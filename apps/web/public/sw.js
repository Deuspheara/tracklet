// The earlier browser app kept a copy of itself with a service worker at this address. This one
// takes its place only to drop that copy and leave; the app registers no worker.
self.addEventListener("install", () => self.skipWaiting());

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((names) =>
        Promise.all(
          names.filter((n) => n.startsWith("tracklet-app-")).map((n) => caches.delete(n)),
        ),
      )
      .then(() => self.registration.unregister()),
  );
});
