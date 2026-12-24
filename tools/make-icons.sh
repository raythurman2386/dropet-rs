#!/usr/bin/env bash
# Dev tooling: regenerates the PWA icon PNGs from the original dropet mark.
# Requires ImageMagick 7 (`magick`). Product builds never need this.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/crates/dropet-web/web/icons"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$OUT"

make_svg() {
  local scale="$1"
  cat <<EOF
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="512" height="512">
  <defs>
    <radialGradient id="bg" cx="50%" cy="46%" r="62%">
      <stop offset="0%" stop-color="#3a101d"/>
      <stop offset="58%" stop-color="#1a0b17"/>
      <stop offset="100%" stop-color="#0b0710"/>
    </radialGradient>
    <linearGradient id="drop" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#f23352"/>
      <stop offset="48%" stop-color="#dc1f3a"/>
      <stop offset="100%" stop-color="#9e1128"/>
    </linearGradient>
    <clipPath id="clip">
      <path d="M30 12a2 2 0 0 1 4 0l11 20a15 15 0 1 1-26 0z"/>
    </clipPath>
  </defs>
  <rect width="64" height="64" fill="url(#bg)"/>
  <g transform="translate(32 33) scale(${scale}) translate(-32 -33)">
    <path d="M30 12a2 2 0 0 1 4 0l11 20a15 15 0 1 1-26 0z" fill="url(#drop)" stroke="#7d0b20" stroke-width="0.9" stroke-linejoin="round"/>
    <g clip-path="url(#clip)">
      <ellipse cx="25.5" cy="28" rx="2.1" ry="4.4" transform="rotate(-24 25.5 28)" fill="#ff9aab" opacity="0.85"/>
      <circle cx="25.2" cy="24.4" r="1" fill="#ffe3e8"/>
      <path d="M31 45c5 2 13 2 19 0l2 5h-23z" fill="#7d0b20" opacity="0.5"/>
    </g>
    <path d="M25 36l2 5M33 34l2 5" stroke="#ffffff" stroke-width="2.8" stroke-linecap="round" fill="none"/>
  </g>
</svg>
EOF
}

make_svg 0.86 > "$TMP/icon.svg"
make_svg 0.78 > "$TMP/maskable.svg"
magick -background none "$TMP/icon.svg" "$OUT/icon-512.png"
magick "$OUT/icon-512.png" -resize 192x192 "$OUT/icon-192.png"
magick "$OUT/icon-512.png" -resize 180x180 "$OUT/apple-touch-icon.png"
magick -background none "$TMP/maskable.svg" "$OUT/maskable-512.png"
chmod 644 "$OUT"/*.png
ls -l "$OUT"
