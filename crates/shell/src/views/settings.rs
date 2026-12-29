//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::{minutes, Date};
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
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
    nav.cut_top(6.0);
    for x in Page::ALL {
        let r = nav.cut_top(40.0).inset(0.0, 1.5);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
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

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Clock => "Saat ve tarih",
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::Rates => "Kurlar",
        Island::Battery => "Pil",
        Island::Lights => "Işıklar",
        Island::Discord => "Discord",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::ShowDesktop => tr("Show desktop"),
        Island::Diary => "Günlük",
    }
}

/// Said under the name of an island that goes online or asks something else for more than this computer knows.
fn island_sub(i: Island) -> &'static str {
    match i {
        Island::Clock => "Yalnızca saat ve tarih. Açıkken \"Saat ve durum\" kendi saatini göstermez",
        Island::Rates => "Serbest piyasa, TCMB ya da Altınkaynak. Adaya tıklayıp seç",
        Island::Battery => "Kulaklık, fare ve telefon. Pillerine 5 dakikada bir bakar",
        Island::Lights => "Philips Hue ve Govee. Yalnızca paneli açıkken bağlanır",
        Island::Diary => "Yeri \"Genel > Günlük\" altında",
        Island::Discord => "Ses kanalındayken ya da oda düğmesi varsa görünür. Ayarı Hesaplar'da",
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

/// The voice channel at Discord: the island, what lets us in, and what is said there.
fn phone(l: &mut List) {
    let st = l.ui.st;
    let (cfg, p) = (&st.cfg.door, &st.phone);
    l.section("Telefondan kumanda (iPhone Kestirmeler)");
    l.toggle("Telefondan kumanda", "Ev ağındaki telefonun müziği ve sesi yönetir", cfg.on, |c| c.door.on ^= true);
    if !cfg.on {
        l.note("Kapalıyken hiçbir şey dinlenmez. İlk açışta Windows güvenlik duvarı sorarsa izin ver, yoksa telefon ulaşamaz.");
        return;
    }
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
    l.pick("Telefondan en yüksek ses", "", picks!(cfg.loudest, door.loudest; "%40" => 40, "%60" => 60, "%80" => 80, "%100" => 100));
    if p.last.is_empty() {
        l.row("Son istekler", "Henüz istek gelmedi", 0.0);
    }
    for (at, what, ok) in &p.last {
        l.row(what, &format!("{} · {}", st.clock(minutes(smooth_platform::util::to_local(*at))), if *ok { "yapıldı" } else { "yapılmadı" }), 0.0);
    }
    l.note("Yalnızca aynı ağdan ve anahtarı bilen istekler kabul edilir; bilgisayar kilitliyken hiçbiri çalışmaz. Anahtarı kimseyle paylaşma. Bağlantı şifreli değildir: ağdaki biri şarkı adını görebilir ama komut veremez. Modemde port açma.");
}

fn discord(l: &mut List) {
    use smooth_core::discord::Status;
    let st = l.ui.st;
    let (cfg, v) = (&st.cfg.discord, &st.voice);
    l.section("Discord");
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
    l.field("Discord uygulama kimliği (Client ID)", "Developer Portal'da, uygulamanın OAuth2 sayfasında yazar", Field::Discord, "192741864418312192");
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
    l.toggle("Kanaldakileri göster", "Sen ve üç kişi. Konuşanda yeşil nokta, sesi kapalı olanda simge", cfg.people, |c| c.discord.people ^= true);
    l.toggle("Yayın durumum", "Ekran paylaşırken adada işaret, sağ tık menüsünde başlat ve durdur", cfg.stream, |c| c.discord.stream ^= true);
    if cfg.stream && v.saved && !v.may_stream && v.status != Some(Status::Asking) {
        l.button("Yayın izni", "Discord'un bunun için bir kez daha onaylaman gerekir", "İzin iste", Act::DiscordAsk);
    }
    if cfg.stream {
        l.note("Discord yalnızca senin yayınını söyler, odadaki öbür kişilerinkini söylemez. Bu yol Discord'un resmi belgelerinde yazmaz, bir güncellemeyle çalışmaz olabilir; ses adasının geri kalanını etkilemez.");
    }
    l.toggle("Katılanları bildir", "", cfg.joins, |c| c.discord.joins ^= true);
    l.toggle("Ayrılanları bildir", "", cfg.leaves, |c| c.discord.leaves ^= true);
    l.toggle("Kendi katılışımı bildir", "", cfg.own, |c| c.discord.own ^= true);
    l.pick("Bildirim süresi", "", picks!(cfg.seconds, discord.seconds; "2 sn" => 2, "4 sn" => 4, "6 sn" => 6, "10 sn" => 10));
    // Those chosen from another server come first, and stay until they are switched off.
    let gone = cfg.rooms.iter().filter(|d| !v.doors.iter().any(|x| x.is(d)));
    let doors: Vec<_> = gone.chain(&v.doors).cloned().collect();
    if doors.is_empty() {
        l.row("Odaya katılma düğmeleri", "Bir ses kanalına gir, o sunucunun odaları burada çıkar", 0.0);
    } else {
        l.note("Odaya katılma düğmeleri: ses kanalında değilken adada görünür, tıklayınca o odaya girersin. En çok 8 oda. Başka sunucunun odaları için o sunucuda bir ses kanalına gir.");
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
    l.note("Yalnızca bu bilgisayardaki Discord uygulamasıyla konuşulur. Dikkat: butonla kapattıysan Smooth kapanınca Discord eski haline, yani açığa dönebilir. Client Secret gerekmez. Yetkiyi silince buradan gider, Discord'da Ayarlar > Yetkili Uygulamalar'dan da kaldırabilirsin.");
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
            l.section(tr("Islands"));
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
            l.note(tr("Drag islands along the bar to arrange them."));
            // Off, at the left edge, in the middle, at the right edge.
            for i in Island::ALL.iter().copied() {
                let now = cfg.bar.seat(screen, i);
                let items = [("Kapalı", Seated::Off), ("←", Seated::Left), ("↔", Seated::Middle), ("→", Seated::Right)];
                let items = items.map(|(name, to)| (name.to_string(), now == to, Act::Set(Rc::new(move |c: &mut Config| c.bar.put(screen, i, to)))));
                l.choose(island_name(i), island_sub(i), &items);
            }
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            if st.shows(Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.section(tr("Apps"));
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
        Page::Home => {
            l.section("Saate basınca açılan panel");
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section("Müzik");
            l.toggle("Pencere önizlemesinde müzik tuşları", "Çubuktaki uygulamanın üstünde beklerken", cfg.home.media, |c| c.home.media ^= true);
            l.section("Şarkı sözleri");
            l.toggle("Çalan şarkının sözlerini göster", "Şarkının adını, sanatçısını ve süresini Unison'a sorar; onda yoksa LRCLIB'e", cfg.lyrics.on, |c| c.lyrics.on ^= true);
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
            l.section("Aeri");
            l.toggle("Aeri bağlantısı", "Oynatıcıda beğeni düğmesi ve Aeri'nin kendi sesi", cfg.home.aeri, |c| c.home.aeri ^= true);
            if cfg.home.aeri {
                l.toggle("Sıradakilerin kapaklarını indir", "Aeri'de henüz görünmemiş olanları, küçük boy, Google'ın resim sunucusundan. En çok 200 MB yer tutar", cfg.home.covers, |c| {
                    c.home.covers ^= true
                });
            }
            l.note("Aeri'de Ayarlar > Connections > Stream Deck açık olmalı. Aeri bu kapıda şifre sormaz: açıkken bu bilgisayardaki her program Aeri'yi yönetebilir.");
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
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
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.toggle("Düşük pil", "Pil adası çubuktayken, cihaz başına bir kez", cfg.alerts.battery, |c| c.alerts.battery ^= true);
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
        Page::Keys => {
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
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
            l.section("Işıklar panelinde görünenler");
            if cfg.lights.cards.is_empty() {
                l.note("Işıklar panelini bir kez aç, bulunan odalar burada sıralanır.");
            }
            for (n, card) in cfg.lights.cards.iter().enumerate() {
                l.room(n, card);
            }
            l.section("Philips Hue");
            l.field("Köprünün IP adresi", "Hue uygulamasında, köprünün ayarlarında yazar", Field::Hue, "192.168.1.20");
            let k = &st.lamps;
            if k.pairing {
                l.row("Köprünün üstündeki düğmeye bas", "30 saniye boyunca deneniyor…", 0.0);
            } else if k.paired {
                l.button("Eşleşti", if k.said.is_empty() { "Işıklar adasını Çubuk sayfasından ekleyebilirsin" } else { k.said }, "Bağlantıyı kaldır", Act::HueForget);
            } else {
                l.button("Eşleşmedi", if k.said.is_empty() { "Önce Eşleştir'e, sonra köprünün düğmesine bas" } else { k.said }, "Eşleştir", Act::HuePair);
            }
            l.note("Yalnızca ev ağındaki bu adrese bağlanılır. Köprünün sertifikası eşleşirken kaydedilir ve her bağlantıda karşılaştırılır; anahtar bu bilgisayarda şifreli durur. Bağlantıyı kaldırınca buradan silinir, köprünün kendi listesinde kalır.");
            l.section("Govee");
            l.toggle("Govee ışıkları", "Işıklar adasında görünür. Govee Home'da LAN Control açık olmalı", cfg.govee.on, |c| c.govee.on ^= true);
            let odd = st.lamps.govee_odd;
            l.field("Işıkların IP adresleri", if odd { "Böyle olmalı: 192.168.1.23, 192.168.1.24" } else { "Boş kalabilir. Işık bulunamazsa yaz, virgülle ayır" }, Field::Govee, "192.168.1.23");
            l.note("Adres Govee Home'da ışığın ayarlarında, LAN Control ya da Wi-Fi bölümünde yazar; orada yoksa modemin bağlı cihazlar listesinde. Model numarası gerekmez, ışık kendisi söyler.");
            l.note("Işıklar paneli açıkken ev ağında aranır; hesap gerekmez, internete çıkmaz. Windows güvenlik duvarı ilk seferde sorarsa özel ağlar için izin ver, yoksa ışıkların yanıtı gelemez. Govee'nin yerel bağlantısı şifresizdir: ağdaki her cihaz bu ışıkları yönetebilir.");
            phone(l);
            discord(l);
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("Login codes are forgotten when Smooth closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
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
