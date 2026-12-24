// dropet-rs service worker: versioned app-shell precache + same-origin offline shell.
// Generated into docs/sw.js by tools/build-web.sh with __BUILD_HASH__ replaced by a hash
// of the shell assets, so every deploy ships a new worker and a new cache.
// Update policy: no prompt. The new worker skips waiting after a successful install,
// claims clients, and the page reloads once when an existing controller is replaced
// (after flushing its localStorage save). First installs do not reload.
const BUILD_HASH = '__BUILD_HASH__';
const CACHE_PREFIX = 'dropet-rs-shell-';
const CACHE_NAME = CACHE_PREFIX + BUILD_HASH;
const SCOPE = new URL('./', self.location.href);
const INDEX_URL = new URL('index.html', SCOPE).href;
const ROOT_URL = SCOPE.href;

// Keep in sync with the staged docs/ files (app.js?v=N must match index.html).
const SHELL = [
  './',
  './index.html',
  './app.js?v=2',
  './dropet_web.wasm',
  './manifest.webmanifest',
  './icons/icon-192.png',
  './icons/icon-512.png',
  './icons/maskable-512.png',
  './icons/apple-touch-icon.png',
];
const SHELL_URLS = new Set(SHELL.map((u) => new URL(u, SCOPE).href));

self.addEventListener('install', (event) => {
  event.waitUntil((async () => {
    const cache = await caches.open(CACHE_NAME);
    // Atomic: any failed asset rejects the install and the old worker stays active.
    await cache.addAll(SHELL);
    // No update UX: activate as soon as the complete shell is cached.
    await self.skipWaiting();
  })());
});

self.addEventListener('activate', (event) => {
  event.waitUntil((async () => {
    const names = await caches.keys();
    await Promise.all(
      names
        .filter((name) => name.startsWith(CACHE_PREFIX) && name !== CACHE_NAME)
        .map((name) => caches.delete(name)),
    );
    await self.clients.claim();
  })());
});

self.addEventListener('fetch', (event) => {
  const req = event.request;
  if (req.method !== 'GET') return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;
  if (!url.pathname.startsWith(SCOPE.pathname)) return;

  if (req.mode === 'navigate') {
    // The pet is a single-page app shell. Only serve the cached index for the app root
    // and index.html; other navigations (docs markdown, etc.) go to the network.
    if (url.pathname !== SCOPE.pathname && url.pathname !== `${SCOPE.pathname}index.html`) {
      return;
    }
    event.respondWith((async () => {
      const cache = await caches.open(CACHE_NAME);
      const hit = (await cache.match(INDEX_URL)) || (await cache.match(ROOT_URL));
      if (hit) return hit;
      return fetch(req);
    })());
    return;
  }

  // Only shell URLs are served from cache; everything else (screenshots, docs files)
  // is left to the network and never writes into the versioned shell cache.
  if (!SHELL_URLS.has(url.href)) return;
  event.respondWith((async () => {
    const cache = await caches.open(CACHE_NAME);
    const hit = await cache.match(req);
    if (hit) return hit;
    return fetch(req);
  })());
});
