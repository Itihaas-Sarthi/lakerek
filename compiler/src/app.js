// Made by Lakerek for a page with an `app` line. It keeps a copy of the page and its pictures, so the app opens without internet.
const KEEP = "lakerek-app-1";
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", e => e.waitUntil(self.clients.claim()));
self.addEventListener("fetch", e => {
  const r = e.request, u = new URL(r.url);
  const ours = r.method === "GET" && u.origin === location.origin && (r.mode === "navigate" || ["image", "font", "style", "script"].includes(r.destination) || /[.]glb$/i.test(u.pathname));
  if (!ours) return; // answers from an API are never kept
  e.respondWith((async () => {
    const box = await caches.open(KEEP);
    try {
      const got = await fetch(r);
      if (got.ok) box.put(r, got.clone());
      return got;
    } catch (x) {
      return (await box.match(r)) || Response.error();
    }
  })());
});
