// dropet web host: the pet itself (simulation + 120x80 pixel renderer) is the Rust-compiled
// WebAssembly module `dropet_web.wasm`. This file only bridges the browser: canvas pixels,
// pointer/keyboard/buttons, localStorage save text, the demo/live toggle, tiny Web Audio
// blips synthesised from the runtime's sound-effect event bits (no audio assets), and PWA
// plumbing (install affordance + service-worker registration/auto-update).
(() => {
  'use strict';

  const W = 120, H = 80, PIX = W * H * 4;
  const SAVE_KEY = 'dropet.save.v1';
  const SOUND_KEY = 'dropet.sound.v1';
  const SAVE_CAP = 8192;
  const NATIVE_FPS = 20;
  // Mirrors rt.blood SFX_* event bits (returned by pet_take_sfx).
  const SFX = {
    HATCH: 1, RARE: 2, FEED: 4, REFUSE: 8, POKE: 16, ANNOY: 32, WASH: 64, PLAY: 128,
    HIT: 256, WIN: 512, MISS: 1024, EVOLVE: 2048, NEW_EGG: 4096, SLEEP: 8192, WAKE: 16384,
    DEATH: 32768,
  };

  const $ = (id) => document.getElementById(id);
  const canvas = $('screen');
  const ctx = canvas.getContext('2d', { alpha: false });
  const image = ctx.createImageData(W, H);
  const errBox = $('error');
  const badge = $('badge');
  const modeLabel = $('mode-label');
  const saveLabel = $('save-label');
  const hint = $('hint');
  const dot = $('dot');
  const installBtn = $('btn-install');
  const installNote = $('install-note');
  const buttons = {
    feed: $('btn-feed'),
    play: $('btn-play'),
    poke: $('btn-poke'),
    wash: $('btn-wash'),
    demo: $('btn-demo'),
    fresh: $('btn-new'),
    sound: $('btn-sound'),
  };
  // logical canvas coordinates of the in-art bottom bar buttons (x: 4/32/60/88, y: 70..77)
  const BAR = {
    feed: [17, 74],
    play: [45, 74],
    poke: [73, 74],
    wash: [101, 74],
  };

  let e = null;
  let handle = 0n;
  let outPtr = 0, saveInPtr = 0, saveOutPtr = 0;
  let mode = 'live'; // 'live' | 'demo'
  let liveAnim = 0, demoAnim = 0;
  let lastFrameMs = 0, lastLiveDraw = 0, lastDemoDraw = 0;
  let saveTimer = 0, lastSaveAt = 0;
  let storageOK = true;
  let soundOn = true;
  let audioCtx = null, masterGain = null;
  let installPrompt = null;
  let reloadingForSw = false;

  function fail(message) {
    errBox.hidden = false;
    errBox.textContent = message;
  }

  function nowSec() { return BigInt(Math.floor(Date.now() / 1000)); }
  function localHour() { return BigInt(new Date().getHours()); }

  function setSaveLabel(text) { saveLabel.textContent = text; }

  // ---- PWA: install affordance, service worker registration and auto-update ---------------
  // Decisions for dropet-rs: same origin storage as the Blood dropet page is intentional;
  // no update prompt UI (a new worker takes over and an already-controlled page reloads once
  // after flushing the save); no export/import migration (iOS Home Screen apps have separate
  // storage; a fresh pet there is expected).
  function isStandalone() {
    try {
      if (window.matchMedia && window.matchMedia('(display-mode: standalone)').matches) return true;
    } catch (_) {}
    return window.navigator.standalone === true;
  }

  function isAppleMobile() {
    const ua = navigator.userAgent || '';
    return /iPad|iPhone|iPod/.test(ua) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
  }

  function refreshInstallUi() {
    const standalone = isStandalone();
    document.documentElement.classList.toggle('standalone', standalone);
    if (!installBtn) return;
    if (standalone) {
      installBtn.hidden = true;
      if (installNote) installNote.hidden = true;
      return;
    }
    const iosHint = isAppleMobile() && !installPrompt;
    installBtn.hidden = !(installPrompt || iosHint);
    installBtn.textContent = installPrompt ? 'Install app' : 'Add to Home Screen';
  }

  function wireInstallUi() {
    window.addEventListener('beforeinstallprompt', (ev) => {
      ev.preventDefault();
      installPrompt = ev;
      refreshInstallUi();
    });
    window.addEventListener('appinstalled', () => {
      installPrompt = null;
      if (installNote) installNote.hidden = true;
      refreshInstallUi();
    });
    if (installBtn) {
      installBtn.addEventListener('click', async () => {
        if (installPrompt) {
          const ev = installPrompt;
          installPrompt = null;
          refreshInstallUi();
          try {
            ev.prompt();
            await ev.userChoice;
          } catch (_) {}
          refreshInstallUi();
        } else if (isAppleMobile() && installNote) {
          installNote.hidden = !installNote.hidden;
        }
      });
    }
    try {
      const mq = window.matchMedia && window.matchMedia('(display-mode: standalone)');
      if (mq) {
        if (mq.addEventListener) mq.addEventListener('change', refreshInstallUi);
        else if (mq.addListener) mq.addListener(refreshInstallUi);
      }
    } catch (_) {}
    refreshInstallUi();
  }

  async function registerServiceWorker() {
    if (!('serviceWorker' in navigator)) return;
    if (location.protocol !== 'http:' && location.protocol !== 'https:') return;
    let controlled = !!navigator.serviceWorker.controller;
    navigator.serviceWorker.addEventListener('controllerchange', () => {
      // First claim on a fresh install needs no reload; a replacement of the controlling
      // worker means the shell updated. Flush the live pet, then reload onto the new shell.
      if (!controlled) {
        controlled = true;
        return;
      }
      if (reloadingForSw) return;
      reloadingForSw = true;
      try { saveNow(); } catch (_) {}
      location.reload();
    });
    try {
      const reg = await navigator.serviceWorker.register('./sw.js', { updateViaCache: 'none' });
      const check = () => { reg.update().catch(() => {}); };
      document.addEventListener('visibilitychange', () => { if (!document.hidden) check(); });
      window.addEventListener('online', check);
      setInterval(check, 60 * 60 * 1000);
    } catch (err) {
      console.warn('dropet: service worker registration failed', err);
    }
  }

  function saveNow() {
    if (!e || handle === 0n || mode !== 'live') return;
    try {
      const n = e.pet_save_text(handle, saveOutPtr, SAVE_CAP);
      if (!n) return;
      const bytes = new Uint8Array(e.memory.buffer, saveOutPtr, n);
      const text = new TextDecoder().decode(bytes);
      if (storageOK) {
        try {
          localStorage.setItem(SAVE_KEY, text);
          setSaveLabel('saved in this browser');
        } catch (_) {
          storageOK = false;
          setSaveLabel('session only (storage blocked)');
        }
      }
      lastSaveAt = Date.now();
    } catch (err) {
      console.error('dropet save failed', err);
    }
  }

  function saveSoon() {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => { saveTimer = 0; saveNow(); }, 350);
  }

  function readStoredSave() {
    try {
      const s = localStorage.getItem(SAVE_KEY) || '';
      return s;
    } catch (_) {
      storageOK = false;
      setSaveLabel('session only (storage blocked)');
      return '';
    }
  }

  // ---- sound: preference (localStorage) + lazy Web Audio synth ----------------------------
  function readSoundPref() {
    try { return localStorage.getItem(SOUND_KEY) !== '0'; } catch (_) { return true; }
  }

  function saveSoundPref() {
    try { localStorage.setItem(SOUND_KEY, soundOn ? '1' : '0'); } catch (_) {}
  }

  function refreshSoundUi() {
    if (!buttons.sound) return;
    buttons.sound.textContent = soundOn ? 'Sound: on' : 'Sound: off';
    buttons.sound.setAttribute('aria-pressed', soundOn ? 'true' : 'false');
  }

  // Must be first called from a user gesture (click/key) so browsers allow playback.
  function ensureAudio() {
    if (!soundOn) return null;
    try {
      if (!audioCtx) {
        const AC = window.AudioContext || window.webkitAudioContext;
        if (!AC) return null;
        audioCtx = new AC();
        masterGain = audioCtx.createGain();
        masterGain.gain.value = 0.085; // gentle overall level: blips, not beeps
        masterGain.connect(audioCtx.destination);
      }
      if (audioCtx.state === 'suspended') {
        const p = audioCtx.resume();
        if (p && p.catch) p.catch(() => {});
      }
      return audioCtx;
    } catch (_) {
      return null;
    }
  }

  function note(ctx, freq, at, dur, type, gain, slideTo) {
    const osc = ctx.createOscillator();
    const g = ctx.createGain();
    osc.type = type || 'sine';
    osc.frequency.setValueAtTime(freq, at);
    if (slideTo) osc.frequency.exponentialRampToValueAtTime(slideTo, at + dur);
    g.gain.setValueAtTime(0.0001, at);
    g.gain.exponentialRampToValueAtTime(gain || 0.5, at + 0.012);
    g.gain.exponentialRampToValueAtTime(0.0001, at + dur);
    osc.connect(g);
    g.connect(masterGain);
    osc.start(at);
    osc.stop(at + dur + 0.03);
  }

  function notes(ctx, seq, type, gain) {
    const t0 = ctx.currentTime + 0.012;
    for (const n of seq) note(ctx, n[0], t0 + n[1], n[2], type, gain, n[3]);
  }

  function playSfx(bits) {
    if (!bits || !soundOn) return;
    const ctx = ensureAudio();
    if (!ctx) return;
    // Larger events subsume the tiny action blip they arrived with.
    if (bits & (SFX.HATCH | SFX.RARE)) bits &= ~SFX.POKE;
    if (bits & SFX.WIN) bits &= ~SFX.HIT;
    if (bits & SFX.DEATH) {
      notes(ctx, [[329.63, 0, 0.16], [261.63, 0.15, 0.18], [196, 0.32, 0.34]], 'triangle', 0.55);
      bits &= ~(SFX.POKE | SFX.HIT | SFX.WIN | SFX.PLAY);
    }
    if (bits & SFX.RARE) {
      // shimmering four-note fanfare for Bombay / Vel-negative / Rh-null
      notes(ctx, [[659.25, 0, 0.12], [830.61, 0.08, 0.12], [987.77, 0.16, 0.12], [1318.51, 0.24, 0.3]], 'triangle', 0.6);
      notes(ctx, [[1975.53, 0.32, 0.3]], 'sine', 0.26);
      bits &= ~SFX.HATCH;
    }
    if (bits & SFX.HATCH) notes(ctx, [[523.25, 0, 0.09], [659.25, 0.07, 0.09], [783.99, 0.14, 0.17]], 'sine', 0.52);
    if (bits & SFX.EVOLVE) {
      notes(ctx, [[392, 0, 0.26, 783.99]], 'triangle', 0.5);
      notes(ctx, [[783.99, 0.1, 0.24, 1174.66]], 'sine', 0.22);
    }
    if (bits & SFX.WIN) notes(ctx, [[523.25, 0, 0.09], [659.25, 0.07, 0.09], [783.99, 0.14, 0.09], [1046.5, 0.21, 0.26]], 'sine', 0.52);
    if (bits & SFX.PLAY) notes(ctx, [[392, 0, 0.07], [523.25, 0.06, 0.07], [659.25, 0.12, 0.1]], 'triangle', 0.42);
    if (bits & SFX.HIT) notes(ctx, [[1174.66, 0, 0.06], [1760, 0.03, 0.09]], 'sine', 0.46);
    if (bits & SFX.MISS) notes(ctx, [[220, 0, 0.11, 164.81]], 'sine', 0.36);
    if (bits & SFX.FEED) notes(ctx, [[293.66, 0, 0.07, 246.94], [246.94, 0.09, 0.09, 220]], 'triangle', 0.5);
    if (bits & SFX.WASH) notes(ctx, [[1318.51, 0, 0.035], [1567.98, 0.06, 0.035], [2093, 0.12, 0.05]], 'sine', 0.3);
    if (bits & SFX.REFUSE) notes(ctx, [[164.81, 0, 0.12, 130.81]], 'square', 0.2);
    if (bits & SFX.ANNOY) notes(ctx, [[196, 0, 0.07], [155.56, 0.09, 0.1]], 'triangle', 0.48);
    if (bits & SFX.NEW_EGG) notes(ctx, [[392, 0, 0.09], [329.63, 0.09, 0.09], [293.66, 0.18, 0.16]], 'sine', 0.42);
    if (bits & SFX.POKE) notes(ctx, [[540, 0, 0.055, 700]], 'sine', 0.36);
    if (bits & SFX.SLEEP) notes(ctx, [[293.66, 0, 0.22, 220]], 'sine', 0.2);
    if (bits & SFX.WAKE) notes(ctx, [[392, 0, 0.12, 523.25]], 'sine', 0.26);
  }

  function flushSfx() {
    if (!e || handle === 0n || !e.pet_take_sfx) return;
    const bits = e.pet_take_sfx(handle) >>> 0;
    if (bits) playSfx(bits);
  }

  function toggleSound() {
    soundOn = !soundOn;
    saveSoundPref();
    refreshSoundUi();
    if (soundOn) {
      const ctx = ensureAudio();
      if (ctx) playSfx(SFX.POKE); // tiny confirmation blip
    }
  }

  function draw() {
    const rgba = new Uint8ClampedArray(e.memory.buffer, outPtr, PIX);
    image.data.set(rgba);
    ctx.putImageData(image, 0, 0);
  }

  function clickAt(cx, cy) {
    if (!e || handle === 0n || mode !== 'live') return 0;
    const changed = e.pet_click(handle, cx, cy, nowSec());
    flushSfx();
    if (changed) saveSoon();
    return changed;
  }

  function flash(name) {
    const b = buttons[name];
    if (!b) return;
    b.classList.add('hit');
    setTimeout(() => b.classList.remove('hit'), 190);
  }

  function pressBar(name) {
    ensureAudio(); // the click is our user gesture; unlock sound before the action
    flash(name);
    const p = BAR[name];
    clickAt(p[0], p[1]);
  }

  function refreshModeUi() {
    const live = mode === 'live';
    for (const k of ['feed', 'play', 'poke', 'wash', 'fresh']) buttons[k].disabled = !live;
    buttons.demo.textContent = live ? 'Watch demo' : 'Back to my pet';
    badge.hidden = live;
    badge.textContent = 'demo';
    badge.classList.toggle('demo', !live);
    modeLabel.textContent = live ? 'Live pet' : 'Demo reel';
    dot.style.background = live ? 'var(--teal)' : 'var(--gold)';
    dot.style.boxShadow = live ? '0 0 8px var(--teal)' : '0 0 8px var(--gold)';
    hint.textContent = live
      ? 'Hover to make its eyes follow you. M toggles the blips.'
      : '48 s loop: egg → hatch → child → Sanguine → Clot → Curdle → sleep. Each loop hatches a new blood type.';
  }

  function toggleDemo() {
    if (!e) return;
    ensureAudio();
    if (mode === 'live') {
      saveNow();
      mode = 'demo';
      demoAnim = 0;
      lastDemoDraw = 0;
      e.pet_set_demo(handle, 1);
    } else {
      mode = 'live';
      lastLiveDraw = 0;
      e.pet_set_demo(handle, 0);
    }
    refreshModeUi();
  }

  function newEgg() {
    if (!e) return;
    ensureAudio();
    if (mode !== 'live') {
      mode = 'live';
      e.pet_set_demo(handle, 0);
      refreshModeUi();
    }
    let ok = true;
    try { ok = window.confirm('Start a fresh egg? Your current drop will be replaced (next generation).'); } catch (_) { ok = true; }
    if (!ok) return;
    const changed = e.pet_reset(handle, nowSec());
    flushSfx();
    if (changed) saveSoon();
    lastLiveDraw = 0;
  }

  function canvasPoint(ev) {
    const r = canvas.getBoundingClientRect();
    return [
      ((ev.clientX - r.left) / r.width) * W,
      ((ev.clientY - r.top) / r.height) * H,
      ev.clientX >= r.left && ev.clientX < r.right && ev.clientY >= r.top && ev.clientY < r.bottom,
    ];
  }

  function wireInput() {
    canvas.addEventListener('pointerdown', (ev) => {
      if (ev.button !== undefined && ev.button !== 0 && ev.pointerType === 'mouse') return;
      ev.preventDefault();
      const [cx, cy] = canvasPoint(ev);
      clickAt(cx, cy);
    });
    canvas.addEventListener('pointermove', (ev) => {
      if (!e || mode !== 'live') return;
      const [cx, cy] = canvasPoint(ev);
      e.pet_gaze(handle, cx, cy, 1);
    });
    canvas.addEventListener('pointerleave', () => {
      if (e && mode === 'live') e.pet_gaze(handle, 0, 0, 0);
    });
    buttons.feed.addEventListener('click', () => pressBar('feed'));
    buttons.play.addEventListener('click', () => pressBar('play'));
    buttons.poke.addEventListener('click', () => pressBar('poke'));
    buttons.wash.addEventListener('click', () => pressBar('wash'));
    buttons.demo.addEventListener('click', toggleDemo);
    buttons.fresh.addEventListener('click', newEgg);
    buttons.sound.addEventListener('click', toggleSound);
    window.addEventListener('pointerdown', ensureAudio, { passive: true });

    window.addEventListener('keydown', (ev) => {
      if (ev.metaKey || ev.ctrlKey || ev.altKey) return;
      const tag = ev.target && ev.target.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      // Let focused HTML buttons handle Space/Enter themselves.
      if ((ev.key === ' ' || ev.key === 'Enter') && tag === 'BUTTON') return;
      if (ev.key === 'm' || ev.key === 'M') { ev.preventDefault(); toggleSound(); return; }
      if (mode !== 'live') {
        if (ev.key === 'Escape') { ev.preventDefault(); toggleDemo(); }
        return;
      }
      const k = ev.key;
      if (k === 'f' || k === 'F' || k === '1') { ev.preventDefault(); pressBar('feed'); }
      else if (k === 'p' || k === 'P' || k === '2') { ev.preventDefault(); pressBar('play'); }
      else if (k === ' ' || k === 'x' || k === 'X' || k === '3') { ev.preventDefault(); pressBar('poke'); }
      else if (k === 'c' || k === 'C' || k === 'w' || k === 'W' || k === '4') { ev.preventDefault(); pressBar('wash'); }
    });

    // Save whenever the page is being hidden/closed.
    document.addEventListener('visibilitychange', () => { if (document.hidden) saveNow(); });
    window.addEventListener('pagehide', saveNow);
    window.addEventListener('beforeunload', saveNow);
  }

  function loop(ms) {
    requestAnimationFrame(loop);
    if (!e || handle === 0n) return;
    const dt = lastFrameMs ? Math.min(0.12, Math.max(0, (ms - lastFrameMs) / 1000)) : 0.05;
    lastFrameMs = ms;
    if (mode === 'live') {
      liveAnim += dt;
      if (!lastLiveDraw || ms - lastLiveDraw >= 1000 / NATIVE_FPS - 2) {
        lastLiveDraw = ms;
        const dirty = e.pet_step(handle, nowSec(), liveAnim, localHour());
        flushSfx();
        if (dirty) saveSoon();
        e.pet_render(handle, nowSec(), liveAnim, outPtr, PIX);
        draw();
        if (Date.now() - lastSaveAt > 5000) saveNow();
      }
    } else {
      demoAnim += dt;
      if (!lastDemoDraw || ms - lastDemoDraw >= 30) {
        lastDemoDraw = ms;
        e.pet_step(handle, nowSec(), demoAnim, localHour());
        flushSfx();
        e.pet_render(handle, nowSec(), demoAnim, outPtr, PIX);
        draw();
      }
    }
  }

  async function boot() {
    if (!window.WebAssembly) throw new Error('This browser does not support WebAssembly.');
    const res = await fetch('dropet_web.wasm', { cache: 'no-cache' });
    if (!res.ok) throw new Error(`dropet_web.wasm: HTTP ${res.status}`);
    const bytes = await res.arrayBuffer();
    const { instance } = await WebAssembly.instantiate(bytes, {});
    e = instance.exports;
    soundOn = readSoundPref();
    refreshSoundUi();
    outPtr = e.dropet_alloc(PIX);
    saveInPtr = e.dropet_alloc(SAVE_CAP);
    saveOutPtr = e.dropet_alloc(SAVE_CAP);
    if (!outPtr || !saveInPtr || !saveOutPtr) throw new Error('WebAssembly allocator returned null');

    const stored = readStoredSave();
    let saveLen = 0;
    if (stored.length) {
      const enc = new TextEncoder().encode(stored);
      if (enc.length <= SAVE_CAP) {
        new Uint8Array(e.memory.buffer, saveInPtr, enc.length).set(enc);
        saveLen = enc.length;
      }
    }
    handle = e.pet_open(saveInPtr, saveLen, nowSec(), localHour(), 0);
    if (handle === 0n) throw new Error('pet_open failed');

    if (!storageOK) setSaveLabel('session only (storage blocked)');
    else if (!stored.length) saveNow();
    else saveSoon(); // persist offline catch-up

    wireInput();
    refreshModeUi();
    requestAnimationFrame(loop);
    registerServiceWorker();
    if (isStandalone() && navigator.storage && navigator.storage.persist) {
      navigator.storage.persist().catch(() => {});
    }
  }

  wireInstallUi();
  boot().catch((err) => {
    console.error(err);
    const local = location.protocol === 'file:';
    fail(
      'dropet could not start.\n' + (err && err.message ? err.message : String(err)) +
      (local ? '\n\nYou opened this page from file:// — browsers cannot fetch dropet_web.wasm there. Serve the folder over http(s) instead, e.g. `python3 -m http.server`.' : '')
    );
  });
})();
