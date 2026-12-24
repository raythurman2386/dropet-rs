# Architecture

`dropet-rs` is a five-crate Cargo workspace arranged so that simulation, pixel art, and
host-specific plumbing stay independent and testable.

```
                 ┌────────────────────┐
                 │    dropet-core     │  pure std, no I/O
                 │ pet · blood · rt   │  simulation, save, SFX bits, demo
                 └─────────┬──────────┘
                           │
                 ┌─────────▼──────────┐
                 │   dropet-render    │  dropet-core + png
                 │ canvas · font      │  120×80 frame, palettes, PNG,
                 │ palette · art      │  half-block / Kitty encoders
                 │ png · term         │
                 └───┬───────────┬────┘
                     │           │
          ┌──────────▼───┐   ┌───▼────────────┐   ┌────────────────────┐
          │  dropet-cli  │   │  dropet-web    │   │  dropet-window     │
          │ config/app/  │   │ cdylib wasm    │   │ winit + softbuffer │
          │ terminal/snd │   │ export table   │   │ reuses cli config  │
          └──────────────┘   └───┬────────────┘   └────────────────────┘
                                 │
                           web/ + docs/ host
```

## Layer contracts

### `dropet-core`
- **No dependencies; no clocks, no filesystem, no stdout.** Times are passed as `i64` unix
  seconds or `f64` animation seconds, so every function is deterministic and unit-testable.
- `pet.rs`: `PetState`, `Advance`, `pet_advance` (analytic offline catch-up, zero-crossings
  for care mistakes, digestion, evolution), feed/play/poke/clean rewards, `stage_progress`,
  `pet_serialize`/`pet_parse`. Save keys and clamps are backwards-compatible with the Blood
  build.
- `blood.rs`: the eleven blood-type ids, weights out of 1000, deterministic `blood_roll`
  (SplitMix64 finalizer + hash helpers), `blood_parse`, toast helpers.
- `fx.rs`: shared action ids, animation timings, `PetFx` (all transient anchors), orb
  position/strike helpers and small math helpers.
- `rt.rs`: `Runtime` wraps `PetState + PetFx`; `rt_act` handles eggs/cooldowns/play rounds/
  pokes/feeding/cleaning; `rt_tick` handles hatch/evolve/poop/death/sleep transitions and
  returns "persistent state changed"; `rt_take_sfx` drains the 16-bit `SFX_*` event mask.
- `demo.rs`: the 48 s scripted timeline (`demo_view`, `demo_view_blood`) and
  `demo_sfx_between(_blood)` event windows for silent hosts.

### `dropet-render`
- `canvas.rs`: `Canvas { px: Vec<u32> }` of 120×80 packed `0xRRGGBB`, plus clipped primitives
  (`can_px`, lines, rects, ellipses, discs, additive glow, alpha blend).
- `color.rs`: packed RGB channels, `col_lerp`, `col_mul`, letterbox color.
- `font.rs`: 3×5 bitmap font table and draw/measure helpers (including shadowed overlays).
- `palette.rs`: `Pal` and every palette: classic Blood crimson O+, eight ABO/Rh shades,
  rare jewel tones, Sanguine/Clot/Curdle derivations, dead husk, scene/HUD/bar/toast colors.
- `art.rs`: `render_frame(&mut Canvas, &PetState, &PetFx, sleeping)` draws the whole scene in
  fixed order: background → floor → candle → poops → back orbit halves → shadow → pet (fill,
  outline, gloss, face, ornaments) → scene FX (hearts, morsel, shards, orb, sparkles, Zzz,
  husk smoke) → front orbits → flashes → toast → bar → HUD. No global state.
- `png.rs`: nearest-neighbor scaling, RGB packing, PNG encode via `png` (Fast for live Kitty
  frames, Default for stills), plus a decoder used by parity tests.
- `term.rs`: `term_grid` maps the canvas to character cells; `halfblock_render` sends a full
  first frame then sparse cursor-addressed diffs with 30% full-repaint threshold;
  `kitty_frame` chunks PNG bytes into 4096-char base64 Kitty transfers; `kitty_probe` and
  `kitty_reply_ok` implement active graphics detection.

### `dropet-cli`
- `config.rs`: env-free `parse_args(args, sound_env)` (unit-tested) + `load_config()`;
  `AppConfig` and `save_path_for`.
- `app.rs`: wall/local time helpers, atomic save file writes, `load_pet_live` (reset, `--blood`
  forcing, offline catch-up), `app_status`/`print_status`, `app_shot`, `app_doctor`, `app_main`.
- `terminal.rs`: `RawMode` RAII termios guard, `poll`/`read` stdin, signal flags
  (`SIGINT/SIGTERM/SIGHUP`), Kitty probe, `compute_layout` (Kitty scale up to 6× or full-grid
  half-block fit), `scan_keys`, frame pacing and the interactive loop. Demo mode never
  touches the save; live mode saves on 10 s cadence/state change/exit.
- `sound.rs`: `sfx_bell_count` maps SFX masks to 0–3 BEL bytes; `take_and_ring`.
- Integration tests live in `tests/cli.rs` (subprocess CLI/shot/status/doctor) and
  `tests/pty.rs` (in-process POSIX PTY harness using `posix_openpt`/`TIOCSWINSZ`).

### `dropet-web`
- Export surface is a small C ABI safe to call from JS: allocator (`dropet_alloc`,
  `dropet_free`), state lifecycle (`pet_open`, `pet_close`, `pet_reset`), frame stepping
  (`pet_step`, `pet_render`), input (`pet_click`, `pet_gaze`), persistence
  (`pet_save_text`), demo (`pet_set_demo`) and sound events (`pet_take_sfx`).
- Handles are indices into a static table of `Option<WebState>` instead of raw pointers, so
  null/stale handles return defaults rather than dereferencing freed memory.
- `web/app.js` owns only browser concerns: canvas RGBA copy, pointer/keyboard mapping,
  `localStorage` save text, Sound toggle persistence and a no-asset Web Audio synth driven by
  `pet_take_sfx` bits. Demo mode accumulates `demo_sfx_between` bits from `pet_step`. It also
  handles `beforeinstallprompt`/iOS install hinting and registers `./sw.js` with
  `updateViaCache: 'none'`; an existing controller being replaced triggers one save + reload
  (first install/claim does not reload). Details: [PWA.md](PWA.md).
- **PWA assets:** `web/manifest.webmanifest` (relative `id`/`start_url`/`scope`, standalone,
  theme/ink colors, `launch_handler: focus-existing`, 192/512 any icons, 512 maskable,
  wide/narrow screenshots); `web/icons/` PNGs (generated by dev tool `tools/make-icons.sh`);
  `web/screenshots/`; `web/sw.template.js` with a `__BUILD_HASH__` placeholder.
- `tools/build-web.sh` compiles release wasm, stages HTML/JS/wasm/manifest/icons/screenshots
  in `docs/`, hashes the precached shell, and writes `docs/sw.js` with cache name
  `dropet-rs-shell-<hash>`. The SW precaches 9 shell URLs atomically, serves cache-first for
  exact shell URLs and cached index for app navigations, deletes only its own cache prefix,
  then `skipWaiting()`+`clients.claim()` for automatic updates. `tools/check-pwa.mjs` validates
  manifest fields, PNG dimensions/aspect rules, links and precache targets.

### `dropet-window`
- Reuses `dropet-cli::config` and app helpers (`load_pet_live`, `sleeping_at`, `app_status`,
  `pet_save_file`).
- winit `ApplicationHandler`: window setup in `resumed`, frame pacing via `about_to_wait`
  (`ControlFlow::WaitUntil`), input in `window_event`, graceful save in `exiting`.
- softbuffer software framebuffer: each redraw fills letterbox `#0b0710`, copies the canvas
  at integer nearest-neighbor scale `min(w/120, h/80)` (clamped 1..12), presents. Scale and
  pointer mapping use the same formula so clicks land accurately at any window size.
- Window attrs: title `dropet`, logical size `120*S x 80*S` (S = `--scale` clamped 2..8),
  `with_window_level(AlwaysOnTop)`, decorations off + top-left position for `--borderless`.
- Keys: F feed, P play/swing, Space poke/swing, C wash, N new egg when dried, Q/Esc quit;
  right-click quits; double-click top-right HUD corner quits; numbers 1–4 mirror actions.
  `DROPET_WINDOW_TEST_FRAMES=N` is a smoke-test hook that exits cleanly after N frames.

## Where to add things

- New care rule / species: add fields to `PetState` in `dropet-core/src/pet.rs` (update
  `Default`, `pet_serialize`, `pet_parse` with forgiving clamps, and tests) and, if it needs
  transient visuals, add an anchor to `PetFx` + runtime setter in `rt.rs`.
- New animation layer: draw it in `art.rs` at the appropriate depth order and add a
  deterministic frame test. If hosts need timing, expose the anchor through `PetFx`.
- New sound cue: define a bit in `rt.rs`, raise it at the event, add a bell policy row in
  `dropet-cli/src/sound.rs` if terminal feedback is wanted, and a synth branch in
  `web/app.js`.
- New host: depend only on `dropet-core`/`dropet-render` (or reuse `dropet-cli::app`/`config`
  for native save/time helpers), drive `Runtime` from wall time, render to a `Canvas`, and
  consume `rt_take_sfx`.

## Save format

Key=value lines starting with `dropet=1`:

```
dropet=1, v, gen, stage, form, blood, dead, born, stage_at, hatched, dead_at, last_seen,
hunger_m, joy_m, bond, care_stage, mistakes, zero_since, h_zero_since, j_zero_since,
h_mistake, j_mistake, weight, poops, poops_due, poop_due_at, egg_pokes, feeds, plays,
pokes, cleans
```

Hearts are stored as milli-hearts; missing/out-of-range values get forgiving defaults
(unknown blood rolls at next hatch; unknown stage clamps; adult with no form derives form from
mistakes). Saves are interchangeable with the Blood implementation.

## Web ABI

| JS call | Signature (wasm) | Purpose |
|---|---|---|
| `dropet_alloc` / `dropet_free` | `(size) -> ptr` / `(ptr, size)` | linear-memory buffers for JS |
| `pet_open` | `(save_ptr, save_len, now, hour, demo) -> handle` | load/advance/init runtime |
| `pet_close` | `(handle) -> bool` | free state slot |
| `pet_set_demo` | `(handle, demo) -> bool` | toggle scripted reel; resets SFX clock |
| `pet_step` | `(handle, now, t, hour) -> u32` | tick live state or accumulate demo SFX |
| `pet_take_sfx` | `(handle) -> u32` | drain SFX event bits |
| `pet_render` | `(handle, now, t, out_ptr, out_len) -> u32` | write 120×80 RGBA (38,400 bytes) |
| `pet_click` | `(handle, cx, cy, now) -> u32` | map tap/button to actions; 1 if saved state changed |
| `pet_gaze` | `(handle, cx, cy, inside) -> bool` | pointer-follow gaze |
| `pet_save_text` | `(handle, out_ptr, out_len) -> u32` | serialize save text |
| `pet_reset` | `(handle, now) -> u32` | fresh egg (generation +1) |

`wasm32-unknown-unknown` release cdylib has **zero imports** and exports `memory`.
