# dropet-rs

**A clean, pure-Rust port of [dropet](https://github.com/raythurman2386/dropet): a 120×80
pixel-art blood-drop desktop pet.** The same deterministic care simulation, eleven blood
types, procedural pixel renderer, sound-effect event bits and 48-second demo reel, rebuilt as
an idiomatic Cargo workspace with zero Blood source in the product.

### ▶ [Play the pure-Rust WASM build in your browser →](https://raythurman2386.github.io/dropet-rs/)

Installable PWA: Chrome/Edge show **Install app**; on iPhone/iPad use Share → **Add to Home
Screen**. After first load the app shell works offline.

[Repo](https://github.com/raythurman2386/dropet-rs) · [Architecture](docs/ARCHITECTURE.md) ·
[PWA notes](docs/PWA.md) · [Porting notes & parity](docs/PORTING.md) ·
[Benchmarks](docs/BENCHMARKS.md) · [Notices](NOTICE.md) · [MIT License](LICENSE)

- **Terminal pet** (`dropet`): truecolor half-block fallback or Kitty graphics, raw-mode
  TUI, save files, `--status`/`--shot`/`--doctor`, optional terminal bell blips.
- **Browser pet / installable PWA** (`dropet-web` + `web/`): the same core and renderer
  compiled to a zero-import `wasm32-unknown-unknown` module; tiny JS host for pixels, input,
  `localStorage`, Web Audio blips, install prompt and offline service-worker shell
  (manifest, maskable icons, screenshots).
- **Native desktop widget** (`dropet-window`): always-on-top software-rendered window
  (winit + softbuffer) with pointer-following eyes and `--borderless` mode.

No Blood toolchain, vendored UI toolkit, Python or Node is required to build or run it.

## Workspace layout

```
dropet-rs/
├── Cargo.toml                     workspace + shared dependencies/release profile
├── Cargo.lock
├── crates/
│   ├── dropet-core/               pure std; zero dependencies
│   │   ├── blood.rs               11 blood types, weights, weighted roll, parse, toasts
│   │   ├── fx.rs                  action ids, timings, PetFx anchors, orb helpers
│   │   ├── pet.rs                 deterministic care simulation + save format
│   │   ├── rt.rs                  actions, cooldowns, toasts, SFX event bits, sleep
│   │   └── demo.rs                48 s showcase timeline + scripted SFX windows
│   ├── dropet-render/             depends on dropet-core + png only
│   │   ├── color.rs canvas.rs     packed RGB math; 120×80 canvas primitives
│   │   ├── font.rs                3×5 hand-drawn pixel font
│   │   ├── palette.rs             blood-type and care-form palettes
│   │   ├── art.rs                 complete procedural frame renderer
│   │   ├── png.rs                 PNG snapshots + decoder (tests/tools)
│   │   └── term.rs                half-block differential grid + Kitty protocol encoder
│   ├── dropet-cli/                binary `dropet` (lib + bin + integration tests)
│   │   ├── config.rs              flags, env, USAGE
│   │   ├── app.rs                 save file, offline catch-up, status/shot/doctor/entry
│   │   ├── terminal.rs            raw mode, Kitty probe, layout, keys, render loop
│   │   └── sound.rs               terminal BEL blip policy
│   ├── dropet-web/                cdylib `wasm32-unknown-unknown` + static PWA host
│   │   ├── src/lib.rs             C ABI export surface + allocator exports
│   │   └── web/                   index.html, app.js, manifest.webmanifest,
│   │                              sw.template.js, icons/, screenshots/
│   └── dropet-window/             binary `dropet-window` (winit + softbuffer)
├── docs/                          GitHub Pages site (incl. generated sw.js + PWA assets)
│                                  + architecture/PWA/porting/benchmark notes
├── tools/                         check.sh, build-web.sh, run-window.sh, check-pwa.mjs,
│                                  make-icons.sh
│   └── benchmarks/                reproducible Blood-vs-Rust benchmark scripts
├── .github/workflows/ci.yml       fmt, clippy, tests and web build on GitHub Actions
└── crates/dropet-render/tests/golden/   60 reference PNG frames for pixel parity
```

Dependency direction is strictly layered:

```
dropet-core   (no deps)
     ▲
dropet-render (dropet-core, png)
     ▲                  ▲
dropet-cli          dropet-web      dropet-window
(libc, chrono)      (wasm cdylib)   (+ winit, softbuffer, dropet-cli app/config helpers)
```

`dropet-core` and `dropet-render` contain no I/O, clocks or host types. Every host drives
the same `Runtime`/`render_frame` pair, so behaviour and pixels are shared end to end.

More detail: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md),
[docs/PORTING.md](docs/PORTING.md) and [docs/BENCHMARKS.md](docs/BENCHMARKS.md).

## Quick start

Requires a Rust toolchain (tested on 1.100.1) with the `wasm32-unknown-unknown` target for
the browser build.

```sh
cargo build --release --workspace

# Terminal pet
./target/release/dropet                    # live (Kitty graphics or half-blocks, auto-detected)
./target/release/dropet --sound            # opt-in BEL blips (--mute silences)
./target/release/dropet --demo             # 48 s scripted showcase loop
./target/release/dropet --status           # state, blood type, growth gates
./target/release/dropet --reset --blood Bombay
./target/release/dropet --demo --at 2.9 --blood Rh-null --scale 2 --shot rare.png

# Native always-on-top desktop widget (X11/XWayland for always-on-top)
./tools/run-window.sh
./tools/run-window.sh --demo --blood Vel
./tools/run-window.sh --borderless

# Pure-Rust WebAssembly + installable offline PWA host (staged to docs/)
./tools/build-web.sh
node tools/check-pwa.mjs                  # static manifest/icons/SW integrity check
python3 -m http.server 8080 -d docs       # open http://127.0.0.1:8080/
# For GitHub-Pages-style subpath testing, serve a parent dir containing dropet-rs/ (copy of docs)
```

`--help` prints all flags. The CLI/save/sound/blood/demo flags match the Blood version:
`--demo`, `--at SECS`, `--shot PATH`, `--scale N`, `--status`, `--reset`, `--save PATH`,
`--sleep`, `--awake`, `--blood TYPE`, `--sound`, `--mute`, `--mode auto|kitty|halfblock`,
`--fps N`, `--doctor`, `--version`, `--help`. `DROPET_SAVE` and `DROPET_SOUND` work as before;
the default save is `${XDG_DATA_HOME:-~/.local/share}/dropet/pet.save` in the same plain-text
format (including `blood=0..10`) as the Blood build.

## Feature parity

- **Care loop:** egg → baby → child → teen → adult; 4 hunger + 4 joy hearts; care gates based
  on both age and care earned; feeding, poking, washing poops, orb mini-game; sleep schedule
  (23:00–06:59 local, ¼ drain); 8-minute care mistakes; 12-hour drying out; offline analytic
  catch-up at the 24 h average sleep factor; generation counter. Deterministic roll helpers
  (`hash2`, `hash3`, `blood_roll`) match the reference bit-for-bit.
- **Blood types:** 11 types rolled once at hatch and stored in the save; O+/A+ common, B+/AB+
  rarer, Rh-negative deeper shades, and rare Bombay/Vel-negative/Rh-null (5% total) with
  emerald/magenta/gold palettes, RARE toast, typed shatter shards/confetti and a platinum
  crown on golden Rh-null Sanguine. `--blood TYPE` forces a type; the demo rotates through all
  eleven per 48 s loop.
- **Renderer:** all 120×80 scene layers ported: gradient/halo/spore backdrop, ledge, candle,
  poops, HUD with hearts/type code/progress rail, action bar, radial-profile drop body with
  morphing stages, outlines/gloss, Grok-style tick faces, all eye/mouth styles, tears, rosy
  cheeks, mould/cracks, crown, Sanguine/Clot/Curdle ornamentation, orbiting comet loops,
  feed morsel, play orb, sparkles/hearts/confetti, toast text, sleep Zzz, husk smoke.
- **Runtime & sound events:** 16 SFX bits in `rt.blood` → `dropet_core::rt::SFX_*`, raised
  for every action family and consumed by hosts. Terminal BEL counts (1/2/3) match; browser
  Web Audio synth (oscillator + gain envelopes) and Sound toggle/`M` preference match.
- **Hosts:** terminal half-block differential renderer + Kitty PNG chunked transfer; browser
  C ABI (`pet_open`, `pet_step`, `pet_render`, `pet_click`, `pet_gaze`, `pet_save_text`,
  `pet_reset`, `pet_set_demo`, `pet_take_sfx`, `pet_close`) with zero WASM imports; native
  window with pointer gaze, clicks, keyboard, titlebar/borderless, always-on-top.
- **Demo:** same 48 s timeline and scripted sound windows; `--blood` affects palette, hatch
  toast and rare chime.

## Installable PWA & offline support

The browser build is a full installable PWA (details: [docs/PWA.md](docs/PWA.md)):

- **Manifest** (`manifest.webmanifest`): relative `id`/`start_url`/`scope` `./` (works under
  `/dropet-rs/`), `display: standalone`, ink theme/background, `launch_handler:
  focus-existing`, 192/512 `any` PNG icons, 512 `maskable`, Apple touch icon, and desktop
  (`wide`) + phone (`narrow`) screenshots for Chrome's richer install UI.
- **Install UI:** captures `beforeinstallprompt` into an **Install app** button; on iPhone/iPad
  shows **Add to Home Screen** with a Share → Add to Home Screen hint; hides itself in
  standalone mode. Safe-area padding and viewport-fit cover handle notches/status bars.
- **Offline service worker:** generated `docs/sw.js` precaches the complete app shell
  (`index.html`, `app.js?v=2`, 126 KB wasm, manifest, icons) into a hash-versioned
  `dropet-rs-shell-<buildhash>` cache. Cache-first for the shell, cached index for app
  navigations, network untouched for non-shell requests. Cache cleanup only touches the
  `dropet-rs-shell-` prefix because `raythurman2386.github.io` hosts other project sites.
- **Updates without UX:** a new worker installs atomically, calls `skipWaiting()` and
  `clients.claim()`; an already-controlled page flushes its pet save and reloads once onto the
  new shell. `updateViaCache: 'none'` + visibility/online/hourly checks work around GitHub
  Pages' `max-age=600`. First install does not reload.
- **Decisions:** shared pet save across `/dropet/` and `/dropet-rs/` (same origin,
  `dropet.save.v1` / `dropet.sound.v1`) is intentional; no export/import migration (iOS Home
  Screen apps have separate storage and start fresh); no background simulation (Rust wasm
  offline catch-up handles elapsed time); no push notifications.
- **Offline use:** load once online, then reload/launch offline — shell and wasm come from
  cache, the save stays in `localStorage`, and the pet catches up from the clock.

### Intentional differences / fixes in the Rust port

- `--reset --status` bumps the generation **once** (the Blood implementation reset again while
  loading for status, bumping twice).
- The browser host calls `dropet_alloc(size)` / `dropet_free(ptr, size)` allocator exports and
  otherwise keeps the same JS bridge; the core/renderer/simulation are all Rust.
- The borderless window is a decorated-free, top-left, always-on-top winit window (portable)
  rather than an X11 override-redirect window; double-click the top-right HUD corner or
  right-click to quit, same as before.
- The native window is silent for now (it has no audio crate); all sound bits are produced by
  the shared runtime for a future host.
- Terminal BEL sound is opt-in (`--sound`), browser audio is on by default after the first
  gesture with a `Sound: on/off` button / `M` (same as the Blood version).

## Benchmarks

Head-to-head numbers against the Blood implementation (same machine, release builds) are in
[**docs/BENCHMARKS.md**](docs/BENCHMARKS.md). Highlights:

| Area | Blood | Rust | Result |
|---|---:|---:|---|
| `dropet_web.wasm` size | 178,125 B | 126,390 B | **−29%** |
| WASM demo render throughput | 1,791 fps | 2,104 fps | **Rust 1.17×** |
| WASM live loop throughput | 3,578 fps | 4,790 fps | **Rust 1.34×** |
| `dropet` terminal binary | 811,960 B | 588,968 B | **−27.5%** |
| `dropet-window` binary | 1,473,168 B | 2,393,768 B | +62.5% |
| CLI PNG `--shot` latency | 3.26 ms | 4.18 ms | Blood 1.28× faster (PNG encode) |
| Terminal half-block demo CPU | 1.35% | 1.45% | Blood slightly lower |
| Terminal Kitty demo CPU / RSS | 6.12% / 6,000 KB | 5.61% / 4,548 KB | Rust lower CPU/RSS, 4.7× bytes |
| Native window demo CPU / RSS | 3.73% / 83,556 KB | 2.73% / 8,940 KB | **Rust −27% CPU, 9.35× less RAM** |

Pixel output is identical in the compared frames (60 golden frames plus WASM frame hash).
The main Rust tradeoff is PNG compression: Rust's slower still-image encoding and larger
Kitty frames come from the `png` crate settings chosen for low CPU. Reproduce with the
scripts in [`tools/benchmarks/`](tools/benchmarks/).

## Verification

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace          # 49 tests
./tools/check.sh                # fmt + clippy + tests + release builds + CLI/window/web/PWA static checks
```

GitHub Actions runs the same fmt/clippy/test/release-build/web-build checks on pushes to
`main` and pull requests (`.github/workflows/ci.yml`).

- **49 tests** across the workspace: 19 core (simulation, blood, runtime, demo, SFX), 13
  renderer (primitives, term encoders, palettes, scene states), 4 CLI flag/sound/key/layout
  unit tests, 4 CLI end-to-end tests, 4 **pure-Rust PTY tests** (half-block live loop + clean
  terminal restore, Kitty probe/graphics handshake, auto fallback, interactive 3-poke rare
  hatch with BEL blips and save), 3 web ABI tests, 2 window tests.
- **Pixel parity:** 60 reference PNGs in `crates/dropet-render/tests/golden/` (51 demo
  timeline moments, 8 blood/hatch variants, 1 scale-2 frame) are compared byte-for-pixel
  against `render_frame`. All 60 match exactly.
- **Browser:** built module is zero-import, 126,390 B; verified in headless Chrome over CDP
  against both the local `docs/` build and the live GitHub Pages site: no console errors,
  3 canvas clicks hatch + save a valid blood type, Web Audio oscillators created, mute/unmute
  + `M` key persist preference, demo hatch chime fires, live save survives demo toggle.
- **PWA:** `node tools/check-pwa.mjs` validates the manifest, icon/screenshot dimensions and
  rules, HTML links and the generated SW shell. Headless Chrome on a local `/dropet-rs/`
  subpath confirmed `Page.getInstallabilityErrors` is empty, `beforeinstallprompt` reveals
  Install app, the SW scope is `/dropet-rs/` with the 9-URL versioned cache, offline reload
  renders the saved pet from cache with no errors, and an update triggers one automatic
  reload while replacing only `dropet-rs-shell-*` caches (unrelated cache preserved).
  The same installability/SW/offline checks passed against the live GitHub Pages site in
  headless Chrome; see [docs/PWA.md](docs/PWA.md).
- **Window:** verified on both X11 (XWayland) and Wayland under this workstation's desktop;
  `DROPET_WINDOW_TEST_FRAMES=N` is a test hook that exits gracefully after N presented
  frames (`closed after N frames`), used by smoke checks.
- **Benchmarks:** see [docs/BENCHMARKS.md](docs/BENCHMARKS.md); scripts in
  `tools/benchmarks/` are dev-only (Python/Node) and not part of the product.
- **Goldens** were captured from the verified Blood reference implementation before porting;
  they are generated regression fixtures, not product code.

## Dependencies

- `dropet-core`: none (`std` only).
- `dropet-render`: `png` (pure-Rust PNG encoder; pulls `flate2`/`miniz_oxide`).
- `dropet-cli`: `libc` (raw tty/poll/signals), `chrono` (local UTC offset).
- `dropet-web`: none; target `wasm32-unknown-unknown`.
- `dropet-window`: `winit`, `softbuffer` (pure-Rust windowing/software framebuffer).

## Credits, references & disclaimers

`dropet-rs` is an independent fan project, **not affiliated with or endorsed by** Bandai,
xAI or Anomaly. It is a direct Rust port of the Blood-language `dropet` project; the
Tamagotchi care-loop research, xAI Grok Bot avatar language and Blood drop-mark inspiration
are credited in [NOTICE.md](NOTICE.md). No third-party artwork, logos, fonts or vendored
source are bundled: the art is procedural Rust code and the only third-party code is the
crates.io dependencies listed in `Cargo.lock`. The names Tamagotchi, Grok, Grok Bot and
Blood, and their marks, belong to their respective owners; the MIT `LICENSE` here does not
grant third-party trademark rights.
