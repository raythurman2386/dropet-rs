#!/usr/bin/env node
// Static PWA integrity check for the staged docs/ site (run after tools/build-web.sh).
// Verifies manifest fields, icon/screenshot PNG sizes, HTML links and the generated SW shell.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const DOCS = path.join(ROOT, 'docs');
const WEB = path.join(ROOT, 'crates', 'dropet-web', 'web');
const fail = (msg) => { throw new Error('pwa check failed: ' + msg); };
const read = (p) => fs.readFileSync(p, 'utf8');
const exists = (p) => fs.existsSync(p);

function pngSize(file) {
  const b = fs.readFileSync(file);
  if (b.length < 24 || b.toString('hex', 0, 8) !== '89504e470d0a1a0a') fail(`${file} is not a PNG`);
  if (b.toString('ascii', 12, 16) !== 'IHDR') fail(`${file} missing IHDR`);
  return { w: b.readUInt32BE(16), h: b.readUInt32BE(20) };
}
function checkImage(src, sizes, where) {
  const file = path.join(DOCS, src);
  if (!exists(file)) fail(`${where}: missing ${src}`);
  const { w, h } = pngSize(file);
  const [sw, sh] = sizes.split('x').map(Number);
  if (w !== sw || h !== sh) fail(`${where}: ${src} is ${w}x${h}, manifest says ${sizes}`);
  return { src, w, h };
}

const manifestPath = path.join(DOCS, 'manifest.webmanifest');
if (!exists(manifestPath)) fail('docs/manifest.webmanifest missing');
const manifest = JSON.parse(read(manifestPath));
const required = ['id', 'name', 'short_name', 'start_url', 'scope', 'display', 'theme_color', 'background_color', 'icons'];
for (const k of required) if (!manifest[k]) fail(`manifest missing ${k}`);
if (manifest.id !== './' || manifest.start_url !== './' || manifest.scope !== './') fail('id/start_url/scope must be relative ./ for GitHub Pages subpath');
if (!['standalone', 'fullscreen', 'minimal-ui'].includes(manifest.display)) fail('display not installable');
if (manifest.prefer_related_applications) fail('prefer_related_applications must be false/absent');

const anyIcons = manifest.icons.filter((i) => (i.purpose || 'any').split(' ').includes('any'));
const iconSizes = new Set();
for (const icon of anyIcons) {
  if (icon.type !== 'image/png' && !/\.png$/i.test(icon.src)) fail(`any icon ${icon.src} should be PNG`);
  const got = checkImage(icon.src, icon.sizes, 'icon');
  iconSizes.add(got.w);
  if (got.w !== got.h || got.w < 144) fail(`any icon ${icon.src} too small or not square`);
}
for (const need of [192, 512]) if (!iconSizes.has(need)) fail(`missing ${need}px any icon`);
if (!manifest.icons.some((i) => i.purpose === 'maskable' && i.sizes === '512x512')) fail('missing 512 maskable icon');
checkImage('icons/apple-touch-icon.png', '180x180', 'apple icon');

// Screenshots: 320..3840, aspect ratio <= 2.3, same aspect per form factor, wide + narrow.
const forms = new Map();
for (const s of manifest.screenshots || []) {
  const got = checkImage(s.src, s.sizes, 'screenshot');
  for (const d of [got.w, got.h]) if (d < 320 || d > 3840) fail(`screenshot ${s.src} dimension ${d} out of range`);
  const ratio = Math.max(got.w, got.h) / Math.min(got.w, got.h);
  if (ratio > 2.3 + 1e-9) fail(`screenshot ${s.src} aspect ratio ${ratio.toFixed(3)} > 2.3`);
  if (!s.form_factor) fail(`screenshot ${s.src} missing form_factor`);
  if (forms.has(s.form_factor)) {
    if (Math.abs(forms.get(s.form_factor) - ratio) > 1e-6) fail('screenshots of one form factor must share an aspect ratio');
  } else forms.set(s.form_factor, ratio);
  if (!s.label) fail(`screenshot ${s.src} missing label`);
}
for (const need of ['wide', 'narrow']) if (!forms.has(need)) fail(`missing ${need} screenshot`);
if (!exists(path.join(DOCS, '.nojekyll'))) fail('docs/.nojekyll missing');

// HTML hooks.
const html = read(path.join(DOCS, 'index.html'));
for (const needle of [
  '<link rel="manifest" href="manifest.webmanifest">',
  '<link rel="apple-touch-icon" href="icons/apple-touch-icon.png">',
  '<meta name="theme-color" content="#0b0710">',
  'viewport-fit=cover',
  '<meta name="apple-mobile-web-app-capable" content="yes">',
  'app.js?v=2',
  'id="btn-install"',
]) {
  if (!html.includes(needle)) fail(`index.html missing ${needle}`);
}
if (!read(path.join(WEB, 'sw.template.js')).includes('__BUILD_HASH__')) fail('SW template placeholder missing');

// Generated service worker.
const swPath = path.join(DOCS, 'sw.js');
if (!exists(swPath)) fail('docs/sw.js missing');
const sw = read(swPath);
if (sw.includes('__BUILD_HASH__')) fail('docs/sw.js still contains placeholder');
const hash = sw.match(/const BUILD_HASH = '([0-9a-f]{12})';/);
if (!hash) fail('sw.js BUILD_HASH missing/invalid');
if (!sw.includes("const CACHE_PREFIX = 'dropet-rs-shell-';")) fail('sw.js cache prefix missing');
if (!sw.includes('self.skipWaiting()') || !sw.includes('self.clients.claim()')) fail('auto-update hooks missing');
if (!sw.includes('name.startsWith(CACHE_PREFIX)') || !sw.includes("caches.open(CACHE_NAME)")) fail('SW cache scoping/versioning missing');
const shellMatch = sw.match(/const SHELL = \[([\s\S]*?)\];/);
if (!shellMatch) fail('SHELL array missing');
const shell = [...shellMatch[1].matchAll(/'([^']+)'/g)].map((m) => m[1]);
if (shell.length < 7) fail('SHELL list too short');
for (const url of shell) {
  const clean = url.split('?')[0].replace(/^\.\//, '');
  const file = clean === '' ? path.join(DOCS, 'index.html') : path.join(DOCS, clean);
  if (!exists(file)) fail(`SW precache target missing: ${url}`);
}
if (!shell.includes('./app.js?v=2')) fail('SW SHELL not synced with app.js?v=2');
if (!sw.includes('const CACHE_NAME = CACHE_PREFIX + BUILD_HASH;')) fail('SW cache name not versioned');

console.log(`pwa check ok: manifest, ${anyIcons.length} any + 1 maskable icons, ${manifest.screenshots.length} screenshots, sw cache dropet-rs-shell-${hash[1]}, ${shell.length} precached shell files`);
