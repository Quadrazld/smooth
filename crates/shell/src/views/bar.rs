//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::battery::{Gauge, Kind as Device, State as Charge};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Beside, Count, Detail, DiskShows, GpuShows, Island};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::lyrics;
use smooth_core::rates::{lira, percent as change, Shown};
use smooth_core::{rect, Rect};
use smooth_platform::tray::Pace;
use std::cmp::Ordering;

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
/// The arrow that leaves out the apps without a window.
pub const ARROW: f32 = 22.0;
/// The room for a line of a song in the pill.
const LINE_W: f32 = 264.0;
/// The pill of a song with words and every button there can be: what it always takes while the panel of the music is pinned.
const PINNED_W: f32 = 8.0 + 30.0 + 10.0 + LINE_W + 12.0 + 26.0 + 6.0 + 4.0 * 26.0 + 24.0 + 8.0;
pub fn pinned_width(st: &State) -> f32 {
    PINNED_W + if st.cfg.home.mixes { 2.0 * 26.0 } else { 0.0 }
}
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

/// A row of the drum that takes the place of an island. Three of them can be seen.
pub const REEL_ROW: f32 = 42.0;
const REEL_W: f32 = 230.0;
pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = height(st, sh, ctx.monitor, i);
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    if st.tells(ctx.monitor, i) {
        message(&mut f, st, true);
        return (f.x.ceil(), h);
    }
    island(&mut f, st, ctx, i);
    let least = st.wide_on(ctx.monitor).filter(|_| i == Island::Pill).unwrap_or(0.0);
    let reel = st.reel_on(ctx.monitor, i).map_or(0.0, |_| REEL_W);
    (f.x.ceil().max(least).max(reel), h)
}
/// The voice channel has two lines and is next to the pill for most, so it is as high. The rates are often next to those.
pub fn at_rest(i: Island) -> f32 {
    if matches!(i, Island::Pill | Island::Discord | Island::Rates) {
        PILL_H
    } else {
        H
    }
}
pub fn height(st: &State, sh: &Shared, monitor: isize, i: Island) -> f32 {
    if st.tells(monitor, i) {
        // The same for all that come together, so that it does not grow and shrink from one to the next.
        let long = |s: &str| sh.measure(&one_line(s), 12.5, 400, None).0 > TEXT_W;
        if st.told() != Some(Pill::Toast) {
            PILL_H
        } else if long(&st.toast_past) || st.toast.iter().chain(st.toasts.iter()).any(|t| long(&t.note.body)) {
            TALL
        } else {
            62.0
        }
    } else if st.reel_on(monitor, i).is_some() {
        REEL_ROW * 3.0
    } else if i == Island::Pill {
        pill_height(st)
    } else {
        at_rest(i)
    }
}
/// A message in the place of the clock: as high as this if it has two lines, and all as wide, so that they can pass by one after another.
pub const TALL: f32 = 78.0;
const TEXT_W: f32 = 310.0;
fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
pub fn pill_height(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(r) = st.reel_on(ctx.monitor, i) {
        return reel(ui, r);
    }
    let (own, i) = (i, st.face(ctx.monitor, i));
    if let Some(whole) = whole(st, ctx.monitor, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Island(i)));
        s.detail = if st.tells(ctx.monitor, i) { String::new() } else { detail(st, i) };
        s.take = match st.pill() {
            _ if i != Island::Pill => None,
            Pill::Shot => st.shot.map(|s| s.id),
            _ => None,
        };
        if i == Island::Downloads {
            s.take = st.fetch().filter(|f| f.done).and_then(|f| st.stashed(&f.path));
        }
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
            Island::ShowDesktop | Island::Lights | Island::Diary => Some(s.label.clone()),
            Island::Downloads if own != i => st.fetch().map(|x| format!("{} · {}", s.label, fetched(st, x))),
            _ => None,
        };
    }
    let wide = ui.p.area().w;
    let mut f = Flow { ui: Some(ui), sh, c, x: 0.0, h };
    if st.tells(ctx.monitor, i) {
        return message(&mut f, st, true);
    }
    if own != i {
        return match i {
            Island::Ask => lone(&mut f, wide, g::ASK, ASK, ("Soru", "sor")),
            Island::Lists => lone(&mut f, wide, g::TODO, LISTS, ("Ortak", "listeler")),
            _ => downloads(&mut f, st, Some(wide)),
        };
    }
    if let (Island::Status, Some(d), Some(ui)) = (i, st.outlet_shown(), &mut f.ui) {
        return outlet(ui, d);
    }
    // Kept wider than what it shows, it has that in its middle. Songs and the volume fill it by themselves.
    if i == Island::Pill && st.pinned && !matches!(st.pill(), Pill::Media | Pill::Volume) {
        let mut own = Flow { ui: None, sh, c, x: 0.0, h };
        island(&mut own, st, ctx, i);
        f.gap(((wide - own.x) / 2.0).max(0.0).floor());
    }
    island(&mut f, st, ctx, i);
    // The clock is in front, and a line below it says that there is something behind.
    let behind = st.fetch().filter(|_| matches!(i, Island::Clock | Island::Status) && st.fetch_host(ctx.monitor) == Some(i));
    if let (Some(x), Some(ui)) = (behind, &mut f.ui) {
        let col = if x.runs() {
            c.accent
        } else if x.done {
            c.good
        } else {
            c.faint
        };
        let line = rect(h / 2.0, h - 3.5, wide - h, 2.0);
        ui.p.fill(line, 1.0, c.track);
        ui.p.fill(rect(line.x, line.y, line.w * if x.done { 1.0 } else { st.fetched_part(x).unwrap_or(0.0) }, line.h), 1.0, col);
    }
}

/// The meters that need no new picture while what they say stays the same.
pub fn meters(st: &State) -> [String; 3] {
    [Island::Memory, Island::Disk, Island::Network].map(|i| detail(st, i))
}
/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Gpu => match gpu(st) {
            (None, _) => String::new(),
            (Some(g), GpuShows::Load) => percent(g.load),
            (Some(g), GpuShows::Memory) => format!("{}, {}", percent(part(g.used, g.total)), bytes(g.used)),
            (Some(g), GpuShows::Temperature) => g.celsius.map(|t| degrees(st, t)).unwrap_or_default(),
        },
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::Rates => st.rates.as_ref().map_or("Henüz fiyat yok".into(), |r| {
            let today = Date::of(st.now);
            let day = match r.since(today) {
                Some(t) => format!("{t} fiyatına göre"),
                None if r.of(today) => "bugün".into(),
                None => format!("{} itibarıyla", r.time(today)),
            };
            let way = |s: &Shown| match smooth_core::rates::way(s.moved) {
                Ordering::Greater => format!(", {day} {} yükseldi", change(s.moved)),
                Ordering::Less => format!(", {day} {} düştü", change(s.moved)),
                Ordering::Equal => String::new(),
            };
            let (from, kind) = (st.cfg.rates.source, st.cfg.rates.kind());
            let all: Vec<_> = r.all(kind).iter().map(|s| format!("{} {} TL{}", s.name, s.value.map_or("–".into(), lira), way(s))).collect();
            format!("{}, {}: {}", from.name(), from.kind_name(kind).to_lowercase(), all.join("; "))
        }),
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Clock => when(st),
        _ => String::new(),
    }
}

/// The date and the time in full.
fn when(st: &State) -> String {
    smooth_core::i18n::long_date(Date::of(st.now)) + ", " + &st.clock(minutes(st.now))
}

/// What a message says in one line, and what a click on it does.
fn answer(st: &State) -> Option<(String, Act)> {
    if st.told() == Some(Pill::Code) {
        return Some((format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode));
    }
    let t = st.toast.as_ref()?;
    let act = match &t.to {
        To::Sender => Act::NoteOpen(t.note.id),
        To::Nobody => Act::NoteDismiss(t.note.id),
        To::Thread(id) => Act::Agent(id.clone()),
        To::Update => Act::Open(What::Update),
        To::Home => Act::Open(What::Home),
        To::Payments => Act::PaymentsSeen,
        To::Lists => Act::Open(What::Widget(Island::Lists)),
    };
    Some((format!("{}: {}. {}", t.note.app, t.note.title, t.note.body), act))
}
/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, monitor: isize, i: Island) -> Option<(String, Act)> {
    if st.tells(monitor, i) {
        return answer(st);
    }
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast | Pill::Code => return answer(st),
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Music)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Clock => Some((tr("Home").to_string(), Act::Toggle(What::Home))),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Timer => st.timer.as_ref().map(|t| (t.name().into(), Act::Toggle(What::Widget(i)))),
        Island::Gpu => w("Ekran kartı"),
        // A single file that has arrived is opened right away; otherwise there is the list.
        Island::Downloads if st.fetch().is_none() => Some((NO_DOWNLOADS.into(), Act::Toggle(What::Widget(i)))),
        Island::Downloads => st.fetch().map(|x| (x.name(), if x.done && st.fetched().count() == 1 { Act::Fetched(x.path.clone()) } else { Act::Toggle(What::Widget(i)) })),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::Rates | Island::Lights => Some((super::settings::island_name(i).into(), Act::Toggle(What::Widget(i)))),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Diary => Some(("Günlük".into(), Act::Toggle(What::Diary))),
        Island::Ask => Some((ASK.into(), Act::Toggle(What::Widget(i)))),
        Island::Lists => Some((LISTS.into(), Act::Toggle(What::Widget(i)))),
        Island::Status | Island::Apps | Island::Tray | Island::Battery | Island::Discord => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

/// The way a price has gone today; nothing if it has not moved.
pub fn arrow(c: &Palette, s: &Shown) -> (&'static str, Color) {
    match smooth_core::rates::way(s.moved) {
        Ordering::Greater => ("▲", c.good),
        Ordering::Less => ("▼", c.bad),
        Ordering::Equal => ("", c.dim),
    }
}
pub fn coin(ui: &mut Ui, r: Rect) {
    let (gold, edge) = (smooth_core::color::rgb(0xe8b93a), smooth_core::color::rgb(0x9a6d10));
    ui.p.circle(r.cx(), r.cy(), 7.0, gold);
    ui.p.ring(r.cx(), r.cy(), 4.6, 1.2, 1.0, edge, edge);
}

/// Stands for the graphics card, for which the font has no sign.
const CARD: char = '\0';
fn sign(ui: &Ui, glyph: char, r: Rect, size: f32, col: Color) {
    if glyph != CARD {
        return ui.p.icon(glyph, r, size, col);
    }
    // A board with two fans, and its connector below.
    let k = size / 15.0;
    let (w, line) = (1.2 * k.max(0.8), |x, y, w, h| rect(r.cx() + x * k, r.cy() + y * k, w * k, h * k));
    ui.p.stroke(line(-7.5, -5.0, 15.0, 9.5), 1.8 * k, w, col);
    for x in [-5.7, 0.7] {
        ui.p.stroke(line(x, -2.8, 5.0, 5.0), 2.5 * k, w, col);
    }
    ui.p.fill(line(-5.0, 5.3, 6.5, 1.6), 0.5 * k, col);
}
/// The graphics card, and what there is to tell about it. Not every one knows its temperature.
fn gpu(st: &State) -> (Option<&smooth_platform::gpu::Gpu>, GpuShows) {
    let g = st.stats.gpus.first();
    (g, if g.is_some_and(|g| g.celsius.is_none()) && st.cfg.bar.gpu == GpuShows::Temperature { GpuShows::Load } else { st.cfg.bar.gpu })
}
pub fn part(v: u64, of: u64) -> f32 {
    v as f32 / of.max(1) as f32
}
/// How much of a download there is, in words.
pub fn fetched(st: &State, x: &Fetch) -> String {
    if x.done {
        return format!("İndirildi · {}", bytes(x.bytes));
    }
    let mut all = vec![];
    if x.paused || x.waits {
        all.push(if x.waits { "Sırada" } else { "Durduruldu" }.into());
    }
    if let Some(p) = st.fetched_part(x) {
        all.push(smooth_core::i18n::percent((p * 100.0) as u32));
    }
    all.push(if x.bytes == 0 && x.total > 0 { bytes(x.total) } else { bytes(x.bytes) });
    if x.speed > 0 && x.runs() {
        all.push(speed(x.speed as f64));
    }
    all.join(" · ")
}
/// The same with more room for it: of how much, and how long it still takes.
/// `sizes`: how much of how much, where there is room for it.
pub fn fetched_fully(st: &State, x: &Fetch, sizes: bool) -> String {
    if !x.runs() || x.total == 0 || x.bytes == 0 {
        return fetched(st, x);
    }
    let mut all = vec![smooth_core::i18n::percent((st.fetched_part(x).unwrap_or(0.0) * 100.0) as u32), format!("{} / {}", bytes(x.bytes), bytes(x.total))];
    if !sizes && x.speed > 0 {
        all.pop();
    }
    if x.speed > 0 {
        all.push(speed(x.speed as f64));
        all.push(format!("{} kaldı", span(((x.total.saturating_sub(x.bytes)) / x.speed).max(60) as i64)));
    }
    all.join(" · ")
}
/// Where downloads come from: the picture of the app, or a folder if nobody knows.
pub fn fetch_logo(ui: &Ui, st: &State, source: smooth_core::clients::Source, from: Option<&str>, r: Rect) {
    match st.fetch_app(source, from) {
        Some(a) => ui.picture(&IconRef::App(a), r),
        None => ui.p.icon(g::DOWNLOAD, r, r.h * 0.8, ui.c.accent),
    }
}
/// The same as something to press: it leads to that program.
pub fn fetch_door(ui: &mut Ui, st: &State, source: smooth_core::clients::Source, from: Option<&str>, r: Rect) {
    use smooth_core::clients::Source;
    fetch_logo(ui, st, source, from, r);
    if st.fetch_app(source, from).is_none() && source != Source::Steam {
        return;
    }
    let label = match source {
        Source::Folder => "Tarayıcının indirmelerini aç",
        Source::Steam => "Steam'in indirmelerini aç",
        Source::Qbit => "qBittorrent'i aç",
    };
    ui.spot(rect(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0), label, 9.0, Act::FetchApp(source, from.map(str::to_owned))).tip = Some(label.into());
}
/// The part of a download that is there, as colour that fills the shape from the left.
pub fn fill(ui: &mut Ui, r: Rect, round: f32, part: f32) {
    ui.p.clip(rect(r.x, r.y, r.w * part, r.h));
    ui.p.fill(r, round, ui.c.accent.alpha(0.28));
    ui.p.unclip();
}
/// What can be done with a download, from the right: the signs and what they do.
pub fn fetch_buttons(x: &Fetch) -> Vec<(char, &'static str, Act)> {
    use smooth_core::clients::Source;
    if x.done {
        let gone = (g::CLOSE, "Kaldır", Act::Unfetch(x.path.clone()));
        return vec![gone, (g::FOLDER, "Klasörde göster", Act::Reveal(x.path.clone()))];
    }
    match x.source {
        Source::Qbit if x.stops && x.paused => vec![(g::PLAY, "Sürdür", Act::FetchPause(x.id.clone(), false))],
        Source::Qbit if x.stops => vec![(g::PAUSE, "Duraklat", Act::FetchPause(x.id.clone(), true))],
        Source::Qbit => vec![(g::FOLDER, "Klasörde göster", Act::Reveal(x.path.clone()))],
        // Steam lets nobody else stop it.
        Source::Steam => vec![(g::OPEN, "Steam'de aç", Act::Url(crate::state::STEAM_DOWNLOADS.into()))],
        // Nobody but the browser can go on with it, so all there is to do is not to see it.
        Source::Folder if x.paused => vec![(g::CLOSE, "Adadan kaldır", Act::Unfetch(x.path.clone()))],
        Source::Folder => vec![],
    }
}
const NO_DOWNLOADS: &str = "Şu an aktif bir indirme yok";
/// The place of the clock was turned to downloads, and there are none.
pub const ASK: &str = "Soru sor";
pub const LISTS: &str = "Ortak listeler";
/// A few words in the place of another island, which keeps its width: on one line, or on `two` where there is no room for that.
fn lone(f: &mut Flow, all: f32, glyph: char, words: &'static str, two: (&'static str, &'static str)) {
    let (c, sh) = (f.c, f.sh);
    let wide = |s: &str, size| sh.measure(s, size, 600, None).0.ceil() + 1.0;
    let (upper, lower) = two;
    let one = wide(words, 13.0);
    let two = wide(upper, 11.5).max(wide(lower, 11.5));
    // The sign goes first where there is little room, the words never.
    let sign = if all >= two + 22.0 + 8.0 + 28.0 { 30.0 } else { 0.0 };
    let whole = one + sign + 28.0 <= all;
    let w = if whole { one } else { two.min(all - 12.0) };
    f.gap(((all - sign - w) / 2.0).floor());
    if sign > 0.0 {
        f.add(22.0, |ui, r| ui.p.icon(glyph, r, 17.0, c.dim));
        f.gap(8.0);
    }
    f.add(w, |ui, r| {
        if whole {
            return ui.text(words, r, 13.0, 600, c.text);
        }
        ui.center(upper, rect(r.x, r.y + 4.0, r.w, 16.0), 11.5, 600, c.text);
        ui.center(lower, rect(r.x, r.y + 20.0, r.w, 16.0), 11.5, 600, c.dim);
    });
}
/// Without a download the island has no width and is not there. `room`: in the place of another island, which keeps its width.
fn downloads(f: &mut Flow, st: &State, room: Option<f32>) {
    let c = f.c;
    let Some(x) = st.fetch() else {
        if let Some(all) = room {
            lone(f, all, g::DOWNLOAD, NO_DOWNLOADS, ("Şu an aktif", "bir indirme yok"));
        }
        return;
    };
    if let Some(p) = st.fetched_part(x) {
        f.add(0.0, |ui, _| {
            let a = ui.p.area();
            fill(ui, a, a.h / 2.0, p);
        });
    }
    f.gap(9.0);
    f.add(22.0, |ui, r| {
        let r = r.center(22.0, 22.0);
        fetch_door(ui, st, x.source, x.from.as_deref(), r);
        // How it stands with it, in the corner of the picture.
        if !x.runs() {
            let (sign, col) = if x.done { (g::CHECK, c.good) } else { (g::PAUSE, c.warn) };
            let spot = rect(r.right() - 8.0, r.bottom() - 8.0, 12.0, 12.0);
            ui.p.circle(spot.cx(), spot.cy(), 6.0, col);
            ui.p.icon(sign, spot, 8.0, c.on_accent);
        }
    });
    f.gap(8.0);
    let sh = f.sh;
    let wide = |s: &str, size, weight| sh.measure(s, size, weight, None).0.ceil() + 1.0;
    // From how many programs something comes just now, without opening anything.
    let apps = Some(st.fetching_apps()).filter(|n| *n > 1).map(|n| n.min(9).to_string());
    const SPOT: f32 = 20.0;
    let mut buttons = fetch_buttons(x);
    // Whatever it is turned to, it keeps its width.
    let most = st.fetched().map(|x| fetch_buttons(x).len()).max().unwrap_or(0);
    let mut apps = apps;
    let w = match room {
        None => {
            // Wide enough for the figures, so that the island does not twitch with every one, and for all it can be turned to.
            st.fetched().map(|x| wide(&x.name(), 13.0, 600).max(wide(&fetched(st, x), 10.5, 400)).min(130.0)).fold(110.0, f32::max)
        }
        Some(all) => {
            let left = |buttons: usize, spot: bool| all - f.x - if buttons > 0 { 14.0 + buttons as f32 * 28.0 } else { 14.0 } - if spot { SPOT + 6.0 } else { 0.0 };
            // What it is and how far it is matter more than what can be done with it: that is in the panel as well.
            while !buttons.is_empty() && left(buttons.len(), apps.is_some()) < 84.0 {
                buttons.pop();
            }
            if left(buttons.len(), apps.is_some()) < 34.0 {
                apps = None;
            }
            left(buttons.len(), apps.is_some())
        }
    };
    let part = st.fetched_part(x).map(|p| smooth_core::i18n::percent((p * 100.0) as u32));
    if room.is_some() && w < 60.0 {
        // Beside a clock alone there is only room for how far it is.
        let said = part.unwrap_or_default();
        f.add(w, |ui, r| ui.center(&said, r, 13.0, 600, c.text));
    } else {
        // As much of it as there is room for, whole parts only.
        let mut below = fetched(st, x);
        while wide(&below, 10.5, 400) > w {
            let Some(cut) = below.rfind(" · ") else { break };
            below.truncate(cut);
        }
        let name = x.name();
        f.add(w, |ui, r| {
            ui.text(&name, rect(r.x, r.y + 4.0, r.w, 18.0), 13.0, 600, c.text);
            ui.text(&below, rect(r.x, r.y + 21.0, r.w, 14.0), 10.5, 400, c.dim);
        });
    }
    if let Some(n) = apps {
        f.gap(6.0);
        f.add(SPOT, |ui, r| {
            let r = r.center(SPOT, SPOT);
            ui.p.fill(r, SPOT / 2.0, c.track);
            crate::ui::number(ui.p, &n, r, 12.0, c.text);
        });
    }
    if room.is_none() {
        f.gap((most - buttons.len()) as f32 * 28.0);
    }
    f.gap(if buttons.is_empty() { 14.0 } else { 6.0 });
    if !buttons.is_empty() {
        for (glyph, label, act) in buttons.iter().rev() {
            f.add(28.0, |ui, r| ui.icon_button(r.center(28.0, 28.0), *glyph, label, act.clone()).tip = Some((*label).into()));
        }
        f.gap(8.0);
    }
}
/// What runs: how far it is, the time, and what can be done with it. Without a timer the island has no width and is not there.
fn timer(f: &mut Flow, st: &State) {
    let Some(t) = &st.timer else { return };
    let c = f.c;
    let (time, full) = t.shown();
    f.gap(9.0);
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 10.5, 3.0, full, c.accent, c.track);
        if t.focus {
            ui.p.icon(g::FOCUS, r, 10.0, c.text);
        }
    });
    f.gap(8.0);
    // The last lap stands below, so that one sees that it was taken.
    let last = smooth_core::laps::laps(&t.laps).last().map(|l| format!("Tur {}  {}", t.laps.len(), smooth_core::laps::exact(l.0)));
    let wide = |f: &Flow, s: &str, size, weight| f.sh.measure(s, size, weight, None).0.ceil() + 1.0;
    let least = wide(f, &countdown(if t.left().as_secs() >= 3600 { 35999 } else { 3599 }.max(t.total)), 15.0, 600);
    let w = last.as_ref().map_or(0.0, |l| wide(f, l, 10.5, 400)).max(least);
    let col = if t.paused.is_some() { c.dim } else { c.text };
    f.add(w, |ui, r| match &last {
        Some(l) => {
            ui.text(&time, rect(r.x, r.y + 4.0, r.w, 18.0), 14.0, 600, col);
            ui.text(l, rect(r.x, r.y + 21.0, r.w, 14.0), 10.5, 400, c.dim);
        }
        None => ui.text(&time, r, 15.0, 600, col),
    });
    f.gap(6.0);
    let mut button = |glyph, label: &str, act: Act| f.add(28.0, |ui, r| ui.icon_button(r.center(28.0, 28.0), glyph, label, act).tip = Some(label.into()));
    if t.paused.is_some() {
        button(g::PLAY, "Sürdür", Act::TimerPause);
    } else {
        button(g::PAUSE, "Duraklat", Act::TimerPause);
    }
    if t.counts_up() && t.paused.is_none() {
        button(g::FLAG, "Tur al", Act::Lap);
    }
    button(g::CLOSE, "Bitir", Act::TimerStop);
    f.gap(6.0);
}
/// The battery of every device, small and beside the time. A ring has no colour until there is something to do.
fn beside(f: &mut Flow, st: &State, i: Island) {
    match st.cfg.bar.batteries {
        Beside::Off => {}
        Beside::Cells => batteries(f, st, i),
        Beside::Rings => rings(f, st, i),
        Beside::Lines | Beside::Fill => signs(f, st, i),
    }
}
/// So wide is a ring. The last one lies in the round end of the island like a ring in a ring, as far from the side as from above.
const RING: f32 = 22.0;
fn after_batteries(st: &State, or: f32) -> f32 {
    match st.cfg.bar.batteries {
        _ if st.gauges.is_empty() => or,
        Beside::Rings => (H - RING) / 2.0,
        Beside::Lines | Beside::Fill => 14.0,
        _ => or,
    }
}
/// So wide is the sign of a device in a size; an even width has its middle between two pixels, like the signs.
fn sign_width(k: Device, size: f32) -> f32 {
    (device_width(k) * size / 17.0 / 2.0).round() * 2.0
}
/// Only the signs. How full they are is told by a bar that stands beside each, or by the sign itself, which fills from below.
fn signs(f: &mut Flow, st: &State, i: Island) {
    const SIZE: f32 = 16.0;
    const BAR: (f32, f32) = (3.0, 14.0);
    let bars = st.cfg.bar.batteries == Beside::Lines;
    f.gap(2.0);
    for d in &st.gauges {
        f.gap(10.0);
        let wide = sign_width(d.kind, SIZE);
        let more = if bars { 4.0 + BAR.0 } else { 0.0 } + if d.power.charging { 10.0 } else { 0.0 };
        f.add(wide + more, |ui, r| {
            let c = ui.c;
            let part = (d.power.percent as f32 / 100.0).clamp(0.0, 1.0);
            let col = charge_color(&c, d);
            let glyph = if d.muted { g::MIC_OFF } else { device_glyph(d.kind) };
            let mut q = r;
            let at = q.cut_left(wide);
            let sign = |ui: &Ui, col| ui.p.icon(glyph, rect(at.cx() - 10.0, at.cy() - 10.0, 20.0, 20.0), SIZE, col);
            if bars {
                sign(ui, if d.muted { c.bad } else { c.text });
                q.cut_left(4.0);
                let bar = q.cut_left(BAR.0).center(BAR.0, BAR.1);
                ui.p.fill(bar, BAR.0 / 2.0, c.track);
                let full = (bar.h * part).max(BAR.0);
                ui.p.fill(rect(bar.x, bar.bottom() - full, bar.w, full), BAR.0 / 2.0, col);
            } else if d.muted {
                sign(ui, c.bad);
            } else {
                sign(ui, c.faint);
                let top = at.cy() + SIZE / 2.0 - SIZE * part;
                ui.p.clip(rect(at.x - 4.0, top, at.w + 8.0, at.bottom() - top));
                sign(ui, col);
                ui.p.unclip();
            }
            if d.power.charging {
                q.cut_left(1.0);
                ui.p.icon(g::BOLT, q, 9.0, c.good);
            }
            let s = ui.spot(r.inset(-4.0, 7.0), &d.said(), 10.0, Act::None);
            s.alt = Act::Open(What::Menu(Menu::Island(i)));
            s.tip = Some(d.said());
        });
    }
}
fn rings(f: &mut Flow, st: &State, i: Island) {
    for d in &st.gauges {
        f.gap(5.0);
        f.add(if d.power.charging { RING + 10.0 } else { RING }, |ui, all| {
            let c = ui.c;
            let r = rect(all.x, all.y, RING, all.h);
            ui.p.ring(r.cx(), r.cy(), RING / 2.0 - 1.0, 2.0, d.power.percent as f32 / 100.0, charge_color(&c, d), c.track);
            let (sign, col) = if d.muted { (g::MIC_OFF, c.bad) } else { (device_glyph(d.kind), c.text) };
            ui.p.icon(sign, r, 9.0, col);
            if d.power.charging {
                ui.p.icon(g::BOLT, rect(r.right() + 1.0, r.y, 9.0, r.h), 9.0, c.good);
            }
            let s = ui.spot(all.inset(-2.0, 8.0), &d.said(), 12.0, Act::None);
            s.alt = Act::Open(What::Menu(Menu::Island(i)));
            s.tip = Some(d.said());
        });
    }
}
fn charge_color(c: &Palette, d: &Gauge) -> Color {
    match d.power.state() {
        Charge::Good => c.good,
        Charge::Fair => c.warn,
        Charge::Poor => c.bad,
    }
}
fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        sign(ui, glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy | Sky::Fog => "☁️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
/// The one Windows has for fog is a white square, so fog is a cloud that lies on lines.
pub fn sky(ui: &Ui, s: Sky, day: bool, r: Rect, size: f32, align: smooth_compose::Align) {
    let (glyph, fog) = (sky_glyph(s, day), s == Sky::Fog);
    let up = if fog { size * 0.17 } else { 0.0 };
    ui.p.text(glyph, rect(r.x, r.y - up, r.w, r.h), Ui::style(size, 400, ui.c.text, align));
    if fog {
        let w = ui.p.measure(glyph, size, 400);
        let x = if align == smooth_compose::Align::Left { r.x + w / 2.0 } else { r.cx() };
        for (down, half) in [(0.47, 0.36), (0.68, 0.24)] {
            let y = r.cy() + size * down;
            ui.p.line((x - w * half, y), (x + w * half, y), (size * 0.09).max(1.2), ui.c.dim);
        }
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
/// The same, by what it comes out of: headphones and monitors have signs with sound in them, so nobody takes them for a battery.
fn outlet_glyph(st: &State) -> char {
    let s = &st.sound;
    match s.devices.iter().find(|d| d.id == s.device).filter(|_| st.cfg.bar.outputs && !s.muted) {
        Some(d) if d.headphones => g::EARS[g::VOLUME.iter().position(|v| *v == volume_glyph(st)).unwrap_or(3)],
        Some(d) if d.screen => g::SCREEN_SOUND,
        _ => volume_glyph(st),
    }
}
/// In the place of the whole island, which keeps its width: what the sound comes out of from now on.
fn sound_glyph(d: &smooth_platform::audio::Device) -> char {
    if d.headphones {
        g::EARS[3]
    } else if d.screen {
        g::SCREEN_SOUND
    } else {
        g::VOLUME[3]
    }
}
/// What is turned in the place of an island, like the drums of a length: the one in the middle counts.
fn reel(ui: &mut Ui, r: &crate::state::Reel) {
    use crate::state::Reels;
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    // It can be taken again before it has come to rest.
    if matches!(r.of, Reels::Outlets(_)) {
        ui.spot(a, "Ses çıkışı", 24.0, Act::Outlet).glow = None;
    }
    ui.p.fill(a.center(a.w - 8.0, REEL_ROW), 14.0, c.track);
    ui.p.clip(a);
    let first = r.drum.at.round() as i32 - 2;
    for place in first..first + 5 {
        let off = place as f32 - r.drum.at;
        let near = (1.0 - off.abs() / 1.75).clamp(0.0, 1.0);
        let y = a.cy() + off * REEL_ROW * (1.0 - 0.06 * off.abs());
        let sign = rect(a.x + 8.0, y - 15.0, 30.0, 30.0);
        let nth = usize::try_from(place).ok();
        let (title, below) = match &r.of {
            Reels::Songs => {
                let (back, on) = st.around();
                if place < -(back.max(1) as i32) || place > on.max(1) as i32 {
                    continue;
                }
                let Some((title, below, song)) = st.song_at(place) else { continue };
                let cover = if place == 0 { st.cover.as_ref().map(|k| k.1.clone()) } else { song.filter(|s| !s.cover.is_empty()).and_then(|s| st.icon(&format!("{}{}", crate::icons::SONG, s.cover))) };
                match cover {
                    Some(b) => ui.p.image(&b, sign, 9.0, near),
                    None => {
                        ui.p.fill(sign, 9.0, music_color(st).alpha(0.16 * near));
                        ui.p.icon(g::NOTE, sign, 13.0, c.dim.alpha(c.dim.a * near));
                    }
                }
                (title, below)
            }
            Reels::Fetches(all) => {
                let Some(x) = nth.and_then(|n| all.get(n)).and_then(|k| st.fetched().find(|f| f.key() == *k)) else { continue };
                fetch_logo(ui, st, x.source, x.from.as_deref(), sign.center(22.0, 22.0));
                (x.name(), fetched(st, x))
            }
            Reels::Outlets(all) => {
                let Some(d) = nth.and_then(|n| all.get(n)).and_then(|id| st.sound.devices.iter().find(|d| d.id == *id)) else { continue };
                ui.p.icon(sound_glyph(d), sign, 19.0, c.accent.alpha(c.accent.a * near));
                (smooth_core::outputs::name(&d.name).to_string(), "Ses çıkışı".into())
            }
            Reels::Sides(all) => {
                let Some(s) = nth.and_then(|n| all.get(n)) else { continue };
                let (glyph, title, below) = match s {
                    Island::Ask => (g::ASK, ASK.into(), "Yerel asistana".into()),
                    Island::Lists => (g::TODO, LISTS.into(), super::share::told(st)),
                    Island::Downloads => (g::DOWNLOAD, super::settings::island_name(*s).into(), st.fetch().map_or(NO_DOWNLOADS.into(), |x| x.name())),
                    _ => (g::CLOCK, st.clock(minutes(st.now)), smooth_core::i18n::short_date(Date::of(st.now))),
                };
                ui.p.icon(glyph, sign, 19.0, c.accent.alpha(c.accent.a * near));
                (title, below)
            }
        };
        let (x, w) = (sign.right() + 10.0, a.right() - 14.0 - sign.right() - 10.0);
        ui.text(&title, rect(x, y - 17.0, w, 18.0), 13.0, 600, c.text.alpha(c.text.a * near));
        ui.text(&below, rect(x, y, w, 16.0), 11.5, 400, c.dim.alpha(c.dim.a * near));
    }
    ui.p.unclip();
}
fn outlet(ui: &mut Ui, d: &smooth_platform::audio::Device) {
    let (a, c) = (ui.p.area(), ui.c);
    let name = smooth_core::outputs::name(&d.name);
    let glyph = sound_glyph(d);
    const SIGN: f32 = 22.0;
    let most = a.w - 2.0 * 12.0 - SIGN - 8.0;
    let w = ui.p.measure(name, 13.0, 600).max(ui.p.measure("Ses çıkışı", 10.5, 400)).ceil().min(most - 1.0) + 1.0;
    let r = a.center(SIGN + 8.0 + w, a.h);
    ui.spot(a, name, a.h / 2.0, Act::Outlet).alt = Act::Open(What::Menu(Menu::Island(Island::Status)));
    ui.p.icon(glyph, rect(r.x, r.y, SIGN, r.h), 19.0, c.accent);
    let x = r.x + SIGN + 8.0;
    ui.text(name, rect(x, r.y + 4.0, w, 18.0), 13.0, 600, c.text);
    ui.text("Ses çıkışı", rect(x, r.y + 21.0, w, 14.0), 10.5, 400, c.dim);
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(5.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

/// The devices whose battery is known, each with five bars. Without any, the island has no width and is not there.
fn batteries(f: &mut Flow, st: &State, i: Island) {
    if st.gauges.is_empty() {
        return;
    }
    // Between a sign and its battery, and on either side of the two, so that what belongs together is closest.
    const GAP: f32 = 5.0;
    const NEAR: f32 = 4.0;
    const SIGN: f32 = 13.0;
    f.gap(7.0);
    for d in &st.gauges {
        let wide = sign_width(d.kind, SIGN);
        let bolt = if d.power.charging { 10.0 } else { 0.0 };
        f.add(GAP + wide + NEAR + CELL.0 + bolt + GAP, |ui, r| {
            let s = ui.spot(r.inset(0.0, 4.0), &d.said(), 16.0, Act::None);
            s.alt = Act::Open(What::Menu(Menu::Island(i)));
            s.tip = Some(d.said());
            let mut q = r.inset(GAP, 0.0);
            // In place of the headset, so that nothing moves. A line through that would mean that one hears nothing.
            let (sign, size, col) = if d.muted { (g::MIC_OFF, 12.0, ui.c.bad) } else { (device_glyph(d.kind), SIGN, ui.c.text) };
            ui.p.icon(sign, q.cut_left(wide), size, col);
            q.cut_left(NEAR);
            five_bars(ui, q.cut_left(CELL.0), d);
            if d.power.charging {
                q.cut_left(3.0);
                ui.p.icon(g::BOLT, q, 9.0, ui.c.good);
            }
        });
    }
    f.gap(7.0);
}
/// The voice channel at Discord, with a button each for the microphone and for all sound. Outside of one there are the channels that were
/// chosen to go to, and without any the island has no width and is not there.
fn voice(f: &mut Flow, st: &State) {
    use smooth_core::discord::Switch;
    let Some(room) = &st.voice.room else { return doors(f, st) };
    // Room for the twenty letters names usually have at most, and for one of those with what they did.
    const MOST: f32 = 180.0;
    const NEWS: f32 = 270.0;
    const BUTTON: f32 = 30.0;
    let news = st.voice.notes.shown().map(|n| n.text());
    let wide = |s: &str, size: f32, weight: u16| f.sh.measure(s, size, weight, None).0.ceil() + 1.0;
    let names = wide(&room.channel, 13.0, 600).max(room.server.as_ref().map_or(0.0, |s| wide(s, 10.5, 400))).min(MOST);
    // News may make it wider, never narrower: its neighbours move enough as it is.
    let w = news.as_ref().map_or(names, |n| wide(n, 13.0, 600).min(NEWS).max(names));
    f.gap(6.0);
    f.add(w + 18.0, |ui, r| {
        let c = ui.c;
        let place = room.server.iter().chain([&room.channel]).map(String::as_str).collect::<Vec<_>>().join(" · ");
        let s = ui.spot(r.inset(0.0, 4.0), "Discord", 16.0, room.link.as_ref().map_or(Act::None, |l| Act::DiscordGo(l.address())));
        s.alt = Act::Open(What::Menu(Menu::Voice));
        s.detail = news.as_ref().map_or(place.clone(), |n| format!("{n}. {place}"));
        s.tip = Some(place);
        let q = r.inset(9.0, 0.0);
        match (&news, &room.server) {
            (Some(n), _) => ui.text(n, q, 13.0, 600, c.text),
            (None, Some(server)) => {
                ui.text(server, rect(q.x, q.cy() - 16.5, q.w, 14.0), 10.5, 400, c.dim);
                ui.text(&room.channel, rect(q.x, q.cy() - 2.5, q.w, 18.0), 13.0, 600, c.text);
            }
            _ => ui.text(&room.channel, q, 13.0, 600, c.text),
        }
    });
    if st.cfg.discord.stream && room.stream == smooth_core::discord::Stream::On {
        f.add(BUTTON, |ui, r| {
            ui.p.icon(g::CAST, r, 16.0, ui.c.bad);
            let s = ui.spot(r.inset(0.0, 5.0), "Yayındasın", 15.0, Act::Open(What::Menu(Menu::Voice)));
            s.alt = Act::Open(What::Menu(Menu::Voice));
            s.tip = Some("Yayındasın".into());
        });
    }
    people(f, room);
    let mic = match (room.muted, room.silenced) {
        (true, true) => "Sunucu mikrofonunu kapattı",
        (true, _) => "Mikrofonu aç",
        _ => "Mikrofonu kapat",
    };
    let ears = if room.deaf { "Sağırlaştırmayı kaldır" } else { "Sağırlaştır" };
    for (which, off, said) in [(Switch::Mic, room.muted, mic), (Switch::Ears, room.deaf, ears)] {
        f.add(BUTTON, |ui, r| {
            let col = if off { ui.c.bad } else { ui.c.text };
            let glyph = match which {
                Switch::Mic if off => g::MIC_OFF,
                Switch::Mic => g::MIC,
                _ => g::HEADPHONES,
            };
            if which == Switch::Ears && off {
                no_ears(ui, r, 16.0, col);
            } else {
                ui.p.icon(glyph, r, 16.0, col);
            }
            let s = ui.spot(r.inset(0.0, 5.0), said, 15.0, Act::DiscordSwitch(which.clone()));
            s.alt = Act::Open(What::Menu(Menu::Voice));
            s.tip = Some(said.into());
        });
    }
    f.gap(6.0);
}
/// Where one can go, two above each other. Only while Discord would hear it.
fn doors(f: &mut Flow, st: &State) {
    const MOST: f32 = 116.0;
    const SIGN: f32 = 21.0;
    const ROW: f32 = 20.0;
    const COUNT: f32 = 20.0;
    // More would push everything else off the bar.
    let all = &st.cfg.discord.rooms[..st.cfg.discord.rooms.len().min(12)];
    if all.is_empty() || st.voice.status != Some(smooth_core::discord::Status::Linked) {
        return;
    }
    f.gap(12.0);
    for (n, pair) in all.chunks(2).enumerate() {
        f.gap(if n > 0 { 18.0 } else { 0.0 });
        let w = pair.iter().map(|d| f.sh.measure(&d.name, 12.5, 600, None).0.ceil() + 1.0).fold(0.0, f32::max).min(MOST);
        let people = |d: &smooth_core::discord::Door| st.voice.inside.iter().find(|i| i.0.is(d)).map_or(&[][..], |i| &i.1);
        let count = if pair.iter().any(|d| !people(d).is_empty()) { COUNT } else { 0.0 };
        f.add(SIGN + w + count, |ui, r| {
            let top = r.cy() - if all.len() == 1 { ROW / 2.0 } else { ROW };
            for (i, d) in pair.iter().enumerate() {
                let q = rect(r.x, top + i as f32 * ROW, r.w, ROW);
                let inside = people(d);
                let some = !inside.is_empty();
                let mut said = format!("{} odasına katıl", d.name);
                if some {
                    said += &format!(". İçeride: {}", inside.iter().take(8).map(String::as_str).collect::<Vec<_>>().join(", "));
                    if inside.len() > 8 {
                        said += &format!(" ve {} kişi daha", inside.len() - 8);
                    }
                    ui.text(&inside.len().to_string(), rect(q.right() - COUNT + 5.0, q.y, COUNT - 5.0, ROW), 12.0, 600, ui.c.good);
                }
                let s = ui.spot(rect(q.x - 6.0, q.y, q.w + 12.0, q.h), &said, 7.0, Act::DiscordSwitch(smooth_core::discord::Switch::Join(d.clone())));
                s.alt = Act::Open(What::Menu(Menu::Island(Island::Discord)));
                s.tip = Some(said);
                ui.p.icon(g::VOLUME[3], rect(q.x - 1.0, q.y, 15.0, q.h), 13.0, if some { ui.c.good } else { ui.c.dim });
                ui.text(&d.name, rect(q.x + SIGN, q.y, w, ROW), 12.5, 600, ui.c.text);
            }
        });
    }
    f.gap(12.0);
}
/// Stays until it is clicked or everything is paid. Its width is the same lit or not, so nothing next to it moves.
fn payments(f: &mut Flow, n: &smooth_core::payments::Notice, lit: bool) {
    let said = format!("{} ödeme", n.count);
    let w = f.sh.measure(&said, 12.5, 700, None).0.ceil() + 1.0;
    f.gap(3.0);
    f.add(w + 36.0, |ui, r| {
        let c = ui.c;
        let col = if n.urgent { c.bad } else { c.warn };
        let q = r.inset(0.0, 7.0);
        ui.p.fill(q, q.h / 2.0, if lit { col } else { col.alpha(0.22) });
        ui.p.stroke(q, q.h / 2.0, 1.2, col);
        let on = if lit { smooth_core::color::rgb(0x141418) } else { c.text };
        ui.p.icon(g::BELL, rect(q.x + 9.0, q.y, 14.0, q.h), 13.0, on);
        ui.text(&said, rect(q.x + 27.0, q.y, w, q.h), 12.5, 700, on);
        let s = ui.spot(q, &said, q.h / 2.0, Act::PaymentsSeen);
        s.alt = Act::Open(What::Menu(Menu::Payments));
        s.detail = format!("{}. {}", n.title, n.body);
        s.tip = Some(format!("{}. Sağ tık: ertele", n.body));
    });
    f.gap(3.0);
}
/// There is no such glyph, so it gets the line of the microphone.
fn no_ears(ui: &Ui, r: Rect, size: f32, col: Color) {
    ui.p.icon(g::HEADPHONES, r, size, col);
    let a = r.center(size * 0.94, size * 0.94);
    ui.p.line((a.x, a.y), (a.right(), a.bottom()), 1.2, col);
}
/// Who is there, two above each other, with a green dot at those who speak and a sign at those who cannot. A click leads to their profile.
fn people(f: &mut Flow, room: &smooth_core::discord::Room) {
    use smooth_core::discord::Off;
    const MOST: f32 = 128.0;
    const DOT: f32 = 15.0;
    const ROW: f32 = 15.0;
    if room.people.is_empty() {
        return;
    }
    for (n, pair) in room.people.chunks(2).enumerate() {
        f.gap(if n > 0 { 9.0 } else { 5.0 });
        let w = pair.iter().map(|p| f.sh.measure(&p.name, 11.5, 500, None).0.ceil() + 1.0).fold(0.0, f32::max).min(MOST);
        f.add(DOT + w, |ui, r| {
            let c = ui.c;
            // One alone is in the middle, unless there is another pair to line up with.
            let top = r.cy() - if room.people.len() == 1 { ROW / 2.0 } else { ROW };
            for (i, p) in pair.iter().enumerate() {
                let q = rect(r.x, top + i as f32 * ROW, r.w, ROW);
                let said = match p.off {
                    _ if p.hushed => format!("{} (sende susturulmuş)", p.name),
                    Off::Nothing => p.name.clone(),
                    Off::Mic => format!("{} (mikrofonu kapalı)", p.name),
                    Off::Ears => format!("{} (sesi kapalı)", p.name),
                };
                // Oneself leads to the channel, as the names of both do.
                let to = p.link.as_ref().or(room.link.as_ref());
                let s = ui.spot(rect(q.x - 4.0, q.y, q.w + 8.0, q.h), &said, 6.0, to.map_or(Act::None, |l| Act::Url(l.address())));
                s.alt = Act::Open(What::Menu(p.who.clone().map_or(Menu::Voice, Menu::Person)));
                s.tip = Some(if p.link.is_some() { format!("{said}. Sağ tık: ses ve susturma") } else { said });
                // Full while they speak, else only its edge, as Discord does it.
                let dot = rect(q.x + 2.0, q.cy() - 3.5, 8.0, 8.0);
                // In the same place, so that nothing moves when somebody switches it.
                let sign = rect(q.x, q.cy() - 5.5, 12.0, 12.0);
                match p.off {
                    _ if p.hushed => ui.p.icon(g::MUTE, sign, 12.0, c.bad),
                    Off::Mic => ui.p.icon(g::MIC_OFF, sign, 12.0, c.bad),
                    Off::Ears => no_ears(ui, sign, 12.0, c.bad),
                    Off::Nothing if p.speaks => ui.p.fill(dot, 4.0, c.good),
                    Off::Nothing => ui.p.stroke(dot, 4.0, 1.3, c.dim),
                }
                ui.text(&p.name, rect(q.x + DOT, q.y, w, ROW), 11.5, 500, if p.speaks { c.text } else { c.dim });
            }
        });
    }
    if room.more > 0 {
        f.gap(8.0);
        let more = format!("+{}", room.more);
        let w = f.sh.measure(&more, 11.5, 600, None).0.ceil() + 1.0;
        f.add(w, |ui, r| {
            ui.text(&more, r, 11.5, 600, ui.c.dim);
            let s = ui.spot(r.inset(-3.0, 8.0), "Kanaldaki diğerleri", 8.0, Act::Open(What::Menu(Menu::People)));
            s.alt = Act::Open(What::Menu(Menu::People));
            s.tip = Some("Kanaldaki diğerleri".into());
        });
    }
    f.gap(5.0);
}
/// How wide the drawing in the sign is at the size of the island. All signs take the same room in the font, which would leave gaps of any width.
fn device_width(k: Device) -> f32 {
    match k {
        Device::Headset => 15.0,
        Device::Mouse => 12.0,
        Device::Keyboard | Device::Gamepad => 17.0,
        Device::Phone => 11.0,
        Device::Other => 10.0,
    }
}
fn device_glyph(k: Device) -> char {
    match k {
        Device::Headset => g::HEADPHONES,
        Device::Mouse => g::MOUSE,
        Device::Keyboard => g::KEYBOARD,
        Device::Gamepad => g::GAMEPAD,
        Device::Phone => g::PHONE,
        Device::Other => g::BLUETOOTH,
    }
}
/// Upright, as that takes half the room, and as high as the sign of the device next to it. All of it is in whole units, or the bars would blur.
const CELL: (f32, f32) = (8.0, 13.0);
fn five_bars(ui: &mut Ui, r: Rect, d: &Gauge) {
    let c = ui.c;
    let case = rect(r.x, (r.cy() - CELL.1 / 2.0).floor(), CELL.0, CELL.1);
    ui.p.stroke(case, 2.0, 1.0, c.dim);
    ui.p.fill(rect(case.x + 2.0, case.y - 1.0, CELL.0 - 4.0, 1.0), 0.5, c.dim);
    let col = charge_color(&c, d);
    for n in 0..d.power.bars() {
        ui.p.fill(rect(case.x + 2.0, case.bottom() - 3.0 - n as f32 * 2.0, CELL.0 - 4.0, 1.0), 0.0, col);
    }
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => {
            pill(f, st, ctx);
            let Some(app) = st.browser_plays().filter(|_| st.pill() == Pill::Media) else { return };
            // So that it is there when it is needed.
            let picture = st.icon(&app).filter(|_| f.ui.is_some());
            if let (Some(ui), Some(l)) = (&mut f.ui, st.logo.as_ref().filter(|_| st.logo_web)) {
                // These have layers of their own, above everything.
                (ui.out.verse, ui.out.marquee, ui.out.wave) = (None, None, None);
                let (tint, night) = (music_color(st), smooth_core::color::rgb(0x14141c));
                logo(ui, l, picture.as_deref(), [night, tint.mix(night, 0.55 - 0.3 * l.up())], g::GLOBE);
            }
            return;
        }
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Battery => return batteries(f, st, i),
        Island::Timer => return timer(f, st),
        Island::Downloads => return downloads(f, st, None),
        Island::Ask => {
            f.gap(12.0);
            f.icon(g::ASK, 15.0, c.dim);
            f.gap(7.0);
            f.text(ASK, 13.0, 600, c.text);
            return f.gap(13.0);
        }
        Island::Lists => {
            let n: usize = smooth_core::share::Kind::ALL.iter().map(|k| st.share.kept.book.open(*k)).sum();
            f.gap(12.0);
            f.icon(g::TODO, 15.0, c.dim);
            f.gap(7.0);
            f.text("Liste", 13.0, 600, c.text);
            if n > 0 {
                f.gap(6.0);
                f.text(&n.to_string(), 13.0, 600, c.accent);
            }
            return f.gap(13.0);
        }
        Island::Discord => {
            voice(f, st);
            // So that it is there when it is needed.
            let app = discord_app(st).filter(|_| f.ui.is_some());
            let picture = app.and_then(|a| st.icon(&a));
            if let (Some(ui), Some(l)) = (&mut f.ui, st.logo.as_ref().filter(|_| !st.logo_web)) {
                use smooth_core::color::rgb;
                logo(ui, l, picture.as_deref(), [rgb(0x20233f), rgb(0x3f49b8).mix(rgb(0x6670ff), l.up())], g::HEADPHONES);
            }
            return;
        }
        Island::Lights => {
            let level = st.lamps.last.percent;
            let synced = st.lamps.sync.is_some();
            return f.add(H, |ui, r| {
                if synced {
                    ui.p.ring(r.cx(), r.cy(), r.h / 2.0 - 1.5, 2.0, 1.0, c.accent, c.accent);
                }
                let Some(level) = level else { return ui.p.icon(g::LAMP, r, 18.0, c.text) };
                // It fills up like a glass, with the night of the button next to it.
                let high = r.h * level as f32 / 100.0;
                let top = r.bottom() - high;
                let signs = |ui: &mut Ui, col| {
                    ui.p.icon(g::LAMP, rect(r.x, r.y + 5.0, r.w, 14.0), 12.0, col);
                    ui.center(&level.to_string(), rect(r.x, r.y + 18.0, r.w, 16.0), 13.0, 700, col);
                };
                ui.p.clip(rect(r.x, r.y, r.w, r.h - high));
                signs(ui, c.text);
                ui.p.unclip();
                ui.p.clip(rect(r.x, top, r.w, high));
                ui.p.circle(r.cx(), r.cy(), r.h / 2.0, NIGHT);
                if level < 100 {
                    // As wide as the button is there.
                    let (q, up) = (r.h / 2.0, r.cy() - top);
                    let half = (q * q - up * up).max(0.0).sqrt() - 0.8;
                    ui.p.fill(rect(r.cx() - half, top, half * 2.0, 1.2), 0.0, Color::WHITE.alpha(0.35));
                }
                signs(ui, Color::WHITE);
                ui.p.unclip();
            });
        }
        Island::Diary => return f.add(H, |ui, r| ui.p.icon(g::ADD, r, 17.0, c.text)),
        Island::ShowDesktop => {
            return f.add(H, |ui, r| match st.sky {
                Some(s) => heaven(ui, r, &s),
                None => ui.p.icon(g::SCREEN, r, 18.0, c.text),
            })
        }
        Island::Status => {
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                draw(f);
                f.gap(9.0);
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Island(Island::Status)));
                    s.detail = detail;
                }
            };
            if let Some(n) = &st.payments_due {
                payments(f, n, st.payments_lit);
            }
            if let Some(w) = &st.weather {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    let day = w.lit(smooth_platform::util::now());
                    let wide = f.sh.measure(sky_glyph(w.sky, day), 14.0, 400, None).0.ceil() + 1.0;
                    f.add(wide, |ui, r| sky(ui, w.sky, day, r, 14.0, smooth_compose::Align::Left));
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                if !st.in_use.microphone.is_empty() {
                    f.icon(g::MIC, 13.0, c.warn);
                    f.gap(7.0);
                }
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0, c.good);
                    f.gap(7.0);
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                // The signs fill their box differently, and are to look alike in size.
                let sign = outlet_glyph(st);
                let size = match sign {
                    g::SCREEN_SOUND => 14.0,
                    s if g::EARS.contains(&s) => 17.5,
                    _ => 15.0,
                };
                f.add(17.0, |ui, r| ui.p.icon(sign, r, size, if st.sound.muted { c.dim } else { c.text }));
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(3.0);
                    f.sized(&smooth_core::i18n::percent(b.percent), "88%", 12.5, 400, c.dim);
                }
            });
            let mut end = 6.0;
            // One clock on a bar is enough.
            if !st.cfg.bar.order_for(st.screen_of(ctx.monitor)).contains(&Island::Clock) {
                chunk(f, tr("Home"), when(st), Act::Toggle(What::Home), &mut |f| {
                    let date = format!("{} {}", weekday_short(day.weekday()), day.d);
                    f.text(&date, 13.0, 400, c.dim);
                    f.gap(7.0);
                    f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
                });
                beside(f, st, i);
                end = after_batteries(st, end);
            }
            f.gap(end);
            return;
        }
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Clock => {
            // Above each other, as that takes the least room.
            let (time, date) = (st.clock(minutes(st.now)), smooth_core::i18n::short_date(day));
            let wide = |s: &str, size, weight| f.sh.measure(s, size, weight, None).0.ceil() + 1.0;
            let w = wide(&st.clock(20 * 60), 13.5, 600).max(wide(&date, 10.5, 400));
            f.gap(1.0);
            f.add(w, |ui, r| {
                ui.center(&time, rect(r.x, r.y + 4.0, r.w, 18.0), 13.5, 600, ui.c.text);
                ui.center(&date, rect(r.x, r.y + 21.0, r.w, 14.0), 10.5, 400, ui.c.dim);
            });
            beside(f, st, i);
            f.gap(if st.cfg.bar.batteries == Beside::Cells && !st.gauges.is_empty() { 4.0 } else { after_batteries(st, 11.0) });
            return;
        }
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Gpu => match gpu(st) {
            (Some(g), GpuShows::Memory) => {
                gauge(f, part(g.used, g.total), CARD);
                f.gap(8.0);
                f.sized(&bytes(g.used), "88,8 GB", 13.0, 600, c.text);
            }
            (Some(g), GpuShows::Temperature) => {
                f.add(17.0, |ui, r| sign(ui, CARD, r, 15.0, c.dim));
                f.gap(7.0);
                f.sized(&degrees(st, g.celsius.unwrap_or(0.0)), "188°", 13.0, 600, c.text);
            }
            (g, _) => {
                let v = g.map_or(0.0, |g| g.load);
                gauge(f, v, CARD);
                f.gap(8.0);
                f.sized(&percent(v), "88%", 13.0, 600, c.text);
            }
        },
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), "88%", 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::Rates => {
            let known = st.rates.as_ref().map(|r| r.all(st.cfg.rates.kind()));
            let places = [("$", "88,88"), ("€", "88,88"), ("", "8.888")];
            for (n, (sign, like)) in places.into_iter().take(if st.cfg.rates.source.has_gold() { 3 } else { 2 }).enumerate() {
                f.gap(if n > 0 { 9.0 } else { 0.0 });
                if sign.is_empty() {
                    f.add(15.0, coin);
                } else {
                    f.text(sign, 13.0, 600, c.dim);
                }
                f.gap(5.0);
                let price = known.as_ref().and_then(|k| k.get(n));
                let value = price.and_then(|p| p.value);
                f.sized(&value.map_or("–".into(), lira), like, 13.0, 600, if value.is_some() { c.text } else { c.dim });
                f.gap(2.0);
                // The arrow keeps its place, so that the island stays as wide without one.
                let (way, col) = price.map_or(("", c.dim), |p| arrow(&c, p));
                f.sized(way, "▲", 9.0, 400, col);
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let icon = st.cfg.bar.icon_size;
    f.gap(5.0);
    f.add(SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw: Drawn::Mark, badge: None, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(r.center(38.0, 34.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            let progress = st.progress(t);
            let badge = st.badge(t);
            s.tip = Some(progress.map_or(name.clone(), |p| format!("{name} · %{}", p.percent)));
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            s.detail = match (progress, &badge) {
                (Some(p), _) => format!("%{}", p.percent),
                (_, Some(Badge::Number(n))) => n.clone(),
                _ => String::new(),
            };
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, badge, magnify: true });
            if let Some(p) = progress {
                // The dot grows along a line below it. It comes first, since each goes beneath the ones before.
                let col = match p.pace {
                    Pace::Going => c.accent,
                    Pace::Paused => c.warn,
                    Pace::Failed => c.bad,
                };
                let mut line = |key: String, w, col| ui.out.sprites.push(Sprite { key, r: rect(icon.x, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), badge: None, magnify: false });
                line(format!("dot:{}", t.id), (icon.w * p.percent as f32 / 100.0).max(4.0), col);
                line(format!("line:{}", t.id), icon.w, c.faint.alpha(c.faint.a * 0.6));
            } else if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), badge: None, magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    // It points the way the island will go. Without a pin that is shut there is nothing to leave out.
    let few = st.cfg.bar.only_open;
    if smooth_core::tasks::any_shut(&st.all_tasks_on(ctx.monitor)) {
        f.add(ARROW, |ui, r| {
            let said = if few { "Bütün uygulamaları göster" } else { "Yalnızca açık olanları göster" };
            // Apart from the light of the last app.
            let r = rect(r.x + 3.0, r.y, r.w - 3.0, r.h);
            ui.p.icon(if few { g::RIGHT } else { g::LEFT }, r, 9.5, c.dim);
            let s = ui.spot(r.inset(0.0, 5.0), said, 8.0, Act::Set(std::rc::Rc::new(|c| c.bar.only_open ^= true)));
            s.role = Role::Toggle(few);
            s.tip = Some(said.into());
        });
    }
    f.gap(5.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// In how many steps the pill fills behind a song.
pub const SONG_STEPS: u32 = 240;

/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().map(|c| c.2[0]).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}
/// What the bars of the wave wear, one after another. The colour that stands out in the cover does so here too: it has one in three.
fn worn([main, other]: [Color; 2]) -> Vec<Color> {
    vec![main, main, other]
}
/// Those of the picture of a song that is only looked at, once that is there.
fn song_colors(st: &State, s: &smooth_core::aeri::Next) -> Option<[Color; 2]> {
    let b = Some(&s.cover).filter(|c| st.cfg.look.album_colour && !c.is_empty()).and_then(|c| st.icon(&format!("{}{c}", crate::icons::SONG)))?;
    let rgba: Vec<u8> = b.bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
    Some(smooth_core::color::colors(&rgba))
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

/// The words are a little ahead of the song, or they would seem late.
pub(super) fn sung_at(st: &State) -> f64 {
    st.sung() + 0.15
}
/// What the pill shows of the line that is sung: one row or two, none in a break.
fn sung(st: &State, sh: &Shared) -> Option<(Vec<String>, lyrics::Part)> {
    let l = st.pill_words()?;
    // Two less, as the last letter must not touch the edge.
    let wide = LINE_W - 2.0;
    let rows = |t: &str| lyrics::rows(t, wide, |s| sh.measure(s, 13.0, 600, None).0);
    let mut p = l.shown(sung_at(st), |t| rows(t).chunks(2).map(|p| p.iter().map(|r| lyrics::letters(r)).sum()).collect())?;
    let rows = rows(l.lines[p.line].sung().0).chunks(2).nth(p.part).unwrap_or_default().to_vec();
    if p.letters.is_empty() {
        p.letters = lyrics::guessed(&rows, p.pace);
    }
    Some((rows, p))
}
/// How long until the pill shows other words.
pub fn next_words(st: &State, sh: &Shared) -> Option<f64> {
    match sung(st, sh) {
        Some((_, p)) => p.left,
        None => st.pill_words()?.first_in(sung_at(st)),
    }
}

/// A notification or a code. `apart`: in the place of the clock.
fn message(f: &mut Flow, st: &State, apart: bool) {
    let c = f.c;
    if st.told() == Some(Pill::Code) {
        let Some(k) = &st.code else { return };
        f.gap(18.0);
        f.icon(g::KEY, 14.0, c.dim);
        f.gap(9.0);
        f.text(&spaced(&k.digits), 16.0, 600, c.text);
        f.gap(10.0);
        f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
        f.gap(18.0);
        return;
    }
    let Some(Toast { note: n, .. }) = &st.toast else { return };
    f.gap(16.0);
    f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
        Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
        None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
        None => ui.p.icon(g::BELL, r, 20.0, c.dim),
    });
    f.gap(13.0);
    let title = if n.title.is_empty() { &n.app } else { &n.title };
    if apart {
        let (body, left) = (one_line(&n.body), st.toasts.left());
        let two = f.sh.measure(&body, 12.5, 400, None).0 > TEXT_W;
        let y = ((f.h - if two { TALL } else { 62.0 }) / 2.0).max(0.0);
        f.add(TEXT_W, |ui, r| {
            let mut top = rect(r.x, y + if two { 9.0 } else { 11.0 }, r.w, 20.0);
            // How many are still to come.
            if left > 0 {
                let s = format!("+{left}");
                let w = ui.p.measure(&s, 11.5, 600) + 14.0;
                let q = rect(top.right() - w, top.y + 1.0, w, 18.0);
                ui.p.fill(q, 9.0, c.track);
                ui.center(&s, q, 11.5, 600, c.dim);
                top.w -= w + 8.0;
            }
            ui.text(title, top, 13.5, 600, c.text);
            if two {
                ui.para(&body, rect(r.x, y + 29.0, r.w, 36.0), 12.5, c.dim);
            } else {
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, y + 31.0, r.w, 18.0), 12.5, 400, c.dim);
            }
        });
    } else {
        let body = n.body.replace('\n', " · ");
        let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
        f.add(w, |ui, r| {
            ui.text(title, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
        });
    }
    f.gap(8.0);
    f.add(30.0, |ui, r| {
        ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    });
    f.gap(12.0);
}

/// What is made louder or quieter: the player alone, by its file, or everything; and how loud it is.
fn loud(st: &State) -> (Option<&str>, f32) {
    let one = st.volume_of.as_ref().and_then(|e| match st.aeri_volume().zip(st.player_file()) {
        Some((v, file)) if e == smooth_core::song::AERI => Some((file, v)),
        _ => st.sound.sessions.iter().find(|s| s.exe == *e).map(|s| (s.exe.as_str(), if s.muted { 0.0 } else { s.volume })),
    });
    match one {
        Some((exe, v)) => (Some(exe), v),
        None => (None, if st.sound.muted { 0.0 } else { st.sound.volume }),
    }
}
/// So much room the volume needs at least beside a song.
const LOUD: f32 = 58.0;
/// The volume in so much room as the buttons of the player had. With enough of it there is a line that shows it, too.
fn loudness(f: &mut Flow, st: &State, room: f32) {
    let (c, (one, v)) = (f.c, loud(st));
    let digits = f.sh.measure("100%", 12.5, 600, None).0.ceil() + 1.0;
    f.add(room, |ui, mut r| {
        let line = room - 18.0 - digits - 18.0;
        if line < 20.0 {
            r = r.center((18.0 + 4.0 + digits).min(room), r.h);
        } else {
            r.cut_right(4.0);
        }
        let sign = r.cut_left(18.0);
        match one {
            Some(exe) => ui.picture(&IconRef::App(exe.into()), sign.center(18.0, 18.0)),
            None => ui.p.icon(volume_glyph(st), sign, 15.0, c.text),
        }
        ui.right(&percent(v), r.cut_right(digits), 12.5, 600, c.text);
        if line >= 20.0 {
            let b = rect(r.x + 7.0, r.cy() - 3.0, line, 6.0);
            ui.p.fill(b, 3.0, c.track);
            ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
        }
    });
}
fn pill(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    match st.pill() {
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            let peeked = st.peeked();
            f.add(0.0, |ui, _| {
                if peeked.is_some() {
                    return;
                }
                let Some(part) = smooth_core::song::part(t.now(), t.duration) else { return };
                let (a, tint) = (ui.p.area(), music_color(st));
                ui.p.clip(rect(a.x, a.y, a.w * part, a.h));
                ui.p.fill_gradient(a, a.h / 2.0, &[(0.0, tint.alpha(0.22)), (1.0, tint.alpha(0.36))], true);
                ui.p.unclip();
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                if let Some((.., song)) = &peeked {
                    match song.filter(|s| !s.cover.is_empty()).and_then(|s| st.icon(&format!("{}{}", crate::icons::SONG, s.cover))) {
                        Some(b) => ui.p.image(&b, r, 9.0, 1.0),
                        None => {
                            ui.p.fill(r, 9.0, music_color(st).alpha(0.16));
                            ui.p.icon(g::NOTE, r, 13.0, c.dim);
                        }
                    }
                    return;
                }
                // While it is muted a sign takes the place of the cover: it comes from below and pushes the cover out, and goes the same way.
                let off = smooth_core::song::eased(st.hush_seen) * r.h;
                let out = |r: Rect| rect(r.x, r.y - off, r.w, r.h);
                if off > 0.0 {
                    ui.p.clip(r);
                }
                if off < r.h {
                    match &st.cover {
                        Some(k) => ui.p.image(&k.1, out(r), 9.0, 1.0),
                        None => ui.picture(&IconRef::App(t.app.clone()), out(r)),
                    }
                }
                if off > 0.0 {
                    let sign = rect(r.x, r.y + r.h - off, r.w, r.h);
                    ui.p.fill(sign, 9.0, c.bad.alpha(0.2));
                    ui.p.icon(g::MUTE, sign, 15.0, c.bad);
                    ui.p.unclip();
                }
                if st.hushed {
                    ui.spot(r, "Susturuldu, sesi aç", 9.0, Act::Unhush).tip = Some("Susturuldu, sesi aç".into());
                    return;
                }
                // Without an app to go to it is a part of the pill like any other.
                if super::home::player_target(st, &t.app).is_some() {
                    ui.spot(r, "Uygulamayı aç", 9.0, Act::Player).tip = Some("Uygulamayı aç".into());
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
            // Where words may come it always has the room for them, or it would grow and shrink with every song.
            let steady = st.cfg.lyrics.pill;
            let shown = if steady { LINE_W } else { w.clamp(60.0, 210.0) };
            use smooth_platform::media::Cmd;
            // Close together: the words need the room more. If only one of them works at the moment, the other keeps its place, but not in a
            // browser: there most pages never have it, and what would be left is a hole.
            let web = smooth_core::song::browser(&t.app);
            let turns = steady || st.pinned || t.can_prev || t.can_next;
            let takes = |there: bool| turns && (there || !web);
            let heart = st.aeri_volume().is_some();
            let (shuffle, repeat) = if st.cfg.home.mixes { st.order() } else { (None, None) };
            // While it is pinned the text has the room of the buttons that are not there.
            let shown = if st.pinned {
                let mixes = st.cfg.home.mixes;
                let missing = [!takes(t.can_prev), !takes(t.can_next), !heart, mixes && shuffle.is_none(), mixes && repeat.is_none()].into_iter().filter(|m| *m).count();
                LINE_W + 26.0 * missing as f32 + if t.sources > 1 { 0.0 } else { 24.0 }
            } else {
                shown
            };
            let sung = sung(st, f.sh).filter(|s| !s.0.is_empty());
            let at = sung_at(st);
            let wind = st.wind.map(|w| w.2);
            // Room for what is said in their place.
            let shown = if peeked.is_some() {
                shown.max(150.0)
            } else if wind.is_some() {
                shown.max(104.0)
            } else {
                shown
            };
            f.add(shown, |ui, r| {
                if let Some((title, below, _)) = &peeked {
                    ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                    return ui.text(below, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
                }
                let words = |rows, p: &lyrics::Part| Sung {
                    rows,
                    style: Ui::style(13.0, 600, c.text, Align::Left),
                    letters: p.letters.clone(),
                    // Dark letters do not shine.
                    glow: c.dark.then_some(c.text),
                    clock: Sings::new(at - p.began, t.playing),
                };
                // While it is wound only the place in it matters.
                if let Some(w) = wind {
                    let mut line = if t.artist.is_empty() { r } else { rect(r.x, 6.0, r.w, 18.0) };
                    let way = if w.forward { g::NEXT } else { g::PREV };
                    ui.p.icon(way, line.cut_left(16.0), 11.0, music_color(st));
                    line.cut_left(4.0);
                    let time = |s: f64| smooth_core::date::countdown(s as i64);
                    ui.text(&format!("{} / {}", time(w.at), time(w.length)), line, 13.0, 600, c.text);
                    if !t.artist.is_empty() {
                        ui.text(&t.title, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
                    }
                    return;
                }
                // A long line takes the place of the name as well; the pill itself never moves.
                if let Some(([one, two], p)) = sung.as_ref().map(|s| (s.0.as_slice(), &s.1)) {
                    let rows = vec![(rect(r.x, 5.0, r.w, 18.0), one.clone()), (rect(r.x, 22.0, r.w, 18.0), two.clone())];
                    ui.out.verse = Some(words(rows, p));
                    return;
                }
                if let Some(([line], p)) = sung.as_ref().map(|s| (s.0.as_slice(), &s.1)) {
                    let whose = if t.artist.is_empty() { t.title.clone() } else { format!("{} – {}", t.title, t.artist) };
                    ui.out.verse = Some(words(vec![(rect(r.x, 6.0, r.w, 18.0), line.clone())], p));
                    return ui.text(&whose, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
                }
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, 6.0, r.w, 18.0), Some(rect(r.x, 23.0, r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, 11.5, 400, c.dim);
                }
            });
            f.gap(12.0);
            let song = peeked.as_ref().and_then(|p| p.2);
            let keys = [takes(t.can_prev), true, takes(t.can_next), heart, shuffle.is_some(), repeat.is_some()].into_iter().filter(|k| *k).count();
            let keys = 26.0 * keys as f32 + if t.sources > 1 { 24.0 } else { 0.0 };
            // While it is made louder or quieter that takes the place of the buttons, and the words stay.
            let loud = st.volume_until.is_some_and(|t| t > std::time::Instant::now());
            if loud && keys < LOUD {
                // The only button has too little room for it.
                loudness(f, st, keys + 32.0);
                return f.gap(8.0);
            }
            f.add(26.0, |ui, r| {
                let own = || st.cover.as_ref().map(|c| c.2).filter(|_| st.cfg.look.album_colour);
                let colors = song.and_then(|s| song_colors(st, s)).or_else(own).map_or_else(|| vec![st.pal.accent], worn);
                let tint = colors[0];
                ui.out.wave = Some((r.center(26.0, 20.0), colors));
                // The song that is looked at can be played there.
                if let Some(s) = song {
                    let r = r.center(34.0, 30.0);
                    ui.p.fill(r, 15.0, tint.alpha(0.2));
                    ui.spot(r, &format!("Çal: {}", s.title), 15.0, Act::Jump(s.index, s.id.clone())).tip = Some("Bu şarkıyı çal".into());
                }
            });
            f.gap(6.0);
            if loud {
                loudness(f, st, keys);
                return f.gap(8.0);
            }
            if let Some(on) = shuffle {
                f.add(26.0, |ui, r| super::home::order_key(ui, r.center(26.0, 30.0), g::SHUFFLE, on, "Karışık çal", Act::Shuffle));
            }
            let mut key = |glyph, label, cmd, there| {
                f.add(26.0, |ui, r| {
                    if there {
                        ui.icon_button(r.center(26.0, 30.0), glyph, label, Act::Media(cmd));
                    }
                })
            };
            if takes(t.can_prev) {
                key(g::PREV, tr("Previous"), Cmd::Prev, t.can_prev);
            }
            let (glyph, label) = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
            key(glyph, label, Cmd::Toggle, true);
            if takes(t.can_next) {
                key(g::NEXT, tr("Next"), Cmd::Next, t.can_next);
            }
            if let Some(now) = repeat {
                let (glyph, label) = super::home::repeats(now);
                f.add(26.0, |ui, r| super::home::order_key(ui, r.center(26.0, 30.0), glyph, now != smooth_core::aeri::Repeat::Off, label, Act::Repeat(now.turned())));
            }
            // Aeri and Windows name the next song at different moments; the pill does not move for that.
            if heart {
                f.add(26.0, |ui, r| super::home::heart(ui, r.center(26.0, 30.0)));
            }
            // Smaller than the others, as it is seldom needed, and only where there is something to turn to.
            if t.sources > 1 {
                f.add(24.0, |ui, r| {
                    let r = r.center(24.0, 30.0);
                    ui.p.icon(g::CAST, r, 12.5, c.dim);
                    ui.spot(r, tr("Another player"), 12.0, Act::Media(Cmd::Other)).tip = Some(tr("Another player").into());
                });
            }
            f.gap(8.0);
        }
        Pill::Toast | Pill::Code => message(f, st, false),
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Volume => {
            let (one, v) = loud(st);
            let digits = f.sh.measure("100%", 13.0, 600, None).0.max(f.sh.measure(&percent(v), 13.0, 600, None).0).ceil() + 1.0;
            let rest = 16.0 + if one.is_some() { 22.0 } else { 18.0 } + 12.0 + 12.0 + digits + 16.0;
            // As wide as what was there when the wheel began.
            let bar = st.wide_on(ctx.monitor).map_or(130.0, |w| (w - rest).max(70.0));
            f.gap(16.0);
            match one {
                Some(exe) => f.add(22.0, |ui, r| ui.picture(&IconRef::App(exe.into()), r.center(22.0, 22.0))),
                None => f.icon(volume_glyph(st), 16.0, c.text),
            }
            f.gap(12.0);
            f.add(bar, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

/// The moon comes up from below and the sun leaves above, as they are pulled, and the other way round.
fn logo(ui: &mut Ui, l: &smooth_core::discord::Logo, picture: Option<&smooth_compose::Bitmap>, deep: [Color; 2], sign: char) {
    const BIG: f32 = 30.0;
    ui.out.covered = true;
    let (a, up) = (ui.p.area(), l.up());
    let deep = deep.map(|c| c.alpha(l.seen));
    ui.p.clip(a);
    ui.p.fill_gradient(a, a.h / 2.0, &[(0.0, deep[0]), (1.0, deep[1])], false);
    // It breaks through the ground.
    let near = 4.0 * up * (1.0 - up);
    let w = BIG + 46.0 * near;
    ui.p.fill(rect(a.cx() - w / 2.0, a.bottom() - 3.5, w, 2.5), 1.25, Color::WHITE.alpha(0.55 * near * l.seen));
    let r = rect(a.cx() - BIG / 2.0, a.cy() - BIG / 2.0 + (1.0 - up) * (a.h + BIG) / 2.0, BIG, BIG);
    match picture {
        Some(b) => ui.p.image_fit(b, r, l.seen),
        None => ui.p.icon(sign, r, 22.0, Color::WHITE.alpha(l.seen)),
    }
    ui.p.unclip();
}
/// Discord among the installed apps.
pub fn discord_app(st: &State) -> Option<String> {
    let open = st.wins.iter().find(|w| crate::acts::is_discord(&w.exe)).and_then(|w| st.owner.get(&w.hwnd));
    // `com.squirrel.Discord.Discord`
    let there = || st.apps.iter().find(|a| crate::acts::is_discord(&a.target) || a.id.to_lowercase().starts_with("com.squirrel.discord")).map(|a| &a.id);
    open.or_else(there).cloned()
}
/// The sky at night.
const NIGHT: Color = smooth_core::color::rgb(0x1a1f4b);
fn heaven(ui: &mut Ui, r: Rect, s: &smooth_core::night::Sky) {
    let up = s.up;
    let air = smooth_core::color::rgb(0x4f9be8).mix(NIGHT, up);
    ui.p.circle(r.cx(), r.cy(), r.h / 2.0, air);
    // They get smaller towards the edge, so that nothing sticks out of the button.
    let fits = |y: f32, big: f32| ((r.h / 2.0 - 1.0 - (y - r.cy()).abs()) / big).clamp(0.0, 1.0);
    for (x, y, big) in [(-11.0, -6.0, 1.1), (14.0, -6.0, 0.9), (13.0, 3.0, 1.0), (-7.0, -13.0, 0.8)] {
        ui.p.circle(r.cx() + x, r.cy() + y, big, Color::WHITE.alpha(0.85 * up * up));
    }
    let sun = r.cy() - up * r.h;
    let k = fits(sun, 11.4);
    if k > 0.0 {
        let col = smooth_core::color::rgb(0xffd65c);
        ui.p.circle(r.cx(), sun, 6.0 * k, col);
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            ui.p.circle(r.cx() + 10.0 * k * a.cos(), sun + 10.0 * k * a.sin(), 1.4 * k, col);
        }
    }
    // It makes room for when it ends, while that is said.
    let until = s.until.map(|m| ui.st.clock(m));
    let late = s.told * s.told * (3.0 - 2.0 * s.told);
    let moon = r.cy() + (1.0 - up) * r.h - 6.0 * late;
    let k = fits(moon, 8.0);
    if k > 0.0 {
        ui.p.circle(r.cx(), moon, 8.0 * k, smooth_core::color::rgb(0xf6ecc4));
        ui.p.circle(r.cx() + 4.0 * k, moon - 2.5 * k, 6.8 * k, air);
    }
    if let Some(t) = until {
        ui.center(&t, rect(r.x, r.y + 22.0, r.w, 13.0), 10.5, 700, Color::WHITE.alpha(late));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_meter_is_painted_again_only_when_it_says_something_else() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        (st.stats.mem_total, st.stats.mem_used) = (32 << 30, 8 << 30);
        let was = meters(&st);
        st.stats.mem_used += 1000;
        assert_eq!(meters(&st), was);
        st.stats.mem_used += 1 << 30;
        let now = meters(&st);
        assert_ne!(now[0], was[0]);
        assert_eq!(now[1..], was[1..]);
    }

    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, 0, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
