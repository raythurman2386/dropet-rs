# Benchmarks: Blood `dropet` vs pure-Rust `dropet-rs`

*Measured on the initial Rust port checkpoint — Rust commit `9fa9948` + docs, against the
Blood implementation at `/mnt/development/dropet` (branch `main`, commit `d45ff39`, Blood
0.0.19).*

## Environment and method

- **Machine:** AMD Ryzen 5 7640HS (12 logical CPUs), Linux desktop, X11/XWayland and Wayland.
- **Binaries:** Blood `dropet` / `dropet-window` from the predecessor build; Rust
  `target/release/dropet` / `target/release/dropet-window` built with
  `opt-level = "s"`, `lto = true`, `panic = "abort"`, `codegen-units = 1`, `strip = true`.
  Rust 1.100.1; Node 26.15.1 (V8) for the WASM microbenchmark.
- **Isolation:** process affinity pinned with `taskset` (CPU 2 for CLI/WASM, CPU 3 for
  windows). Runs were sequential, not concurrent.
- **Reproduction scripts** live in [`tools/benchmarks/`](../tools/benchmarks/):
  - `cli_terminal.py` — CLI latency, shot scale sweep and PTY terminal CPU/RSS/output.
    Defaults: version n=100, status n=80, shots n=30, 2 × 4.8 s terminal runs per mode.
  - `wasm.mjs` — module compile/instantiate, 3,600-frame demo and live loops (4/3 runs,
    median), frame parity hash.
  - `window.py` — X11 window demo at 20 fps, 3 × 4.0 s samples after 1.8 s warmup.

CLI timings include process spawn/exit and (for `--shot`) PNG encoding and file write. The
WASM benchmark isolates `pet_step` + `pet_render` + `pet_take_sfx` inside V8.

## 1. Artifact sizes

| Artifact | Blood | Rust | Change |
|---|---:|---:|---:|
| `dropet` terminal binary | 811,960 B | 588,968 B | **−27.5%** |
| `dropet-window` binary | 1,473,168 B | 2,393,768 B | **+62.5%** |
| `dropet_web.wasm` | 178,125 B | 126,390 B | **−29.0%** |

The window binary is larger because it statically links winit/softbuffer and related pure-Rust
windowing crates. The terminal binary is smaller despite including a full std-based renderer and
PNG encoder.

## 2. CLI latency (median)

| Command | Blood | Rust | Rust vs Blood |
|---|---:|---:|---:|
| `--version` (n=100) | 0.775 ms | 0.820 ms | +5.8% slower (1.06×) |
| `--status` (n=80) | 0.799 ms | 0.944 ms | +18.1% slower (1.18×) |
| `--shot --demo --at 28.5 --scale 4` (n=30) | 3.258 ms | 4.176 ms | +28.2% slower (1.28×) |
| `--shot --demo --at 2.9 --blood Rh-null --scale 4` (n=30) | 3.294 ms | 4.607 ms | +39.9% slower (1.40×) |
| `--shot --demo --at 13.9 --scale 6` (n=30) | 4.643 ms | 6.528 ms | +40.6% slower (1.41×) |

### Shot scale sweep (`--demo --at 28.5`)

| Scale | Blood | Rust | Ratio |
|---|---:|---:|---:|
| 1 (120×80) | 1.660 ms | 2.111 ms | 1.27× |
| 2 (240×160) | 2.198 ms | 2.486 ms | 1.13× |
| 4 (480×320) | 3.165 ms | 4.170 ms | 1.32× |
| 6 (720×480) | 4.531 ms | 6.454 ms | 1.42× |

Rust's fixed startup cost is slightly higher (~0.05–0.15 ms), and the gap grows with output
size: Rust uses the `png` crate's `Default` compression for stills, which is slower than the
Blood writer's deflate path. At scale 1 the difference is ~0.45 ms; at scale 6 it is ~1.9 ms.
This is an encoder tradeoff, not renderer cost — see the WASM results below.

## 3. WASM compute (Node/V8, 120×80, 3,600 frames)

| Metric | Blood | Rust | Result |
|---|---:|---:|---:|
| Module size | 178,125 B | 126,390 B | Rust 29% smaller |
| Imports | 0 | 0 | equal |
| Memory after run | 1,245,184 B | 1,245,184 B | equal |
| Demo: `step`+`render`+`sfx` | 0.558 ms/frame · 1,791 fps | 0.475 ms/frame · 2,104 fps | **Rust 1.17×** (17% more fps) |
| Live: `step`+`render`+`sfx` | 0.280 ms/frame · 3,578 fps | 0.209 ms/frame · 4,790 fps | **Rust 1.34×** (34% more fps) |
| Fixed demo frame hash at t=25.0 | `ae2b512` | `ae2b512` | **pixel-identical** |

Initial module setup is negligible for both (sub-millisecond in V8; V8 compiles wasm functions
lazily, so the "compile" number is not a meaningful differentiator). Both modules use
1,245,184 bytes of linear memory after the benchmark. The live loop is 20 fps-equivalent
`pet_step`/`pet_render`/`pet_take_sfx` calls starting from a fresh pet; the demo loop covers a
full 48 s animation loop (3,600 frames = 3.75 loops).

## 4. Terminal loop (demo, 20 fps, ~4.8 s under PTY)

| Mode | Metric | Blood | Rust | Result |
|---|---|---:|---:|---|
| Half-block 100×36 | CPU (one core) | 1.35% | 1.45% | +0.10 pp (+7%) |
| | Peak RSS | 3,240 KB | 3,412 KB | +5% |
| | Output bytes | 1,317,358 | 1,265,777 | −4% |
| Kitty 120×40 cells / 1200×800 px (6× PNG) | CPU (one core) | 6.12% | 5.61% | −0.51 pp (−8%) |
| | Peak RSS | 6,000 KB | 4,548 KB | −24% |
| | Output bytes | 1,483,001 | 7,007,157 | **4.72× more bytes** |
| | Frames | 96 | 95 | ~equal |

PTY CPU numbers are sensitive to scheduling and terminal backpressure; rep-to-rep variation of
roughly ±0.5 pp was observed for Kitty. The byte difference is deterministic: Blood averages
~15.4 KB per compressed Kitty frame, Rust ~73.7 KB. The cause is `png` crate `Fast`
compression for live frames (chosen for low CPU); a stronger compression setting would shrink
bandwidth at some CPU cost. Half-block output is within a few percent.

## 5. Native window (X11/XWayland, demo, 20 fps, 480×320, 3 × 4 s samples)

| Metric | Blood (`pkg/ui` + wgpu-native) | Rust (`winit` + `softbuffer`) | Result |
|---|---:|---:|---:|
| CPU (one core) | 3.73% | 2.73% | **−27% relative** |
| RSS median | 83,556 KB | 8,940 KB | **9.35× smaller** |

This compares whole rendering stacks, not just languages: Blood uses `pkg/ui`'s wgpu-native
host (Vulkan, software fallback on this machine), while Rust uses a pure-Rust `softbuffer`
X11 software framebuffer. The large memory difference is primarily the GPU/Vulkan stack vs a
direct software surface. Rust's CPU utilization was also lower and very stable across reps
(2.48–2.73%, vs 3.72–3.73% for Blood).

## Summary

| Area | Winner | Notes |
|---|---|---|
| WASM size | **Rust** | 29% smaller |
| WASM compute throughput | **Rust** | 1.17× demo, 1.34× live |
| Terminal binary size | **Rust** | 27% smaller |
| Terminal half-block runtime | **Blood** (slightly) | ~7% lower CPU, ~5% lower RSS |
| Terminal Kitty runtime | **Rust** (CPU/RSS) | −8% CPU, −24% RSS; 4.7× more bytes |
| CLI cold start / PNG shots | **Blood** | Rust 1.06–1.41× slower; PNG-encode bound |
| Native window CPU/RSS | **Rust** | −27% CPU; 9.35× less RAM |
| Native window binary size | **Blood** | Rust 62% larger |
| Pixel output | **Tie** | 60/60 golden frames and WASM frame hashes identical |

### Observations / possible follow-ups

- The two biggest Rust wins are the WASM build and the native window's memory footprint.
- The main Rust regression is still-image encoding latency (and, linked to the same PNG
  settings, Kitty bandwidth). Tuning the PNG compression/filter policy in
  `dropet-render/src/png.rs` for the two use cases (stills vs live Kitty) is the obvious next
  optimization if startup/latency or bandwidth matter more than CPU.
- The terminal half-block loop and CLI startup are already within a few percent / ~0.1–0.2 ms
  of the Blood implementation; both are far below human perception at 20 fps.

## Re-running

```sh
cargo build --release --workspace
./tools/build-web.sh

python3 tools/benchmarks/cli_terminal.py \
  --blood ../dropet/dropet --rust target/release/dropet

node tools/benchmarks/wasm.mjs \
  --blood ../dropet/docs/dropet_web.wasm --rust docs/dropet_web.wasm

python3 tools/benchmarks/window.py \
  --blood ../dropet/dropet-window --rust target/release/dropet-window
```

Pass `--selftest` to `cli_terminal.py` for a shorter harness check, or `--help` on each script
for options. The Blood binaries are only needed for re-running the comparison; they are not
required to build or test `dropet-rs`.
