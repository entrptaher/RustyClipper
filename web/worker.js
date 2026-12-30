// Only public app files belong in the offline cache. Never intercept file inputs,
// blob URLs, custom URLs, uploads, or other pages served on the same origin.
const base = self.registration.scope;
const prefix = 'rustyclipper-' + base + '-';
const version = prefix + '12';
const assets = ['index.html', 'icon-192.png', 'icon-512.png', 'app.webmanifest']
  .map((file) => new URL(file, base).href);

self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(version).then((cache) =>
    cache.addAll(assets.map((url) => new Request(url, { cache: 'reload' })))));
});

self.addEventListener('activate', (event) => {
  event.waitUntil(caches.keys().then((keys) => Promise.all(keys
    .filter((key) => key.startsWith(prefix) && key !== version)
    .map((key) => caches.delete(key)))));
});

self.addEventListener('fetch', (event) => {
  if (event.request.method !== 'GET') return;
  const url = event.request.url === base ? assets[0] : event.request.url;
  if (!assets.includes(url)) return;
  event.respondWith(caches.open(version).then(async (cache) =>
    (await cache.match(url)) || fetch(event.request)));
});
