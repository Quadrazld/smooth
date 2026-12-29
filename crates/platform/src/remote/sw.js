// Only there to say so when the computer cannot be reached. Nothing of what plays is kept.
const page = `<!DOCTYPE html><html lang="tr"><meta charset="utf-8"><meta name="viewport" content="width=device-width,viewport-fit=cover"><meta http-equiv="refresh" content="8"><title>Smooth</title>
<style>body{margin:0;height:100vh;display:grid;place-content:center;justify-items:center;text-align:center;gap:12px;background:linear-gradient(170deg,#6b3b46,#3a2740 48%,#1b1420);color:#f4f1ee;font:16px/1.3 -apple-system,sans-serif}h1{font-size:24px;margin:0}p{margin:0;max-width:270px;opacity:.7}a{margin-top:10px;padding:15px 26px;border-radius:25px;background:#f4f1ee;color:#33222f;font-weight:600;text-decoration:none}</style>
<h1>Bilgisayara ulaşılamıyor</h1><p>Bilgisayar açık ve telefon aynı Wi-Fi'da olmalı.</p><a href="/">Yeniden dene</a></html>`
self.addEventListener('install', () => self.skipWaiting())
self.addEventListener('activate', e => e.waitUntil(clients.claim()))
self.addEventListener('fetch', e => {
  if (e.request.mode == 'navigate') e.respondWith(fetch(e.request).catch(() => new Response(page, { headers: { 'Content-Type': 'text/html; charset=utf-8' } })))
})
