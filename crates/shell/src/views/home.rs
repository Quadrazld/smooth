//! The panel of the clock: timer, things kept, the day. And the one of the pill: what is playing.
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::date::{clock, countdown, minutes};
use smooth_core::i18n::{capital, long_date, tr, weekday_short};
use smooth_core::lyrics;
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 456.0;
const PAD: f32 = 18.0;
const LIST: f32 = 186.0;
const LIST_LEAST: f32 = 94.0;
/// Words or songs, shuffle, repeat.
const CHOICE: f32 = 36.0;
/// A song that waits.
pub const SONG: f32 = 44.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.notifications, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
/// Three rows of four months.
const MONTHS: f32 = 3.0 * 42.0;
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1);
    let start = first.week_start(st.cfg.general.week_starts_monday);
    ((first.days() - start.days()) as usize + first.month_len() as usize).div_ceil(7)
}
/// So many things of a day are shown.
const AGENDA: usize = 4;
/// How many fit under the month. Where the screen is too low, the list above gives way first, and then these.
fn agenda_rows(st: &State, ctx: Ctx) -> usize {
    (2..=AGENDA).rev().find(|n| least(st, *n) <= ctx.h - 24.0).unwrap_or(1)
}
/// The height with so many of them and the list as low as it gets.
fn least(st: &State, rows: usize) -> f32 {
    height(st, rows) - if tab(st).is_some() { LIST - LIST_LEAST } else { 0.0 }
}
/// Whether the panel has room on the screen as it is.
pub fn fits(st: &State, ctx: Ctx) -> bool {
    least(st, 1) <= ctx.h - 24.0
}

/// How high the player is: it has a row more if the volume of its program can be set.
fn media_height(st: &State) -> f32 {
    116.0 + if st.aeri_volume().is_some() || st.player_session().is_some() { 38.0 } else { 0.0 }
}
/// Where the player is in the panel.
pub fn card(st: &State) -> Option<Rect> {
    st.track.is_some().then(|| rect(PAD, PAD, W - 2.0 * PAD, media_height(st)))
}
pub fn music_size(st: &State, ctx: Ctx) -> (f32, f32) {
    if st.pinned {
        return (W, FULL + words_height(st, ctx));
    }
    if st.track.is_none() {
        return (W, 2.0 * PAD + 120.0);
    }
    let more = [if chooses(st) { CHOICE } else { 0.0 }, box_height(st, ctx)];
    (W, 2.0 * PAD + media_height(st) + more.iter().filter(|h| **h > 0.0).map(|h| h + 10.0).sum::<f32>())
}
pub fn music(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area().inset(PAD, PAD);
    if st.track.is_none() {
        // It was closed while the panel was open.
        pin(ui, rect(a.right() - 28.0, a.y, 28.0, 28.0));
        return ui.empty(a, g::VOLUME[3], "Çalan bir şey yok", "Bir oynatıcı başlatınca burada görünür");
    }
    media(ui, a.cut_top(media_height(st)));
    if chooses(st) {
        a.cut_top(10.0);
        choice(ui, a.cut_top(CHOICE));
    }
    if box_height(st, ui.ctx) > 0.0 {
        a.cut_top(10.0);
        under(ui, a);
    }
    if stretches(st) || st.pinned {
        // In the margin at the end that is away from the bar, which is the one that moves.
        let a = ui.p.area();
        let top = st.cfg.bar.edge == smooth_core::config::Edge::Top;
        let r = rect(a.cx() - 60.0, if top { a.bottom() - 17.0 } else { 1.0 }, 120.0, 16.0);
        ui.p.fill(r.center(38.0, 4.0), 2.0, ui.c.dim.alpha(0.55));
        let s = ui.spot(r, if st.pinned { "Paneli taşı, uzat ya da kısalt" } else { "Paneli uzat ya da kısalt" }, 8.0, Act::Stretch);
        s.tip = Some(if st.pinned { "Sağa sola çekince taşınır, yukarı aşağı çekince boyu değişir" } else { "Boyunu değiştirmek için sürükle" }.into());
    }
}

/// Whether there is anything to choose above the words.
fn chooses(st: &State) -> bool {
    st.aeri_says().is_some() || st.order() != (None, None)
}
/// Whether there is a queue to show at all.
fn queued(st: &State) -> bool {
    st.aeri_says().is_some_and(|a| !a.next.is_empty())
}
/// Whether the songs to come are on show: they were asked for, or nobody wants the words.
pub fn queue(st: &State) -> bool {
    !finding(st) && !lists(st) && queued(st) && (st.queue || st.words.song.is_empty())
}
/// Whether the playlists are on show. Only Aeri can play them.
pub fn lists(st: &State) -> bool {
    !finding(st) && st.on_lists && st.aeri_says().is_some()
}
/// Whether songs are looked for there.
pub fn finding(st: &State) -> bool {
    st.finding && st.aeri_says().is_some()
}
fn songs_found(st: &State) -> &[smooth_core::aeri::Next] {
    match &st.hits {
        Some((_, Hits::Songs(all))) => all,
        _ => &[],
    }
}
/// What to hear again is offered as long as nothing is looked for.
fn offered(st: &State) -> &[smooth_core::again::Shelf] {
    if st.hits.is_none() && st.seeking.is_none() {
        &st.again
    } else {
        &[]
    }
}
/// The name above them.
const SHELF: f32 = 30.0;
fn words_found(st: &State) -> Option<&lyrics::Lyrics> {
    match &st.words.search {
        Search::Found(l) if !l.wordless() && !st.words.song.is_empty() => Some(l),
        _ => None,
    }
}
/// Whether there is a list that can be made higher. Where words are wanted a song without any leaves the panel as high as it was.
pub fn stretches(st: &State) -> bool {
    st.track.is_some() && (queue(st) || lists(st) || finding(st) || st.cfg.lyrics.on)
}
/// All there can be above the words, and the margins.
const FULL: f32 = 2.0 * PAD + 116.0 + 38.0 + 10.0 + CHOICE + 10.0;
/// What there is of that now.
fn above(st: &State) -> f32 {
    2.0 * PAD + media_height(st) + if chooses(st) { CHOICE + 10.0 } else { 0.0 } + 10.0
}
/// How high the words were made. On a low screen they end before the edge.
pub fn words_height(st: &State, ctx: Ctx) -> f32 {
    let (want, rest) = if st.pinned { (st.pinned_high, FULL) } else { (st.cfg.home.words, above(st)) };
    want.min(ctx.h - 90.0 - rest).max(smooth_core::config::Home::WORDS_MIN)
}
/// How high the box under the player is; 0 if there is nothing for it.
pub fn box_height(st: &State, ctx: Ctx) -> f32 {
    if st.pinned {
        // The panel keeps one height whatever plays, and the box has all that is left.
        FULL - above(st) + words_height(st, ctx)
    } else if stretches(st) {
        words_height(st, ctx)
    } else {
        0.0
    }
}
pub(super) fn repeats(now: smooth_core::aeri::Repeat) -> (char, &'static str) {
    use smooth_core::aeri::Repeat;
    match now {
        Repeat::Off => (g::REPEAT[0], "Tekrar kapalı"),
        Repeat::All => (g::REPEAT[1], "Listeyi tekrarlıyor"),
        Repeat::One => (g::REPEAT[2], "Şarkıyı tekrarlıyor"),
    }
}
/// Shuffle or repeat on the pill, small as the buttons around it: in the colour of the song while it is on.
pub(super) fn order_key(ui: &mut Ui, r: Rect, glyph: char, on: bool, label: &str, act: Act) {
    ui.p.icon(glyph, r, 14.0, if on { music_color(ui.st) } else { ui.c.dim });
    let s = ui.spot(r, label, r.h.min(r.w) / 2.0, act);
    s.role = Role::Toggle(on);
    s.tip = Some(label.into());
}
/// Words or queue, and the two buttons for the order of the songs.
fn choice(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (shuffle, repeat) = st.order();
    let mut button = |ui: &mut Ui, glyph, on: bool, label: &str, act| {
        let b = r.cut_right(36.0);
        r.cut_right(6.0);
        ui.p.fill(b, 12.0, if on { music_color(st).alpha(0.26) } else { c.well });
        ui.p.icon(glyph, b, 14.0, if on { c.text } else { c.dim });
        let s = ui.spot(b, label, 12.0, act);
        s.role = Role::Toggle(on);
        s.tip = Some(label.into());
    };
    if let Some(now) = repeat {
        let (glyph, label) = repeats(now);
        button(ui, glyph, now != smooth_core::aeri::Repeat::Off, label, Act::Repeat(now.turned()));
    }
    if let Some(on) = shuffle {
        button(ui, g::SHUFFLE, on, "Karışık çal", Act::Shuffle);
    }
    if st.aeri_says().is_some() {
        let on = finding(st);
        button(ui, g::SEARCH, on, "Şarkı ara", Act::Find(!on));
    }
    let q = queue(st);
    let mut items = vec![];
    if !st.words.song.is_empty() {
        items.push(("Sözler".to_string(), !q && !lists(st) && !finding(st), Act::Queue(false)));
    }
    if queued(st) {
        items.push((format!("Sıradakiler  {}", st.aeri_says().map_or(0, |a| a.next.len())), q, Act::Queue(true)));
    }
    if st.aeri_says().is_some() {
        items.push(("Listeler".to_string(), lists(st), Act::Lists));
    }
    if !items.is_empty() {
        ui.segments(r, &items);
    }
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let list = if tab(st).is_some() { LIST - list_height(st, ctx) } else { 0.0 };
    (W, (height(st, agenda_rows(st, ctx)) - list).min(ctx.h - 24.0))
}
/// Where the screen is too low for everything, the list makes room.
fn list_height(st: &State, ctx: Ctx) -> f32 {
    (LIST - (height(st, agenda_rows(st, ctx)) - (ctx.h - 24.0)).max(0.0)).max(LIST_LEAST)
}
fn height(st: &State, rows: usize) -> f32 {
    let h = &st.cfg.home;
    let mut y = PAD + 50.0 + 12.0;
    if h.timer {
        y += WORK + 10.0;
    }
    if tab(st).is_some() {
        y += 36.0 + 10.0 + LIST + 10.0;
    }
    if h.calendar {
        y += 34.0 + if st.months { MONTHS } else { 22.0 + weeks(st) as f32 * 40.0 } + 8.0 + st.agenda(st.day).len().clamp(1, rows) as f32 * 40.0 + 8.0 + 40.0 + PAD - 4.0;
    }
    y
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&capital(&long_date(st.today())), rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if h.timer {
        works(ui, a.cut_top(WORK));
        a.cut_top(10.0);
    }
    if let Some(on) = tab(st) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Stash => (tr("Stash"), 0),
                    Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
            })
            .collect();
        let mut row = a.cut_top(36.0);
        if on == Tab::Notes && !st.notes.is_empty() {
            let b = row.cut_right(36.0);
            row.cut_right(8.0);
            ui.p.fill(b, 14.0, c.track);
            ui.icon_button(b, g::DELETE, "Bütün bildirimleri temizle", Act::NotesClear).tip = Some("Hepsini temizle".into());
        }
        ui.segments(row, &items);
        a.cut_top(10.0);
        let mut list = a.cut_top(list_height(st, ui.ctx));
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
            }
        } else {
            let extra = if on == Tab::Stash { 34.0 } else { 0.0 };
            ui.out.body = Some((list, rows as f32 * row_height(on) + extra));
        }
    }
    if h.calendar {
        calendar(ui, a);
    }
}

/// What brings the player to the front: a task with a window, or an installed app without one.
pub fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::media_app(source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let open = player_target(st, &t.app);
    ui.p.fill_gradient(r, 18.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let mut a = r.inset(12.0, 12.0);
    // Aeri's own volume, if it tells: the one in the mixer would come on top of it.
    let own = st.aeri_volume().map(|volume| smooth_platform::audio::Session { exe: st.player_file().unwrap_or_default().into(), volume, muted: false, playing: t.playing });
    if let Some(s) = own.as_ref().or_else(|| st.player_session()) {
        loudness(ui, a.cut_bottom(30.0), s, own.is_some());
        a.cut_bottom(8.0);
    }
    let cover = a.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.p.fill(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0, act.clone());
        s.detail = t.title.clone();
        if st.aeri_says().is_some_and(|a| a.id.is_some()) {
            s.alt = Act::Open(What::Menu(Menu::Playing));
        }
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    let b = top.cut_right(30.0);
    pin(ui, rect(b.x, b.y, 28.0, 28.0));
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    if st.aeri_likes().is_some() {
        let b = top.cut_right(30.0);
        heart(ui, rect(b.x, b.y, 28.0, 28.0));
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
        if st.aeri_says().is_some_and(|a| a.id.is_some()) {
            s.alt = Act::Open(What::Menu(Menu::Playing));
        }
    }
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        let line = rect(a.x, a.y + 3.0, a.w, 14.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        ui.text(&countdown(now as i64), keys.cut_left(w), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), keys.cut_right(w), 11.5, 400, c.dim);
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

/// Whether Aeri likes the song on show; nothing if that is not certain.
pub(super) fn heart(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    let Some(liked) = ui.st.aeri_likes() else { return };
    let label = if liked { "Beğeniyi kaldır" } else { "Beğen" };
    ui.p.icon(g::HEART[liked as usize], r, 15.0, if liked { c.bad } else { c.dim });
    let s = ui.spot(r, label, r.h.min(r.w) / 2.0, Act::Like(!liked));
    s.role = Role::Toggle(liked);
    s.tip = Some(label.into());
}

/// Keeps the panel open, whatever else is clicked.
fn pin(ui: &mut Ui, r: Rect) {
    let on = ui.st.pinned;
    if on {
        ui.p.fill(r, r.h / 2.0, music_color(ui.st).alpha(0.3));
    }
    let label = if on { "İğneyi çıkar ve kapat" } else { "Açık kalsın" };
    ui.p.icon(g::PIN, r, 14.0, if on { ui.c.text } else { ui.c.dim });
    let s = ui.spot(r, label, r.h / 2.0, Act::PinMusic);
    s.role = Role::Toggle(on);
    s.tip = Some(label.into());
}

/// How loud the program that plays is. Its picture and name say that this is not the volume of everything.
fn loudness(ui: &mut Ui, mut r: Rect, s: &smooth_platform::audio::Session, aeri: bool) {
    let c = ui.c;
    let name = if aeri { "Aeri".to_string() } else { ui.st.program_name(&s.exe) };
    let i = r.cut_left(28.0).center(24.0, 24.0);
    ui.picture(&IconRef::App(s.exe.clone()), i);
    // It has no switch for silence.
    if !aeri {
        ui.spot(i.inset(-2.0, -2.0), &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
    }
    r.cut_left(8.0);
    const ALL: &str = "Tüm tarayıcıyı kısar";
    let browser = smooth_core::song::browser(&s.exe);
    let wide = ui.p.measure(&name, 12.5, 600).max(if browser { ui.p.measure(ALL, 11.0, 400) } else { 0.0 }).ceil() + 1.0;
    let label = r.cut_left(wide.min(130.0));
    if browser {
        ui.text(&name, rect(label.x, label.y - 1.0, label.w, 17.0), 12.5, 600, c.text);
        ui.text(ALL, rect(label.x, label.y + 15.0, label.w, 15.0), 11.0, 400, c.dim);
    } else {
        ui.text(&name, label, 12.5, 600, c.text);
    }
    r.cut_left(12.0);
    let said = if s.muted { "Sessiz".to_string() } else { super::bar::percent(s.volume) };
    ui.right(&said, r.cut_right(44.0), 11.5, 400, c.dim);
    r.cut_right(6.0);
    let slide = if aeri { Slide::Aeri } else { Slide::App(s.exe.clone()) };
    super::quick::session_slider(ui, r.center(r.w, 20.0), &format!("{name} ses düzeyi"), s, slide);
}

/// The words of the song or the songs to come, with a bar to go through them.
fn under(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 18.0, music_color(st).alpha(0.07));
    let mut a = rect(r.x + 8.0, r.y + 6.0, r.w - 12.0, r.h - 12.0);
    let total = if finding(st) {
        ui.field(a.cut_top(36.0).inset(2.0, 0.0), Field::Find, "Şarkı ya da sanatçı ara", Some(g::SEARCH), 13.5);
        a.cut_top(6.0);
        let say = match &st.hits {
            Some((_, Hits::Songs(all))) if !all.is_empty() => None,
            _ if st.seeking.is_some() => Some("Aranıyor…"),
            Some((_, Hits::Songs(_))) => Some("Şarkı bulunamadı"),
            Some((_, Hits::Failed)) => Some("Arama yapılamadı, birazdan yeniden dene"),
            None if !offered(st).is_empty() => None,
            None => Some("Bulduğun şarkı Aeri'de çalar"),
        };
        if let Some(say) = say {
            return ui.center(say, a.inset(14.0, 0.0), 12.5, 400, c.faint);
        }
        songs_found(st).len() as f32 * SONG + offered(st).iter().map(|s| SHELF + s.songs.len() as f32 * SONG).sum::<f32>()
    } else if queue(st) {
        st.aeri_says().map_or(0, |a| a.next.len()) as f32 * SONG
    } else if lists(st) {
        let n = st.lists.as_ref().map_or(0, Vec::len);
        if n == 0 {
            return ui.center("Aeri'de sana ait liste bulunamadı", r.inset(14.0, 0.0), 12.5, 400, c.faint);
        }
        n as f32 * SONG
    } else if let Some(l) = words_found(st) {
        foot(ui, a.cut_bottom(28.0).inset(8.0, 0.0), l);
        let rows = verses(ui, l, a.w - BAR);
        let high = rows.iter().map(|x| verse_height(x, l.timed)).sum::<f32>();
        // The last line stays clear of the edge, where everything fades.
        if high > a.h {
            high + 48.0
        } else {
            high
        }
    } else {
        let say = match &st.words.search {
            _ if st.words.song.is_empty() => "Bu parçada söz yok",
            Search::Waiting | Search::Asking => "Sözler aranıyor…",
            Search::Nothing => "Bu şarkının sözleri bulunamadı",
            Search::Found(_) => "Bu parçada söz yok",
        };
        return ui.center(say, r.inset(14.0, 0.0), 12.5, 400, c.faint);
    };
    if total > a.h {
        ui.p.fill(bar_track(a), 3.0, c.track);
    }
    ui.out.bar = true;
    ui.out.body = Some((a, total.max(a.h)));
}
/// Whose words these are, and how much later they come.
fn foot(ui: &mut Ui, r: Rect, l: &lyrics::Lyrics) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = rect(r.x, r.y + 2.0, r.w, 26.0);
    if l.timed {
        let value = lyrics::delay(st.words.late);
        let mut keys = foot.cut_right(114.0);
        let (later, sooner) = ("Sözler yarım saniye daha geç gelsin", "Sözler yarım saniye daha erken gelsin");
        for (r, glyph, label, by) in [(keys.cut_right(26.0), g::UP, later, 1), (keys.cut_left(26.0), g::DOWN, sooner, -1)] {
            ui.p.icon(glyph, r, 12.0, c.dim);
            let s = ui.spot(r, label, 13.0, Act::Lyrics(by));
            s.tip = Some(label.into());
            s.detail = value.clone();
        }
        ui.center(&value, keys, 11.5, 400, if st.words.late != 0 { c.text } else { c.faint });
        foot.cut_right(8.0);
    }
    let from = if l.by.is_empty() { l.source.clone() } else { format!("{} · {}", l.source, l.by) };
    let from = if l.timed { from } else { format!("Senkron değil · {from}") };
    let w = (ui.p.measure(&from, 11.5, 400) + 1.0).min(foot.w);
    let foot = foot.cut_left(w);
    ui.text(&from, foot, 11.5, 400, c.faint);
    if !l.link.is_empty() {
        ui.spot(foot.inset(-6.0, 2.0), &format!("Sözlerin kaynağı: {from}"), 9.0, Act::Url(l.link.clone()));
    }
}
/// The size of the letters, how heavy they are, how high a row is, and what is between two lines. The line that is sung is only
/// brighter, so that nothing moves.
fn verse_style(timed: bool) -> (f32, u16, f32, f32) {
    if timed {
        (15.5, 600, 21.0, 11.0)
    } else {
        (13.5, 400, 19.0, 5.0)
    }
}
/// The same for how it sounds, which stands below a line in other letters.
const SAID: (f32, u16, f32) = (13.0, 400, 18.0);
struct Verse {
    rows: Vec<String>,
    said: Vec<String>,
}
/// The lines of the words, each broken into rows for a list so wide. We break them ourselves, or the letters that light up would not be
/// where the others were. Found once for each song, as all of it has to be measured.
fn verses(ui: &Ui, l: &lyrics::Lyrics, w: f32) -> Rc<Vec<Verse>> {
    use std::hash::{Hash, Hasher};
    type Known = (u64, Rc<Vec<Verse>>);
    thread_local!(static KNOWN: std::cell::RefCell<Known> = std::cell::RefCell::default());
    let mut h = std::hash::DefaultHasher::new();
    (l.timed, w.to_bits()).hash(&mut h);
    l.lines.iter().for_each(|l| (&l.text, l.said.as_ref().map(|s| &s.text)).hash(&mut h));
    let song = h.finish();
    if let Some(v) = KNOWN.with_borrow(|k| (k.0 == song).then(|| k.1.clone())) {
        return v;
    }
    let (size, weight, ..) = verse_style(l.timed);
    let broken = |t: &str, size, weight| lyrics::rows(t, w - 18.0, |s| ui.p.measure(s, size, weight));
    let rows = |t: &str| if t.is_empty() { vec!["♪".to_string()] } else { broken(t, size, weight) };
    let said = |s: &lyrics::Said| broken(&s.text, SAID.0, SAID.1);
    let v = Rc::new(l.lines.iter().map(|x| Verse { rows: rows(&x.text), said: x.said.as_ref().map(said).unwrap_or_default() }).collect::<Vec<_>>());
    KNOWN.set((song, v.clone()));
    v
}
fn verse_height(v: &Verse, timed: bool) -> f32 {
    let (_, _, row, gap) = verse_style(timed);
    v.rows.len() as f32 * row + v.said.len() as f32 * SAID.2 + gap
}
/// How long until the list turns to another line.
pub fn next_line(st: &State) -> Option<f64> {
    let l = st.words.timed()?;
    let at = super::bar::sung_at(st);
    l.whole(at).map_or_else(|| l.first_in(at), |p| p.left)
}
/// The sign for the end of the queue: its rows, and an arrow that goes in below. No font of Windows has it.
fn to_the_end(ui: &Ui, r: Rect, col: smooth_core::color::Color) {
    let at = |x: f32, y: f32| (r.cx() + x * 0.72, r.cy() + y * 0.72);
    for (a, b) in [
        ((-8.0, -6.5), (8.0, -6.5)),
        ((1.0, 0.0), (8.0, 0.0)),
        ((1.0, 6.5), (8.0, 6.5)),
        ((-8.0, -2.0), (-8.0, 4.0)),
        ((-8.0, 3.5), (-2.5, 3.5)),
        ((-5.0, 0.5), (-2.0, 3.5)),
        ((-5.0, 6.5), (-2.0, 3.5)),
    ] {
        ui.p.line(at(a.0, a.1), at(b.0, b.1), 1.2, col);
    }
}
/// A song of the queue: a click plays it, and the two lines at its end drag it to another place. One that was `found` is put into
/// the queue there instead.
fn song(ui: &mut Ui, r: Rect, n: &smooth_core::aeri::Next, carried: bool, found: bool) {
    let (st, c) = (ui.st, ui.c);
    if carried {
        // Nothing shines through it.
        let whole = rect(r.x, r.y + 1.0, r.w, r.h - 2.0);
        ui.p.fill(whole, 10.0, c.solid);
        ui.p.fill(whole, 10.0, music_color(st).alpha(0.3));
    }
    let hit = rect(r.x, r.y + 1.0, r.w, r.h - 2.0);
    let s = ui.spot(hit, &format!("Çal: {}", n.title), 10.0, if found { Act::PlaySong(n.id.clone()) } else { Act::Jump(n.index, n.id.clone()) });
    s.detail = n.artist.clone();
    if !found {
        s.alt = Act::Open(What::Menu(Menu::Song(n.index, n.id.clone())));
    }
    let mut r = r.inset(6.0, 0.0);
    let grip = if found { Rect::default() } else { r.cut_right(32.0).center(32.0, 32.0) };
    if found {
        for (end, glyph, label, all) in [(true, None, "En sona ekle", &st.ended), (false, Some(g::ADD), "Çalan şarkının ardına ekle", &st.added)] {
            let b = r.cut_right(32.0);
            let b = b.center(32.0, 32.0);
            // Once the song is there it cannot be put there again.
            let there = all.contains(&n.id);
            match (there, glyph) {
                (true, _) => ui.p.icon(g::CHECK, b, 13.0, music_color(st)),
                (_, Some(glyph)) => ui.p.icon(glyph, b, 13.0, c.dim),
                _ => to_the_end(ui, b, c.dim),
            }
            let label = if there { "Sırada" } else { label };
            let s = ui.spot(b, &format!("{label}: {}", n.title), 10.0, if there { Act::None } else { Act::Enqueue(n.id.clone(), end) });
            s.tip = Some(label.into());
        }
        r.cut_right(6.0);
    }
    for y in [-4.0, 2.0].into_iter().filter(|_| !found) {
        ui.p.fill(rect(grip.cx() - 7.0, grip.cy() + y, 14.0, 2.0), 1.0, if carried { c.text } else { c.dim });
    }
    if !found {
        let s = ui.spot(grip, &format!("Taşı: {}", n.title), 10.0, Act::Carry(n.index, n.id.clone()));
        s.alt = Act::Open(What::Menu(Menu::Song(n.index, n.id.clone())));
        let b = r.cut_right(32.0).center(32.0, 32.0);
        // The first one is there already.
        if st.aeri_says().and_then(|a| a.next.first()).is_some_and(|f| f.index != n.index) {
            ui.p.icon(g::ADD, b, 13.0, c.dim);
            let s = ui.spot(b, &format!("Çalan şarkının ardına al: {}", n.title), 10.0, Act::Sooner(n.index, n.id.clone()));
            s.tip = Some("Çalan şarkının ardına al".into());
            s.alt = Act::Open(What::Menu(Menu::Song(n.index, n.id.clone())));
        }
        r.cut_right(6.0);
    }
    let pic = r.cut_left(34.0).center(34.0, 34.0);
    r.cut_left(10.0);
    // Out of sight there is no need to load it either.
    let there = !n.cover.is_empty() && ui.p.sees(pic);
    let kept = there.then(|| st.icon(&format!("{}{}", crate::icons::SONG, n.cover))).flatten();
    match kept {
        Some(b) => ui.p.image(&b, pic, 7.0, 1.0),
        None => {
            ui.p.fill(pic, 7.0, music_color(st).alpha(0.16));
            ui.p.icon(g::NOTE, pic, 14.0, c.dim);
        }
    }
    if n.seconds > 0 {
        ui.right(&countdown(n.seconds as i64), r.cut_right(48.0), 11.5, 400, c.faint);
        r.cut_right(8.0);
    }
    let artist = if n.artist.is_empty() { tr("Unknown artist") } else { &n.artist };
    ui.text(&n.title, rect(r.x, r.y + 4.0, r.w, 20.0), 13.5, 600, c.text);
    ui.text(artist, rect(r.x, r.y + 23.0, r.w, 16.0), 11.5, 400, c.dim);
}
/// A playlist: a click has Aeri play it. Those nobody else may look into it can only show.
fn playlist(ui: &mut Ui, r: Rect, l: &smooth_core::playlist::List) {
    use smooth_core::playlist::{link, LIKED};
    let (st, c) = (ui.st, ui.c);
    let (liked, plays) = (l.id == LIKED, link(l).is_some());
    let name = if liked { "Beğenilenler" } else { &l.title };
    let s = ui.spot(rect(r.x, r.y + 1.0, r.w, r.h - 2.0), &format!("{}: {name}", if plays { "Listeyi çal" } else { "Aeri'de aç" }), 10.0, Act::PlayList(l.id.clone()));
    s.tip = Some(if plays { "Aeri'de çal" } else { "Aeri'de açılır, çalmayı oradan başlat" }.into());
    let mut r = r.inset(6.0, 0.0);
    let pic = r.cut_left(34.0).center(34.0, 34.0);
    r.cut_left(10.0);
    let there = !l.cover.is_empty() && ui.p.sees(pic);
    let kept = there.then(|| st.icon(&format!("{}{}", crate::icons::SONG, l.cover))).flatten();
    match kept {
        Some(b) => ui.p.image(&b, pic, 7.0, 1.0),
        None => {
            ui.p.fill(pic, 7.0, music_color(st).alpha(if liked { 0.34 } else { 0.16 }));
            ui.p.icon(if liked { g::HEART[1] } else { g::NOTE }, pic, 14.0, if liked { c.text } else { c.dim });
        }
    }
    if plays {
        return ui.text(name, rect(r.x, r.cy() - 10.0, r.w, 20.0), 13.5, 600, c.text);
    }
    ui.text(name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.5, 600, c.text);
    ui.text("Aeri'de açılır", rect(r.x, r.y + 23.0, r.w, 16.0), 11.5, 400, c.dim);
}
pub fn music_body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    a.w -= BAR;
    if finding(st) {
        for s in offered(st) {
            let head = a.cut_top(SHELF);
            ui.text(s.title(), rect(head.x + 6.0, head.y + 6.0, head.w - 12.0, 20.0), 12.5, 600, c.dim);
            for n in &s.songs {
                song(ui, a.cut_top(SONG), n, false, true);
            }
        }
        for (i, n) in songs_found(st).iter().enumerate() {
            song(ui, rect(a.x, a.y + i as f32 * SONG, a.w, SONG), n, false, true);
        }
        return;
    }
    if queue(st) {
        let next = st.aeri_says().map_or(&[][..], |a| &a.next);
        let carried = st.lifted.as_ref().map(|l| l.from);
        // The one that is being dragged lies above the others.
        for (i, n) in next.iter().enumerate().filter(|x| carried != Some(x.0)).chain(next.iter().enumerate().filter(|x| carried == Some(x.0))) {
            let top = st.lifted.as_ref().map_or(i as f32 * SONG, |l| l.top(i));
            song(ui, rect(a.x, a.y + top, a.w, SONG), n, carried == Some(i), false);
        }
        return;
    }
    if lists(st) {
        for (i, l) in st.lists.iter().flatten().enumerate() {
            playlist(ui, rect(a.x, a.y + i as f32 * SONG, a.w, SONG), l);
        }
        return;
    }
    let Some(l) = words_found(st) else { return };
    let at = super::bar::sung_at(st);
    let (now, along) = (l.whole(at), l.along(at));
    let seek = l.timed && st.track.as_ref().is_some_and(|t| t.can_seek);
    let (size, weight, high, gap) = verse_style(l.timed);
    let style = |color| Ui::style(size, weight, color, Align::Left);
    let all = verses(ui, l, a.w);
    for (i, verse) in all.iter().enumerate() {
        let rows = &verse.rows;
        let r = a.cut_top(verse_height(verse, l.timed));
        let place = |n: usize| rect(r.x + 8.0, r.y + gap / 2.0 + n as f32 * high, r.w - 16.0, high);
        let here = now.as_ref().filter(|p| p.line == i);
        if here.is_some() {
            ui.out.follow = Some(r);
        }
        match here.filter(|_| !l.lines[i].text.is_empty()) {
            // It lights up letter by letter, as in the pill.
            Some(p) => {
                ui.out.verse = Some(Sung {
                    rows: rows.iter().enumerate().map(|(n, t)| (place(n), t.clone())).collect(),
                    style: style(c.text),
                    letters: if p.letters.is_empty() { lyrics::guessed(rows, p.pace) } else { p.letters.clone() },
                    glow: c.dark.then_some(c.text),
                    clock: Sings::new(at - p.began, st.track.as_ref().is_some_and(|t| t.playing)),
                });
            }
            None => {
                let color = match l.timed {
                    false => c.dim,
                    true if here.is_some() => c.text,
                    true => c.faint,
                };
                rows.iter().enumerate().for_each(|(n, t)| ui.p.text(t, place(n), style(color)));
            }
        }
        if !verse.said.is_empty() {
            let at_row = |n: usize| {
                let top = place(rows.len());
                rect(top.x, top.y + n as f32 * SAID.2, top.w, SAID.2)
            };
            let style = |color| Ui::style(SAID.0, SAID.1, color, Align::Left);
            // It goes along with the line above, and both are over at the same time.
            match along.as_ref().filter(|p| p.line == i) {
                Some(p) => {
                    ui.out.said = Some(Sung {
                        rows: verse.said.iter().enumerate().map(|(n, t)| (at_row(n), t.clone())).collect(),
                        style: style(c.text),
                        letters: if p.letters.is_empty() { lyrics::guessed(&verse.said, p.pace) } else { p.letters.clone() },
                        glow: None,
                        clock: Sings::new(at - p.began, st.track.as_ref().is_some_and(|t| t.playing)),
                    });
                }
                None => {
                    let color = if l.timed { c.faint } else { c.dim };
                    verse.said.iter().enumerate().for_each(|(n, t)| ui.p.text(t, at_row(n), style(color)));
                }
            }
        }
        if seek {
            let text = if l.lines[i].text.is_empty() { "♪" } else { &l.lines[i].text };
            ui.spot(rect(r.x, r.y + 1.0, r.w, r.h - 2.0), &format!("Buradan çal: {text}"), 9.0, Act::Verse(i));
        }
    }
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

/// The card of what goes by the clock: it is as high whatever it shows, so that nothing below it moves.
const WORK: f32 = 156.0;
/// A number on a drum.
pub const DRUM_ROW: f32 = 30.0;
fn works(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    ui.card(r);
    let mut a = r.inset(8.0, 10.0);
    let runs = |w: Work| match w {
        Work::Off | Work::Sleep => st.off.is_some_and(|p| p.sleep == (w == Work::Sleep)),
        _ => st.timer.as_ref().is_some_and(|t| t.work() == w),
    };
    let row = a.cut_top(34.0);
    let cells = ui.signed_segments(row, &Work::ALL.map(|w| (Some(w.glyph()), w.name().into(), w == st.work, Act::Work(w))));
    // A dot at those that run.
    for (_, r) in Work::ALL.into_iter().zip(cells).filter(|x| runs(x.0)) {
        ui.p.circle(r.right() - 6.0, r.y + 6.0, 2.5, ui.c.accent);
    }
    a.cut_top(8.0);
    let a = a.inset(6.0, 0.0);
    match (st.work, &st.timer, &st.off) {
        (w, Some(t), _) if t.work() == w => running(ui, a, t),
        (Work::Off | Work::Sleep, _, Some(p)) if runs(st.work) => planned(ui, a, p),
        (w, ..) => choose(ui, a, w),
    }
}
/// How long it is to take, and when that is over.
fn choose(ui: &mut Ui, mut a: Rect, w: Work) {
    let (st, c) = (ui.st, ui.c);
    let mut right = a.cut_right(a.w * 0.42);
    let secs = st.lengths[w as usize].secs();
    if w == Work::Stopwatch {
        ui.text("00:00", a.center(a.w - 20.0, 44.0), 34.0, 600, c.text);
    } else {
        let box_ = a.center(a.w, DRUM_ROW * 3.0);
        ui.p.fill(box_.center(box_.w, DRUM_ROW), 9.0, c.track);
        for (half, minutes) in box_.columns(2, 0.0).into_iter().zip([false, true]) {
            drum(ui, half, w, minutes);
        }
    }
    right.cut_left(16.0);
    let col = right.center(right.w, 84.0);
    let (title, time) = match w {
        Work::Stopwatch => ("Sıfırdan sayar", String::new()),
        _ if secs == 0 => ("Süreyi kaydırarak seç", String::new()),
        Work::Off => ("Kapanma saati", st.clock(minutes(st.now + secs))),
        Work::Sleep => ("Uyku saati", st.clock(minutes(st.now + secs))),
        _ => ("Bitiş", st.clock(minutes(st.now + secs))),
    };
    let top = rect(col.x, col.y, col.w, 42.0);
    if time.is_empty() {
        ui.center(title, top, 12.5, 400, c.dim);
    } else {
        ui.center(title, rect(top.x, top.y, top.w, 17.0), 12.0, 400, c.dim);
        ui.center(&time, rect(top.x, top.y + 16.0, top.w, 24.0), 17.0, 600, c.text);
    }
    let b = rect(col.x, col.bottom() - 36.0, col.w, 36.0);
    // Nobody is to lose one that runs without knowing.
    let other = st.timer.as_ref().filter(|t| !matches!(w, Work::Off | Work::Sleep) && t.work() != w);
    let said = other.map(|t| format!("Başlayınca {} biter", t.work().name().to_lowercase()));
    let kind = if w == Work::Stopwatch || secs > 0 { Kind::Primary } else { Kind::Normal };
    ui.button(b, None, "Başlat", kind, if kind == Kind::Primary { Act::Begin } else { Act::None }).tip = said;
}
/// One drum: what is in the middle counts. Further up and down the numbers get smaller and fade.
fn drum(ui: &mut Ui, r: Rect, w: Work, minutes: bool) {
    let (st, c) = (ui.st, ui.c);
    let l = &st.lengths[w as usize];
    let (d, unit, name) = if minutes { (&l.minutes, "dk", "Dakika") } else { (&l.hours, "sa", "Saat") };
    let n = rect(r.x + r.w / 2.0 - 34.0, r.y, 34.0, r.h);
    ui.p.clip(r);
    let first = d.at.round() as i64 - 2;
    for place in first..first + 5 {
        let off = place as f32 - d.at;
        let near = (1.0 - off.abs() / 1.75).clamp(0.0, 1.0);
        let y = r.cy() + off * DRUM_ROW * (1.0 - 0.06 * off.abs());
        let size = 15.0 + 5.0 * (1.0 - off.abs()).max(0.0);
        ui.right(&d.number(place).to_string(), rect(n.x, y - DRUM_ROW / 2.0, n.w, DRUM_ROW), size, 600, c.text.alpha(c.text.a * near));
    }
    ui.p.unclip();
    ui.text(unit, rect(n.right() + 7.0, r.cy() - 8.0, 24.0, 18.0), 13.0, 400, c.dim);
    let s = ui.spot(r, &format!("{name}: {}", d.value()), 10.0, Act::Drum(minutes));
    s.glow = None;
}
fn running(ui: &mut Ui, mut a: Rect, t: &Timer) {
    let c = ui.c;
    let (time, full) = t.shown();
    let ring = a.cut_left(72.0);
    ui.p.ring(ring.cx(), ring.cy(), 27.0, 5.0, full, c.accent, c.track);
    ui.p.icon(t.work().glyph(), ring, 17.0, c.dim);
    a.cut_left(12.0);
    let mut put = |gl, l, act| {
        let b = a.cut_right(36.0).center(36.0, 36.0);
        a.cut_right(6.0);
        ui.p.fill(b, 18.0, c.track);
        ui.icon_button(b, gl, l, act).tip = Some(l.into());
    };
    put(g::CLOSE, tr("End"), Act::TimerStop);
    let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
    put(gl, l, Act::TimerPause);
    if t.counts_up() && t.paused.is_none() {
        put(g::FLAG, "Tur al", Act::Lap);
    }
    let said = match t.laps.len() {
        _ if t.focus => tr("Focus: alerts are quiet").to_string(),
        _ if t.paused.is_some() => "Duraklatıldı".into(),
        0 => t.work().name().into(),
        n => format!("{n} tur"),
    };
    two(ui, a, &time, &said);
}
/// The computer goes off or to sleep by itself.
fn planned(ui: &mut Ui, mut a: Rect, p: &smooth_core::shutdown::Plan) {
    let (st, c) = (ui.st, ui.c);
    let now = super::bar::utc(st);
    let sign = a.cut_left(72.0);
    ui.p.fill(sign.center(56.0, 56.0), 28.0, c.track);
    let (work, what, stop) = if p.sleep { (Work::Sleep, "Uykuya", "Uykuyu iptal et") } else { (Work::Off, "Kapanmaya", "Kapatmayı iptal et") };
    ui.p.icon(work.glyph(), sign, 22.0, c.accent);
    a.cut_left(12.0);
    let b = a.cut_right(36.0).center(36.0, 36.0);
    a.cut_right(6.0);
    ui.p.fill(b, 18.0, c.track);
    ui.icon_button(b, g::CLOSE, stop, Act::OffNever).tip = Some(stop.into());
    two(ui, a, &st.clock(minutes(st.now + p.at - now)), &format!("{what} {} kaldı", smooth_core::shutdown::span(p.minutes(now))));
}
/// A time, and below it what it is.
fn two(ui: &Ui, a: Rect, time: &str, said: &str) {
    let a = a.center(a.w, 52.0);
    ui.text(time, rect(a.x, a.y, a.w, 34.0), 26.0, 600, ui.c.text);
    ui.text(said, rect(a.x, a.y + 34.0, a.w, 18.0), 12.5, 400, ui.c.dim);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Notes => st.notes.len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Notes => {
            for n in &st.notes {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
        }
    }
}

fn calendar(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let monday = st.cfg.general.week_starts_monday;
    let today = st.today();
    let mut head = a.cut_top(34.0);
    let step = |n: i64| {
        Act::Day(if st.months {
            st.day.add_months(n as i32 * 12)
        } else if st.month {
            st.day.add_months(n as i32)
        } else {
            st.day.add(n * 7)
        })
    };
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::APPS, "Bütün aylar", Act::Months).role = Role::Toggle(st.months);
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = smooth_core::i18n::month_year(st.day);
    // Forms want the number of the month.
    let number = format!("({}. ay)", st.day.m);
    let (w, more) = (ui.p.measure(&title, 14.0, 600) + 8.0, ui.p.measure(&number, 13.0, 400) + 2.0);
    let mut t = head.cut_left(w + more + 26.0);
    ui.spot(t.inset(-4.0, 3.0), tr("Whole month"), 9.0, Act::Month).role = Role::Toggle(st.month);
    ui.p.icon(if st.month { g::UP } else { g::DOWN }, t.cut_right(20.0), 10.0, c.dim);
    ui.text(&title, t.cut_left(w), 14.0, 600, c.text);
    ui.text(&number, t, 13.0, 400, c.dim);

    if st.months {
        for row in 0..3 {
            for (i, r) in a.cut_top(MONTHS / 3.0).inset(0.0, 2.0).columns(4, 6.0).into_iter().enumerate() {
                let m = row * 4 + i as i32 + 1;
                let d = st.day.add_months(m - st.day.m as i32);
                let on = m == st.day.m as i32;
                ui.p.fill(r, 12.0, if on { c.accent } else { c.card });
                if !on && (d.y, d.m) == (today.y, today.m) {
                    ui.p.stroke(r, 12.0, 1.5, c.accent);
                }
                let name = format!("{} ({m})", capital(smooth_core::i18n::month(m as u8)));
                ui.center(&name, r, 13.0, if on { 600 } else { 400 }, if on { c.on_accent } else { c.text });
                ui.spot(r, &name, 12.0, Act::InMonth(d)).role = Role::Radio(on);
            }
        }
        a.cut_top(8.0);
        return agenda(ui, a);
    }
    let first = if st.month { smooth_core::date::Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(monday);
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    for week in 0..weeks(st) {
        for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if st.month && d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 13.5, 600, col);
            for k in 0..st.agenda(d).len().min(3) {
                let n = st.agenda(d).len().min(3) as f32;
                ui.p.circle(q.cx() + (k as f32 - (n - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
            }
            ui.spot(q, &long_date(d), 12.0, Act::Day(d)).role = Role::Radio(on);
        }
    }
    a.cut_top(8.0);
    agenda(ui, a);
}
/// What is on the chosen day.
fn agenda(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    let rows = agenda_rows(st, ui.ctx);
    for (i, (start, end, title, place, own)) in list.iter().take(rows).enumerate() {
        let mut r = a.cut_top(40.0).inset(0.0, 2.0);
        ui.p.fill(r, 11.0, c.card);
        if let Some(p) = st.payments.iter().find(|p| own.is_none() && !p.paid && p.name == *title && p.is_on(st.day)) {
            let menu = Act::Open(What::Menu(Menu::Payment(p.name.clone(), p.day)));
            let s = ui.spot(r, title, 11.0, menu.clone());
            s.alt = menu;
            s.detail.clone_from(place);
            s.tip = Some("Ertelemek için tıkla".into());
        }
        let all_day = end - start >= 86400 || minutes(*start) == 0 && (own.is_some() || end > start && minutes(*end) == 0);
        let past = if all_day { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(*start), st.h24()) };
        ui.text(&when, r.cut_left(62.0), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if i + 1 == rows && list.len() > rows {
            ui.right(&format!("+{}", list.len() - rows), r.cut_right(34.0).inset(6.0, 0.0), 12.0, 600, c.dim);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}
