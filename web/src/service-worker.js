// Only public static resources are cached. Authenticated documents, API results,
// pictures, and workspace data never enter Cache Storage.
const CACHE = `tackle-public-${BUILD_ID}`;
const PUBLIC = [
  "/offline.html",
  "/Tackle-mark.svg",
  "/fonts/IBMPlexSans-Regular.ttf",
  "/fonts/IBMPlexSans-SemiBold.ttf",
  "/icons/icon-192.png",
  "/icons/icon-512.png",
  "/icons/maskable-512.png",
  "/icons/apple-touch-icon.png",
];
self.addEventListener("install", (event) =>
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(PUBLIC))),
);
self.addEventListener("activate", (event) =>
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter((key) => key.startsWith("tackle-public-") && key !== CACHE)
            .map((key) => caches.delete(key)),
        ),
      )
      .then(() => self.clients.claim()),
  ),
);
self.addEventListener("message", (event) => {
  if (event.data?.type === "ACTIVATE") self.skipWaiting();
});
self.addEventListener("fetch", (event) => {
  const url = new URL(event.request.url);
  if (
    event.request.method !== "GET" ||
    url.origin !== self.location.origin ||
    url.pathname.startsWith("/api/")
  )
    return;
  if (event.request.mode === "navigate") {
    event.respondWith(
      fetch(event.request).catch(async () => {
        const cache = await caches.open(CACHE);
        return (await cache.match("/offline.html")) ?? Response.error();
      }),
    );
  } else if (
    PUBLIC.includes(url.pathname) ||
    url.pathname.startsWith("/_next/static/") ||
    url.pathname.startsWith("/fonts/")
  ) {
    event.respondWith(
      (async () => {
        const cache = await caches.open(CACHE).catch(() => undefined);
        const cached = await cache?.match(event.request).catch(() => undefined);
        if (cached) return cached;
        const response = await fetch(event.request);
        if (cache && response.ok && response.type === "basic")
          event.waitUntil(
            cache.put(event.request, response.clone()).catch(() => {}),
          );
        return response;
      })(),
    );
  }
});
