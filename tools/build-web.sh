#!/usr/bin/env bash
# Dev tooling: builds the pure-Rust WebAssembly module, stages the static PWA host in docs/
# and generates docs/sw.js with a content-hash cache version for the precached app shell.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
WEB="crates/dropet-web/web"

cargo build -p dropet-web --target wasm32-unknown-unknown --release
WASM="target/wasm32-unknown-unknown/release/dropet_web.wasm"
cp "$WASM" "$WEB/dropet_web.wasm"

mkdir -p docs/icons docs/screenshots
cp "$WEB/index.html" docs/index.html
cp "$WEB/app.js" docs/app.js
cp "$WASM" docs/dropet_web.wasm
cp "$WEB/manifest.webmanifest" docs/manifest.webmanifest
cp "$WEB"/icons/*.png docs/icons/
if [ -d "$WEB/screenshots" ]; then
  cp "$WEB"/screenshots/*.png docs/screenshots/ 2>/dev/null || true
fi

# Shell version = hash of every precached asset (order and names deterministic).
HASH="$({
  sha256sum docs/index.html docs/app.js docs/dropet_web.wasm docs/manifest.webmanifest
  find docs/icons -type f -name '*.png' -print0 | LC_ALL=C sort -z | xargs -0 sha256sum
} | sha256sum | cut -c1-12)"
sed "s/__BUILD_HASH__/${HASH}/g" "$WEB/sw.template.js" > docs/sw.js

: > docs/.nojekyll
SIZE=$(stat -c%s "$WASM")
echo "built docs/: dropet_web.wasm ($SIZE bytes, $(( (SIZE + 500) / 1000 )) KB rounded), sw cache dropet-rs-shell-$HASH"
