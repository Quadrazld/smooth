'use strict'
const $ = i => document.getElementById(i), B = document.body
const svg = (n, p) => `<svg width="${n}" height="${n}" viewBox="0 0 24 24">${p}</svg>`
const PLAY = svg(34, '<path d="M8 5.5v13l10.5-6.5z"/>'), PAUSE = svg(34, '<path stroke-width="5" d="M8.5 7v10M15.5 7v10"/>')
const SOUND = '<path fill="currentColor" d="M4 9.5v5h3.5L12 18V6L7.5 9.5z"/>', CROSS = svg(20, '<path d="M6 6l12 12M18 6L6 18"/>')
// Names of songs are written by strangers: they only ever become text.
const el = (tag, name, text) => { const e = document.createElement(tag); if (name) e.className = name; if (text != null) e.textContent = text; return e }

// What may be done with the computer itself, and whether it was told that somebody looks at that.
let pc = null, told = false, aside = false
let now = null, queue = [], recent = [], lists = [], again = [], words = null, ahead = 0
let source = null, tab = 'queue', held = null, late = false, shown = ''
// What a finger has just set counts for a moment, whatever arrives.
const mine = {}
const fresh = k => mine[k] && Date.now() < mine[k]
const touch = k => mine[k] = Date.now() + 900

// An iPhone brings its magnifier for text when a finger rests, even where there is none. Nothing may begin that but the boxes one writes in.
// Where a touch is to scroll or to press something it goes on as ever; the sliders hear of the finger in another way.
const plain = t => !(t instanceof Element) || !t.closest('input:not(.tap)')
for (const n of ['selectstart', 'contextmenu', 'dragstart']) document.addEventListener(n, e => { if (plain(e.target)) e.preventDefault() })
document.addEventListener('touchstart', e => {
  const t = e.target
  if (e.cancelable && t instanceof Element && !t.closest('input,button,a,.sheet,.shade,.cover')) e.preventDefault()
}, { passive: false })

// A short tick under the finger. An iPhone gives none to pages, except when a switch is turned, so one that nobody sees is turned.
const tock = document.createElement('label')
tock.className = 'tock'; tock.ariaHidden = 'true'; tock.innerHTML = '<input type="checkbox" switch tabindex="-1">'; document.body.append(tock)
// Newer iPhones want the finger itself on the switch: one that nobody sees lies over what is pressed or held. Never over what scrolls: a list does not move under a finger that is on a switch.
function feel() {
  for (const b of document.querySelectorAll('button:not(:has(>.tap)),.art:not(:has(>.tap)),.fat:not(:has(>.tap)),.track:not(:has(>.tap))')) {
    if (b.closest('.sheet') && !b.closest('header,.grip,.plus,.press')) continue
    const t = el('input', 'tap')
    t.type = 'checkbox'; t.tabIndex = -1; t.ariaHidden = 'true'; t.setAttribute('switch', '')
    b.classList.add('felt'); b.append(t)
  }
}
if (!navigator.vibrate && 'switch' in HTMLInputElement.prototype) {
  feel(); new MutationObserver(feel).observe(document.body, { childList: true, subtree: true })
  // A finger that has gone elsewhere meanwhile does not mean this button any more, but the switch would take it for a press. One that is disabled lets go.
  let t = null, x, y
  const off = () => { if (t) t.disabled = true }
  document.addEventListener('touchstart', e => { const p = e.target; t = p instanceof Element && p.matches('.tap') && !p.closest('.fat,.track,.grip') ? p : null; x = e.touches[0].clientX; y = e.touches[0].clientY }, { capture: true, passive: true })
  document.addEventListener('touchmove', e => { const f = e.touches[0]; if (t && Math.hypot(f.clientX - x, f.clientY - y) > 24) off() }, { capture: true, passive: true })
  const over = e => { if (e.type == 'touchcancel') off(); const was = t; t = null; if (was) setTimeout(() => was.disabled = false, 80) }
  for (const n of ['touchend', 'touchcancel']) document.addEventListener(n, over, { capture: true, passive: true })
}
// Ticks while a finger holds something. The switch under it jumps to its other side each time, and the phone takes that for a switch being turned.
// It only looks at a finger that has rested there for a fifth of a second.
function hold(e) {
  const t = e.querySelector('.tap')
  if (!t) { buzz(); return { tick: buzz, end: buzz } }
  let on = false, ready = false
  const tick = () => { if (!ready) return; on = !on; t.style.transform = `translateX(${(on ? -1 : 1) * Math.max(300, 2 * e.offsetWidth)}px)`; t.getBoundingClientRect() }
  const wait = setTimeout(() => { ready = true; tick() }, 230)
  return { tick, end: () => { clearTimeout(wait); ready = false; setTimeout(() => { t.style.transform = ''; t.checked = false }, 80) } }
}
function buzz() { if (navigator.vibrate) navigator.vibrate(8); else tock.click() }
document.addEventListener('click', e => { if (e.isTrusted && e.target instanceof Element && !e.target.closest('.tap') && e.target.closest('button,.cover,.words p,.wheel p')) buzz() }, true)

// Opened from the home screen, an iPhone may give the page less than the whole screen and leave a bar of plain colour at the bottom.
function fills() {
  const root = document.documentElement.style, upright = innerHeight > innerWidth, side = [screen.width, screen.height].sort((a, b) => a - b)
  const [wide, tall] = upright ? side : side.reverse()
  // What it says about the window can be too little, so only the screen counts, and the page never gets higher than that.
  const all = navigator.standalone && Math.abs(innerWidth - wide) < 2 && tall - innerHeight < 130
  const probe = document.body.appendChild(document.createElement('div'))
  probe.style.cssText = 'position:fixed;inset:0;visibility:hidden;pointer-events:none'
  const seen = probe.offsetHeight
  probe.remove()
  if (all) root.setProperty('--tall', tall + 'px'); else root.removeProperty('--tall')
  // From this height on an iPhone has no home button.
  root.setProperty('--lift', (all && side[0] + side[1] > 1180 ? upright ? 46 : 30 : 0) + 'px')
  root.setProperty('--low', (all ? Math.max(0, tall - seen) : 0) + 'px')
}
fills(); addEventListener('resize', fills)

let hides
function tell(text) {
  $('toast').textContent = text; $('toast').classList.add('up')
  clearTimeout(hides); hides = setTimeout(() => $('toast').classList.remove('up'), 1900)
}
const face = (name, why, hint) => {
  B.classList.remove('wait', 'lost', 'pair')
  if (name) B.classList.add(name)
  if (name) aside = false
  if (name) document.querySelectorAll('.sheet').forEach(s => s.classList.remove('up'))
  if (!name) looks()
  if (why) { $('why').textContent = why; $('hint').textContent = hint }
}
const gone = () => { face('lost', 'Bilgisayara ulaşılamıyor', "Bilgisayar kapalı ya da uykuda olabilir. Açıksa interneti ve telefonunla aynı Wi-Fi'da olduğunu kontrol et."); let_go() }
const locked = () => { face('lost', 'Bilgisayar kilitli', 'Kilidi açınca kumanda kendiliğinden çalışır.'); told = null }

async function post(path, what) {
  const stop = new AbortController(), t = setTimeout(() => stop.abort(), 8000)
  try {
    const r = await fetch(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(what), signal: stop.signal })
    if (path == '/do' && r.status == 401) face('pair')
    if (r.status == 423) locked()
    return await r.json()
  } catch { if (!document.hidden) check(); return { ok: false, say: 'Bilgisayara ulaşılamıyor' } } finally { clearTimeout(t) }
}
async function ask(what, good) {
  const a = await post('/do', what)
  if (!a.ok) tell(a.say); else if (good) tell(good)
  return a
}
// While a finger slides, one request is on its way at a time, and the newest value goes next.
const under = {}
async function slide(k, what) {
  if (k in under) { under[k] = what; return }
  under[k] = null
  for (let w = what; w; w = under[k], under[k] = null) { const a = await post('/do', w); if (!a.ok) { tell(a.say); break } }
  delete under[k]
}

function listen() {
  if (source || away()) return
  const s = source = new EventSource('/watch')
  told = false
  const on = (n, f) => s.addEventListener(n, e => { f(JSON.parse(e.data)) })
  on('time', t => ahead = t - Date.now())
  on('wave', dance)
  if (!calm.matches) post('/do', { c: 'wave', v: !document.hidden })
  on('lock', l => { if (l) locked(); else if (!B.className.match(/pair/)) face('') })
  on('now', n => { take(n) })
  on('queue', q => { queue = q; if (held) late = true; else if (tab == 'queue') list() })
  on('recent', r => { recent = r; if (tab == 'recent') list() })
  on('lists', l => { lists = l; if (tab == 'lists') list() })
  on('again', r => { again = r; shelves() })
  on('pc', p => { pc = p; pcs() })
  on('words', w => { words = w; sing() })
  s.onerror = () => { deaf(); look() }
}
function deaf() { if (source) { source.close(); source = null } }
let retry
// Why does nobody answer: is this phone unknown, is the computer locked, or is it not there?
async function look() {
  clearTimeout(retry)
  if (away()) return
  // Still nothing to see: say what is going on instead of showing an empty screen.
  const slow = setTimeout(() => { if (B.classList.contains('wait')) face('lost', 'Bilgisayar aranıyor', '') }, 700)
  const stop = new AbortController(), t = setTimeout(() => stop.abort(), 3500)
  try {
    const r = await fetch('/me', { signal: stop.signal })
    if (r.status == 401) return face('pair')
    if (r.status == 423) locked(); else if (r.ok) return listen()
  } catch { gone() } finally { clearTimeout(t); clearTimeout(slow) }
  retry = setTimeout(look, 3000)
}
// A computer that fell asleep leaves the line as it is, so nothing would ever say that it is gone.
let checks
async function check() {
  if (checks || !source) return
  checks = true
  const stop = new AbortController(), t = setTimeout(() => stop.abort(), 3500)
  try { await fetch('/me', { signal: stop.signal }) } catch { if (source && !document.hidden) { deaf(); gone(); clearTimeout(retry); retry = setTimeout(look, 3000) } } finally { clearTimeout(t); checks = false }
}
document.addEventListener('visibilitychange', () => {
  if (!document.hidden) rested = false
  if (away()) { deaf(); clearTimeout(retry) } else if (source) { if (!document.hidden) check(); if (!calm.matches) post('/do', { c: 'wave', v: !document.hidden }) } else look()
  if (document.hidden) $('clip').pause(); else if (now) { film(); tick(); play_card() }
  for (const ms of [0, 300, 1000]) setTimeout(where, ms)
  stay()
})
$('again').onclick = () => { face('lost', 'Bilgisayar aranıyor', ''); look() }

const place = () => !now ? 0 : Math.max(0, Math.min(now.duration || 1e9, now.position + (now.playing ? (Date.now() + ahead - now.at) / 1000 : 0)))
const clock = s => { s = Math.floor(s); const m = Math.floor(s / 60); return (m > 59 ? Math.floor(m / 60) + ':' + String(m % 60).padStart(2, '0') : m) + ':' + String(s % 60).padStart(2, '0') }
let heard = null, later
function take(n) {
  const old = now
  heard = { ...n }; clearTimeout(later)
  // Word that was on its way while a finger pressed is old, but it may be the last there is.
  if (old && fresh('playing') && n.playing != old.playing) { n.playing = old.playing; n.position = old.position; n.at = old.at; later = setTimeout(() => take(heard), 950) }
  if (old && fresh('browsers')) n.browsers = old.browsers
  if (old && fresh('outputs')) n.outputs = old.outputs
  if (old && fresh('volume')) { n.volume = old.volume; n.muted = old.muted }
  if (old && fresh('seek')) { n.position = old.position; n.at = old.at }
  now = n; paint()
  if (old && old.title != n.title && !calm.matches) for (const i of ['title', 'artist']) $(i).animate([{ opacity: 0, transform: 'translateY(9px)' }, { opacity: 1, transform: 'none' }], { duration: 340, easing: 'ease-out' })
}
function dim(c, most) {
  const v = [1, 3, 5].map(i => parseInt(c.substr(i, 2), 16)), k = Math.min(1, most / Math.max(1, .3 * v[0] + .59 * v[1] + .11 * v[2]))
  return `rgb(${v.map(x => Math.round(x * k)).join()})`
}
// The colour of the cover for what is lit: as bright as it has to be to stand out here.
function bright(c) {
  const v = [1, 3, 5].map(i => parseInt(c.substr(i, 2), 16)), l = .3 * v[0] + .59 * v[1] + .11 * v[2], k = l < 170 ? (170 - l) / (255 - l) : 0
  return `rgb(${v.map(x => Math.round(x + (255 - x) * k)).join()})`
}
// Behind everything the cover once more, far out of focus. The next one comes over the one before.
function behind(u) {
  const [a, b] = $('back').children, next = a.classList.contains('on') ? b : a
  if (!u) { a.className = b.className = ''; return }
  next.onload = () => { next.className = 'on'; (next == a ? b : a).className = '' }
  next.src = u
}
let webbed = false, before = false
function paint() {
  const n = now
    B.classList.toggle('off', !n.playing)
  if ($('toggle').dataset.is != '' + n.playing) { $('toggle').dataset.is = n.playing; $('toggle').innerHTML = n.playing ? PAUSE : PLAY; if (!calm.matches) $('toggle').firstChild.animate([{ transform: 'scale(.5)', opacity: 0 }, { transform: 'scale(1.12)', opacity: 1, offset: .6 }, { transform: 'none' }], 260) }
  $('toggle').ariaLabel = n.playing ? 'Duraklat' : 'Oynat'
  const none = !n.players.length
  for (const b of ['toggle', 'prev', 'next', 'mute', 'hush']) $(b).disabled = none
  $('like').hidden = n.liked == null; $('like').classList.toggle('on', !!n.liked); $('like').ariaLabel = n.liked ? 'Beğeniyi kaldır' : 'Beğen'
  $('shuffle').classList.toggle('none', n.shuffle == null); $('shuffle').classList.toggle('on', !!n.shuffle); $('shuffle').ariaPressed = !!n.shuffle
  $('repeat').classList.toggle('none', n.repeat == null); $('repeat').classList.toggle('on', n.repeat > 0); $('repeat').ariaLabel = ['Tekrarla', 'Hepsi tekrarlanıyor', 'Bu şarkı tekrarlanıyor'][n.repeat || 0]
  $('repeat').innerHTML = svg(24, '<path d="M4 11V9a3 3 0 0 1 3-3h12M16.5 3.5L19 6l-2.5 2.5M20 13v2a3 3 0 0 1-3 3H5M7.5 20.5L5 18l2.5-2.5"/>' + (n.repeat == 2 ? '<path d="M11 10.5l1.2-.8v4.8"/>' : ''))
  $('here').disabled = !n.url
  $('here').hidden = n.web; lows()
  if (n.web && $('sheet').classList.contains('up')) shut()
  $('addto').hidden = $('dislike').hidden = !n.aeri || !n.title
  $('t-recent').hidden = !n.recent; $('web').ariaChecked = n.browsers
  if (!n.recent && tab == 'recent') turn('queue')
  night(); stay(); card(); outlet()
  const p = JSON.stringify(n.players)
  if ($('pick').dataset.is != p) {
    $('pick').dataset.is = p
    $('pick').replaceChildren(...n.players.filter(p => !p[2]).slice(0, 2).map(([key, name]) => { const b = el('button', '', name); b.ariaLabel = name + ' programına geç'; b.onclick = () => ask({ c: 'player', v: key }); return b }))
    $('isle').hidden = none
  }
  const u = n.cover ? '/cover?' + n.cover : ''
  if (($('img').getAttribute('src') || '') != u) {
    if (u) { $('img').src = $('mini').src = $('thumb').src = u } else { $('img').removeAttribute('src'); $('mini').removeAttribute('src'); $('thumb').removeAttribute('src') }
    behind(u)
  }
  $('img').hidden = !n.cover; $('thumb').hidden = !n.cover; if ([called($('title'), n.title || (n.players.length ? 'Bir şey çalmıyor' : 'Müzik programı açık değil')), called($('artist'), n.artist || '')].includes(true)) { changed = Date.now(); seat(); runs(); bare() } $('mini').style.visibility = n.cover ? '' : 'hidden'
  if (n.colours.length) { const s = document.documentElement.style; s.setProperty('--c1', dim(n.colours[0], 78)); s.setProperty('--c2', dim(n.colours[1] || n.colours[0], 44)); s.setProperty('--a', bright(n.colours[0])) }
  if (!n.playing) dance([])
  loud(); film(); tick()
  // What a browser plays has no words and hardly a cover: its picture goes up by itself, and afterwards all is as it was.
  if (n.web != webbed) {
    webbed = n.web; B.classList.toggle('web', webbed)
    if (webbed) { vast(false); before = B.classList.contains('sing'); turned(true) } else turned(before)
  }
}
function loud() {
  const n = now, v = n.muted ? 0 : n.volume ?? 0, off = n.muted
  $('volume').querySelector('i').style.width = v + '%'; $('volume').querySelector('b').textContent = off ? 'Sessiz' : n.volume == null ? '' : '%' + n.volume
  $('volume').ariaValueNow = v
  // A finger may be on it: only the picture is changed, and only for another one.
  for (const b of [$('mute'), $('hush')]) if (b.dataset.is != '' + off) { b.dataset.is = off; b.querySelector('svg')?.remove(); b.insertAdjacentHTML('afterbegin', svg(28, SOUND + (off ? '<path d="M15 9.5l5 5M20 9.5l-5 5"/>' : '<path d="M15.500 9.500a4 4 0 0 1 0 5M18 7a7.500 7.500 0 0 1 0 10"/>'))) }
  for (const b of [$('mute'), $('hush')]) { b.classList.toggle('on', off); b.ariaLabel = b.id == 'hush' ? 'Ses' : off ? 'Sesi aç' : 'Sustur' }
}
function tick() {
  if (!now) return
  const s = place(), d = now.duration
  $('seek').querySelector('i').style.width = d ? s / d * 100 + '%' : 0
  $('now').textContent = d ? clock(s) : ''; $('long').textContent = d ? clock(d) : ''
  $('seek').ariaValueMax = Math.round(d); $('seek').ariaValueNow = Math.round(s); $('seek').ariaValueText = clock(s)
  follow(false)
}
setInterval(() => { if (!document.hidden && now && now.playing) tick() }, 250)

// The picture that moves: Apple's, by the address Aeri has found. Only while it plays, and never with a sound.
let film_on = localStorage.getItem('film') != '0'
const calm = matchMedia('(prefers-reduced-motion:reduce)')
function film() {
  const v = $('clip'), url = film_on && !calm.matches && now && now.clip || ''
  $('moving').ariaChecked = film_on
  if (url != shown) { shown = url; B.classList.remove('moves'); if (url) v.src = url; else { v.removeAttribute('src'); v.load() } }
  if (!url) return
  if (now.playing && !document.hidden && (!B.classList.contains('sing') || B.classList.contains('bare'))) v.play().catch(() => { }); else v.pause()
}
$('clip').onplaying = () => { if (shown) B.classList.add('moves') }
$('clip').onerror = () => B.classList.remove('moves')
$('moving').onclick = () => { film_on = !film_on; localStorage.setItem('film', film_on ? 1 : 0); film() }

// The letters of the line that is sung light up and rise one after another, as in the panel (`wave` in core/lyrics.rs).
const FLOAT = 900, CREST = .4
let waves = [], began = 0
// Letters of these are joined to each other, and would not be the same alone.
const joined = /[\u0590-\u109f\u1780-\u18af]/
function wave(box, text, beats, high) {
  const all = []
  for (const [at, time, n] of beats) for (let i = 0; i < n; i++) {
    if (time <= 0) { all.push([at, 330, at, FLOAT]); continue }
    const lit = at + time * i / n, lights = time * (1 / n + .1), slow = lights > FLOAT * CREST
    all.push([lit, lights, slow ? lit : lit + lights - FLOAT * CREST, slow ? lights / CREST : FLOAT])
  }
  const words = text.split(/(\s+)/)
  if (joined.test(text) || !all.length || all.length != words.reduce((s, w) => s + (w.trim() ? [...w].length : 0), 0)) { box.textContent = text; return false }
  let k = 0
  box.replaceChildren(...words.map(w => {
    if (!w.trim()) return ' '
    const o = el('span', 'w')
    for (const c of w) {
      const s = el('span', '', c), [lit, lights, up, floats] = all[k++]
      // Nothing begins before the line does.
      const run = (frames, at, long) => { const a = s.animate(frames, { delay: Math.max(0, at), duration: Math.max(1, long), fill: 'both' }); a.pause(); waves.push(a) }
      run([{ opacity: .42 }, { opacity: 1 }], lit, lights)
      if (!calm.matches) run([{ transform: 'none', easing: 'ease-in-out' }, { transform: `translateY(${-high}px)`, offset: CREST, easing: 'ease-in-out' }, { transform: 'none' }], up, floats)
      o.append(s)
    }
    return o
  }))
  return true
}
function still(p, l) { p.classList.remove('wave'); p.replaceChildren(l.t || '♪'); if (l.s) p.append(el('small', '', l.s)) }
function start(p, l) {
  waves.forEach(a => a.cancel()); waves = []
  if (!l || !l.t) return
  const a = el('span'), b = l.s && el('small')
  const yes = wave(a, l.t, l.b, 3)
  if (b && !wave(b, l.s, l.sb, 2)) b.textContent = l.s
  p.replaceChildren(a); if (b) p.append(b)
  p.classList.toggle('wave', yes); began = l.at; along(true)
}
// The letters have a clock of their own, which is set only when it is wrong: every setting would be seen.
function along(set) {
  if (!waves.length || !now) return
  const t = Math.max(0, (place() - began) * 1000), end = a => a.effect.getComputedTiming().endTime
  // One that is over stays as it is: to play it would begin it anew.
  // The one that is over last tells the time; once it is over, there is nothing left to set.
  const last = waves.reduce((a, b) => end(b) > end(a) ? b : a)
  const off = Math.abs((last.currentTime || 0) - Math.min(t, end(last))) > 90
  for (const a of waves) { if (set || off) a.currentTime = Math.min(t, end(a)); if (a.currentTime >= end(a)) continue; if (now.playing) { if (a.playState == 'paused') a.play() } else if (a.playState != 'paused') a.pause() }
}

let line = -2
function sing() {
  const w = $('words'); line = -2; waves = []
  const all = words && words.lines || []
  w.classList.toggle('plain', !words || !words.timed); reads = 0
  w.replaceChildren(...(all.length ? all : [{ t: 'Bu şarkının sözü yok' }]).map(l => { const p = el('p', '', l.t || '♪'); if (l.s) p.append(el('small', '', l.s)); if (l.at != null) p.onclick = () => begin(p, l.at); return p }))
  w.scrollTop = 0; follow(true); bare()
}
function follow(at_once) {
  if (!B.classList.contains('sing') || !words || !words.timed) return
  const s = place(); let i = -1
  words.lines.forEach((l, n) => { if (l.at != null && l.at <= s) i = n })
  if (i == line && !at_once) return along(false)
  const w = $('words'), p = w.children[Math.max(0, i)]
  if (i != line) {
    if (words.lines[line]) still(w.children[line], words.lines[line])
    start(p, words.lines[i]); line = i
  }
  ;[...w.children].forEach((x, n) => x.classList.toggle('now', n == i))
  if (p && Date.now() > reads) w.scrollTo({ top: p.offsetTop - w.clientHeight / 2 + p.offsetHeight / 2, behavior: at_once || calm.matches ? 'auto' : 'smooth' })
}
// Who looks for a line is not pulled back to the one that is sung.
let reads = 0
for (const n of ['touchmove', 'wheel']) $('words').addEventListener(n, () => reads = Date.now() + 4000, { passive: true })
// The song goes to the line that was touched.
function begin(p, at) {
  if (!now.seek) return tell('Bu şarkı sarılamıyor')
  if (!calm.matches) p.animate([{ transform: 'scale(.96)' }, { transform: 'none' }], { duration: 260, easing: 'ease-out' })
  reads = 0; go_to(at)
}

// A spring from where the finger left it, as fast as the finger was. Gives back what stops it.
function glide(x, to, v, put, done) {
  let last = performance.now(), id = 0
  const from = x < to ? 1 : -1
  const run = t => {
    let left = Math.min(.05, Math.max(0, (t - last) / 1000)); last = t
    for (; left > 0; left -= .004) { const d = Math.min(left, .004); v += (210 * (to - x) - 28 * v) * d; x += v * d }
    if (Math.abs(to - x) < .002 && Math.abs(v) < .03 || (x - to) * from > 0) { put(to); return done && done() }
    put(x); id = requestAnimationFrame(run)
  }
  id = requestAnimationFrame(run)
  return () => cancelAnimationFrame(id)
}
// The last places of a finger, and how fast it was with them, in pixels a millisecond.
function pace(ways, v, at) { ways.push([v.timeStamp, at]); if (ways.length > 5) ways.shift() }
function speed(ways, v, at) { const w = ways[0], t = w ? v.timeStamp - w[0] : 0; return t > 0 && t < 160 ? (at - w[1]) / t : 0 }

// The cover flies into the island at the top, where the music dances as in the bar of Smooth, and the words take its place. `f` says how far it is; a finger can throw it there and pull it back.
let f = 0, takes = false, landing = () => { }
const art = document.querySelector('.art')
const middle = r => [r.left + r.width / 2, r.top + r.height / 2]
function fly(v) {
  f = v
  const flies = v > 0 && v < 1
  B.classList.toggle('flies', flies)
  if (!flies) { art.style.transform = art.style.borderRadius = ''; return }
  // Taken along by the name it becomes the small picture beside it, else the one in the island.
  const m = $('mini').getBoundingClientRect(), t = $('thumb').getBoundingClientRect(), n = $('name').getBoundingClientRect(), [x, y] = middle($('cover').getBoundingClientRect())
  const [mx, my] = !takes ? middle(m) : $('thumb').hidden ? [n.left + 26, n.top + 26] : middle(t)
  const size = (takes ? 52 : m.width) / art.offsetWidth, rest = B.classList.contains('off') ? .9 : 1, now = rest + (size - rest) * v
  art.style.transform = `translate(${(mx - x) * v}px,${(my - y) * v}px) scale(${now})`
  art.style.borderRadius = (22 + (9 - 22) * v) / now + 'px'
}
function sings(on) {
  B.classList.toggle('sing', on); film(); follow(true)
  $('verse').ariaPressed = on; $('cover').tabIndex = on ? -1 : 0; $('isle').ariaLabel = on ? 'Kapağı göster' : 'Kapağı buraya al'
}
function turned(on, v = 0) {
  landing(); landing = () => { }; if (slid) slide_to(0)
  if (on != B.classList.contains('sing')) { if (!f && !on) f = 1; sings(on) }
  if (calm.matches || document.hidden || f == (on ? 1 : 0) && !v) return fly(on ? 1 : 0)
  landing = glide(f, on ? 1 : 0, v, fly)
}
// The words grow down over what one does not need while reading. `g` says how far they have, and the page follows it: see `--g`.
let g = 0, going = () => { }
function put(v) {
  const was = g; g = v
  B.style.setProperty('--g', v); B.classList.toggle('vast', v == 1); B.classList.toggle('grows', v > 0 && v < 1)
  if (v != 1) softer()
  if (!was && v) bare()
  if (takes) {
    fly(v)
    if (!v || v == 1) { takes = false; B.classList.remove('takes'); if (!v) sings(false) }
  }
  // Without words it was the cover that stood there, and so it stays.
  if (!v && B.classList.contains('bare')) { B.classList.remove('bare'); sings(false); fly(0) }
  if ((v == 1) != (was == 1)) { $('grow').ariaExpanded = v == 1; $('grow').ariaLabel = v == 1 ? 'Sözleri küçült' : 'Sözleri büyüt'; runs() }
  // The line that is sung stays in the middle.
  const w = $('words'), p = w.children[Math.max(0, line)]
  if (p && words && words.timed && Date.now() > reads) w.scrollTop = p.offsetTop - w.clientHeight / 2 + p.offsetHeight / 2
}
function vast(on, v = 0) {
  going()
  const to = on ? 1 : 0
  if (g == to) return
  if (calm.matches || document.hidden) return put(to)
  seat(); going = glide(g, to, v, put)
}
// Around the arrow and at the name of the song the finger takes them along.
for (const e of [$('pull'), $('name'), art]) {
  let id = null, x = 0, y = 0, from = 0, far = 0, on = false, ways = []
  e.addEventListener('pointerdown', v => {
    if (!now || webbed || !v.isPrimary || v.button) return
    id = v.pointerId; x = v.clientX; y = v.clientY; on = false; ways = []
  })
  e.addEventListener('touchmove', v => { if (on && v.cancelable) v.preventDefault() }, { passive: false })
  addEventListener('pointermove', v => {
    if (v.pointerId !== id) return
    if (!on) {
      const dx = v.clientX - x, dy = v.clientY - y
      if (Math.hypot(dx, dy) < 8) return
      if (Math.abs(dx) > Math.abs(dy)) return id = null
      // From the cover there is only the way down: the words come, and it goes beside the name. Without words it stays.
      if (!B.classList.contains('sing')) {
        if (dy < 0) return id = null
        landing(); landing = () => { }; if (slid) slide_to(0)
        if (f) fly(0)
        sings(true)
        if (wordless()) B.classList.add('bare'); else { takes = true; B.classList.add('takes') }
      } else if (f != 1) { landing(); landing = () => { }; fly(1) }
      on = true; going(); y = v.clientY; from = g; seat()
      // So far the name goes from one end to the other.
      const top = x => { B.style.setProperty('--g', x); return $('name').getBoundingClientRect().top }
      far = Math.max(140, -top(0) + top(1)); top(g)
    }
    pace(ways, v, v.clientY)
    // Not quite to either end: what is done there waits for the finger to let go.
    put(Math.min(.999, Math.max(.001, from + (v.clientY - y) / far)))
  })
  const end = v => {
    if (v.pointerId !== id) return
    id = null
    if (!on) return
    on = false; drawn = v.timeStamp
    const fast = speed(ways, v, v.clientY)
    vast(Math.abs(fast) > .35 ? fast > 0 : g > .5, fast * 1000 / far)
  }
  addEventListener('pointerup', end); addEventListener('pointercancel', end)
}
// Whoever has pulled did not mean the button under the finger.
let drawn = 0
document.addEventListener('click', v => { if (v.isTrusted && drawn && v.timeStamp - drawn < 350) { v.stopPropagation(); v.preventDefault() } }, true)
$('grow').onclick = e => { e.stopPropagation(); vast(g < .5) }

// Nothing to sing: while the words are grown, the cover takes their place. It waits a moment, since the words come after the song.
let bares = 0, changed = 0
const wordless = () => !(words && words.lines && words.lines.some(l => /[^\s♪]/.test(l.t || '')))
function bare() {
  clearTimeout(bares)
  if (!wordless()) return B.classList.remove('bare')
  if (!g || webbed || !now) return
  const wait = changed + 900 - Date.now()
  if (wait > 0 && !B.classList.contains('bare')) bares = setTimeout(bare, wait); else { B.classList.add('bare'); film() }
}

// What a finger does elsewhere: the cover thrown up goes into the island, pulled aside it brings the next song or the one before;
// pulled down from the edge above the words it comes back; and the songs rise from the keys.
let slid = 0
function slide_to(x) { slid = x; art.classList.toggle('slides', x != 0); art.style.transform = x ? `translateX(${x}px) rotate(${x / 45}deg) scale(${B.classList.contains('off') ? .9 : 1})` : ''; art.style.opacity = x ? Math.max(0, 1 - Math.abs(x) / innerWidth) : '' }
function next_song(way, v) {
  const far = innerWidth * 1.05, was = $('img').getAttribute('src'), come = () => { slide_to(way * far * .6); landing = glide(way * .6, 0, 0, x => slide_to(x * far)) }
  buzz(); ask({ c: way > 0 ? 'next' : 'prev' })
  if (calm.matches) return slide_to(0)
  landing = glide(slid / far, -way, v * 1000 / far, x => slide_to(x * far), () => {
    // The new cover comes from the other side. If there is none, the old one does.
    const end = Date.now() + 1100, wait = setInterval(() => { if ($('img').getAttribute('src') != was && $('img').complete || Date.now() > end) { clearInterval(wait); come() } }, 40)
    landing = () => clearInterval(wait)
  })
}
{
  let id = null, x = 0, y = 0, what = '', whose = 'queue', way = '', far = 1, ways = [], from = 0
  const reset = () => { id = null; way = '' }, pulled = () => $(whose == 'pc' ? 'box' : 'sheet')
  document.addEventListener('pointerdown', v => {
    if (!v.isPrimary) return
    reset()
    const t = v.target
    if (!now || !now.players.length || v.button || !(t instanceof Element) || !t.closest('main') || /over|lost|pair|wait/.test(B.className)) return
    const sing = B.classList.contains('sing'), bared = B.classList.contains('bare')
    what = t.closest('.art') && (!sing || bared) ? 'art' : t.closest('.keys,.low') && !webbed ? 'songs' : sing && !webbed && v.clientY < $('words').getBoundingClientRect().top + 12 ? 'top' : ''
    whose = t.closest('#mypc') ? 'pc' : t.closest('#mine') ? 'lists' : 'queue'
    if (what) { id = v.pointerId; x = v.clientX; y = v.clientY; ways = [] }
  })
  document.addEventListener('touchmove', v => { if (id != null && what && v.cancelable) v.preventDefault() }, { passive: false })
  addEventListener('pointermove', v => {
    if (v.pointerId !== id) return
    let dx = v.clientX - x, dy = v.clientY - y
    if (!way) {
      if (Math.hypot(dx, dy) < 9) return
      const side = Math.abs(dx) > Math.abs(dy)
      way = what == 'art' ? side ? 'side' : dy < 0 && !g ? 'up' : '' : what == 'top' ? !side && dy > 0 ? 'down' : '' : !side && dy < 0 ? 'songs' : ''
      if (!way) return reset()
      x = v.clientX; y = v.clientY; dx = dy = 0; landing(); landing = () => { }
      if (way == 'side') from = slid
      if (way == 'up') { slide_to(0); from = f; sings(true); far = Math.max(120, middle($('cover').getBoundingClientRect())[1] - middle($('mini').getBoundingClientRect())[1]) }
      if (way == 'down') { going(); far = g ? 300 : Math.max(120, middle($('cover').getBoundingClientRect())[1] - middle($('mini').getBoundingClientRect())[1]); from = g; if (!f) f = 1; sings(false) }
      if (way == 'songs') { if (whose != 'pc') turn(whose); const s = pulled(); rise(s); s.classList.add('pulls'); far = s.offsetHeight }
    }
    pace(ways, v, way == 'side' ? v.clientX : v.clientY)
    if (way == 'side') slide_to(from + dx || .01)
    if (way == 'up') fly(Math.min(.999, Math.max(.001, from - dy / far)))
    if (way == 'down') { const p = Math.min(.999, Math.max(.001, dy / far)); if (from) put(from * (1 - p)); fly(1 - p) }
    if (way == 'songs') pulled().style.transform = `translateY(${Math.min(far, Math.max(0, far + dy))}px)`
  })
  const end = v => {
    if (v.pointerId !== id) return
    const was = way, side = was == 'side', fast = speed(ways, v, side ? v.clientX : v.clientY), quick = Math.abs(fast) > .35 && v.type == 'pointerup'
    reset()
    if (!was) return
    drawn = v.timeStamp
    if (side) {
      const go = quick ? fast * slid > 0 : v.type == 'pointerup' && Math.abs(slid) > innerWidth * .3
      if (go) return next_song(slid < 0 ? 1 : -1, fast)
      const wide = innerWidth; landing = glide(slid / wide, 0, fast * 1000 / wide, p => slide_to(p * wide))
    }
    if (was == 'up') turned(quick ? fast < 0 : f > .4, -fast * 1000 / far)
    if (was == 'down') { const back = quick ? fast > 0 : f < .6; if (from) vast(!back); turned(!back, -fast * 1000 / far) }
    if (was == 'songs') {
      const s = pulled(), up = quick ? fast < 0 : y - v.clientY > far * .3
      s.classList.remove('pulls'); s.getBoundingClientRect(); s.style.transform = ''
      if (!up) shut()
    }
  }
  addEventListener('pointerup', end); addEventListener('pointercancel', end)
}

// Below the grown words the song stands in the middle with its picture, or on the left if it needs the room. What does not fit there either runs.
function called(e, text) { if (e.dataset.t == text) return false; e.dataset.t = text; const s = el('span', '', text); s.dataset.t = text; e.replaceChildren(s); return true }
// How wide it is below the grown words. Measured apart: a name that is cut off tells an iPhone only what is seen of it.
const gauge = document.body.appendChild(el('span', 'gauge'))
function wide(e) { gauge.className = 'gauge ' + e.id; gauge.textContent = e.dataset.t || ''; return Math.ceil(gauge.getBoundingClientRect().width) }
let mid = 0
function seat() {
  const all = Math.max(wide($('title')), wide($('artist'))) + 1 + ($('thumb').hidden ? 0 : 64)
  mid = Math.max(0, ($('name').clientWidth - all) / 2); B.style.setProperty('--mid', mid + 'px')
}
function runs() {
  for (const e of [$('title'), $('artist')]) {
    e.classList.remove('runs'); const s = e.firstChild
    if (!s) continue
    s.getAnimations().forEach(a => a.cancel())
    if (g != 1 || calm.matches) continue
    const long = wide(e)
    // It may still be on its way to its place, so what it has now does not count.
    if (long <= $('name').clientWidth - mid - ($('thumb').hidden ? 0 : 64) + 1) continue
    e.classList.add('runs')
    const all = 2400 + (long + 48) * 26
    s.animate([{ transform: 'none' }, { transform: 'none', offset: 2400 / all }, { transform: `translateX(${-long - 48}px)` }], { duration: all, iterations: Infinity })
  }
}
addEventListener('resize', () => { seat(); runs() })

// The button for silence first brings the bar, whose own button is then under the finger and does it. The bar goes by itself, or with a touch elsewhere.
let soft = 0
function softer() { clearTimeout(soft); B.classList.remove('louder') }
const stays = () => { clearTimeout(soft); soft = setTimeout(softer, 3500) }
$('hush').onclick = () => { B.classList.add('louder'); stays() }
addEventListener('pointerdown', v => { if (!B.classList.contains('louder')) return; if (v.target instanceof Element && v.target.closest('.vol')) clearTimeout(soft); else softer() }, true)
for (const n of ['pointerup', 'pointercancel']) addEventListener(n, () => { if (B.classList.contains('louder')) stays() }, true)
// One tap on the cover brings the words, two take the song ten seconds on or back, by the side; every further one adds ten. The first
// waits for a second one only where the song can be moved.
let taps = 0, tapped = 0, leaps = 0, leapt = 0
const leap = art.appendChild(el('b', 'leap'))
function skips(way) {
  if (leapt * way < 0) leapt = 0
  const at = place(), to = Math.min(now.duration, Math.max(0, at + 10 * way))
  leapt += 10 * way; go_to(to)
  leap.className = 'leap up ' + (way > 0 ? 'fore' : 'aft'); leap.textContent = (way > 0 ? '+' : '−') + Math.abs(leapt) + ' sn'
  clearTimeout(leaps); leaps = setTimeout(() => { leapt = 0; leap.classList.remove('up') }, 700)
}
$('cover').onclick = v => {
  const bared = B.classList.contains('bare'), sing = B.classList.contains('sing')
  if (sing && !bared) return
  const r = art.getBoundingClientRect(), way = v.clientX < r.left + r.width / 2 ? -1 : 1
  if (now && now.seek && now.duration && v.detail && art.contains(v.target)) {
    clearTimeout(taps)
    const again = v.timeStamp - tapped < (leapt ? 700 : 300)
    tapped = v.timeStamp
    if (again) return skips(way)
    if (!sing) taps = setTimeout(() => { if (!B.classList.contains('sing') && !B.classList.contains('over')) turned(true) }, 300)
  } else if (!sing) turned(true)
}
$('cover').onkeydown = k => { if (k.target == $('cover') && (k.key == 'Enter' || k.key == ' ')) { k.preventDefault(); turned(true) } }
$('isle').onclick = $('verse').onclick = () => turned(!B.classList.contains('sing'))

// How loud it is comes from the computer, as long as this page can be seen. Their colours go on from bar to bar as there.
const bars = [...$('wave').children]
let passed = 0, steps = 0
function dance(v) {
  bars.forEach((b, i) => b.style.height = 3 + (v[i] || 0) * .23 + 'px')
  const c = (now && now.colours || []).map(bright), t = Date.now()
  if (c.length > 1 && t - passed > 1100 && v.some(x => x > 2)) { passed = t; steps++ }
  bars.forEach((b, i) => { b.style.transitionDelay = `0s,${i * 70}ms`; b.style.background = c.length ? c[(i + c.length - steps % c.length) % c.length] : '' })
}

// What the finger covers is told above it.
function tip(e, x, text) {
  const t = $('tip'), r = e.getBoundingClientRect()
  t.textContent = text
  const half = t.offsetWidth / 2
  t.style.transform = `translate(${Math.min(innerWidth - half - 8, Math.max(half + 8, r.left + r.width * x)) - half}px,${r.top - t.offsetHeight - 12}px)`
  t.classList.add('up')
}
function slider(e, can, moved) {
  let down = false, box, held, step
  // As it was before it grew under the finger.
  const at = v => { const x = Math.min(1, Math.max(0, (v.clientX - box.left) / box.width)), says = moved(x, false), n = Math.round(x * 10); if (says) tip(e, x, says); if (n != step) { if (step != null) held.tick(); step = n } }
  e.onpointerdown = v => { if (!now || !can()) return; down = true; held = hold(e); step = null; box = e.querySelector('.bar').getBoundingClientRect(); e.classList.add('grab'); try { e.setPointerCapture(v.pointerId) } catch { } at(v) }
  e.onpointermove = v => { if (down) at(v) }
  e.onpointerup = e.onpointercancel = () => { if (down) { down = false; held.end(); e.classList.remove('grab'); $('tip').classList.remove('up'); moved(null, true) } }
}
function volume(v) { touch('volume'); if (now.volume == v && !now.muted) return; now.volume = v; now.muted = false; loud(); slide('volume', { c: 'volume', v }) }
slider($('volume'), () => now.players.length, (x, end) => { if (end) return; volume(Math.round(x * 100)) })
// Winding would stutter with every step, so the song goes there when the finger lets go.
slider($('seek'), () => now.seek && now.duration, (x, end) => {
  touch('seek')
  if (end) return ask({ c: 'seek', v: now.position })
  now.position = x * now.duration; now.at = Date.now() + ahead; tick()
  return clock(now.position)
})
const arrows = (e, f) => e.onkeydown = k => { const d = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[k.key]; if (d && now) { k.preventDefault(); f(d) } }
arrows($('volume'), d => volume(Math.min(100, Math.max(0, (now.volume ?? 0) + 5 * d))))
function go_to(at) { now.position = at; now.at = Date.now() + ahead; touch('seek'); tick(); follow(true); ask({ c: 'seek', v: at }) }
arrows($('seek'), d => { if (now.seek) go_to(Math.min(now.duration, Math.max(0, place() + 5 * d))) })

// A heart given jumps and throws sparks; one taken back only sinks for a moment.
function pop(b, yes) {
  if (calm.matches) return
  const s = b.querySelector('svg'), to = (e, frames, duration, more) => e.animate(frames, { duration, easing: 'ease-out', ...more })
  b.classList.add('pop')
  if (!yes) return to(s, [{ transform: 'none' }, { transform: 'scale(.62) rotate(-14deg)', offset: .3 }, { transform: 'scale(1.1) rotate(8deg)', offset: .65 }, { transform: 'none' }], 380)
  to(s, [{ transform: 'scale(.5)' }, { transform: 'scale(1.5)', offset: .35 }, { transform: 'scale(.88)', offset: .62 }, { transform: 'scale(1.08)', offset: .82 }, { transform: 'none' }], 560)
  const spark = (css, frames, ms) => { const e = el('em'); Object.assign(e.style, css); b.append(e); to(e, frames, ms, { fill: 'both' }).finished.finally(() => e.remove()) }
  spark({ width: '56px', height: '56px', margin: '-28px', border: '3px solid var(--a)' }, [{ transform: 'scale(.3)', opacity: .9 }, { transform: 'scale(1.25)', opacity: 0 }], 480)
  for (let i = 0; i < 8; i++) {
    const a = i * Math.PI / 4 + .3, far = i % 2 ? 30 : 38, go = f => `translate(${Math.cos(a) * far * f}px,${Math.sin(a) * far * f}px)`
    spark({ width: '6px', height: '6px', margin: '-3px', background: i % 2 ? 'var(--t)' : 'var(--a)' }, [{ transform: go(.35), opacity: 1 }, { transform: go(.9), opacity: 1, offset: .6 }, { transform: go(1.05) + ' scale(.2)', opacity: 0 }], 620)
  }
}
// Said outright, never "the other way": the phone may have slept and not know how things are.
function want(on) { if (!now) return; now.position = place(); now.at = Date.now() + ahead; now.playing = on; touch('playing'); paint(); return ask({ c: 'play', v: on }) }
$('toggle').onclick = () => want(now && !now.playing)
$('next').onclick = () => ask({ c: 'next' })
$('prev').onclick = () => ask({ c: 'prev' })
$('mute').onclick = () => { if (!now) return; touch('volume'); now.muted = !now.muted; loud(); ask({ c: 'mute', v: now.muted }) }
$('like').onclick = () => { now.liked = !now.liked; paint(); pop($('like'), now.liked); ask({ c: 'like', v: now.liked }) }
$('shuffle').onclick = () => ask({ c: 'shuffle' })
$('repeat').onclick = () => ask({ c: 'repeat' })
$('here').onclick = () => { shut(); if (now && /^https:\/\/(music\.youtube\.com|open\.spotify\.com|music\.apple\.com)\//.test(now.url)) window.open(now.url, '_blank', 'noopener') }

const shut = () => { aside = false; B.classList.remove('over'); document.querySelectorAll('.sheet').forEach(s => s.classList.remove('up')); if (document.activeElement) document.activeElement.blur(); looks() }
const rise = s => { s.classList.remove('high'); s.scrollTop = 0; s.classList.add('up'); B.classList.add('over'); looks() }
// From the time that is being chosen to the computer it is for. Beside the card, or pulled down, all of it closes.
const back = () => { $('menu').classList.remove('up'); rise($('box')); aside = false }
$('shade').onclick = shut
addEventListener('keydown', k => { if (k.key == 'Escape') shut() })
// A sheet can be pulled down by its head, the songs also up; a card with choices wherever one holds it, unless there is more to scroll to.
document.querySelectorAll('.sheet').forEach(s => {
  const h = s.querySelector('header'), menu = s.classList.contains('menu'); let from = null, at = 0, far = 0, free = false, high = 0, moved = 0
  s.addEventListener('pointerdown', e => {
    if (e.target.closest('[data-close],.wheels,.press') || held) return
    free = h.contains(e.target) || menu && s.scrollHeight <= s.clientHeight + 1
    if (!free && (!menu || s.scrollTop > 0)) return
    from = e.clientY; far = 0; at = e.timeStamp; high = s.offsetHeight
  })
  // Otherwise the phone would take the pull for its own.
  s.addEventListener('touchmove', e => { const y = from == null ? 0 : e.touches[0].clientY - from; if (e.cancelable && (free ? Math.abs(y) > 6 : y > 0)) e.preventDefault() }, { passive: false })
  addEventListener('pointermove', e => {
    if (from == null) return
    far = e.clientY - from
    if (!free && far < 0) far = 0
    const goes = Math.abs(far) > 6
    if (goes) s.classList.add('pulls')
    s.style.transform = goes && (far > 0 || menu) ? `translateY(${far > 0 ? far : -Math.min(18, Math.sqrt(-far) * 1.6)}px)` : ''
    s.style.height = goes && far < 0 && !menu ? Math.min(innerHeight * .94, high - far) + 'px' : ''
  })
  const end = e => {
    if (from == null) return
    from = null; s.classList.remove('pulls'); s.style.transform = s.style.height = ''
    if (Math.abs(far) > 6) moved = e.timeStamp
    if (e.type != 'pointerup') return
    const fast = Math.abs(far) > 30 && Math.abs(far) / (e.timeStamp - at) > .5
    if (far > 90 || far > 0 && fast) { if (s.classList.contains('high') && far < 260) s.classList.remove('high'); else shut() }
    else if (!menu && (far < -50 || far < 0 && fast)) s.classList.add('high')
  }
  addEventListener('pointerup', end); addEventListener('pointercancel', end)
  // Whoever has pulled did not mean the line under the finger.
  s.addEventListener('click', e => { if (e.timeStamp - moved < 350 && moved) { e.stopPropagation(); e.preventDefault() } }, true)
})
document.querySelectorAll('[data-close]').forEach(b => b.onclick = () => aside ? back() : shut())
$('songs').onclick = () => { turn('queue'); rise($('sheet')) }
$('mypc').onclick = () => rise($('box'))
$('mine').onclick = () => { turn('lists'); rise($('sheet')) }
$('more').onclick = () => { $('choices').hidden = false; $('lists').replaceChildren(); $('menu-name').textContent = 'Diğer'; rise($('menu')) }
function turn(t) { tab = t; $('t-queue').ariaSelected = t == 'queue'; $('t-recent').ariaSelected = t == 'recent'; $('t-lists').ariaSelected = t == 'lists'; $('t-find').ariaSelected = t == 'find'; $('seeks').hidden = t != 'find'; $('find').hidden = t != 'recent';  $('sheet').scrollTop = 0; list(true); if (t == 'lists') ask({ c: 'mine' }); if (t == 'find' && !found.length) $('seeks').focus() }
// The computer itself. It opens the line to its lights only while they are looked at, so it has to hear when that is.
function looks() {
  // While a time is chosen one comes back to it, and the lights are not to be looked for anew.
  const on = aside || $('box').classList.contains('up')
  if (!source || on === told) return
  told = on; post('/do', { c: 'pc', v: on })
}
function lows() {
  const web = !!now && now.web, may = !!pc && !!(pc.lights || pc.sleep || pc.off)
  for (const b of ['songs', 'verse', 'mine']) $(b).hidden = web
  $('mypc').hidden = !may; document.querySelector('.low').hidden = web && !may
  if (!may && $('box').classList.contains('up')) shut()
}
function pcs() {
  lows()
  const all = pc.lights || [], box = $('lamps'), ids = JSON.stringify([pc.why, all.map(l => l.id)])
  box.hidden = !pc.lights
  // The rows stay, so that a switch moves and does not jump.
  if (box.dataset.is != ids) {
    box.dataset.is = ids
    box.replaceChildren(...(all.length ? all.map(l => {
      const b = el('button', 'm'), s = el('span'); s.append(el('b'), el('small')); b.append(s, el('span', 'sw')); b.role = 'switch'
      b.onclick = async () => {
        const me = pc.lights && pc.lights.find(x => x.id == l.id); if (!me) return
        me.on = !me.on; pcs()
        const a = await ask({ c: 'light', id: me.id, v: me.on })
        if (!a.ok) { me.on = !me.on; pcs() }
      }
      return b
    }) : [el('p', 'empty', pc.why)]))
  }
  all.forEach((l, i) => {
    const b = box.children[i]; b.ariaChecked = l.on
    b.querySelector('b').textContent = l.name
    b.querySelector('small').textContent = !l.on ? 'Kapalı' : l.sync ? 'Ekranla senkron' : l.level == null ? 'Açık' : 'Açık, %' + l.level
  })
  $('doze').hidden = !pc.sleep; $('shutoff').hidden = !pc.off; $('power').hidden = !pc.sleep && !pc.off
  counts()
}
function counts() {
  const left = pc && pc.at ? Math.ceil((pc.at - Date.now() - ahead) / 1000) : 0
  $('soon').hidden = left <= 0
  $('doze').ariaPressed = left > 0 && pc.sleeps; $('shutoff').ariaPressed = left > 0 && !pc.sleeps
  if (left > 0) $('soon').firstChild.textContent = clock(left) + ' sonra ' + (pc.sleeps ? 'uyuyacak' : 'kapanacak')
}
setInterval(() => { if (pc && pc.at && !document.hidden) counts() }, 500)
$('stay').onclick = () => ask({ c: 'stay' }, 'İptal edildi')
// A tap asks when; a finger that rests begins with one minute, or calls off what was to come.
function slowly(b, c, title, verb) {
  let id = null, x, y, t, h, held = false
  const begin = v => ask({ c, v }), mine = () => pc.at && pc.sleeps == (c == 'doze')
  const end = () => { if (id == null) return; id = null; clearTimeout(t); h.end(); b.classList.remove('fills') }
  b.addEventListener('pointerdown', v => {
    held = false
    if (!v.isPrimary || v.button) return
    end(); id = v.pointerId; x = v.clientX; y = v.clientY; h = hold(b); b.classList.add('fills')
    t = setTimeout(() => { held = true; h.tick(); end(); if (mine()) $('stay').click(); else begin(1) }, 600)
  })
  addEventListener('pointermove', v => { if (v.pointerId === id && Math.hypot(v.clientX - x, v.clientY - y) > 24) { held = true; end() } })
  for (const n of ['pointerup', 'pointercancel']) addEventListener(n, v => { if (v.pointerId === id) end() })
  b.onclick = () => {
    if (held) { held = false; return }
    aside = true; $('box').classList.remove('up')
    drums(title, c, verb, v => { back(); begin(v) }, mine() && (() => { back(); $('stay').click() }))
  }
}
slowly($('doze'), 'doze', 'Bilgisayar ne zaman uyusun?', 'uyut')
slowly($('shutoff'), 'off', 'Bilgisayar ne zaman kapansın?', 'kapat')
// Songs by words, while one types. The computer asks YouTube Music, and only once the fingers rest for a moment.
let found = [], seeks = '', rest, asked = 0
$('t-find').onclick = () => turn('find')
function results(all, say) { found = all; seeks = say; $('list').classList.remove('old'); if (tab == 'find') { list(true); $('sheet').scrollTop = 0 } }
async function seek() {
  clearTimeout(rest)
  const v = $('seeks').value.trim(), n = ++asked
  if (v.length < 2) return results([], '')
  // What was found before stays in sight until there is something new.
  if (found.length) $('list').classList.add('old'); else results([], 'Aranıyor')
  const a = await post('/do', { c: 'find', v })
  if (n == asked) results(a.songs || [], a.ok ? 'Şarkı bulunamadı' : a.say)
}
$('seeks').oninput = () => { clearTimeout(rest); rest = setTimeout(seek, 280) }
$('seeks').onkeydown = e => { if (e.key == 'Enter' && !e.isComposing) { e.preventDefault(); $('seeks').blur(); seek() } }
// Its picture flies to where the queue is.
function flies(line) {
  const p = line.querySelector('img,s'), to = $('t-queue')
  to.animate([{ transform: 'none' }, { transform: 'scale(1.14)', color: 'var(--a)' }, { transform: 'none' }], { duration: 420, delay: calm.matches ? 0 : 380, easing: 'ease-out' })
  if (calm.matches || !p || !p.isConnected) return
  const a = p.getBoundingClientRect(), b = to.getBoundingClientRect(), c = p.cloneNode(), s = c.style
  c.onerror = c.onload = null; c.className = 'flown'; s.left = a.x + 'px'; s.top = a.y + 'px'; document.body.append(c)
  const x = b.x + b.width / 2 - a.x - a.width / 2, y = b.y + b.height / 2 - a.y - a.height / 2
  c.animate([{ transform: 'none' }, { transform: `translate(${x * .25}px,${y * .55 - 26}px) scale(.9)`, offset: .5 }, { transform: `translate(${x}px,${y}px) scale(.2)`, opacity: .3 }], { duration: 480, easing: 'cubic-bezier(.4,0,.3,1)' }).onfinish = () => c.remove()
  setTimeout(() => c.remove(), 700)
}
const PLUS = svg(22, '<path d="M12 5v14M5 12h14"/>'), DONE = svg(22, '<path d="M5 13l5 5L20 7"/>')
// Those that were put there from here. Once is enough, as long as they are still to come.
const lined = new Set()
const LAST = svg(22, '<path d="M4 5.500h16M13 12h7M13 18.500h7M4 10v5.500h5.500M7 12.500l3 3-3 3"/>')
function plus(x, line, end) {
  const there = !end && lined.has(x.id) && queue.some(q => q.id == x.id), sign = end ? LAST : PLUS
  const b = side('x plus' + (there ? ' done' : ''), x.t + (end ? ' en sona ekle' : ' çalanın ardına ekle'), there ? DONE : sign, async () => {
    if (b.classList.contains('done')) return
    const face = m => { b.querySelector('svg').outerHTML = m; b.querySelector('svg').animate([{ transform: 'scale(.3)' }, { transform: 'none' }], { duration: 320, easing: 'cubic-bezier(.3,1.9,.5,1)' }) }
    face(DONE); b.classList.add('done'); flies(line)
    const a = await ask({ c: 'enqueue', id: x.id, v: !!end }, end ? 'En sona eklendi' : 'Çalan şarkının ardına eklendi')
    if (a.ok) { if (!end) lined.add(x.id) } else { face(sign); b.classList.remove('done') }
  })
  return b
}
$('t-queue').onclick = () => turn('queue'); $('t-recent').onclick = () => turn('recent'); $('t-lists').onclick = () => turn('lists'); $('find').oninput = () => list()
// Smooth may still be fetching it.
function pic(x) {
  if (!x.c) return el('s')
  const i = el('img'), waits = [250, 500, 1000, 2000, 3000]; let tries = 0
  i.loading = 'lazy'; i.alt = ''; i.src = '/small/' + x.c
  i.onerror = () => { if (++tries > waits.length) return i.replaceWith(el('s')); i.style.visibility = 'hidden'; setTimeout(() => { i.src = '/small/' + x.c + '?' + tries }, waits[tries - 1]) }
  i.onload = () => i.style.visibility = ''
  return i
}
function row(x, does) {
  const l = el('div', 'line'), b = el('button', 'row'), s = el('span', '', x.t)
  b.append(pic(x))
  s.append(el('small', '', x.a)); b.append(s); b.onclick = does; l.append(b); return l
}
// A link is taken as soon as it is there.
$('paste').oninput = async () => {
  const p = $('paste'), url = p.value.trim()
  if (!/^https:\/\/\S*[?&]list=\S+/.test(url)) return
  p.disabled = true; const a = await post('/do', { c: 'keep', url }); p.disabled = false
  tell(a.say); if (a.ok) p.value = ''
}
const side = (name, label, icon, does) => { const b = el('button', name); b.innerHTML = icon; b.ariaLabel = label; if (does) b.onclick = does; return b }
function list(fresh) {
  let rows
  // What was found does not change with the queue.
  if (tab == 'find' && !fresh) return
  if (tab == 'queue') rows = queue.map((x, n) => {
    const l = row(x, () => { shut(); ask({ c: 'jump', v: x.i, id: x.id }) })
    const g = side('grip', x.t + ' taşı', svg(22, '<path d="M5 9h14M5 15h14"/>'))
    g.onpointerdown = e => lift(e, n)
    g.onkeydown = e => { const d = { ArrowUp: -1, ArrowDown: 1 }[e.key]; if (d && queue[n + d]) { e.preventDefault(); drop(n, n + d); $('list').children[n + d].querySelector('.grip').focus() } }
    const place = () => queue.findIndex(q => q.i == x.i && q.id == x.id)
    l.more = () => [x.t, ['Şimdi çal', START, () => { shut(); ask({ c: 'jump', v: x.i, id: x.id }) }],
      ...(n ? [['Çalanın ardına al', PLUS, () => { const at = place(); if (at > 0) { flies(l); first(at) } }]] : []),
      ['Sıradan çıkar', CROSS, () => { queue = queue.filter(q => q.i != x.i || q.id != x.id); list(); ask({ c: 'remove', v: x.i, id: x.id }) }]]
    l.append(g)
    return l
  })
  else if (tab == 'lists') rows = lists.map(x => {
    const l = row({ t: x.id == 'LM' ? 'Beğenilenler' : x.t, c: x.c, a: x.ok ? 'Dokun, çalsın' : 'Bilgisayarda açılır' }, () => { shut(); ask({ c: 'start', id: x.id }) })
    l.classList.toggle('liked', x.id == 'LM')
    l.more = () => [x.id == 'LM' ? 'Beğenilenler' : x.t, [x.ok ? 'Çal' : "Bilgisayarda aç", START, () => { shut(); ask({ c: 'start', id: x.id }) }],
      ...(x.own ? [['Listeyi kaldır', CROSS, () => { lists = lists.filter(q => q.id != x.id); list(); ask({ c: 'drop', id: x.id }) }]] : [])]
    return l
  })
  else if (tab == 'find') rows = found.map((x, n) => {
    const l = row(x, () => { shut(); ask({ c: 'again', id: x.id }) })
    l.more = () => may(x, l); l.append(plus(x, l), plus(x, l, true)); l.classList.add('comes'); l.style.animationDelay = Math.min(n, 9) * 32 + 'ms'
    return l
  })
  else {
    const low = s => s.toLocaleLowerCase('tr'), a = low($('find').value.trim())
    rows = recent.filter(x => low(x.t + ' ' + x.a).includes(a)).map(x => {
      const l = row(x, () => { shut(); ask({ c: 'again', id: x.id }) })
      l.more = () => may(x, l); l.append(plus(x, l), plus(x, l, true))
      return l
    })
  }
  $('list').classList.toggle('lists', tab == 'lists')
  $('shelves').hidden = tab != 'lists' || !again.length
  // Links are for those whose lists Aeri has not told.
  $('paste').hidden = tab != 'lists' || lists.some(x => !x.own)
  const none = tab == 'find' ? seeks || "Bulduğun şarkı Aeri'de çalar" : tab == 'lists' ? "YouTube Music'te listeyi aç, Paylaş'tan bağlantıyı kopyala, yukarı yapıştır. Liste herkese açık ya da liste dışı olmalı." : tab == 'recent' ? "Aeri'de çaldığın şarkılar burada görünür" : now && now.aeri ? 'Sırada şarkı yok' : "Sırayı yalnızca Aeri gösterir"
  $('list').replaceChildren(...(rows.length ? rows : [el('p', 'empty', none)]))
}
// What YouTube Music thinks one would like to hear again, a shelf each.
function shelves() {
  $('shelves').replaceChildren(...again.flatMap(r => {
    const s = el('div', 'shelf')
    s.append(...r.s.map(x => { const b = el('button', 'tile'); b.append(pic(x), el('span', '', x.t), el('small', '', x.a)); b.onclick = () => { shut(); ask({ c: 'again', id: x.id }) }; b.more = () => may(x, b); return b }))
    return [el('h2', '', r.t), s]
  }), el('h2', '', 'Listelerin'))
  $('shelves').hidden = tab != 'lists' || !again.length
}
const START = svg(22, '<path d="M8 5l11 7-11 7z"/>')
// What can be done with a song that is not in the queue.
function may(x, l) {
  const add = end => async () => {
    const b = l.querySelectorAll('.plus')[end ? 1 : 0]
    if (b) return b.click()
    flies(l)
    const a = await ask({ c: 'enqueue', id: x.id, v: end }, end ? 'En sona eklendi' : 'Çalan şarkının ardına eklendi')
    if (a.ok && !end) lined.add(x.id)
  }
  return [x.t, ['Şimdi çal', START, () => { shut(); ask({ c: 'again', id: x.id }) }], ['Çalanın ardına ekle', PLUS, add(false)], ['En sona ekle', LAST, add(true)]]
}
// A finger that rests on something gets what can be done with it, right there. It may lift and choose, or slide to it and let go.
const popup = $('pop'), choice = popup.firstChild
let rester = null, skip = false, slides = null
const unmenu = () => { if (popup.hidden) return; popup.hidden = true; document.querySelectorAll('.meant').forEach(l => l.classList.remove('meant')) }
function offer(l, x, y) {
  if (!popup.hidden || held) return
  const [name, ...all] = l.more()
  choice.replaceChildren(el('p', '', name), ...all.map(([say, icon, does]) => { const b = el('button', '', say); b.role = 'menuitem'; b.insertAdjacentHTML('beforeend', icon); b.onclick = () => { unmenu(); does() }; return b }))
  popup.hidden = false; l.classList.add('meant')
  const w = choice.offsetWidth, h = choice.offsetHeight, left = Math.max(12, Math.min(x - 36, innerWidth - w - 12)), low = y + 18 + h < innerHeight - 12, top = low ? y + 18 : Math.max(12, y - 18 - h)
  choice.style.left = left + 'px'; choice.style.top = top + 'px'; choice.style.transformOrigin = `${x - left}px ${low ? 0 : h}px`
  if (!calm.matches) choice.animate([{ transform: 'scale(.4)', opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: 240, easing: 'cubic-bezier(.3,1.4,.5,1)' })
  buzz()
}
const lets = () => { if (rester) clearTimeout(rester.t); rester = null }
const holds = e => { const l = e.target instanceof Element && !e.target.closest('.grip,.plus') && e.target.closest('.line,.tile'); return l && l.more ? l : null }
$('sheet').addEventListener('pointerdown', e => {
  lets(); const l = holds(e)
  if (!l || e.button || !e.isPrimary) return
  const { clientX: x, clientY: y } = e
  rester = { x, y, t: setTimeout(() => { rester = null; skip = true; slides = { x, y }; offer(l, x, y) }, 420) }
})
$('sheet').addEventListener('contextmenu', e => { const l = holds(e); if (l && !skip && e.pointerType == 'mouse') { lets(); offer(l, e.clientX, e.clientY) } })
const pointed = e => { const b = document.elementFromPoint(e.clientX, e.clientY); return b && b.closest('#pop button') }
addEventListener('pointermove', e => {
  if (rester && Math.hypot(e.clientX - rester.x, e.clientY - rester.y) > 10) lets()
  if (!slides) return
  if (Math.hypot(e.clientX - slides.x, e.clientY - slides.y) > 14) slides.far = true
  const b = slides.far && pointed(e); choice.querySelectorAll('.on').forEach(o => o.classList.toggle('on', o == b)); if (b) b.classList.add('on')
})
const lifts = e => {
  lets(); if (!slides) return
  const b = e.type == 'pointerup' && slides.far && pointed(e); slides = null
  // The press that ends here means the menu, not the song below it.
  setTimeout(() => skip = false, 80); if (b) b.click()
}
addEventListener('pointerup', lifts); addEventListener('pointercancel', lifts)
document.addEventListener('click', e => { if (skip && e.isTrusted) { e.preventDefault(); e.stopPropagation() } }, true)
// Nothing scrolls below it.
$('sheet').addEventListener('touchmove', e => { if (slides && e.cancelable) e.preventDefault() }, { passive: false })
// Beside it, a touch closes it at once and does nothing else. Every new touch begins afresh, however the one before has ended.
addEventListener('pointerdown', e => {
  if (!e.isPrimary) return
  slides = null; skip = !popup.hidden && !(e.target instanceof Element && e.target.closest('#pop>div'))
  if (skip) { unmenu(); slides = { x: e.clientX, y: e.clientY } }
}, true)
addEventListener('keydown', k => { if (k.key == 'Escape') unmenu() })
// Its places stay, the songs go through them.
function drop(from, to) {
  const x = queue[from], places = queue.map(q => q.i)
  const all = queue.slice(); all.splice(to, 0, all.splice(from, 1)[0])
  queue = all.map((q, n) => ({ ...q, i: places[n] })); list()
  ask({ c: 'move', v: x.i, id: x.id, to })
}
// To the top: it comes up from where it was, and those above it make room.
function first(n) {
  const high = $('list').children[n].offsetHeight
  drop(n, 0)
  if (!calm.matches) [...$('list').children].slice(0, n + 1).forEach((l, i) => l.animate([{ transform: `translateY(${i ? -high : n * high}px)` }, { transform: 'none' }], { duration: 340, easing: 'cubic-bezier(.2,.8,.2,1)' }))
}
// The song lies under the finger, and the others make room where it would go.
function lift(e, from) {
  e.preventDefault()
  if (held) return
  const box = $('list'), sheet = $('sheet'), rows = [...box.children], me = rows[from], high = me.offsetHeight, y0 = e.clientY, top = sheet.scrollTop
  let to = from, y = y0, frame
  const felt = hold(e.currentTarget)
  held = me; late = false; me.classList.add('held'); box.classList.add('sorts')
  const put = () => {
    const go = Math.min((rows.length - 1 - from) * high, Math.max(-from * high, y - y0 + sheet.scrollTop - top))
    const was = to
    to = from + Math.round(go / high); if (to != was) felt.tick()
    me.style.transform = `translateY(${go}px)`
    rows.forEach((r, n) => { if (r != me) r.style.transform = n > from && n <= to ? `translateY(${-high}px)` : n < from && n >= to ? `translateY(${high}px)` : '' })
  }
  // At the edges the list goes on, also under a finger that rests.
  const run = () => {
    const s = sheet.getBoundingClientRect()
    if (y > s.bottom - 60) sheet.scrollTop += 6; else if (y < s.top + 95 && y < y0) sheet.scrollTop -= 6
    put(); frame = requestAnimationFrame(run)
  }
  const move = v => { if (v.pointerId == e.pointerId) { y = v.clientY; put() } }
  const end = v => {
    if (v.pointerId != e.pointerId) return
    removeEventListener('pointermove', move); removeEventListener('pointerup', end); removeEventListener('pointercancel', end); cancelAnimationFrame(frame); felt.end()
    if (v.type == 'pointercancel') { y = y0 + top - sheet.scrollTop; put() }
    me.classList.add('lands'); me.style.transform = `translateY(${(to - from) * high}px)`
    setTimeout(() => {
      held = null; box.classList.remove('sorts')
      // The list has changed meanwhile, so nobody knows where it should go.
      if (late || to == from) list(); else drop(from, to)
    }, 210)
  }
  addEventListener('pointermove', move); addEventListener('pointerup', end); addEventListener('pointercancel', end); run()
}

// The computer counts, so the music stops also when this phone is long asleep.
function night() {
  const m = now && now.until ? Math.max(1, Math.ceil((now.until - Date.now() - ahead) / 60000)) : 0
  $('left').textContent = m > 59 ? Math.floor(m / 60) + ':' + String(m % 60).padStart(2, '0') : m ? m + ' dk' : ''; $('sleep').classList.toggle('night', !!m)
  // It fills as the night light does here, until the music stops.
  if (m) $('sleep').style.setProperty('--f', Math.max(0, Math.min(100, 100 - (now.until - Date.now() - ahead) / (now.minutes || m) / 600)) + '%')
  $('sleep').ariaLabel = m ? `Uyku zamanlayıcısı, müzik ${m} dakika sonra durur` : 'Uyku zamanlayıcısı'
}
setInterval(() => { if (!document.hidden && now && now.until) night() }, 5000)
// Numbers on a drum, as the phone has them in its own timer. The browser turns it and lets it rest on a number.
const HIGH = 44
function wheel(most, name, value, says) {
  const w = el('div', 'wheel'), all = []
  w.tabIndex = 0; w.setAttribute('role', 'spinbutton'); w.ariaLabel = name; w.ariaValueMin = 0; w.ariaValueMax = most
  for (let i = 0; i <= most; i++) { const p = el('p', '', i); p.onclick = () => go(i); all.push(p); w.append(p) }
  const go = i => w.scrollTo({ top: Math.max(0, Math.min(most, i)) * HIGH, behavior: calm.matches ? 'auto' : 'smooth' })
  const turn = () => {
    const at = w.scrollTop / HIGH, n = Math.max(0, Math.min(most, Math.round(at)))
    for (let i = Math.max(0, n - 4); i <= Math.min(most, n + 4); i++) { const d = Math.max(-3, Math.min(3, i - at)); all[i].style.transform = `perspective(400px) rotateX(${-d * 21}deg) scale(${1 - Math.abs(d) * .05})`; all[i].style.opacity = 1 - Math.abs(d) * .3 }
    if (w.value != n) { if (w.value != null) buzz(); w.value = n; w.ariaValueNow = n; says() }
  }
  w.onscroll = turn
  w.onkeydown = e => { const d = { ArrowUp: -1, ArrowDown: 1 }[e.key]; if (d) { e.preventDefault(); go(w.value + d) } }
  w.start = () => { w.scrollTop = value * HIGH; turn() }
  return w
}
const long = m => [Math.floor(m / 60) && Math.floor(m / 60) + ' saat', m % 60 && m % 60 + ' dakika'].filter(Boolean).join(' ')
// When something is to happen by itself: the music stops, or the computer sleeps or goes off. `off` calls off what runs, if anything does.
function drums(title, kept, verb, begin, off) {
  $('choices').hidden = true; $('menu-name').textContent = title
  const last = Math.min(599, +localStorage.getItem(kept) || 30), box = el('div', 'wheels'), start = el('button', 'wide first')
  const chosen = () => (h.value || 0) * 60 + (m.value || 0), says = () => { start.disabled = !chosen(); start.textContent = chosen() ? long(chosen()) + ' sonra ' + verb : 'Süre seç' }
  const h = wheel(9, 'Saat', Math.floor(last / 60), () => says()), m = wheel(59, 'Dakika', last % 60, () => says())
  const unit = t => { const b = el('b'); b.append(el('span', '', t)); return b }
  box.append(h, unit('saat'), m, unit('dk'))
  start.onclick = () => { const v = chosen(); localStorage.setItem(kept, v); begin(v) }
  const end = el('button', 'wide', 'Zamanlayıcıyı kapat'); end.onclick = off
  $('lists').replaceChildren(box, start, ...(off ? [end] : [])); rise($('menu')); h.start(); m.start(); says()
}
$('sleep').onclick = () => drums('Müzik ne zaman dursun?', 'sleep', 'durdur',
  v => { shut(); ask({ c: 'sleep', v }, long(v) + ' sonra müzik duracak') },
  now && now.until && (() => { shut(); ask({ c: 'sleep', v: 0 }, 'Zamanlayıcı kapandı') }))
// While music plays and this can be seen the phone does not lock itself. It takes the lock back whenever we go out of sight.
let awake = localStorage.getItem('awake') != '0', lock = null, asks = false
const let_go = () => { if (lock) { lock.release(); lock = null } }
async function stay(loudly) {
  if (!navigator.wakeLock) return
  $('awake').hidden = false; $('awake').ariaChecked = awake
  const want = () => awake && !document.hidden && now && now.playing && !B.classList.contains('lost')
  if (!want()) return let_go()
  if (lock || asks) return
  asks = true
  try { const l = await navigator.wakeLock.request('screen'); lock = l; l.onrelease = () => { if (lock == l) lock = null } } catch { if (loudly) tell('iPhone izin vermedi. Düşük Güç Modu açık olabilir') }
  asks = false
  if (!want()) let_go()
}
$('awake').onclick = () => { awake = !awake; localStorage.setItem('awake', awake ? 1 : 0); stay(true) }
// The card on the lock screen is for pages that sound, so silence plays here as long as the card is wanted, and keeps us awake out of
// sight. How loud the computer is cannot be there: those buttons are the phone's own.
let carded = localStorage.getItem('card') == '1', hush = null, rests = 0, rested = false, opened = false
const M = navigator.mediaSession
function silence() {
  // A minute, as the phone does not take something short for music.
  const rate = 8000, n = rate * 60, b = new ArrayBuffer(44 + n * 2), v = new DataView(b), put = (at, s) => [...s].forEach((c, i) => v.setUint8(at + i, c.charCodeAt(0)))
  put(0, 'RIFF'); v.setUint32(4, 36 + n * 2, true); put(8, 'WAVEfmt '); v.setUint32(16, 16, true); v.setUint16(20, 1, true); v.setUint16(22, 1, true)
  v.setUint32(24, rate, true); v.setUint32(28, rate * 2, true); v.setUint16(32, 2, true); v.setUint16(34, 16, true); put(36, 'data'); v.setUint32(40, n * 2, true)
  const a = new Audio(URL.createObjectURL(new Blob([b], { type: 'audio/wav' }))); a.loop = true
  // The phone draws its button by this sound, not by what it is told: it has to play and rest as the song does.
  a.onplaying = () => {
    const first = !opened
    opened = true; if (first) card.is = ''
    if (now) card()
    if (first) { nudges = 3; setTimeout(nudge, 500) }
  }
  // It begins again, and the phone may take that for the song.
  a.onseeked = where
  return a
}
// The phone may not show the card until the sound has stopped once and gone on, and once is not always enough: the first few touches do it.
// The song itself knows nothing of this.
let nudges = 0, soon
function nudge() {
  if (!hush || hush.paused || !nudges || !now || !now.playing) return
  nudges--; const a = hush; a.pause()
  setTimeout(() => { if (hush == a && now && now.playing) play_card() }, 200)
}
// Where the song is. The phone would rather show where our silence is, above all when it is locked, so it is told again and again.
function where() {
  if (!M || !carded || !now) return
  try { if (now.duration) M.setPositionState({ duration: now.duration, position: Math.min(now.duration, place()), playbackRate: 1 }); else M.setPositionState() } catch { }
}
setInterval(() => { if (now && now.playing && hush && !hush.paused) where() }, 2000)
function away() { return document.hidden && !(carded && opened && !rested) }
// The phone lets it begin only under a finger.
async function play_card(loudly) {
  if (!carded || !M || hush && !hush.paused || opened && now && !now.playing) return
  if (navigator.audioSession) navigator.audioSession.type = 'playback'
  hush ||= silence()
  try { await hush.play() } catch (e) { if (loudly && e.name == 'NotAllowedError') tell('Telefon izin vermedi') }
}
// Any touch will do, also where there is nothing to press and no click comes of it.
for (const n of ['touchend', 'pointerup', 'click', 'change']) addEventListener(n, () => { if (hush && !hush.paused) { clearTimeout(soon); soon = setTimeout(nudge, 350) } else play_card() }, { capture: true, passive: true })
function card() {
  $('card').hidden = !M; $('card').ariaChecked = carded;
  clearTimeout(rests)
  if (!M || !carded || !now) return
  const n = now, is = [n.title, n.artist, n.cover].join('\n')
  if (card.is != is) {
    card.is = is
    M.metadata = new MediaMetadata({ title: n.title || 'Smooth', artist: n.artist, artwork: n.cover ? [{ src: location.origin + '/cover?' + n.cover, sizes: '512x512', type: 'image/jpeg' }] : [] })
  }
  if (opened && hush && n.playing == hush.paused) { if (n.playing) play_card(); else hush.pause() }
  M.playbackState = n.playing ? 'playing' : 'paused'
  const hand = (k, f) => { try { M.setActionHandler(k, f) } catch { } }
  // The phone may have slept, and then the line is dead without anybody saying so.
  const again = async f => { rested = false; await f(); if (document.hidden) { deaf(); look() } }
  for (const k of ['play', 'pause']) hand(k, () => again(() => want(k == 'play')))
  hand('previoustrack', () => again(() => ask({ c: 'prev' }))); hand('nexttrack', () => again(() => ask({ c: 'next' })))
  hand('seekto', n.seek ? e => { now.position = e.seekTime; now.at = Date.now() + ahead; touch('seek'); tick(); card(); ask({ c: 'seek', v: e.seekTime }) } : null)
  where()
  // Not all night for nothing.
  if (!n.playing) rests = setTimeout(() => { if (document.hidden) { rested = true; deaf(); clearTimeout(retry) } }, 600000)
}
$('card').onclick = e => {
  e.stopPropagation(); carded = !carded; localStorage.setItem('card', carded ? 1 : 0)
  if (carded) play_card(true)
  else if (hush) { hush.pause(); URL.revokeObjectURL(hush.src); hush = null; opened = false; card.is = ''; M.metadata = null; M.playbackState = 'none'; if (navigator.audioSession) navigator.audioSession.type = 'auto' }
  card()
}
$('web').onclick = () => { if (!now) return; touch('browsers'); now.browsers = !now.browsers; paint(); ask({ c: 'browsers', v: now.browsers }) }
// What the computer is heard through. It is only told if the settings there say so. The signs reach as far from the middle on every side, and
// are 28 wide as the one across from them: 27 would stand half a pixel off in its button.
const HEARD = { h: '<path d="M5 13.500v-2a7 7 0 0 1 14 0v2"/><rect x="3" y="13.500" width="4" height="6" rx="1.600"/><rect x="17" y="13.500" width="4" height="6" rx="1.600"/>', s: '<rect x="3" y="4" width="18" height="12" rx="2.200"/><path d="M9 20h6M12 16v4"/>', '': '<rect x="6" y="3" width="12" height="18" rx="2.500"/><circle cx="12" cy="14.500" r="3"/><path d="M12 7.500h0"/>' }
let choosing = false
function outlet() {
  const all = now.outputs || [], me = all.find(o => o[2]), is = me ? me[1] : ''
  for (const b of [$('out'), $('exit')]) {
    b.hidden = !all.length
    if (b.dataset.is != is) { b.dataset.is = is; b.innerHTML = svg(28, HEARD[is]) }
    b.ariaLabel = 'Ses çıkışı' + (me ? ': ' + me[0] : '')
  }
  if (choosing && $('menu').classList.contains('up') && $('menu-name').textContent == 'Bilgisayarın sesi nereden çıksın?') outlets()
  else choosing = false
}
function outlets() {
  const p = JSON.stringify(now.outputs)
  if (choosing == p) return
  choosing = p
  $('lists').replaceChildren(...now.outputs.map(([name, kind, on], v) => {
    const b = el('button', 'm out'), s = el('span', '', name)
    b.ariaPressed = on; b.insertAdjacentHTML('beforeend', svg(24, HEARD[kind])); b.append(s)
    if (on) b.insertAdjacentHTML('beforeend', svg(22, '<path d="M5 12.500l4.500 4.500L19 7.500"/>'))
    b.onclick = () => { shut(); if (on) return; touch('outputs'); now.outputs = now.outputs.map((o, i) => [o[0], o[1], i == v]); paint(); ask({ c: 'output', v, name }, 'Ses: ' + name) }
    return b
  }))
}
$('out').onclick = $('exit').onclick = () => { if (!now) return; $('choices').hidden = true; $('menu-name').textContent = 'Bilgisayarın sesi nereden çıksın?'; choosing = false; outlets(); rise($('menu')) }
$('dislike').onclick = () => { shut(); ask({ c: 'dislike' }, 'Beğenmediğin kaydedildi') }
$('addto').onclick = async () => {
  $('choices').hidden = true; $('menu-name').textContent = 'Hangi listeye?'; $('lists').replaceChildren(el('p', 'empty', 'Listelerin alınıyor'))
  const a = await post('/do', { c: 'lists' })
  const all = a.ok && a.lists || []
  $('lists').replaceChildren(...(all.length ? all.map(([id, name]) => { const b = el('button', 'm', name); b.onclick = async () => { shut(); const r = await post('/do', { c: 'addto', id }); tell(r.say) }; return b }) : [el('p', 'empty', a.ok ? 'Liste yok' : a.say)]))
}

$('pair').onsubmit = e => e.preventDefault()
$('code').oninput = async () => {
  const c = $('code'); c.value = c.value.replace(/\D/g, '').slice(0, 6)
  if (c.value.length < 6) return
  c.disabled = true; $('said').textContent = 'Bakılıyor'
  const a = await post('/pair', { code: c.value })
  c.disabled = false; c.value = ''
  $('said').textContent = a.ok ? 'Bir kez yapılır.' : a.say
  if (a.ok) { face('wait'); look() } else c.focus()
}
if ('serviceWorker' in navigator) navigator.serviceWorker.register('/sw.js').catch(() => { })
look()
