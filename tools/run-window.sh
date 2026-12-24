#!/usr/bin/env bash
# Runs the native always-on-top window on X11/XWayland (unsetting WAYLAND_DISPLAY gives
# winit's X11 backend, where always-on-top is widely supported).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="$ROOT/target/release/dropet-window"
if [ ! -x "$BIN" ]; then
  cargo build --release -p dropet-window --manifest-path "$ROOT/Cargo.toml"
fi
exec env -u WAYLAND_DISPLAY "$BIN" "$@"
