// The TypeScript shop was a PWA, and every browser that visited it still runs its service worker,
// which answers page loads with the old build. This worker replaces it and removes itself.
// It takes over at once and reloads the open tabs: the old build calls an API that no longer exists.
// Delete this file once no browser can still hold the old worker.
self.addEventListener('install', () => self.skipWaiting());

self.addEventListener('activate', (event) => {
    event.waitUntil(
        self.registration
            .unregister()
            .then(() => caches.keys())
            .then((names) => Promise.all(names.map((name) => caches.delete(name))))
            .then(() => self.clients.matchAll({ type: 'window' }))
            .then((tabs) => Promise.all(tabs.map((tab) => tab.navigate(tab.url)))),
    );
});
