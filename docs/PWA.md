# PWA support

`dropet-rs` is installable and works offline from `https://raythurman2386.github.io/dropet-rs/`
(GitHub Pages, `main` → `/docs`). Everything is still static files; the browser host added
only a manifest, icons, screenshots and a service worker around the existing 126 KB WASM
pet.

## Files

Source of truth lives in `crates/dropet-web/web/`; `tools/build-web.sh` stages it into
`docs/`:

| Source | Staged output | Purpose |
|---|---|---|
| `web/manifest.webmanifest` | `docs/manifest.webmanifest` | Web app manifest: relative `id`/`start_url`/`scope` `./`, standalone display, colors, icons, screenshots, `launch_handler` |
| `web/icons/icon-192.png`, `icon-512.png` | `docs/icons/…` | `purpose: "any"` PNG app icons |
| `web/icons/maskable-512.png` | `docs/icons/maskable-512.png` | `purpose: "maskable"` Android adaptive icon (art inside the 80% safe circle) |
| `web/icons/apple-touch-icon.png` | `docs/icons/apple-touch-icon.png` | 180×180 opaque full-bleed iOS icon |
| `web/screenshots/wide.png`, `narrow.png` | `docs/screenshots/…` | Manifest screenshots for Chrome's richer install UI (1280×1302 desktop, 780×1688 mobile) |
| `web/sw.template.js` | `docs/sw.js` | Service worker template; build injects the cache hash |
| `web/index.html` | `docs/index.html` | Manifest/Apple/theme/safe-area tags, install button + iOS hint |
| `web/app.js` | `docs/app.js` | Install prompt handling, SW registration, single auto-reload on update |
| `tools/make-icons.sh` | — | Dev-only ImageMagick script that regenerates the icon PNGs from the drop mark |
| `tools/check-pwa.mjs` | — | Static PWA integrity check (manifest fields, PNG sizes, screenshots, SW shell list) |

`tools/build-web.sh` hashes `index.html`, `app.js`, `dropet_web.wasm`, the manifest and all
icons, substitutes `__BUILD_HASH__` in `sw.js`, and copies icons/screenshots. The shell cache
is named `dropet-rs-shell-<hash>`; any deploy that changes a precached file produces a new
worker script and a new cache.

## Manifest

- **Subpath-safe:** `id`, `start_url` and `scope` are `./`. This works both at the live
  `/dropet-rs/` prefix and at a local server root. `id` resolves to the app's directory URL,
  keeping it distinct from the Blood `/dropet/` app on the same origin.
- **Display:** `standalone`, `orientation: "any"`, `background_color` / `theme_color`
  `#0b0710` (ink, matches the page), `categories` games/entertainment/lifestyle.
- **`launch_handler`:** `{ "client_mode": "focus-existing" }` (Chromium) so reopening an
  installed pet focuses the existing window instead of racing multiple windows on the same
  save. Safari ignores it.
- **Icons:** 192/512 `any` PNGs, a separate 512 `maskable` PNG, and the Apple link in HTML.
  Apple touch icon is opaque/full-bleed; maskable art is inside the central safe circle.
- **Screenshots:** `wide` (desktop) and `narrow` (phone) PNGs captured from the real page
  with the crowned O+ Sanguine adult; labels included for accessibility. They satisfy
  Chrome's 320–3840 px, ≤ 2.3 aspect-ratio rules and match their declared `sizes`.
- No `prefer_related_applications`, `shortcuts`, share target or protocol handlers.

## Service worker behavior

`docs/sw.js` is a small hand-written worker (no Workbox/Node build step):

- **Precache (9 URLs):** `./`, `./index.html`, `./app.js?v=2`, `./dropet_web.wasm`,
  `./manifest.webmanifest`, and the four icons. Relative URLs resolve against the worker
  URL, so scope is `/dropet-rs/` on Pages. `cache.addAll` is atomic: a missing asset fails
  the install and leaves the old worker active.
- **Fetch:** only same-origin `GET` within scope.
  - Navigations to the scope root or `index.html` return the cached `index.html` (network
    fallback when uncached). Other navigations (`BENCHMARKS.md`, etc.) go to the network.
  - Only URLs in the exact precached shell set are served cache-first. Screenshots, docs and
    anything else are untouched and never written into the shell cache.
  - Cross-origin and non-GET requests are ignored.
- **Cache isolation:** caches are prefixed `dropet-rs-shell-` and activation only deletes
  caches with that prefix. `raythurman2386.github.io` is shared by other project sites, so
  cleanup never touches other caches.
- **Update policy — automatic, no prompt UI:**
  1. A new worker precaches the new hash-named cache, then calls `skipWaiting()`.
  2. On activation it prunes older `dropet-rs-shell-*` caches and calls `clients.claim()`.
  3. In the page, `controllerchange` distinguishes first claim from a replacement. On a
     real replacement the page calls `saveNow()` (and re-saves the sound pref), then reloads
     once; the new document runs matching HTML/JS/WASM from the new cache.
  4. Registration uses `{ updateViaCache: 'none' }` (GitHub Pages sends `max-age=600`).
     Update checks run on the browser's normal navigation checks plus `visibilitychange`
     (visible), `online`, and an hourly timer while open.
- **First load:** registration starts after the pet boots; the worker claims the page without
  causing a reload. Offline capability begins once precache installs (the page shell is
  ~170 KB + icons; trivial for Cache Storage).
- **Offline pet behavior:** the shell loads offline; `pet_open` in Rust wasm already applies
  the analytic offline catch-up (`pet_advance` with `SLEEP_AVG_FACTOR`), and the save stays
  in `localStorage`. The SW never touches pet data or attempts background simulation.

## Install UI

- `beforeinstallprompt` is prevented and stored; it shows the hidden **Install app** button.
  Clicking calls `prompt()` in the user gesture and hides on accepted install; a later event
  can reappear the button after dismissal. `appinstalled` hides it.
- On iPhone/iPad, where no install prompt event exists, the button reads **Add to Home
  Screen** and toggles the hint “tap Share, then Add to Home Screen”.
- In standalone mode (`display-mode: standalone` or `navigator.standalone`) the install
  button/hint are hidden. Installed standalone mode also requests persistent storage
  (`navigator.storage.persist()`, best effort).
- Layout: `viewport-fit=cover` plus safe-area padding, dark `theme-color`/html background and
  Apple status-bar metadata so the installed window avoids white flashes and notch overlap.

## Deliberate product decisions

- **Same pet across `/dropet/` and `/dropet-rs/` is intentional.** Both live on the same
  GitHub Pages origin and use the same `localStorage` keys (`dropet.save.v1`,
  `dropet.sound.v1`), so one browser profile shares the pet and sound preference. Service
  worker caches remain path-scoped by registration; manifests use different relative IDs.
- **No export/import migration.** iOS Home Screen web apps get an isolated storage container
  (localStorage/IndexedDB/Cache Storage separate from Safari); installing there starts a
  fresh pet, and the UI does not provide a transfer flow. This is accepted.
- **No update prompt UX.** Updates activate and reload automatically as described above
  (save flushed first). No modal/banner/button is required from the user.
- **No push/background execution.** A static PWA cannot schedule reliable background pet
  timers; dropet's deterministic offline catch-up already covers elapsed time on next open.
  Web Push reminders would need a push service/backend and are out of scope.
- **No manifest shortcuts yet.** Feed/Play/Poke shortcuts would need `?action=` handling;
  left for a future pass.
- **Same-origin storage caveat on iOS:** Safari tabs are subject to ITP's 7-day script
  storage cap; an installed Home Screen web app's storage is isolated and exempt from that
  cap, but starts with its own save.

## Browser requirements (2026)

- **Chromium (desktop/Android):** manifest + HTTPS + `name`, 192/512 `any` icons,
  `start_url`, installable `display`, `prefer_related_applications` false/absent are checked
  for installability; a service worker is no longer required for menu/prompt installs, but
  ours provides real offline shell behavior. `beforeinstallprompt` is Chromium-only.
- **Safari iOS/iPadOS 26:** any Home Screen addition opens as a web app by default (user can
  turn off “Open as Web App”); there are zero WebKit installability requirements. Manifest
  still supplies name/icons/start URL/scope/id; `apple-touch-icon` takes precedence for the
  icon; no `beforeinstallprompt`.
- **Safari macOS:** Add to Dock works; full-bleed maskable icon is provided for Dock.
- **Firefox:** no install prompt; page and offline shell still work in tabs.

## Verification

Static check (also in `tools/check.sh` and CI):

```sh
./tools/build-web.sh
node tools/check-pwa.mjs
```

`tools/check-pwa.mjs` validates manifest required fields, relative `id`/`start_url`/`scope`,
192/512 `any` + maskable icons and real PNG dimensions, Apple icon, screenshot dimensions
and aspect rules, HTML link/meta tags, generated SW hash/cache prefix, and that every
precached shell URL exists in `docs/`.

Headless Chrome CDP verification performed on a local subpath server
(`http://127.0.0.1:8798/dropet-rs/`):

- Page boots with zero console/page errors; manifest link resolves; CDP
  `Page.getAppManifest` reports no parse errors; `Page.getInstallabilityErrors` is `[]`;
  `beforeinstallprompt` fires and reveals **Install app**.
- SW registers at scope `/dropet-rs/`, activates and controls the page without reloading
  the first load; cache `dropet-rs-shell-caa16900cba4` contains all 9 shell URLs.
- Three pokes hatch the egg and save `stage=1`; with Chrome network emulated offline,
  reload still renders the pet canvas from cache, shows no error box, retains the save, and
  the SW remains in control.
- Auto-update test: bumping the served `sw.js` cache hash and calling
  `registration.update()` installs the new worker; the page reloads exactly once (save
  intact), the new `dropet-rs-shell-feedfacecafe` cache is active, the old shell cache is
  deleted, and a pre-existing unrelated same-origin cache (`unrelated-project-cache`) is
  preserved.
Live GitHub Pages verification (commit `baa1161`, headless Chrome against
`https://raythurman2386.github.io/dropet-rs/`):

- `manifest.webmanifest` → `200 application/manifest+json; charset=utf-8`; `sw.js` →
  `200 application/javascript; charset=utf-8`; all icons/screenshots → `200 image/png`
  (GitHub Pages `cache-control: max-age=600`).
- Page boots with no console/page errors and footer `126 KB wasm`; manifest link resolves;
  CDP `Page.getAppManifest` parse errors `[]`; `Page.getInstallabilityErrors` is `[]`;
  `beforeinstallprompt` fired and showed **Install app**.
- SW activated at scope `https://raythurman2386.github.io/dropet-rs/`, controlled the page
  without a first-load reload, and cached all 9 shell URLs in
  `dropet-rs-shell-caa16900cba4`.
- Three clicks hatched and saved (`stage=1`); with network emulated offline, reload rendered
  the pet canvas (9,600 sampled non-ink pixels) with no error box, save intact and SW still in
  control.

Not verified on physical iOS/Android devices in this environment; browser-specific behavior
above is based on current WebKit/MDN/Chrome documentation and headless Chromium checks.

## Optional next steps

- Real-device pass (Android install/WebAPK, iPhone Add to Home Screen on iOS 26, offline
  launch in standalone).
- Manifest `shortcuts` for Feed/Play/Poke with a one-shot boot action.
- Export/import save text if iOS Safari-to-installed continuity or extra eviction resilience
  is wanted later.
