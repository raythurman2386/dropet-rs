#!/usr/bin/env node
// Microbenchmark the Rust dropet WebAssembly module against the predecessor Blood build.
// Usage (from repo root, after `tools/build-web.sh`):
//   node tools/benchmarks/wasm.mjs [--blood PATH] [--rust PATH] [--frames N]
// Node >= 22 (global BigInt WebAssembly i64 support is standard). Output: JSON + RATIOS line.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const PIX = 120 * 80 * 4;
const SAVE_CAP = 8192;
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');

function arg(name, fallback) {
  const i = process.argv.indexOf(`--${name}`);
  return i >= 0 && process.argv[i + 1] ? process.argv[i + 1] : fallback;
}
const BLOOD = arg('blood', path.join(ROOT, '..', 'dropet', 'docs', 'dropet_web.wasm'));
const RUST = arg('rust', path.join(ROOT, 'docs', 'dropet_web.wasm'));
const N = parseInt(arg('frames', '3600'), 10);

function median(a) { const b = [...a].sort((x, y) => x - y); return b[Math.floor(b.length / 2)]; }

function benchOne(bytes, label) {
  const mod = new WebAssembly.Module(bytes);
  const imports = WebAssembly.Module.imports(mod);
  const exports = WebAssembly.Module.exports(mod).map((e) => e.name);
  const compileMs = [];
  for (let i = 0; i < 20; i++) {
    const fresh = new Uint8Array(bytes); // uncached copy: V8 does lazy wasm compilation
    const t = process.hrtime.bigint();
    new WebAssembly.Module(fresh);
    compileMs.push(Number(process.hrtime.bigint() - t) / 1e6);
  }
  const instMs = [];
  for (let i = 0; i < 80; i++) {
    const t = process.hrtime.bigint();
    new WebAssembly.Instance(mod, {});
    instMs.push(Number(process.hrtime.bigint() - t) / 1e6);
  }
  const e = new WebAssembly.Instance(mod, {}).exports;
  const allocName = exports.includes('blood_alloc') ? 'blood_alloc' : 'dropet_alloc';
  const alloc = (n) => (allocName === 'blood_alloc' ? e.blood_alloc(n, 1) : e.dropet_alloc(n));
  const outPtr = alloc(PIX);
  const savePtr = alloc(SAVE_CAP);
  const now = BigInt(Math.floor(Date.now() / 1000));
  const hour = 12n;
  const frameStep = 1 / 20;
  const frameT = (i) => (i % 960) * frameStep; // 48 s loop at 20 fps

  const openDemo = (demo) => e.pet_open(savePtr, 0, now, hour, demo ? 1 : 0);
  // Warm the JS-to-wasm call sites.
  let h = openDemo(true);
  e.pet_set_demo(h, 1);
  for (let i = 0; i < 240; i++) {
    const t = frameT(i);
    e.pet_step(h, now, t, hour);
    e.pet_render(h, now, t, outPtr, PIX);
    e.pet_take_sfx(h);
  }
  e.pet_close(h);

  const runDemo = () => {
    const hh = openDemo(true);
    e.pet_set_demo(hh, 1);
    const t0 = process.hrtime.bigint();
    for (let i = 0; i < N; i++) {
      const t = frameT(i);
      e.pet_step(hh, now, t, hour);
      e.pet_render(hh, now, t, outPtr, PIX);
      e.pet_take_sfx(hh);
    }
    const dt = Number(process.hrtime.bigint() - t0) / 1e6;
    e.pet_close(hh);
    return dt;
  };
  const demoRuns = [];
  for (let r = 0; r < 4; r++) demoRuns.push(runDemo());
  const demoMed = median(demoRuns);

  const runLive = () => {
    const hh = openDemo(false);
    const t0 = process.hrtime.bigint();
    for (let i = 0; i < N; i++) {
      const t = i * frameStep;
      const ni = now + BigInt(Math.floor(i * frameStep));
      e.pet_step(hh, ni, t, hour);
      e.pet_render(hh, ni, t, outPtr, PIX);
      e.pet_take_sfx(hh);
    }
    const dt = Number(process.hrtime.bigint() - t0) / 1e6;
    e.pet_close(hh);
    return dt;
  };
  const liveRuns = [];
  for (let r = 0; r < 3; r++) liveRuns.push(runLive());
  const liveMed = median(liveRuns);

  // Frame parity at Sanguine adult t=25.0.
  const h2 = openDemo(true);
  e.pet_set_demo(h2, 1);
  e.pet_render(h2, now, 25.0, outPtr, PIX);
  const frame = new Uint8Array(e.memory.buffer, outPtr, PIX).slice();
  let hash = 2166136261 >>> 0;
  for (let i = 0; i < PIX; i++) {
    hash ^= frame[i];
    hash = Math.imul(hash, 16777619) >>> 0;
  }
  e.pet_close(h2);

  return {
    label,
    bytes: bytes.length,
    imports: imports.length,
    exports: exports.length,
    allocName,
    compile_ms: +median(compileMs).toFixed(3),
    instantiate_ms: +median(instMs).toFixed(4),
    demo_ms_total: +demoMed.toFixed(2),
    demo_ms_per_frame: +(demoMed / N).toFixed(4),
    demo_fps: +(N / (demoMed / 1000)).toFixed(0),
    live_ms_per_frame: +(liveMed / N).toFixed(4),
    live_fps: +(N / (liveMed / 1000)).toFixed(0),
    memory_bytes: e.memory.buffer.byteLength,
    frame_hash_t25: hash.toString(16),
  };
}

for (const p of [BLOOD, RUST]) {
  if (!fs.existsSync(p)) {
    console.error(`wasm not found: ${p}`);
    process.exit(1);
  }
}
const blood = benchOne(fs.readFileSync(BLOOD), 'blood');
const rust = benchOne(fs.readFileSync(RUST), 'rust');
console.log(JSON.stringify({ blood, rust }, null, 2));
console.log('RATIOS',
  'demo_speedup(blood/rust)=' + (blood.demo_ms_per_frame / rust.demo_ms_per_frame).toFixed(2),
  'live_speedup(blood/rust)=' + (blood.live_ms_per_frame / rust.live_ms_per_frame).toFixed(2),
  'size_ratio(rust/blood)=' + (rust.bytes / blood.bytes).toFixed(3),
  'same_frame=' + (blood.frame_hash_t25 === rust.frame_hash_t25));
