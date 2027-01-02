//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, percent, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::{minutes, Date};
use smooth_core::guides::Guide;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 690.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

/// The pages, by what they are about.
const GROUPS: [(&str, &[Page]); 4] = [
    ("Temel", &[Page::General, Page::Look, Page::Bar, Page::Islands, Page::Search, Page::Alerts]),
    ("Paneller", &[Page::Home, Page::Music, Page::Feeds, Page::Ai]),
    ("Bağlantılar", &[Page::Phone, Page::Discord, Page::Lights, Page::Share]),
    ("Yardım", &[Page::Guides, Page::Privacy, Page::About]),
];

pub fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::WINDOW, tr("Bar")),
        Page::Islands => (g::APPS, "Adalar"),
        Page::Search => (g::KEYBOARD, "Başlat ve kısayollar"),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Home => (g::CLOCK, "Saat paneli"),
        Page::Music => (g::NOTE, "Müzik ve sözler"),
        Page::Feeds => (g::SUN, "Hava ve takvim"),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Phone => (g::PHONE, "Telefon"),
        Page::Discord => (g::HEADSET, "Discord"),
        Page::Lights => (g::LAMP, "Işıklar"),
        Page::Share => (g::TODO, "Ortak listeler"),
        Page::Guides => (g::FILE, "Kurulum talimatları"),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

/// What else people may call a page, to find it by.
fn also(p: Page) -> &'static str {
    match p {
        Page::General => "dil language boyut ölçek açılış başlangıç günlük otomatik karşılama selam günaydın iyi akşamlar",
        Page::Look => "tema renk karanlık koyu açık animasyon yazı tipi",
        Page::Bar => "görev çubuğu taskbar gizle ikon simge",
        Page::Islands => "ada saat ses çıkışı kulaklık hoparlör monitör şarj pil halka çubuk dolan simge kronometre zamanlayıcı ekran kartı gpu kurlar dolar altın işlemci bellek",
        Page::Search => "kısayol tuş klavye alt tab windows",
        Page::Alerts => "rahatsız etme sessiz bildirim sesi ses yükseklik saat adası indirme steam qbittorrent torrent",
        Page::Home => "zamanlayıcı odak pano yapılacaklar soru sor yerel asistan yapay zeka sohbet",
        Page::Music => "şarkı spotify aeri apple music lyrics romanization türkçe okunuş karışık çal tekrar döngü shuffle repeat",
        Page::Feeds => "hava durumu şehir takvim ödeme github",
        Page::Ai => "claude codex limit",
        Page::Phone => "iphone kumanda kestirme shortcut anahtar bilgisayarım ışık lamba uyku uyut kapat",
        Page::Discord => "ses kanalı mikrofon yayın oda",
        Page::Share => "eksik yemek alışveriş market liste eşitle senkron bilgisayar kod ev aile",
        Page::Lights => "lamba ampul philips hue govee birleştir grup merge senkron ekran renk ambilight sync geçiş hızlı yumuşak",
        Page::Guides => "yardım kurulum nasıl txt rehber",
        Page::Privacy => "gizlilik internet ağ pano",
        Page::About => "sürüm güncelleme çıkış kapat yeniden başlat restart",
    }
}
/// The settings that are about an island, opened where they are.
pub fn of_island(i: Island) -> Act {
    let (page, part) = match i {
        Island::Pill => (Page::Music, "Şarkı sözleri"),
        Island::Clock => return Act::Open(What::Settings(Page::General)),
        Island::Timer => (Page::Home, tr("Focus")),
        Island::Downloads => (Page::Alerts, tr("Notifications")),
        Island::Apps | Island::Tray => (Page::Bar, tr("Apps")),
        Island::Ai => (Page::Ai, tr("On the bar")),
        Island::Github => (Page::Feeds, "GitHub"),
        Island::Lights => (Page::Lights, "Panelde görünenler"),
        Island::Lists => (Page::Share, "Ortak listeler"),
        Island::Discord => (Page::Discord, "Adada görünenler"),
        Island::Diary => (Page::General, "Günlük"),
        Island::Ask => (Page::Home, "Soru sor"),
        Island::ScreenTime => (Page::Islands, "Takip"),
        Island::Wallpaper => return Act::Open(What::Settings(Page::Look)),
        Island::ShowDesktop => (Page::Bar, tr("Position")),
        Island::Status | Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network | Island::Rates | Island::Battery => (Page::Islands, "Ayrıntılar"),
    };
    Act::Part(page, part.into())
}
/// What a part of a page is kept under.
pub fn part(p: Page, name: &str) -> String {
    format!("{p:?}/{name}")
}
/// Somebody is looking for a setting.
pub fn looks(st: &State) -> bool {
    !st.draft(Field::Settings).trim().is_empty()
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    ui.field(nav.cut_top(34.0), Field::Settings, "Ayarlarda ara", Some(g::SEARCH), 13.0);
    nav.cut_top(4.0);
    let looking = looks(ui.st);
    const HEAD: f32 = 23.0;
    // On a low screen the lines move closer together.
    let line = ((nav.h - HEAD * GROUPS.len() as f32) / Page::ALL.len() as f32).min(32.0);
    for (group, pages) in GROUPS {
        ui.text(group, nav.cut_top(HEAD).inset(11.0, 0.0), 11.0, 600, c.faint);
        for &x in pages {
            let r = nav.cut_top(line).inset(0.0, 1.0);
            let on = x == p && !looking;
            let (gl, name) = page(x);
            if on {
                ui.out.ring = Some((r, 10.0));
            }
            ui.spot(r, name, 10.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
            let mut q = r.inset(11.0, 0.0);
            ui.p.icon(gl, q.cut_left(18.0), 14.0, if on { c.accent } else { c.dim });
            q.cut_left(11.0);
            ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
            if x == Page::About && ui.st.update.newer().is_some() {
                ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
            }
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(if looking { "Bulunan ayarlar" } else { page(p).1 }, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = { 1e5 - List::new(ui, p, rect(0.0, 0.0, a.w, 1e5), true).list() };
    if looking && h == 0.0 {
        return ui.empty(a, g::SEARCH, tr("Nothing found"), ui.st.draft(Field::Settings));
    }
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    List::new(ui, p, a, false).list();
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    page: Page,
    /// Parts so far.
    parts: usize,
    /// The part that is being listed is closed.
    shut: bool,
    /// Only what has these words in it is listed, from all pages.
    seek: String,
    /// The name of the part, and whether it stands above what was found in it.
    part: (String, bool),
}

type Pick<'x> = (&'x str, bool, Change);

impl<'u, 'a, 'p> List<'u, 'a, 'p> {
    fn new(ui: &'u mut Ui<'a, 'p>, page: Page, a: Rect, dry: bool) -> Self {
        let seek = ui.st.draft(Field::Settings).trim().to_string();
        List { ui, a, dry, page, parts: 0, shut: false, seek, part: Default::default() }
    }
    fn list(mut self) -> f32 {
        if self.seek.is_empty() {
            let p = self.page;
            rows(&mut self, p);
            return self.a.h;
        }
        // Whole pages first.
        let named = |p: &Page| smooth_core::search::holds(&format!("{} {}", page(*p).1, also(*p)), &self.seek);
        let named: Vec<Page> = Page::ALL.into_iter().filter(named).collect();
        for p in named {
            self.part = (String::new(), true);
            let seek = std::mem::take(&mut self.seek);
            self.button(page(p).1, "Ayar sayfası", "Sayfayı aç", Act::Open(What::Settings(p)));
            self.seek = seek;
        }
        for p in Page::ALL {
            (self.page, self.part) = (p, Default::default());
            rows(&mut self, p);
        }
        self.a.h
    }
    /// Whether a row is among what is looked for. The first of a part has its name above it, which leads there.
    fn found(&mut self, title: &str, sub: &str) -> bool {
        if self.seek.is_empty() {
            return !self.shut;
        }
        if !smooth_core::search::holds(&format!("{title} {sub} {}", self.part.0), &self.seek) {
            return false;
        }
        if !std::mem::replace(&mut self.part.1, true) {
            self.a.cut_top(6.0);
            let r = self.a.cut_top(28.0);
            if !self.dry {
                let name = page(self.page).1;
                let all = if self.part.0.is_empty() || self.part.0 == name { name.to_string() } else { format!("{name}  ›  {}", self.part.0) };
                let w = self.ui.p.measure(&all, 12.5, 600) + 16.0;
                self.ui.spot(rect(r.x, r.y, w.min(r.w), r.h), &all, 8.0, Act::Part(self.page, self.part.0.clone()));
                self.ui.text(&all, r.inset(8.0, 0.0), 12.5, 600, self.ui.c.dim);
            }
        }
        true
    }
    /// The name of a part. A click opens or closes it; what is in it stands a little further in.
    fn section(&mut self, s: &str) {
        const IN: f32 = 14.0;
        if !self.seek.is_empty() {
            self.part = (s.to_string(), false);
            return;
        }
        if self.parts > 0 {
            (self.a.x, self.a.w) = (self.a.x - IN, self.a.w + IN);
        }
        // The last page has one part only.
        let open = self.ui.st.folds.get(&part(self.page, s)).copied().unwrap_or(self.page == Page::About);
        self.parts += 1;
        self.shut = !open;
        let r = self.a.cut_top(46.0).inset(0.0, 3.0);
        (self.a.x, self.a.w) = (self.a.x + IN, self.a.w - IN);
        if self.dry {
            return;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.track);
        self.ui.spot(r, s, ROW_RADIUS, Act::Fold(self.page, s.to_string(), !open)).detail = if open { "Açık" } else { "Kapalı" }.into();
        let mut q = r.inset(ROW_PAD, 0.0);
        self.ui.p.icon(if open { g::UP } else { g::DOWN }, q.cut_right(16.0), 12.0, c.dim);
        self.ui.text(s, q, 13.5, 600, c.text);
    }
    /// What a page is good for, above everything else on it.
    fn intro(&mut self, s: &str) {
        if !self.seek.is_empty() {
            return;
        }
        self.note(s);
        self.a.cut_top(4.0);
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        if !self.found(title, sub) {
            return None;
        }
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// What the rows below are about, as wide as they are.
    fn tabs(&mut self, items: &[(String, bool, Act)]) {
        if self.shut || !self.seek.is_empty() {
            return;
        }
        let r = self.a.cut_top(44.0).inset(0.0, 3.0);
        if !self.dry {
            self.ui.segments(r, items);
        }
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    /// How to set up what the page is about, in a text file of its own.
    fn guide(&mut self, title: &str, guide: Guide) {
        self.button(title, guide.about(), "Talimatları aç", Act::Guide(guide));
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    /// A room in the panel of lights: whether it is there, and a button that puts it above the others.
    fn room(&mut self, n: usize, card: &smooth_core::config::Card) {
        const TOP: f32 = 92.0;
        let Some(q) = self.row(&card.name, "", 44.0 + 10.0 + TOP) else { return };
        let (id, name) = (card.id.clone(), &card.name);
        let r = rect(q.right() - 52.0, q.cy() - 17.0, 52.0, 34.0);
        let same = id.clone();
        let hide = move |c: &mut Config| c.lights.cards.iter_mut().filter(|c| c.id == same).for_each(|c| c.hidden ^= true);
        self.ui.toggle(r, 4.0, 12.0, !card.hidden, name, Act::Set(Rc::new(hide)));
        if n > 0 {
            let b = rect(r.x - 10.0 - TOP, q.cy() - 16.0, TOP, 32.0);
            self.ui.button(b, None, "En üste al", Kind::Normal, Act::Set(Rc::new(move |c| c.lights.first(&id)))).detail = name.clone();
        }
    }
    /// Something that connects: whether it is on, and when it last did.
    fn link(&mut self, title: &str, sub: &str, on: bool, last: Option<(String, String, bool)>) {
        let Some(q) = self.row(title, sub, 128.0) else { return };
        let (ui, c) = (&self.ui, self.ui.c);
        let r = rect(q.right() - 128.0, q.y, 128.0, q.h);
        let state = if on { ("Açık", c.good) } else { ("Kapalı", c.faint) };
        let Some((time, more, fine)) = last else { return ui.right(state.0, r, 12.5, 600, state.1) };
        ui.right(&time, rect(r.x, r.y + 9.0, r.w, 20.0), 12.5, 600, if on { c.text } else { c.dim });
        ui.right(&more, rect(r.x, r.y + 29.0, r.w, 18.0), 12.0, 400, if fine { c.faint } else { c.warn });
    }
    fn note(&mut self, s: &str) {
        if self.shut || !self.seek.is_empty() {
            return;
        }
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

const ISLANDS: [(&str, &[Island]); 4] = [
    ("Temel", &[Island::Pill, Island::Apps, Island::Status, Island::Clock, Island::Timer, Island::Downloads, Island::Tray, Island::ShowDesktop]),
    ("Günlük kullanım", &[Island::Rates, Island::Battery, Island::Lights, Island::Discord, Island::Diary, Island::Ask, Island::Lists, Island::Wallpaper]),
    ("Takip", &[Island::Ai, Island::Github, Island::ScreenTime]),
    ("Bilgisayarın durumu", &[Island::Cpu, Island::Gpu, Island::Memory, Island::Disk, Island::Network]),
];

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Clock => "Saat ve tarih",
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Timer => "Kronometre ve zamanlayıcı",
        Island::Downloads => "İndirmeler",
        Island::Gpu => "Ekran kartı",
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::Rates => "Kurlar",
        Island::Battery => "Şarj",
        Island::Lights => "Işıklar",
        Island::Discord => "Discord",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::ShowDesktop => tr("Show desktop"),
        Island::Diary => "Günlük",
        Island::Ask => super::bar::ASK,
        Island::Lists => "Ortak listeler",
    }
}

/// Said under the name of an island that goes online or asks something else for more than this computer knows.
fn island_sub(i: Island) -> &'static str {
    match i {
        Island::Pill => "Ortadaki müzik adası. Bildirimler de burada çıkar",
        Island::Downloads => "İndirme başlayınca kısa süre saatin adasında görünür. Kendi adası olsun istersen Bildirimler sayfasından ayır",
        Island::Timer => "Çalışınca müzik adasının yanında kendiliğinden çıkar. Başka yerde istersen seç",
        Island::Clock => "Yalnızca saat ve tarih. Açıkken öbür adadaki saat gizlenir",
        Island::Rates => "Serbest piyasa, TCMB ya da Altınkaynak. Adaya tıklayıp seç",
        Island::Battery => "Kulaklık, fare ve telefon. Aşağıdan saatin yanına da alabilirsin",
        Island::Lights => "Philips Hue ve Govee. Ayarı Işıklar sayfasında",
        Island::Diary => "Yeri \"Genel > Günlük\" altında",
        Island::Lists => "Saati yukarı ya da aşağı çekince gelir. Evdeki eksikler ve yemekler",
        Island::Ask => "Saati yukarı ya da aşağı çekince gelir. Soru, bu bilgisayardaki Yerel Asistan'a gider",
        Island::Discord => "Ses kanalındayken ya da oda düğmesi varsa görünür. Ayarı Discord sayfasında",
        _ => "",
    }
}

/// The players whose songs can have words: the usual ones, those chosen before, and whatever offers something to play now.
fn players(st: &State) -> Vec<(String, String)> {
    use smooth_core::song::{player, AERI, APPLE, BROWSER, SPOTIFY};
    let mut all = [(AERI, "Aeri"), (SPOTIFY, "Spotify"), (APPLE, "Apple Music"), (BROWSER, "Tarayıcı")].map(|(k, n)| (k.to_string(), n.to_string())).to_vec();
    let now = st.players.iter().map(|p| p.app.as_str()).chain(st.track.as_ref().map(|t| t.app.as_str()));
    let named = now.map(|a| (player(a), st.app_name(a)));
    for (key, name) in named.chain(st.cfg.lyrics.apps.iter().map(|k| (player(k), smooth_core::i18n::capital(k)))) {
        if !key.is_empty() && !all.iter().any(|x| x.0 == key) {
            all.push((key, name));
        }
    }
    all
}

/// The button for the diaries, and where it stands.
fn diary(l: &mut List) {
    let st = l.ui.st;
    l.section("Günlük");
    let shown = st.shows(Island::Diary);
    let (screens, chosen): (Vec<Screen>, _) = (st.displays.iter().map(|s| s.1).collect(), st.chosen_screen());
    let turn = move |c: &mut Config| {
        if shown {
            screens.iter().for_each(|s| c.bar.put(*s, Island::Diary, Seated::Off));
        } else {
            c.bar.put(chosen, Island::Diary, Seated::Left);
        }
    };
    l.switch("Günlük", "Yuvarlak + düğmesi. Yazdıkların yalnızca bu bilgisayarda durur", shown, Act::Set(Rc::new(turn)));
    if shown {
        let corner = st.cfg.diary.corner;
        l.choose(
            "Düğmenin yeri",
            "Köşedeyken üstüne pencere gelince çekilir",
            &[("Sol üst köşe".into(), corner, Act::Set(Rc::new(|c| c.diary.corner = true))), ("Çubukta".into(), !corner, Act::Set(Rc::new(|c| c.diary.corner = false)))],
        );
        l.button("Günlükler", "Çalışırken Win tuşuna basıp \"günlük\" yazarak da açılır", "Aç", Act::Open(What::Diary));
    }
}

/// Lists the computers of the home have in common.
fn share(l: &mut List) {
    let st = l.ui.st;
    let (cfg, s) = (&st.cfg.share, &st.share);
    l.intro("Evdeki bilgisayarlar aynı iki listeyi görür: eksikler ve yemekler. Onayla'ya basınca yazdıkların birlikte öbür bilgisayarlara gider. Hesap gerekmez, internete çıkılmaz.");
    l.section("Ortak listeler");
    let (on, shown) = (cfg.on, st.shows(Island::Lists));
    let (screens, chosen): (Vec<Screen>, _) = (st.displays.iter().map(|s| s.1).collect(), st.chosen_screen());
    let turn = move |c: &mut Config| {
        c.share.on = !on;
        if on {
            screens.iter().for_each(|s| c.bar.put(*s, Island::Lists, Seated::Off));
        } else if !shown {
            c.bar.put(chosen, Island::Lists, Seated::Middle);
        }
    };
    l.switch("Ortak listeler", "Saatin adasına gelir. Öbür ekran için: Adalar", on, Act::Set(Rc::new(turn)));
    if !on {
        l.note("Kapalıyken hiçbir şey dinlenmez. İlk açışta Windows güvenlik duvarı sorarsa özel ağlar için izin ver, yoksa öbür bilgisayarlar ulaşamaz.");
        return;
    }
    l.field("Adın", "Bir şey ekleyince öbür bilgisayarlarda bu yazar", Field::ShareName, &st.user);
    l.toggle("Saatin yerinde", "Saati yukarı ya da aşağı çekince gelir. Kapalıyken kendi adası olur", cfg.with_clock, |c| c.share.with_clock ^= true);
    l.toggle("Ekleyince haber ver", "20 dakikada en çok bir bildirim. Arada eklenenler bir sonrakinde toplanır", cfg.news, |c| c.share.news ^= true);
    l.section("Bilgisayarlar");
    match &s.code {
        Some(code) => {
            let said = if s.said.is_empty() { "Öbür bilgisayarda bu sayfadaki Kodu gir'e yaz. 10 dakika geçerli" } else { s.said };
            l.button(&format!("{} {}", &code[..3], &code[3..]), said, "Vazgeç", Act::SharePair(false));
        }
        None => l.button("Bilgisayar ekle", "Burada 6 haneli bir kod çıkar, öbür bilgisayara yazarsın", "Kod göster", Act::SharePair(true)),
    }
    if s.code.is_none() {
        l.field("Kodu gir", "Öbür bilgisayarda çıkan 6 hane", Field::ShareCode, "123 456");
        let (title, said) = match (s.joining, s.said) {
            (true, _) => ("Bağlanıyor", "Öbür bilgisayar aranıyor"),
            (_, "") => ("Kodla bağlan", "İki bilgisayar da aynı ev ağında olmalı"),
            (_, why) => ("Bağlanmadı", why),
        };
        l.button(title, said, "Bağlan", Act::Submit(Field::ShareCode));
    }
    for m in &s.kept.mates {
        l.row(&m.name, &format!("Son görülme: {}", super::home::ago(st, m.at / 1000)), 0.0);
    }
    if s.kept.key.is_some() && !s.kept.mates.is_empty() {
        l.button("Bu bilgisayarı ayır", "Listeler burada kalır ama artık eşitlenmez", "Ayır", Act::ShareLeave);
    }
    l.note("Yalnızca ev ağında çalışır ve şifrelidir. Kodu bilmeyen bilgisayar listeleri göremez; eşleşen bilgisayar da listelerden başka bir şeye ulaşamaz. Birini tümüyle çıkarmak için ondan ayrıl ya da hepsini ayırıp yeniden eşleştir.");
}
/// Questions for the assistant on this computer.
fn ask(l: &mut List) {
    let st = l.ui.st;
    l.section("Soru sor");
    let shown = st.shows(Island::Ask);
    let (screens, chosen): (Vec<Screen>, _) = (st.displays.iter().map(|s| s.1).collect(), st.chosen_screen());
    let turn = move |c: &mut Config| {
        if shown {
            screens.iter().for_each(|s| c.bar.put(*s, Island::Ask, Seated::Off));
        } else {
            c.bar.put(chosen, Island::Ask, Seated::Middle);
        }
    };
    l.switch("Soru sor", "Yazdığın soru bu bilgisayardaki Yerel Asistan'da açılır. Öbür ekran için: Adalar", shown, Act::Set(Rc::new(turn)));
    if shown {
        l.toggle("Saatin yerinde", "Saati yukarı ya da aşağı çekince gelir. Kapalıyken kendi adası olur", st.cfg.ask.with_clock, |c| c.ask.with_clock ^= true);
        l.field("Programın yeri", "Boşsa masaüstündeki \"Yerel Asistan\" kısayolu", Field::AskProgram, "C:\\...\\Yerel Asistan.lnk");
        l.note("Soru internete gitmez ve Smooth'ta saklanmaz.");
    }
}

/// The page that an iPhone opens as a remote.
fn remote(l: &mut List) {
    let st = l.ui.st;
    let (cfg, r) = (&st.cfg.remote, &st.remote);
    l.section("Kumanda sayfası");
    l.toggle("Kumanda sayfası", "Kapak, ses, sözler ve sıradakiler telefonunda. Yalnızca ev ağında", cfg.on, |c| c.remote.on ^= true);
    if !cfg.on {
        l.note("Kapalıyken hiçbir şey dinlenmez.");
        return;
    }
    if !r.said.is_empty() {
        l.row("Kumanda kapalı", r.said, 0.0);
    }
    match &r.code {
        Some((code, setup)) => {
            l.row(setup, "1. Telefonda Safari'yi aç, bunu başındaki http:// ile yaz ve adımları izle", 0.0);
            l.button(code, "2. Kumanda açılınca bu kodu yaz. 10 dakika ve tek telefon için geçerli", "Vazgeç", Act::PhoneCancel);
            l.note(&format!("Telefonda sertifikanın ayrıntısında SHA-256 olarak aynısı yazmalı: {}", r.print));
        }
        None if r.paired => l.button("Telefon eşleşti", "Yeni telefon eşleşince eskisi çıkar", "Başka telefon eşleştir", Act::PhonePair),
        None => l.button("Telefonu eşleştir", "Bir kez yapılır, yaklaşık 5 dakika sürer", "Eşleştir", Act::PhonePair),
    }
    if let Some(a) = r.address.as_ref().filter(|_| r.paired) {
        l.row(a, "Kumandanın adresi", 0.0);
    }
    if r.paired {
        l.button("Telefonu çıkar", "Telefon hemen kumanda edemez olur. Yeniden kullanmak için baştan eşleştirirsin", "Çıkar", Act::PhoneForget);
    }
    l.toggle("Son çaldıkların görünsün", "Telefonda, Smooth açıldığından beri Aeri'de çalan şarkılar", cfg.recent, |c| c.remote.recent ^= true);
    l.toggle("Tekrar dinle görünsün", "Telefonda, YouTube Music'in sana önerdiği şarkılar. Aeri'nin ana sayfasından okunur", cfg.again, |c| c.remote.again ^= true);
    l.toggle("Tarayıcıdaki medya da", "Kumanda sayfasında YouTube gibi sekmeler de görünür. Kestirmeler tarayıcıya yine dokunmaz", cfg.browsers, |c| c.remote.browsers ^= true);
    l.toggle("Ses çıkışını telefondan seç", "Telefon cihazların adını görür. Listesi Adalar > Ayrıntılar'da", cfg.outputs, |c| c.remote.outputs ^= true);
    l.toggle("Işıkları telefondan aç kapat", "Bilgisayarım sekmesinde. Sıran, gizlediklerin ve birleştirdiklerin aynıdır", cfg.lights, |c| c.remote.lights ^= true);
    l.toggle("Bilgisayarı telefondan uyut", "Dokununca süre seçersin, basılı tutunca 1 dakika sayar. Telefondan uyandırılamaz", cfg.sleep, |c| c.remote.sleep ^= true);
    l.toggle("Bilgisayarı telefondan kapat", "Dokununca süre seçersin, basılı tutunca 1 dakika sayar. Kaydetmediğin iş kaybolabilir", cfg.off, |c| c.remote.off ^= true);
    l.note("Bağlantı şifrelidir. Telefon çalan medyayı yönetir; ses çıkışını, ışıkları, uykuyu ve kapatmayı yalnızca burada izin verdiysen. Kilidi açık telefonunu eline alan ve ev ağında olan biri de bunları yapabilir. Telefon dosyalarına, programlarına ve Discord'a ulaşamaz, bilgisayar kilitliyken hiçbir şey yapmaz.");
}
/// What the sound comes out of, on the island of the clock and status.
fn outputs(l: &mut List) {
    let st = l.ui.st;
    let bar = &st.cfg.bar;
    l.toggle("Ses çıkışı adada", "Simge kulaklığı ya da monitörü gösterir, yukarı aşağı çekince değişir", bar.outputs, |c| c.bar.outputs ^= true);
    if bar.outputs || st.cfg.remote.outputs {
        l.note("Aralarında geçilecek cihazlar. Kapattıkların atlanır:");
        for d in st.sound.devices.iter().take(24) {
            let (on, id) = (!bar.outputs_out.contains(&d.id), d.id.clone());
            l.switch(smooth_core::outputs::name(&d.name), "", on, Act::Set(Rc::new(move |c| c.bar.offer_output(&id, !on))));
        }
    }
}
/// What an iPhone may do here, and what lets it in.
fn phone(l: &mut List) {
    let st = l.ui.st;
    let (cfg, p) = (&st.cfg.door, &st.phone);
    l.intro("Telefonun bilgisayarın kumandası olur. Yerinden kalkmadan şarkıyı durdurur, geçer, sesi kısarsın; telefonda bulduğun şarkıyı bilgisayarda çalarsın. Düğmeleri Denetim Merkezi'ne ya da ana ekrana koyabilirsin. Yalnızca iPhone'da ve ev ağında çalışır, hesap ya da ek uygulama gerekmez.");
    remote(l);
    l.section("Kestirmeler");
    l.toggle("Kestirmelerle kumanda", "Ev ağındaki telefonun müziği ve sesi yönetir", cfg.on, |c| c.door.on ^= true);
    if !cfg.on {
        l.guide("Nasıl kurulur?", Guide::Phone);
        l.note("Kapalıyken hiçbir şey dinlenmez. İlk açışta Windows güvenlik duvarı sorarsa izin ver, yoksa telefon ulaşamaz.");
        return;
    }
    l.guide("Nasıl kurulur?", Guide::Phone);
    l.section("Telefona yazılacaklar");
    match p.at {
        Some(at) => drop(l.row(&format!("http://{at}/v1"), "Kestirmeye yazılacak adres", 0.0)),
        None => drop(l.row("Kapalı", p.said, 0.0)),
    }
    match &p.key {
        Some(k) => l.button(k, "Telefona aynen, küçük harfle ve çizgileriyle yaz", "Gizle", Act::DoorKey(false)),
        None => l.button("Anahtar", "Bu bilgisayarda şifreli durur, ağa gönderilmez", "Göster", Act::DoorKey(true)),
    }
    l.button("Anahtarı kopyala", "Kopyalama geçmişine yazılmaz", "Kopyala", Act::DoorCopy);
    l.button("Yeni anahtar", "Eskisi hemen geçersiz olur, telefona yenisini yazman gerekir", "Değiştir", Act::DoorNew);
    l.section("Son istekler");
    if p.last.is_empty() {
        l.row("Henüz istek gelmedi", "", 0.0);
    }
    for (at, what, ok) in &p.last {
        l.row(what, &format!("{} · {}", st.clock(minutes(smooth_platform::util::to_local(*at))), if *ok { "yapıldı" } else { "yapılmadı" }), 0.0);
    }
    l.note("Yalnızca ev ağından ve anahtarı bilen istekler çalışır; bilgisayar kilitliyken hiçbiri. Anahtarı paylaşma, modemde port açma.");
}

/// The voice channel at Discord: the island, what lets us in, and what is said there.
fn discord(l: &mut List) {
    use smooth_core::discord::Status;
    let st = l.ui.st;
    let (cfg, v) = (&st.cfg.discord, &st.voice);
    l.intro("Ses kanalındayken odada kimlerin olduğunu ve kimin konuştuğunu çubukta görürsün. Discord'u açmadan mikrofonunu kapatır, tek tıkla odaya girersin.");
    l.section("Kurulum");
    l.guide("Nasıl kurulur?", Guide::Discord);
    let shown = st.shows(Island::Discord);
    let (screens, chosen): (Vec<Screen>, _) = (st.displays.iter().map(|s| s.1).collect(), st.chosen_screen());
    let turn = move |c: &mut Config| {
        if shown {
            screens.iter().for_each(|s| c.bar.put(*s, Island::Discord, Seated::Off));
        } else {
            c.bar.put(chosen, Island::Discord, Seated::Middle);
        }
    };
    l.switch("Ses kanalı adası", "Ses kanalındayken sunucuyu, odayı ve mikrofonu gösterir", shown, Act::Set(Rc::new(turn)));
    l.field("Uygulama kimliği (Client ID)", "Nereden alınacağı talimatlarda yazar", Field::Discord, "192741864418312192");
    let (title, said) = match v.status {
        _ if v.odd_id => ("Kimlik yanlış", "17-20 haneli bir sayı olmalı. Client Secret'ı buraya yazma"),
        _ if cfg.client_id.is_empty() => ("Ayarlanmadı", "Önce uygulama kimliğini yaz"),
        Some(Status::Closed) if !v.saved => (Status::Closed.title(), "Discord'u aç, sonra yeniden Yetkilendir'e bas"),
        Some(s) => (s.title(), s.said()),
        None if v.saved => ("Yetki var", "Ada açılınca bağlanır"),
        None => (Status::NoAccess.title(), Status::NoAccess.said()),
    };
    let said = if v.said.is_empty() { said } else { v.said };
    match v.status {
        _ if cfg.client_id.is_empty() || v.odd_id => drop(l.row(title, said, 0.0)),
        Some(Status::Asking) => l.button(title, said, "Yeniden sor", Act::DiscordAsk),
        Some(Status::Linked | Status::Linking) => drop(l.row(title, said, 0.0)),
        Some(Status::Closed) | None if v.saved => drop(l.row(title, said, 0.0)),
        _ => l.button(title, said, "Yetkilendir", Act::DiscordAsk),
    }
    if v.saved {
        l.button("Saklı yetki", "Bu bilgisayarda şifreli durur", "Yetkiyi sil", Act::DiscordForget);
    }
    // The rest has nothing to act on yet.
    if cfg.client_id.is_empty() {
        return;
    }
    l.section("Adada görünenler");
    l.toggle("Kanaldakileri göster", "Sen ve üç kişi. Konuşanda yeşil nokta, sesi kapalı olanda simge", cfg.people, |c| c.discord.people ^= true);
    l.toggle("Yayın durumum", "Ekran paylaşırken adada işaret, sağ tık menüsünde başlat ve durdur", cfg.stream, |c| c.discord.stream ^= true);
    if cfg.stream && v.saved && !v.may_stream && v.status != Some(Status::Asking) {
        l.button("Yayın izni", "Discord'un bunun için bir kez daha onaylaman gerekir", "İzin iste", Act::DiscordAsk);
    }
    if cfg.stream {
        l.note("Yalnızca senin yayının görünür. Discord bunu resmi olarak belgelemez, bir güncellemeyle bozulabilir.");
    }
    l.section(tr("Notifications"));
    l.toggle("Katılanları bildir", "", cfg.joins, |c| c.discord.joins ^= true);
    l.toggle("Ayrılanları bildir", "", cfg.leaves, |c| c.discord.leaves ^= true);
    l.toggle("Kendi katılışımı bildir", "", cfg.own, |c| c.discord.own ^= true);
    l.pick("Bildirim süresi", "", picks!(cfg.seconds, discord.seconds; "2 sn" => 2, "4 sn" => 4, "6 sn" => 6, "10 sn" => 10));
    l.section("Odaya katılma düğmeleri");
    // Those chosen from another server come first, and stay until they are switched off.
    let gone = cfg.rooms.iter().filter(|d| !v.doors.iter().any(|x| x.is(d)));
    let doors: Vec<_> = gone.chain(&v.doors).cloned().collect();
    if doors.is_empty() {
        l.row("Henüz oda yok", "Bir ses kanalına gir, o sunucunun odaları burada çıkar", 0.0);
    } else {
        l.note("En çok 8 oda. Hiçbir ses kanalında değilken adada görünür, tıklayınca girersin.");
        for d in doors {
            let on = cfg.rooms.iter().any(|x| x.is(&d));
            let name = d.name.clone();
            let turn = move |c: &mut Config| {
                if on {
                    c.discord.rooms.retain(|x| !x.is(&d));
                } else if c.discord.rooms.len() < smooth_core::discord::Door::MOST {
                    c.discord.rooms.push(d.clone());
                }
            };
            l.switch(&name, "Adada katılma düğmesi", on, Act::Set(Rc::new(turn)));
        }
    }
    l.note("Mikrofonu buradan kapattıysan, Smooth kapanınca Discord'da açığa dönebilir.");
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.toggle("Açılışta karşıla", "Oturum açınca, uykudan ya da yarım saatlik aradan dönünce adada bir selam", cfg.general.greets, |c| c.general.greets ^= true);
            diary(l);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            l.pick(
                tr("Hide by itself"),
                tr("Touch the screen edge to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.section(tr("Apps"));
            l.toggle("Simgelerde sayı ve ilerleme", "Okunmamış mesajlar, süren kopyalama ve indirmeler", cfg.bar.badges, |c| c.bar.badges ^= true);
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            l.toggle("Menüde son açılan dosyalar", "Uygulamaya sağ tıklayınca dosya adları da görünür", cfg.bar.menu_recent, |c| c.bar.menu_recent ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Islands => {
            l.note(tr("Drag islands along the bar to arrange them."));
            // One bar needs no choice of screens.
            let screen = st.chosen_screen();
            if st.displays.len() > 1 {
                let all: Vec<_> = st.displays.iter().map(|s| s.1.number).collect();
                for line in all.chunks(4) {
                    let items: Vec<_> = line.iter().map(|n| (crate::views::screen_name(st, *n), *n == screen.number, Act::Screen(*n))).collect();
                    l.tabs(&items);
                }
                l.button(screen.key, "Ayarlar bu monitöre bağlı, numarası değişse de onunla kalır", "Tanıt", Act::Numbers);
            }
            for (group, islands) in ISLANDS {
                l.section(group);
                for i in islands.iter().copied() {
                    let now = cfg.bar.seat(screen, i);
                    let items = [("Kapalı", Seated::Off), ("Sol", Seated::Left), ("Orta", Seated::Middle), ("Sağ", Seated::Right)];
                    let items = items.map(|(name, to)| (name.to_string(), now == to, Act::Set(Rc::new(move |c: &mut Config| c.bar.put(screen, i, to)))));
                    l.choose(island_name(i), island_sub(i), &items);
                }
            }
            l.section("Ayrıntılar");
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            l.pick(
                "Saatin yanında şarj",
                "Kulaklık, fare ve telefon için",
                picks!(cfg.bar.batteries, bar.batteries; "Kapalı" => Beside::Off, "Çubuk" => Beside::Lines, "Dolan" => Beside::Fill, "Halka" => Beside::Rings, "Pil" => Beside::Cells),
            );
            outputs(l);
            if st.shows(Island::Gpu) {
                l.pick("Ekran kartı adasında", "", picks!(cfg.bar.gpu, bar.gpu; "Yük" => GpuShows::Load, "Bellek" => GpuShows::Memory, "Sıcaklık" => GpuShows::Temperature));
            }
            if st.shows(Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
        }
        Page::Home => {
            l.section("Saate basınca açılan panel");
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
            ask(l);
        }
        Page::Music => {
            l.guide("Sözler, okunuş ve müzik adası", Guide::Music);
            l.section("Şarkı sözleri");
            l.toggle("Çalan şarkının sözlerini göster", "Şarkının adı Unison'a, onda yoksa LRCLIB'e sorulur", cfg.lyrics.on, |c| c.lyrics.on ^= true);
            if cfg.lyrics.on {
                l.toggle("Yabancı alfabelerin Türkçe okunuşu yazılsın", "Yunan, Kiril ve Kore alfabesi. Adada okunuşu, panelde sözün altında", cfg.lyrics.sounds, |c| {
                    c.lyrics.sounds ^= true
                });
                l.toggle("Söylenen satır çubukta da görünsün", "Şarkı çalarken, ortadaki adada", cfg.lyrics.pill, |c| c.lyrics.pill ^= true);
                for (key, name) in players(st) {
                    let on = cfg.lyrics.chosen(&key);
                    let about =
                        if key == smooth_core::song::BROWSER { "Chrome, Edge, Firefox, Brave, Opera, Opera GX… 15 dakikadan kısa her video sorulur" } else { "Bu uygulamada çalanlar için" };
                    l.switch(&name, about, on, Act::Set(Rc::new(move |c| c.lyrics.choose(&key, !on))));
                }
                l.note("Başka bir uygulama, içinde bir şey çalarken bu listeye gelir. Sözler bu bilgisayarda saklanır, aynı şarkı bir daha sorulmaz.");
            }
            l.section("Müzik adası");
            l.toggle("Karışık çal ve tekrar düğmeleri", "Çubuktaki müzik adasında, şarkı değiştirme düğmelerinin iki yanında", cfg.home.mixes, |c| c.home.mixes ^= true);
            l.section("Aeri");
            l.toggle("Aeri bağlantısı", "Oynatıcıda beğeni düğmesi ve Aeri'nin kendi sesi", cfg.home.aeri, |c| c.home.aeri ^= true);
            if cfg.home.aeri {
                l.toggle("Sıradakilerin kapaklarını indir", "Aeri'de henüz görünmemiş olanları, küçük boy, Google'ın resim sunucusundan. En çok 200 MB yer tutar", cfg.home.covers, |c| {
                    c.home.covers ^= true
                });
            }
            l.note("Aeri'de Ayarlar > Connections > Stream Deck açık olmalı. Açıkken bu bilgisayardaki her program Aeri'yi yönetebilir.");
            l.section("Uygulama önizlemesi");
            l.toggle("Pencere önizlemesinde müzik tuşları", "Çubuktaki uygulamanın üstünde beklerken", cfg.home.media, |c| c.home.media ^= true);
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle("Ekran paylaşırken sus", "Yayında, kayıtta ya da projektörde hapta yazı çıkmaz, hepsi ana panelde bekler", cfg.alerts.quiet_shared, |c| c.alerts.quiet_shared ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.toggle(
                "Saatin adasında göster",
                "Ada mesaj sığacak kadar genişler, müzik adası rahat kalır. Kapalıyken ya da saatsiz bir ekran varsa müzik adasında çıkar",
                cfg.alerts.with_clock,
                |c| c.alerts.with_clock ^= true,
            );
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle("Bildirim sesi", "Kısa ve yumuşak iki nota. Rahatsız etme açıkken ve ekran paylaşırken çalmaz", cfg.alerts.sound, |c| c.alerts.sound ^= true);
            if cfg.alerts.sound {
                if let Some(q) = l.row("Sesin yüksekliği", "Kaydırırken çalar", 300.0) {
                    let level = cfg.alerts.sound_level;
                    l.ui.slider(rect(q.right() - 290.0, q.cy() - 14.0, 160.0, 28.0), level, None, "Bildirim sesinin yüksekliği", Slide::Chime);
                    let color = l.ui.c.text;
                    l.ui.right(&percent(level), rect(q.right() - 126.0, q.y, 46.0, q.h), 12.5, 400, color);
                    l.ui.button(rect(q.right() - 68.0, q.cy() - 15.0, 68.0, 30.0), None, "Dinle", Kind::Normal, Act::Chime);
                }
                l.note("Programlar kendi sesini de çalıyorsa iki ses duyarsın. Windows'unkini kapatmak için: Windows Ayarları > Sistem > Bildirimler > Bildirimlerin ses çalmasına izin ver.");
            }
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle("İndirme adası", "Tarayıcı, Steam ve qBittorrent indirmeleri. Hangi ekranda duracağı Adalar'da seçilir", cfg.alerts.downloads, |c| c.alerts.downloads ^= true);
            if cfg.alerts.downloads {
                l.toggle("İndirmeler saatin yerinde", "Başlayınca birkaç saniye görünür. Yukarı ya da aşağı çekince öne gelir", cfg.alerts.downloads_with_clock, |c| {
                    c.alerts.downloads_with_clock ^= true
                });
                l.note("Torrentleri adadan durdurmak istersen: qBittorrent > Web Arayüzü'nü aç, IP adresini 127.0.0.1 yap, UPnP'yi kapat, bir kullanıcı adı ile parola belirle ve API anahtarı oluştur. Kimlik doğrulamasını kapatma. Başka türlü açıksa Smooth onu kullanmaz.");
            }
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.toggle("Düşük pil", "Şarj adası çubuktayken, cihaz başına bir kez", cfg.alerts.battery, |c| c.alerts.battery ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits"));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let main = st.main_screen();
            let on = cfg.bar.seat(main, Island::Ai) != Seated::Off;
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| c.bar.put(main, Island::Ai, if on { Seated::Off } else { Seated::Middle }))));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.guide("Takvim ve ödemeler nasıl eklenir?", Guide::Feeds);
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section("Ödemeler");
            let said = match st.payments_said {
                "" if cfg.feeds.payments.is_empty() => "Excel dosyasının tam yolu. İlk sayfada Ödeme, Tarih, Durum sütunları olmalı".to_string(),
                "" => format!("{} ödeme takvimde, {} tanesi ödenmedi", st.payments.len(), st.payments.iter().filter(|p| !p.paid).count()),
                e => e.to_string(),
            };
            l.field("Ödeme tablosu", &said, Field::Payments, "C:\\...\\Ödemeler.xlsx");
            if !cfg.feeds.payments.is_empty() && st.payments_said.is_empty() {
                l.button("Tabloyu aç", "Excel'de Ödendi yapıp kaydedince hatırlatma da biter", "Aç", Act::Url(cfg.feeds.payments.clone()));
            }
            if !cfg.feeds.payments.is_empty() {
                l.button("Hatırlatma nasıl görünür", "Bildirim çıkar, saatin yanındaki işaret yanıp söner. Ses yok", "Dene", Act::PaymentsTry);
            }
            l.section("GitHub");
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Phone => phone(l),
        Page::Discord => discord(l),
        Page::Share => share(l),
        Page::Lights => {
            l.intro("Odandaki ışıkları telefona uzanmadan çubuktan açar, kapatır, kısar ve rengini değiştirirsin.");
            l.guide("Nasıl kurulur?", Guide::Lights);
            l.section("Philips Hue");
            l.field("Köprünün IP adresi", "Hue uygulamasında, köprünün ayarlarında yazar", Field::Hue, "192.168.1.20");
            let k = &st.lamps;
            if k.pairing {
                l.row("Köprünün üstündeki düğmeye bas", "30 saniye boyunca deneniyor…", 0.0);
            } else if k.paired {
                l.button("Eşleşti", if k.said.is_empty() { "Işıklar adasını Adalar sayfasından ekleyebilirsin" } else { k.said }, "Bağlantıyı kaldır", Act::HueForget);
            } else {
                l.button("Eşleşmedi", if k.said.is_empty() { "Önce Eşleştir'e, sonra köprünün düğmesine bas" } else { k.said }, "Eşleştir", Act::HuePair);
            }
            l.section("Govee");
            l.toggle("Govee ışıkları", "Govee Home'da LAN Control açık olmalı", cfg.govee.on, |c| c.govee.on ^= true);
            let odd = st.lamps.govee_odd;
            l.field("Işıkların IP adresleri", if odd { "Böyle olmalı: 192.168.1.23, 192.168.1.24" } else { "Boş kalabilir. Işık bulunamazsa yaz, virgülle ayır" }, Field::Govee, "192.168.1.23");
            l.note("İnternete çıkılmaz. Govee'nin yerel bağlantısı şifresizdir: ağdaki her cihaz bu ışıkları yönetebilir.");
            l.section("Ekranla senkron");
            l.row("Işıklar ekrandaki renklere uyar", "Işıklar panelindeki Senkronu başlat ile. Karttaki küçük lamba hangi ışıklar olduğunu seçer", 0.0);
            l.pick("Hangi ekran", "Değişiklik senkronu yeniden başlatınca geçerli olur", picks!(cfg.lights.screen, lights.screen; "Ana ekran" => LitBy::Main, "Öbür ekran" => LitBy::Other));
            l.pick("Geçiş", "Film yumuşak, oyun hızlı. Senkronu yeniden başlat", picks!(cfg.lights.pace, lights.pace; "Yumuşak" => Pace::Soft, "Dengeli" => Pace::Even, "Hızlı" => Pace::Quick));
            if cfg.govee.on {
                l.pick(
                    "İki çubuklu Govee",
                    "H6056, H6046, H6047, H6048. Ters: yerleri değişir",
                    picks!(cfg.govee.bars, govee.bars; "Tek renk" => Bars::One, "Sağ sol" => Bars::Sides, "Ters" => Bars::Swapped),
                );
                if cfg.govee.bars != Bars::One {
                    l.pick(
                        "Çubuktaki renk sayısı",
                        "Üst üste ayrı renkler. Bir yer yanmazsa başka sayı dene",
                        picks!(cfg.govee.stages, govee.stages; "Tek" => Stages::One, "3" => Stages::Three, "5" => Stages::Five, "6" => Stages::Six, "10" => Stages::Ten),
                    );
                    if cfg.govee.stages != Stages::One {
                        l.toggle("Alt üst ters", "Ekranın üstü çubuğun altında görünüyorsa aç", cfg.govee.flipped, |c| c.govee.flipped ^= true);
                    }
                }
            }
            l.note("Hue en hızlı eğlence alanıyla uyar: Hue uygulamasında bir alan olsun, köprüyü 2.0'dan önce eşleştirdiysen bağlantıyı kaldırıp yeniden eşleştir. Yoksa senkron yine çalışır, daha yavaş.");
            l.note("Ekranın görüntüsü bu bilgisayardan çıkmaz ve saklanmaz. Işıklara yalnızca renk ve parlaklık gider.");
            l.section("Birleştirilmiş ışıklar");
            l.row("Farklı marka ışıkları birleştir", "Işıklar panelinin altındaki düğmeden ışıkları seç, bir ad ver", 0.0);
            for m in &cfg.lights.merged {
                let id = m.id.clone();
                l.button(&m.name, &format!("{} ışık birlikte", m.of.len()), "Ayır", Act::LightSplit(id));
            }
            l.section("Panelde görünenler");
            if cfg.lights.cards.is_empty() {
                l.note("Işıklar panelini bir kez aç, bulunan odalar burada sıralanır.");
            }
            // Those that are all in one the user put together are not in the panel.
            let shown = |c: &&smooth_core::config::Card| !cfg.lights.merged.iter().any(|m| m.whole.contains(&c.id));
            for (n, card) in cfg.lights.cards.iter().filter(shown).enumerate() {
                l.room(n, card);
            }
        }
        Page::Guides => {
            l.note("Her biri ayrı bir metin dosyasıdır, bu bilgisayarda durur ve Not Defteri'nde açılır.");
            for g in Guide::ALL {
                l.guide(g.title(), g);
            }
            let folder = smooth_platform::util::data_dir().join(smooth_core::guides::FOLDER);
            l.button("Hepsinin olduğu klasör", "", tr("Open folder"), Act::Url(folder.to_string_lossy().into_owned()));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("Login codes are forgotten when Smooth closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.toggle("Anahtarları atla", "Erişim anahtarına ya da şifreye benzeyen yazı listeye girmez", cfg.feeds.skip_secrets, |c| c.feeds.skip_secrets ^= true);
            l.section(tr("What goes online"));
            traffic(l);
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Smooth {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button("Smooth'u yeniden başlat", "Kapanıp hemen geri açılır. Süren zamanlayıcı devam eder", "Yeniden başlat", Act::Restart);
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Everything that Smooth connects to, with the last time it did.
fn traffic(l: &mut List) {
    use smooth_core::traffic::{home, online, Shown};
    let st = l.ui.st;
    let on = |i| st.shows(i);
    let shown = Shown { rates: on(Island::Rates), limits: on(Island::Ai), battery: on(Island::Battery), lights: on(Island::Lights), discord: on(Island::Discord) };
    l.note("Yalnızca açtıkların bağlanır. Saatler Smooth'un gerçekten yaptığı bağlantılardır, son açılıştan beri tutulur ve diske yazılmaz.");
    for r in online(&st.cfg, shown, &st.asked_online) {
        let last = r.last.as_ref().map(|s| {
            let at = smooth_platform::util::to_local(s.at);
            let day = Date::of(at);
            let time = st.clock(minutes(at));
            let time = if day == st.today() { time } else { format!("{} {time}", smooth_core::i18n::short_date(day)) };
            (
                time,
                if !r.on {
                    format!("kapalı · {} kez", s.times)
                } else if s.answered {
                    format!("{} kez", s.times)
                } else {
                    "yanıt gelmedi".into()
                },
                s.answered,
            )
        });
        l.link(r.name, &format!("{} · {}", r.to, r.often), r.on, last);
    }
    l.section("Evden dışarı çıkmayanlar");
    for r in home(&st.cfg, shown) {
        l.link(r.name, &format!("{} · {}", r.to, r.often), r.on, None);
    }
    l.section("Ne gönderilir");
    l.note("Hava durumu: şehrin konumu. Kurlar: hiçbir şey. GitHub: yazdığın kullanıcı adı. Takvimler: yalnızca eklediğin adres.");
    l.note("Şarkı sözleri: çalan şarkının adı, sanatçısı ve süresi, yalnızca seçtiğin uygulamalar için. Tarayıcı seçiliyse 15 dakikaya kadar her video sorulur.");
    l.note("Discord: yalnızca verdiğin izin yenilenir. Yeni sürüm: Smooth'un sürüm numarası. Bağlandığın her site ayrıca IP adresini görür.");
    l.note("Web aramaları tarayıcında açılır, bu listede yer almaz. Diğer programların bağlantıları da burada görünmez.");
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Whatever is in no group could not be found by anybody.
    #[test]
    fn every_page_and_island_is_in_one_group() {
        let pages: Vec<Page> = GROUPS.iter().flat_map(|x| x.1).copied().collect();
        assert_eq!(pages.len(), Page::ALL.len());
        assert!(Page::ALL.iter().all(|p| pages.contains(p)));
        let islands: Vec<Island> = ISLANDS.iter().flat_map(|x| x.1).copied().collect();
        assert_eq!(islands.len(), Island::ALL.len());
        assert!(Island::ALL.iter().all(|i| islands.contains(i)));
    }
    /// The guides send people to pages by their names.
    #[test]
    fn the_guides_name_pages_that_are_there() {
        // The language itself is shared by all tests.
        let words = include_str!("../../../core/src/lang/tr.txt");
        let turkish = |n: &'static str| words.lines().filter_map(|l| l.split_once(" = ")).find(|l| l.0 == n).map_or(n, |l| l.1);
        let names: Vec<&str> = Page::ALL.into_iter().map(|p| turkish(page(p).1)).collect();
        for g in Guide::ALL {
            let text = g.text().split_whitespace().collect::<Vec<_>>().join(" ");
            for (n, _) in text.match_indices("Ayarlar > ") {
                let (before, after) = (&text[..n], &text[n + "Ayarlar > ".len()..]);
                // Those of Aeri, Discord and Outlook are not ours.
                let others = ["Aeri'de", "Discord'da ise", "1."].iter().any(|w| before.trim_end().ends_with(w));
                assert!(others && !names.iter().any(|x| after.starts_with(x)) || names.iter().any(|x| after.starts_with(x)), "{g:?}: {}", after.chars().take(40).collect::<String>());
            }
        }
        for n in names {
            assert!(Guide::Start.text().contains(n), "the first guide does not tell of {n}");
        }
    }
    /// A part that was given another name would be opened in vain.
    #[test]
    fn every_island_leads_to_a_part_that_is_there() {
        let all = include_str!("settings.rs").split("mod tests").next().unwrap();
        for i in Island::ALL {
            if let Act::Part(_, name) = of_island(*i) {
                let there = all.contains(&format!("l.section(\"{name}\")")) || all.contains(&format!("l.section(tr(\"{name}\"))")) || all.contains(&format!("(\"{name}\", &["));
                assert!(there || tr("Focus") == name || tr("Apps") == name || tr("Position") == name || tr("On the bar") == name || tr("Notifications") == name, "{name}");
            }
        }
    }
}
