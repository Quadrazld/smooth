// Only there to say so when the computer cannot be reached: a computer that sleeps does not refuse, it says nothing for a minute, and the
// screen would stay black that long. Nothing of what plays is kept.
const page = `<!DOCTYPE html><html lang="tr"><meta charset="utf-8"><meta name="viewport" content="width=device-width,viewport-fit=cover"><title>Smooth</title>
<style>html,body{height:100%}body{margin:0;display:grid;place-content:center;justify-items:center;text-align:center;gap:12px;background:linear-gradient(170deg,#6b3b46,#3a2740 48%,#1b1420) fixed;color:#f4f1ee;font:16px/1.35 -apple-system,sans-serif;user-select:none;-webkit-user-select:none}h1{font-size:24px;margin:0}p{margin:0;max-width:290px;min-height:66px;opacity:.7}button{margin-top:10px;height:50px;padding:0 26px;border:0;border-radius:25px;background:#f4f1ee;color:#33222f;font:inherit;font-weight:600}.logo{display:grid;place-items:center;width:148px;height:84px;border-radius:42px;background:#000c;box-shadow:inset 0 0 0 1px #ffffff1c,0 18px 50px #0007;margin-bottom:14px}.logo svg{overflow:visible;fill:#ffb38a;stroke:none}.logo rect{transform-box:fill-box;transform-origin:center;animation:rest 2.4s ease-in-out infinite alternate}.logo rect:nth-child(2){animation-delay:-.7s}.logo rect:nth-child(3){animation-delay:-1.5s}.logo rect:nth-child(4){animation-delay:-2.1s}@keyframes rest{from{transform:scaleY(.22);opacity:.5}to{transform:scaleY(.55);opacity:.9}}@media(prefers-reduced-motion:reduce){.logo rect{animation:none;transform:scaleY(.35)}}</style>
<span class="logo" aria-hidden="true"><svg width="49" height="44" viewBox="0 0 49 44"><rect x="0" y="9" width="7" height="26" rx="3.5"/><rect x="14" y="0" width="7" height="44" rx="3.5"/><rect x="28" y="11" width="7" height="22" rx="3.5"/><rect x="42" y="5" width="7" height="34" rx="3.5"/></svg></span><h1>Bilgisayar aranıyor</h1><p></p><button>Yeniden dene</button>
<script>
const say = (a, b) => { document.querySelector('h1').textContent = a; document.querySelector('p').textContent = b }
let next, turn = 0
async function look() {
  clearTimeout(next)
  const mine = ++turn, stop = new AbortController(), t = setTimeout(() => stop.abort(), 3500)
  try { await fetch('/me', { signal: stop.signal, cache: 'no-store' }); if (mine == turn) location.replace('/'); return } catch { } finally { clearTimeout(t) }
  if (mine != turn) return
  say('Bilgisayara ulaşılamıyor', "Bilgisayar kapalı ya da uykuda olabilir. Açıksa interneti ve telefonunla aynı Wi-Fi'da olduğunu kontrol et.")
  next = setTimeout(look, 4000)
}
document.querySelector('button').onclick = () => { say('Bilgisayar aranıyor', ''); look() }
document.addEventListener('visibilitychange', () => { if (!document.hidden) look(); else { turn++; clearTimeout(next) } })
look()
</script></html>`
self.addEventListener('install', () => self.skipWaiting())
self.addEventListener('activate', e => e.waitUntil(clients.claim()))
self.addEventListener('fetch', e => {
  if (e.request.mode != 'navigate') return
  const away = () => new Response(page, { headers: { 'Content-Type': 'text/html; charset=utf-8' } })
  e.respondWith(Promise.race([fetch(e.request).catch(away), new Promise(f => setTimeout(() => f(away()), 1800))]))
})
