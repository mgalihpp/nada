// Nada service worker: keeps the app shell and WASM available offline and serves downloaded
// tracks. API and signed media requests are never cached.
const SHELL = "nada-shell-v2";
const AUDIO = "nada-audio";
const SHELL_URLS = ["/", "/manifest.webmanifest", "/icons/logo.svg", "/icons/icon-192.png"];

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches
      .open(SHELL)
      .then((cache) => cache.addAll(SHELL_URLS))
      .catch(() => undefined)
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((k) => k.startsWith("nada-shell-") && k !== SHELL).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  // Authenticated API responses and signed, range-requested media stay out of every cache.
  if (url.pathname.startsWith("/api/") || url.pathname.startsWith("/media/")) return;

  if (url.pathname.startsWith("/offline/")) {
    event.respondWith(serveDownloaded(req, url));
    return;
  }

  if (req.mode === "navigate") {
    event.respondWith(networkFirst(req, "/"));
    return;
  }

  if (url.pathname.startsWith("/assets/") || url.pathname.startsWith("/wasm/") || SHELL_URLS.includes(url.pathname) || url.pathname.startsWith("/icons/")) {
    event.respondWith(networkFirst(req, null));
  }
});

// Network first so a new build is picked up at once; the cache answers when offline.
async function networkFirst(req, fallbackPath) {
  const cache = await caches.open(SHELL);
  try {
    const res = await fetch(req);
    if (res.ok && res.type === "basic") {
      cache.put(fallbackPath ?? req, res.clone());
    }
    return res;
  } catch (err) {
    const hit = (await cache.match(req)) || (fallbackPath && (await cache.match(fallbackPath)));
    if (hit) return hit;
    if (fallbackPath) return offlinePage();
    throw err;
  }
}

function offlinePage() {
  const html =
    '<!doctype html><html lang="id"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">' +
    "<title>Nada offline</title><body style=\"margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;" +
    'background:#0B0C10;color:#F4F2EE;font-family:system-ui,sans-serif;text-align:center">' +
    "<div><h1 style=\"font-size:20px\">Kamu lagi offline</h1><p style=\"color:#A8ADB8\">Buka Nada lagi pas sinyal balik.</p></div></body></html>";
  return new Response(html, { status: 503, headers: { "content-type": "text/html; charset=utf-8" } });
}

// Downloaded tracks live in the `nada-audio` cache under `/offline/<track_id>`. The audio
// element seeks with Range requests, so answer them with 206 slices of the cached blob.
async function serveDownloaded(req, url) {
  const cache = await caches.open(AUDIO);
  const hit = await cache.match(url.pathname);
  if (!hit) return new Response("Lagu belum diunduh", { status: 404 });
  const range = req.headers.get("range");
  if (!range) return hit;
  const blob = await hit.blob();
  const size = blob.size;
  const m = /bytes=(\d*)-(\d*)/.exec(range);
  let start = m && m[1] ? parseInt(m[1], 10) : 0;
  let end = m && m[2] ? parseInt(m[2], 10) : size - 1;
  if (m && !m[1] && m[2]) {
    start = Math.max(0, size - parseInt(m[2], 10));
    end = size - 1;
  }
  if (start >= size || start > end) {
    return new Response(null, { status: 416, headers: { "content-range": `bytes */${size}` } });
  }
  end = Math.min(end, size - 1);
  const type = hit.headers.get("content-type") || "audio/mp4";
  return new Response(blob.slice(start, end + 1, type), {
    status: 206,
    headers: {
      "content-type": type,
      "content-length": String(end - start + 1),
      "content-range": `bytes ${start}-${end}/${size}`,
      "accept-ranges": "bytes",
    },
  });
}
