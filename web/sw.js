// Keeps a copy of the app's own files so that it opens at once, and without the network. Only the
// files listed here: what the app asks the server for is never touched.
const CACHE = 'tracklet-app-__HASH__';
const PAGE = new URL('./', self.location).href;
const FILES = ['boot-__HASH__.js', 'tracklet-__HASH__.js', 'tracklet-__HASH__.wasm', 'favicon.svg']
  .map((name) => new URL(name, self.location).href);
// How long a page may take to answer before the kept one is shown instead.
const PATIENCE_MS = 4000;

self.addEventListener('install', (e) => {
  e.waitUntil(caches.open(CACHE)
    .then((cache) => cache.addAll([PAGE, ...FILES]))
    .then(() => self.skipWaiting()));
});

self.addEventListener('activate', (e) => {
  e.waitUntil(caches.keys()
    .then((names) => Promise.all(names
      .filter((n) => n.startsWith('tracklet-app-') && n !== CACHE)
      .map((n) => caches.delete(n))))
    .then(() => self.clients.claim()));
});

// The server's page when it can be had, so a new version is picked up at once.
async function page(request) {
  const kept = await caches.match(PAGE, { cacheName: CACHE, ignoreVary: true });
  if (!kept) return fetch(request);
  try {
    const fresh = await fetch(request, { signal: AbortSignal.timeout(PATIENCE_MS) });
    return fresh.ok ? fresh : kept;
  } catch {
    return kept;
  }
}

self.addEventListener('fetch', (e) => {
  const { request } = e;
  if (request.method !== 'GET') return;
  const url = new URL(request.url);
  const address = url.origin + url.pathname;
  if (request.mode === 'navigate') {
    if (address === PAGE || address === `${PAGE}index.html`) e.respondWith(page(request));
  } else if (FILES.includes(address)) {
    e.respondWith(caches.match(address, { cacheName: CACHE, ignoreVary: true }).then((kept) => kept ?? fetch(request)));
  }
});
