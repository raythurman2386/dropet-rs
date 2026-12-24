#!/usr/bin/env bash
# Dev check: fmt, clippy, all tests, release builds, web build/wasm sanity, surface smokes.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p dropet-cli -p dropet-window
./tools/build-web.sh

BIN="$ROOT/target/release/dropet"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

test "$("$BIN" --version)" = "0.1.0"
"$BIN" --reset --save "$TMP/forced.save" --blood Bombay >/dev/null 2>&1
grep -q '^gen=1$' "$TMP/forced.save"
grep -q '^blood=8$' "$TMP/forced.save"

"$BIN" --reset --save "$TMP/pet.save" --status --awake | grep -q "generation 1  EGG"
"$BIN" --reset --save "$TMP/pet.save" --status --awake | grep -q "generation 2  EGG"
"$BIN" --demo --at 2.9 --blood Rh-null --scale 2 --shot "$TMP/rare.png"
test -s "$TMP/rare.png"
echo "cli smoke ok: version, forced blood save, single-bump reset, PNG shot"

if command -v node >/dev/null 2>&1; then
  node -e "
    const fs = require('fs');
    const bytes = fs.readFileSync('$ROOT/docs/dropet_web.wasm');
    const mod = new WebAssembly.Module(bytes);
    const imports = WebAssembly.Module.imports(mod);
    if (imports.length) throw new Error('wasm imports: ' + JSON.stringify(imports));
    const names = WebAssembly.Module.exports(mod).map((e) => e.name);
    for (const n of ['memory','dropet_alloc','dropet_free','pet_open','pet_close','pet_step','pet_render','pet_click','pet_gaze','pet_save_text','pet_reset','pet_set_demo','pet_take_sfx'])
      if (!names.includes(n)) throw new Error('missing export ' + n);
    console.log('wasm smoke ok:', bytes.length, 'bytes, 0 imports,', names.length, 'exports');
  "
  node tools/check-pwa.mjs
fi

if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && command -v timeout >/dev/null 2>&1; then
  set +e
  env DROPET_WINDOW_TEST_FRAMES=4 timeout 10 "$ROOT/target/release/dropet-window" --demo >"$TMP/win.out" 2>"$TMP/win.err"
  rc=$?
  set -e
  if [ "$rc" -eq 0 ] && grep -q "closed after" "$TMP/win.err"; then
    echo "window smoke ok: $(tail -1 "$TMP/win.err")"
  else
    echo "window smoke failed rc=$rc: $(cat "$TMP/win.err")"
    exit 1
  fi
else
  echo "window smoke skipped (no display)"
fi

echo "check ok"
