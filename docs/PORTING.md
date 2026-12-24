# Porting notes: Blood `dropet` → pure-Rust `dropet-rs`

Reference implementation: [raythurman2386/dropet](https://github.com/raythurman2386/dropet)
(Blood 0.0.19, branch `main`, commit `d45ff39`; local checkout was `/mnt/development/dropet`).
The Rust port preserves deterministic behaviour and exact pixels, then applies the small
cleanups listed at the bottom. Performance results are in
[docs/BENCHMARKS.md](BENCHMARKS.md).

## What was ported directly

| Blood source | Rust destination | Notes |
|---|---|---|
| `pet.blood` | `crates/dropet-core/src/pet.rs` + `blood.rs` | same constants, algorithms, clamps, save key names and order |
| `rt.blood` | `crates/dropet-core/src/rt.rs` (+ `fx.rs`) | same cooldown logic, toast strings, SFX bits |
| `demo.blood` | `crates/dropet-core/src/demo.rs` | same 48 s timeline and SFX event windows |
| `art.blood` | `crates/dropet-render/src/art.rs`, `palette.rs` | same draw order, math, palettes and ornaments |
| `font.blood`, `canvas.blood`, `color.blood` | `font.rs`, `canvas.rs`, `color.rs` | primitives kept literal so floating rounding matches |
| `png.blood` | `png.rs` | uses the pure-Rust `png` crate instead of hand-written zlib; tests compare decoded pixels |
| `output.blood` | `term.rs` | half-block diff algorithm and Kitty base64 chunking ported verbatim |
| `app.blood` | `dropet-cli/src/{config,app,terminal,sound,lib}.rs` | flags, help, status/shot/doctor, raw terminal loop |
| `window/main.blood` | `dropet-window/src/main.rs` | same input mapping/gaze/actions, new winit+softbuffer host |
| `web/main.blood` | `dropet-web/src/lib.rs` | same ABI semantics, safe handle table, `dropet_alloc`/`dropet_free` |
| `web/index.html`, `web/app.js` | `crates/dropet-web/web/` | browser glue only; allocator names and branding updated |

## Parity evidence

### Pixel parity

Before writing Rust, 60 reference PNGs were captured from the Blood binary into
`crates/dropet-render/tests/golden/`:

- `t_00_40.png` … `t_46_00.png` — 51 moments across the 48 s demo reel (egg cracks, hatch
  pop, baby feed/chomp/refuse frames, child orb game at each hit/win, clean sparkles, every
  evolution morph, Sanguine/Clot/Curdle ornaments, sleep Zzz and orbit phases).
- `bombay_hatch.png`, `bombay_baby.png`, `vel_teen.png`, `rhnull_sanguine.png`,
  `rhnull_curdle.png`, `abpos_teen.png`, `abneg_teen.png`, `apos_egg.png` — rare/common
  blood palettes, HUD codes, hover sparkle, rare confetti and the platinum crown.
- `scale2_rhnull_hatch.png` — nearest-neighbor 2× output.

`art::tests::matches_blood_golden_frames_pixel_for_pixel` renders each case and fails on the
first differing byte; all 60 are pixel-identical. CLI test `demo_shots_match_reference_pixels`
additionally runs the built binary with `--shot` for a subset and compares decoded PNGs.
A separate ad-hoc check against the Blood binary matched 7/7 `--shot --scale 2` cases
(including Rh-null hatch/sanguine/curdle, Bombay baby, Vel teen, child play, sleep).

### Behaviour tests

- Every core unit test from the Blood tests was ported (19 core tests), including exact
  distribution bounds for 10,000 `blood_roll` seeds, analytic offline zero-crossings, save
  round-trips/clamps, runtime cooldown/play/SFX assertions and demo rotation/SFX windows.
- 4 renderer primitive tests + 13 art/palette tests + 4 CLI unit tests + 4 web ABI tests +
  2 window tests.
- Blood's Python PTY harness smokes were replaced with pure-Rust PTY integration tests in
  `crates/dropet-cli/tests/pty.rs`: half-block demo output and terminal restore, Kitty probe
  and chunked PNG frame, auto fallback when the probe goes unanswered, and interactive
  3-poke rare hatch with save persistence + BEL blips.
- **Total: 49 tests** (`cargo test --workspace`), plus `cargo clippy -D warnings` clean.
- **Performance:** `docs/BENCHMARKS.md` records the head-to-head benchmarks against the Blood
  build (WASM size/throughput, CLI latency, terminal PTY CPU/RSS/bytes, window CPU/RSS) and
  the reproduction scripts live in `tools/benchmarks/`.
- **PWA:** `docs/PWA.md` documents the manifest, icons/screenshots, generated service worker
  and auto-update policy. `node tools/check-pwa.mjs` runs the static integrity checks; headless
  Chrome verified installability errors empty, SW scope/caches, offline reload and automatic
  update reload on a local `/dropet-rs/` subpath.

### Host verification

- **Browser:** `tools/build-web.sh` builds a **zero-import** release wasm (126,390 bytes at
  this checkpoint, displayed as 126 KB in the page footer). Headless Chrome CDP smoke against
  the local `docs/` server verified: page loads with no console errors, WASM exports present,
  3 canvas clicks hatch the egg and save `stage=1` with a valid rolled `blood=`, Web Audio
  oscillators are synthesised (`AudioContext` + note envelopes), mute/unmute and `M` persist
  `dropet.sound.v1`, the demo toggle disables live controls and its scripted hatch adds a
  3-note chime after 2.5 s, and returning to live preserves the save and sound preference.
- **Window:** built with winit 0.30 + softbuffer 0.4; smoke-run on both X11/XWayland and
  Wayland with the `DROPET_WINDOW_TEST_FRAMES` hook. X11 run reported
  `closed after 6 frames (6 renders)` with exit 0 and saved the pet; Wayland demo reported
  `closed after 4 frames (3 renders)`.

## Deliberate differences / cleanups

1. **`--reset --status` generation bug fixed.** In the Blood CLI, the reset branch saved a
   new egg and then called `app_status`, whose `load_pet_live` applied `cfg.reset` a second
   time, bumping the generation twice. Rust prints the freshly saved egg directly once.
   Tested in `cli.rs`.
2. **Dead code removed.** Two impossible conditions (`now <= last_seen` followed by
   `now > last_seen`, and `t >= 8.0 && t < 7.0`) were dropped; no behaviour change.
3. **Rust idioms where semantics are identical.** `Range::contains`, `f64::clamp` and
   collapsible `else if` branches were used to satisfy clippy; golden parity confirms exact
   output. Version string in the usage header comes from `CARGO_PKG_VERSION`.
4. **Web ABI allocator renamed** to `dropet_alloc`/`dropet_free` (one size argument) and
   handles are table indices instead of raw boxed pointers; all `pet_*` functions keep the
   same parameter order and semantics.
5. **Window host:** software framebuffer via winit/softbuffer replaces Blood's `pkg/ui`
   wgpu-native host. Borderless is a no-decoration top-left always-on-top window rather than
   X11 override-redirect; double-click HUD corner and right-click quit remain. Window audio
   is not wired yet.
6. **PNG compression:** `png` crate produces different compressed bytes than Blood's zlib
   writer, so parity checks decode pixels rather than comparing PNG container bytes.
7. **Terminal sound** remains opt-in BEL blips with the same 0/1/2/3 mapping. No change to
   save format, default paths, sound keys, or CLI flags.

## How to re-verify a change

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
./tools/check.sh
```

For a new visual feature, capture a new reference PNG (if comparing against the Blood
implementation) into `crates/dropet-render/tests/golden/` and add it to `GOLDEN_TIMES` or
`GOLDEN_BLOOD` in `art.rs`. Keep `dropet-core` and `dropet-render` free of host I/O.
