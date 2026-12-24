#!/usr/bin/env bash
# Dev tooling: builds the pure-Rust WebAssembly module and stages the static browser host.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
cargo build -p dropet-web --target wasm32-unknown-unknown --release
WASM="target/wasm32-unknown-unknown/release/dropet_web.wasm"
cp "$WASM" crates/dropet-web/web/dropet_web.wasm
mkdir -p docs
cp crates/dropet-web/web/index.html docs/index.html
cp crates/dropet-web/web/app.js docs/app.js
cp crates/dropet-web/web/dropet_web.wasm docs/dropet_web.wasm
: > docs/.nojekyll
SIZE=$(stat -c%s "$WASM")
echo "built docs/: dropet_web.wasm ($SIZE bytes, $(( (SIZE + 500) / 1000 )) KB rounded)"
