//! Right-click menus.
use crate::icons::LINE;
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::jumplist::{Entry, Face, Sign};
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;
use std::rc::Rc;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
    /// Shown instead of the glyph.
    pic: Option<String>,
}
impl Item {
    fn high(&self) -> f32 {
        if self.glyph == TITLE {
            HEAD
        } else if self.glyph == LOUD {
            SLIDER
        } else {
            ROW
        }
    }
}
const ROW: f32 = 34.0;
const HEAD: f32 = 26.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// The name of the lines below it.
const TITLE: char = '\u{1}';
/// Leaves the place of the icon empty.
const NONE: char = '\0';
/// How loud somebody is.
const LOUD: char = '\u{2}';
const SLIDER: f32 = 44.0;

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
/// As many lines as an app may add to its menu on a screen of that height, so that the rest still fits.
pub fn room(high: f32, own: usize) -> usize {
    let rest = (ROW * (12 + own) as f32) + 4.0 * GAP + 60.0;
    (((high - rest) / ROW).max(0.0) as usize).min(22)
}
fn sign(s: Sign) -> char {
    match s {
        Sign::Shop => g::SHOP,
        Sign::Library => g::LIBRARY,
        Sign::Community => g::GLOBE,
        Sign::Friends => g::PEOPLE,
        Sign::Settings => g::SETTINGS,
        Sign::Screen => g::SCREEN,
        Sign::Headset => g::HEADSET,
        Sign::Cloud => g::CLOUD,
        Sign::Exit => g::POWER,
    }
}
/// What the app itself has to offer, then what the user has added.
fn lines(st: &State, id: &str) -> Vec<Option<Item>> {
    let line = |e: &Entry, pic: String| Some(Item { glyph: NONE, label: e.title.clone(), act: Act::Line(Rc::new(e.clone())), bad: false, pic: Some(pic) });
    let mut v = vec![];
    for s in &st.lines.0 {
        v.push(Some(Item { glyph: TITLE, label: s.title.clone(), act: Act::None, bad: false, pic: None }));
        v.extend(s.entries.iter().map(|e| match e.face() {
            Face::Own => line(e, format!("{LINE}{}|{}", e.icon.1, e.icon.0)),
            Face::Game(n) => line(e, format!("{}{n}", smooth_platform::apps::STEAM)),
            Face::Program(p) => line(e, format!("{LINE}0|{}\\System32\\{p}", std::env::var("SystemRoot").unwrap_or_default())),
            Face::Sign(s) => Some(Item { glyph: sign(s), label: e.title.clone(), act: Act::Line(Rc::new(e.clone())), bad: false, pic: None }),
        }));
    }
    if !st.lines.1.is_empty() {
        if !v.is_empty() {
            v.push(None);
        }
        v.extend(st.lines.1.iter().map(|e| line(e, id.to_string())));
    }
    if !v.is_empty() {
        v.push(None);
    }
    v
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false, pic: None });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true, pic: None });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = lines(st, id);
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false, pic: None };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Person(w) => {
            use smooth_core::discord::Switch;
            let title = |s: &str| Some(Item { glyph: QUESTION, label: s.into(), act: Act::None, bad: false, pic: None });
            let Some(p) = st.voice.room.as_ref().and_then(|r| r.find(w)) else { return vec![title("Kanaldan ayrıldı")] };
            let mut v = vec![title(&p.name), i(LOUD, &format!("{} sesi", p.name), Act::Slide(Slide::Person(w.clone())))];
            v.push(match p.hushed {
                true => i(g::VOLUME[3], "Susturmayı kaldır", Act::DiscordSwitch(Switch::Hush(w.clone(), false))),
                false => i(g::MUTE, "Sustur (yalnızca sen duymazsın)", Act::DiscordSwitch(Switch::Hush(w.clone(), true))),
            });
            if let Some(l) = &p.link {
                v.extend([None, i(g::PERSON, "Discord'da profilini aç", Act::Url(l.address()))]);
            }
            v
        }
        Menu::Voice => {
            use smooth_core::discord::Switch;
            let mut v = vec![];
            if let Some(room) = &st.voice.room {
                use smooth_core::discord::Stream;
                let stream = match room.stream {
                    _ if !st.cfg.discord.stream => None,
                    Stream::Closed => None,
                    Stream::On => Some(bad(g::CAST, "Yayını durdur", Act::DiscordSwitch(Switch::Stream))),
                    Stream::Off => Some(i(g::CAST, "Yayın başlat", Act::DiscordSwitch(Switch::Stream))),
                    Stream::Unsure => Some(i(g::CAST, "Yayını başlat ya da durdur", Act::DiscordSwitch(Switch::Stream))),
                };
                if let Some(s) = stream {
                    v.extend([s, None]);
                }
                let here = |d: &&smooth_core::discord::Door| room.door.as_ref().is_none_or(|h| !h.is(d));
                v.extend(st.cfg.discord.rooms.iter().filter(here).map(|d| i(g::VOLUME[3], &format!("{} odasına geç", d.name), Act::DiscordSwitch(Switch::Join(d.clone())))));
                v.extend([bad(g::SIGN_OUT, "Kanaldan ayrıl", Act::DiscordSwitch(Switch::Leave)), None]);
            }
            v.extend(items(st, monitor, &Menu::Island(smooth_core::config::Island::Discord)));
            v
        }
        Menu::People => {
            let rest = st.voice.room.iter().flat_map(|r| &r.rest);
            rest.filter_map(|p| i(if p.hushed { g::MUTE } else { g::PERSON }, &p.name, Act::Open(What::Menu(Menu::Person(p.who.clone()?)))).into()).collect()
        }
        Menu::Payments => {
            let title = Item { glyph: QUESTION, label: "Hangisini erteleyeceksin?".into(), act: Act::None, bad: false, pic: None };
            let mut all: Vec<_> = st.payments.iter().filter(|p| !p.paid && p.due() <= st.today().add(smooth_core::payments::SOON)).collect();
            all.sort_by_key(|p| p.due());
            // The oldest are the most urgent, and nobody has more than that.
            let lines = all.iter().take(12).map(|p| i(g::CALENDAR, &format!("{} · {}", p.name, smooth_core::i18n::short_date(p.due())), Act::Open(What::Menu(Menu::Payment(p.name.clone(), p.day)))));
            let mut v = vec![Some(title)];
            v.extend(lines);
            v
        }
        Menu::Payment(name, day) => {
            let title = |s: &str| Some(Item { glyph: QUESTION, label: s.into(), act: Act::None, bad: false, pic: None });
            let Some(p) = st.payments.iter().find(|p| p.name == *name && p.day == *day && !p.paid) else { return vec![title("Bu ödeme bitti")] };
            let mut v = vec![title(&format!("{name}: ne zaman ödeyeceksin?"))];
            // Two weeks are enough to wait for money, and fit on any screen.
            v.extend((1..=14).map(|n| st.today().add(n)).map(|d| i(if p.due() == d { g::CHECK } else { NONE }, &smooth_core::i18n::long_date(d), Act::PaymentLater(name.clone(), *day, Some(d)))));
            if p.later.is_some() {
                v.extend([None, i(g::RESTART, "Ertelemeyi kaldır", Act::PaymentLater(name.clone(), *day, None))]);
            }
            v
        }
        Menu::Island(island) => {
            use smooth_core::config::{Beside, Island};
            let mut v = vec![];
            let devices = match island {
                Island::Battery => true,
                Island::Clock | Island::Status => st.cfg.bar.batteries != Beside::Off && !st.gauges.is_empty(),
                _ => false,
            };
            if devices {
                v.push(i(g::REFRESH, "Şarjları kontrol et", Act::AskBatteries));
            } else if *island == Island::Rates {
                v.push(i(g::REFRESH, "Fiyatları yenile", Act::AskRates));
            }
            if st.cfg.bar.may_leave(st.screen_of(monitor), *island) {
                v.push(i(g::HIDE, "Bu ekranda gösterme", Act::LeaveScreen(monitor, *island)));
            }
            if st.cfg.bar.hide != smooth_core::config::Hide::Always {
                let off = st.put_off.contains(&monitor);
                v.push(i(if off { g::SCREEN } else { g::HIDE }, if off { "Çubuk bu ekrana geri gelsin" } else { "Çubuk bu ekrandan çekilsin" }, Act::PutOff(monitor)));
            }
            if !v.is_empty() {
                v.push(None);
            }
            if st.update.newer().is_some() {
                v.extend([i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None]);
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), super::settings::of_island(*island)),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Islands))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url(smooth_platform::util::system("taskmgr.exe"))),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::RESTART, "Yeniden başlat", Act::Restart),
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(st, key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Song(index, id) => {
            let mut v = vec![i(g::PLAY, "Şimdi çal", Act::Jump(*index, id.clone()))];
            if st.aeri_says().is_some_and(|a| a.row(*index, id).is_some_and(|n| n > 0)) {
                v.insert(0, i(g::NEXT, "Sıradaki olarak çal", Act::Sooner(*index, id.clone())));
            }
            v
        }
        Menu::Playing => vec![i(g::ADD, "En sona ekle", Act::Again(false)), i(g::NEXT, "Sıradaki olarak çal", Act::Again(true))],
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => v.extend([
                    i(g::WINDOW, tr("Open"), Act::Url(p.clone())),
                    i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())),
                    i(g::WORDS, "Resimdeki yazıyı kopyala", Act::Words(p.clone())),
                    i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone())),
                ]),
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let least = if matches!(m, Menu::Person(_)) { 210.0 } else { 120.0 };
    let w = w.fold(least, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| i.as_ref().map_or(GAP, Item::high)).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(i.high());
        if i.glyph == TITLE {
            ui.text(&i.label, r.inset(11.0, 0.0), 11.5, 600, c.dim);
            continue;
        }
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        if let (LOUD, Act::Slide(s @ Slide::Person(w))) = (i.glyph, &i.act) {
            let Some(p) = ui.st.voice.room.as_ref().and_then(|r| r.find(w)) else { continue };
            let mut q = r.inset(9.0, 6.0);
            let volume = if p.hushed { 0 } else { p.volume };
            ui.right(&format!("%{volume}"), q.cut_right(44.0), 12.5, 600, c.dim);
            ui.slider(q, volume as f32 / smooth_core::discord::LOUDEST as f32, Some(if volume == 0 { g::MUTE } else { g::VOLUME[3] }), &i.label, s.clone());
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if let Some(b) = i.pic.as_ref().and_then(|k| ui.st.icon(k)) {
            ui.p.image_fit(&b, place.center(16.0, 16.0), 1.0);
        } else if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}
