//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod air;
pub mod bar;
pub mod clips;
pub mod diary;
pub mod home;
pub mod lights;
pub mod menu;
pub mod quick;
pub mod settings;
pub mod share;
pub mod start;
pub mod switcher;
pub mod update;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{g, Ctx, Ui};
use smooth_compose::painter::Shared;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const STATS: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    pub const LIMITS: u32 = 1 << 15;
    pub const GITHUB: u32 = 1 << 16;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const UPDATE: u32 = 1 << 23;
    pub const PLAYERS: u32 = 1 << 24;
    pub const RATES: u32 = 1 << 25;
    pub const BATTERIES: u32 = 1 << 26;
    /// Another line of a song, or other words. The pill hears of it as `PILL`, if it shows them.
    pub const LYRICS: u32 = 1 << 31;
    pub const LAMPS: u32 = 1 << 27;
    pub const VOICE: u32 = 1 << 28;
    pub const PAYMENTS: u32 = 1 << 29;
    /// The song has gone on so far that the pill shows it.
    pub const SONG: u32 = 1 << 30;
    pub const ALL: u32 = u32::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Music => tr("Music").into(),
        What::Start => tr("Start").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update => tr("New version").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Windows(id) => st.app_name(id),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::APP.into(),
        What::Diary => "Günlük".into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Number(n) => screen_name(st, *n),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(w: &What) -> u32 {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | SONG | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS,
        What::Island(I::Clock) => NOTES | ICONS | CLOCK | TIMER | MEDIA | BATTERIES,
        What::Island(I::Status) => NOTES | ICONS | BATTERIES | TIMER | MEDIA | PAYMENTS | CLOCK | NET | SOUND | POWER | WEATHER | PRIVACY,
        What::Island(I::Tray) => TRAY | ICONS,
        What::Island(I::Diary) => 0,
        What::Island(I::ShowDesktop) => LAMPS,
        What::Island(I::Lights) => LAMPS,
        What::Widget(I::Lights) => LAMPS | VIEW | EDIT,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Memory | I::Cpu | I::Gpu | I::Disk | I::Network) => STATS,
        What::Widget(I::Memory | I::Cpu | I::Gpu | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::Ai) | What::Widget(I::Ai) => LIMITS | CLOCK,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::Battery) => BATTERIES,
        What::Widget(I::Downloads) => TIMER | VIEW,
        What::Island(I::Ask) => 0,
        What::Widget(I::Ask) => VIEW | EDIT,
        What::Island(I::Lists) => LISTS,
        What::Widget(I::Lists) => LISTS | VIEW | EDIT,
        What::Island(I::Timer | I::Downloads) | What::Widget(I::Timer) => TIMER,
        What::Island(I::Discord) => VOICE | ICONS,
        What::Island(I::Rates) | What::Widget(I::Rates) => RATES,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Widget(_) => VIEW,
        What::Music => MEDIA | LYRICS | SOUND | ICONS | VIEW | EDIT,
        What::Home => TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE,
        What::Start => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Quick(_) => SOUND | NET | POWER | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Weather => WEATHER,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA,
        What::Carried(_) => APPS | ICONS,
        What::Menu(Menu::Person(_) | Menu::People) => VIEW | VOICE,
        What::Menu(_) => VIEW | ICONS,
        What::Tip(_) | What::Number(_) => 0,
        What::Diary => VIEW | EDIT,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE | LAMPS | VOICE,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: opening it only makes the panel taller, painted in place.
pub struct Key {
    shell: String,
    content: String,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else {
        Change::InPlace
    }
}

/// One song in the pill after another: they lie side by side and pass by.
pub fn passes(old: &Key, new: &Key) -> bool {
    let song = |k: &Key| k.shell.starts_with("m\n");
    song(old) && song(new) || turned(old, new).is_some()
}
const REEL: &str = "reel";
/// A drum takes the place of an island, or goes: what is in the middle of both is the same.
pub fn reels(old: &Key, new: &Key) -> bool {
    is_reel(old) != is_reel(new)
}
pub fn is_reel(k: &Key) -> bool {
    k.shell == REEL
}
/// The island of downloads was turned to another one, by so many: aside, or up and down. Messages in the place of the clock follow each other like that too.
fn turned(old: &Key, new: &Key) -> Option<(i32, i32)> {
    let read = |k: &Key| {
        let mut parts = k.shell.split('\n');
        let kind = parts.next().filter(|p| matches!(*p, "f" | "n"))?;
        Some((kind == "n", parts.next()?.parse::<i32>().ok()?, parts.next()? == "aside"))
    };
    let ((a, was, _), (b, now, aside)) = (read(old)?, read(new)?);
    if a != b {
        return None;
    }
    let by = now.wrapping_sub(was);
    (by != 0).then_some(if aside { (by, 0) } else { (0, by) })
}

/// Which way the next page lies, where the page itself tells: songs that are only looked at lie above each other, so many up or down.
pub fn peeks(old: &Key, new: &Key) -> Option<(i32, i32)> {
    if let Some(by) = turned(old, new) {
        return Some(by);
    }
    let read = |k: &Key| k.shell.strip_prefix("m\n")?.split_once('\n').and_then(|(by, t)| Some((by.parse::<i32>().ok()?, t.to_string())));
    let (a, b) = (read(old)?, read(new)?);
    (a.1 == b.1 && a.0 != b.0).then(|| (0, b.0 - a.0))
}

/// How far the belt is held away from the page on show, by a hand that has not let go yet: in pages, aside and down.
pub fn lag(st: &State, monitor: isize, w: &What) -> Option<(f32, f32)> {
    use smooth_core::config::Island as I;
    match w {
        What::Island(i) if st.tells(monitor, *i) => None,
        What::Island(i @ (I::Clock | I::Status | I::Downloads)) => {
            let shares = *i == I::Downloads || st.hosts(monitor, *i);
            st.fetch_turn.lag().filter(|_| shares).map(|l| if st.fetch_aside { (l, 0.0) } else { (0.0, l) })
        }
        _ => None,
    }
}

pub fn key(st: &State, monitor: isize, w: &What) -> Key {
    use smooth_core::config::Island as I;
    let turns = |what: &dyn std::fmt::Debug| format!("f\n{}\n{}\n{what:?}", st.fetch_turn.by, if st.fetch_aside { "aside" } else { "" });
    // The outputs of sound pass by in the same way, on top of what the downloads behind the same island do.
    let outlet = |by: i32| format!("f\n{}\n\n{:?}", by.wrapping_add(st.outlet_turn.by), st.outlet_shown().map(|d| &d.id));
    let (shell, content) = match w {
        What::Island(i) if st.reel_on(monitor, *i).is_some() => (REEL.into(), String::new()),
        What::Island(I::Pill) => (
            match st.pill() {
                Pill::Media => format!("m\n{}\n{}", st.peek.map_or(0, |p| p.by), st.track.as_ref().map_or("", |t| t.title.as_str())),
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
                p => format!("{p:?}"),
            },
            String::new(),
        ),
        What::Island(i) if st.tells(monitor, *i) && st.told() == Some(Pill::Toast) => (format!("n\n{}\n", st.toast_no), String::new()),
        What::Island(i) if st.tells(monitor, *i) => ("code".into(), String::new()),
        What::Island(i) if st.face(monitor, *i) == I::Downloads => (turns(&st.fetch().map(Fetch::key)), String::new()),
        What::Island(i) if st.face(monitor, *i) != *i => (turns(&st.face(monitor, *i)), String::new()),
        What::Island(I::Status) if st.cfg.bar.outputs => (outlet(if st.hosts(monitor, I::Status) { st.fetch_turn.by } else { 0 }), String::new()),
        // The other side of the same island: from one to the other they pass by.
        What::Island(i @ (I::Clock | I::Status)) if st.hosts(monitor, *i) => (turns(i), String::new()),
        What::Island(i) => (format!("{i:?}"), String::new()),
        What::Home => ("home".into(), format!("{:?}", st.tab)),
        // Another song begins at the top of its words again.
        What::Music => {
            ("music".into(), format!("{}{}{:?}{}", home::queue(st), home::lists(st), home::finding(st).then(|| st.hits.as_ref().map(|f| &f.0)), st.track.as_ref().map_or("", |t| t.title.as_str())))
        }
        What::Clips => ("clips".into(), format!("{:?}", st.sort)),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", st.draft(Field::Search).is_empty()), String::new()),
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        What::Settings(p) => ("settings".into(), if settings::looks(st) { "looking".into() } else { format!("{p:?}") }),
        // From the safe to the book everything stays where it is.
        What::Diary => (
            match st.desk.room {
                crate::diary::Room::Vault(_) | crate::diary::Room::Open => "book".into(),
                r => format!("diary{r:?}"),
            },
            String::new(),
        ),
        What::Widget(I::Lists) => ("common".into(), format!("{:?}", st.share.face)),
        What::Widget(I::Lights) => ("lights".into(), st.lamps.merging.is_some().to_string()),
        w => (format!("{w:?}"), String::new()),
    };
    Key { shell, content }
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Home => home::size(st, ctx),
        What::Music => home::music_size(st, ctx),
        What::Start => start::size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Update => update::size(st, sh, ctx),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Weather => {
            let (wide, high) = widgets::size(st, ctx, w);
            // As wide as the island it grows out of, as far as what is in it can be read then.
            let island = crate::overlay::panel_owner(st, w).map_or(wide, |i| bar::size(st, sh, ctx, i).0);
            (island.clamp(widgets::least(w).min(wide), wide), high)
        }
        What::Windows(_) => widgets::size(st, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Tip(t) => (sh.measure(t, 12.5, 400, None).0.min(420.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Number(_) => (190.0, 190.0),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
        What::Diary => diary::size(ctx),
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

/// What a screen is called wherever it can be chosen.
pub fn screen_name(st: &State, number: u32) -> String {
    let main = st.main_screen().number == number;
    format!("Ekran {number}{}", if main { " (Ana)" } else { "" })
}

/// Corner radius of the glass.
pub fn radius(w: &What, h: f32) -> f32 {
    match w {
        What::Island(_) => (h / 2.0).min(24.0),
        What::Menu(_) => 18.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        What::Widget(_) | What::Weather | What::Windows(_) => 24.0,
        _ => 28.0,
    }
}

pub fn draw(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Music => home::music(ui),
        What::Start => start::draw(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update => update::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::Number(n) => {
            let mut a = ui.p.area();
            let name = screen_name(ui.st, *n);
            ui.center(&name, a.cut_bottom(46.0).inset(8.0, 0.0), 14.0, 600, ui.c.dim);
            a.y += 10.0;
            ui.center(&n.to_string(), a, 104.0, 700, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
        What::Diary => diary::draw(ui),
    }
    if folds(w) {
        // In the margin over the page, so no page has to make room for it. It ends above everything there is to press: see `--render .. spots`.
        let a = ui.p.area();
        let r = smooth_core::rect(a.right() - 54.0, 1.0, 34.0, 12.0);
        let top = ui.st.cfg.bar.edge == smooth_core::config::Edge::Top;
        ui.p.icon(if top { g::UP } else { g::DOWN }, r, 9.0, ui.c.dim);
        ui.spot(r, "Küçült", 6.0, Act::Close).tip = Some("Küçült".into());
    }
}

/// Whether it has an arrow in the corner that puts it back into the bar. The others have a cross, or go by themselves.
fn folds(w: &What) -> bool {
    matches!(w, What::Home | What::Music | What::Start | What::Clips | What::Quick(_) | What::Widget(_) | What::Weather)
}

/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home => home::body(ui),
        What::Music => home::music_body(ui),
        What::Start => start::body(ui),
        What::Clips => clips::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update => update::body(ui),
        What::Diary => diary::body(ui),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_menu_hears_of_pictures_that_come_after_it_opened() {
        assert_ne!(topics(&What::Menu(Menu::App("Brave".into()))) & topic::ICONS, 0);
    }
    #[test]
    fn downloads_pass_by_only_when_they_are_turned() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let w = What::Island(smooth_core::config::Island::Downloads);
        let was = key(&st, 0, &w);
        st.fetch_turn.turn(1);
        let next = key(&st, 0, &w);
        assert!(passes(&was, &next) && change(&was, &next) == Change::Page);
        assert_eq!((peeks(&was, &next), peeks(&next, &was)), (Some((0, 1)), Some((0, -1))));
        (st.fetch_aside, st.fetch_turn) = (true, Default::default());
        assert_eq!(peeks(&next, &key(&st, 0, &w)), Some((-1, 0)));
    }
    #[test]
    fn a_hand_holds_the_belt_between_two_pages() {
        use smooth_core::{config::Island, queue::Peek};
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let w = What::Island(Island::Downloads);
        let was = key(&st, 0, &w);
        st.fetch_turn.begin(Peek::END, false);
        st.fetch_turn.pull(10.0, 9, 9);
        // The next page is there, but only a quarter of it, and the song in the pill has nothing to do with it.
        assert_eq!((peeks(&was, &key(&st, 0, &w)), lag(&st, 0, &w), lag(&st, 0, &What::Island(Island::Pill))), (Some((0, 1)), Some((0.0, -0.75)), None));
        st.fetch_turn.end();
        assert!(key(&st, 0, &w).shell == was.shell && lag(&st, 0, &w).is_none());
    }
    #[test]
    fn a_drum_takes_the_place_of_its_own_island_only() {
        use smooth_core::config::Island;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.alerts.downloads_with_clock = false;
        let w = What::Island(Island::Status);
        let was = key(&st, 0, &w);
        st.reel = Some(Reel { of: Reels::Outlets(vec!["a".into(), "b".into()]), drum: smooth_core::drum::Drum::line(0, 1, 0) });
        let drum = key(&st, 0, &w);
        assert!(reels(&was, &drum) && reels(&drum, &was) && !reels(&drum, &drum) && !passes(&was, &drum) && change(&was, &drum) == Change::Page);
        assert!([Island::Pill, Island::Clock, Island::Downloads].iter().all(|i| st.reel_on(0, *i).is_none()));
        // It keeps its page while it turns.
        st.reel.iter_mut().for_each(|r| r.drum.turn(1));
        assert!(key(&st, 0, &w).shell == drum.shell);
        // Nothing plays any more: there is nothing to turn in the pill.
        st.reel = Some(Reel { of: Reels::Songs, drum: smooth_core::drum::Drum::line(-1, 1, 0) });
        assert!(st.reel_on(0, Island::Pill).is_none() && st.reel_on(0, Island::Status).is_none());
    }
    #[test]
    fn outputs_pass_by_and_the_status_comes_back() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.bar.outputs = true;
        st.cfg.alerts.downloads_with_clock = false;
        st.sound.devices = ["a", "b"].map(|id| smooth_platform::audio::Device { id: id.into(), ..Default::default() }).into();
        let w = What::Island(smooth_core::config::Island::Status);
        let was = key(&st, 0, &w);
        st.outlet_turn.turn(1);
        st.outlet = Some(Outlet { to: "b".into() });
        let other = key(&st, 0, &w);
        assert!(passes(&was, &other) && was.shell != other.shell);
        // Downloads that are turned somewhere else have nothing to do with it.
        (st.fetch_aside, st.fetch_turn.by) = (true, 5);
        assert_eq!(key(&st, 0, &w).shell, other.shell);
        st.outlet = None;
        st.outlet_turn.turn(1);
        assert_eq!(peeks(&other, &key(&st, 0, &w)), Some((0, 1)));
        // What is passed over is not offered.
        st.cfg.bar.offer_output("a", false);
        assert_eq!(st.outlets().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["b"]);
    }
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, 0, &What::Home);
        st.tab = Tab::Todo;
        let todo = key(&st, 0, &What::Home);
        assert_eq!(change(&home, &todo), Change::Content);
        st.month = true;
        assert_eq!(change(&todo, &key(&st, 0, &What::Home)), Change::InPlace);
        assert_eq!(change(&key(&st, 0, &What::Settings(Page::General)), &key(&st, 0, &What::Settings(Page::Look))), Change::Content);
        let clips = key(&st, 0, &What::Clips);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, 0, &What::Clips)), Change::Content);
        assert_eq!(change(&key(&st, 0, &What::Quick(Quick::Main)), &key(&st, 0, &What::Quick(Quick::Wifi))), Change::Page);
        assert_eq!(change(&key(&st, 0, &What::Welcome(0)), &key(&st, 0, &What::Welcome(1))), Change::Page);
        assert_eq!(change(&home, &key(&st, 0, &What::Settings(Page::General))), Change::Page);
    }
}
