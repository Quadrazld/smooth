//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// The screen that lights go with.
    LitBy { Main, Other }
);
choice!(
    /// How closely lights follow the screen: in a film softly, in a game at once.
    Pace { Even, Soft, Quick }
);
choice!(Stages { One, Three, Five, Six, Ten });
impl Stages {
    /// `None`: one colour, in as many parts as the lamp has.
    pub fn count(self) -> Option<usize> {
        [None, Some(3), Some(5), Some(6), Some(10)][self as usize]
    }
}
choice!(
    /// What a pair of bars on one cable shows of the screen: one colour, its two sides, or those the other way round.
    Bars { One, Sides, Swapped }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// What the island of the graphics card tells.
    GpuShows { Load, Memory, Temperature }
);
choice!(
    /// How the batteries stand beside the time, if they do. They have no island of their own then.
    Beside { Off, Lines, Fill, Rings, Cells }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

/// An edge of the screen that an island can be pinned to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin {
    Left,
    Right,
}

/// A screen that has a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    /// The monitor by its name, which its islands go by: it stays when the numbers change.
    pub key: &'static str,
    /// The one the settings of Windows show for it. The main screen need not be the first.
    pub number: u32,
    pub main: bool,
}
/// What monitors are called where it has to be told which is which, by the name each gives itself and its path in the system
/// (`\\\\?\\DISPLAY#GBT2744#5&3f&1&UID33025#{…}`). One without a name goes by its model in the path. Of those with the same name the second is
/// `G27Q2 (2)`; the path decides which that is, since the order in which Windows lists them changes with the main screen.
pub fn screen_keys(found: &[(String, String)]) -> Vec<String> {
    let own = |(name, path): &(String, String)| match name.trim() {
        "" => path.split('#').nth(1).unwrap_or("").to_owned(),
        n => n.to_owned(),
    };
    let names: Vec<String> = found.iter().map(own).collect();
    let nth = |i: usize| (0..names.len()).filter(|j| names[*j] == names[i] && (&found[*j].1, *j) < (&found[i].1, i)).count() + 1;
    names.iter().enumerate().map(|(i, n)| if n.is_empty() || nth(i) == 1 { n.clone() } else { format!("{n} ({})", nth(i)) }).collect()
}
/// A name for good. There are only as many as monitors were ever connected, and `Screen` can be copied that way.
pub fn keep(name: &str) -> &'static str {
    static KEPT: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(vec![]);
    let mut all = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = all.iter().find(|k| **k == name) {
        return k;
    }
    let new: &'static str = Box::leak(name.into());
    all.push(new);
    new
}
/// The numbers of screens as the settings of Windows show them, by what the system calls the screens. That is the place in `order`, its
/// list of the screens in use, and not the number in the name: `DISPLAY2` can be screen 1. For one that is not in the list the name has
/// to do, and without a number of its own it gets the lowest that is free.
pub fn screen_numbers(names: &[&str], order: &[String]) -> Vec<u32> {
    let mut out: Vec<u32> = names.iter().map(|n| order.iter().position(|o| o == n).map_or(0, |i| i as u32 + 1)).collect();
    for i in 0..out.len() {
        if out[..i].contains(&out[i]) {
            out[i] = 0;
        }
    }
    for i in 0..out.len() {
        if out[i] == 0 {
            let own = names[i].to_ascii_uppercase().rsplit_once("DISPLAY").and_then(|x| x.1.parse().ok()).filter(|n| *n > 0 && !out.contains(n));
            out[i] = own.unwrap_or(0);
        }
    }
    for i in 0..out.len() {
        if out[i] == 0 {
            out[i] = (1..).find(|n| !out.contains(n)).unwrap_or(1);
        }
    }
    out
}

/// The islands of one screen. Nothing is forced into them, so a screen may show only the clock.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Own {
    pub order: Vec<Island>,
    /// Of those: the ones that sit at the left edge of the screen, and at the right one. The rest stay in the middle.
    pub left: Vec<Island>,
    pub right: Vec<Island>,
    /// Those that would come by themselves, but not on this screen.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub without: Vec<Island>,
    /// The button for the desktop was pulled out of its corner and is like any other.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub free: bool,
}
impl Own {
    fn repair(&mut self) {
        once(&mut self.order);
        once(&mut self.left);
        once(&mut self.right);
        self.left.retain(|i| self.order.contains(i));
        self.right.retain(|i| self.order.contains(i) && !self.left.contains(i));
        once(&mut self.without);
        self.without.retain(|i| i.visits() && !self.order.contains(i));
        self.free &= self.order.contains(&Island::ShowDesktop);
    }
}
fn once(v: &mut Vec<Island>) {
    let mut seen = std::collections::HashSet::new();
    v.retain(|i| seen.insert(*i));
}
/// Whether an island is on a screen, and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Seated {
    Off,
    Left,
    Middle,
    Right,
}

/// What cannot be read is left out by itself: a screen, or one of its islands.
fn read_screens<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<String, Own>, D::Error> {
    let v = toml::Value::deserialize(d)?;
    let list = |v: &toml::Value, k: &str| -> Option<Vec<Island>> {
        let all = v.get(k)?.as_array()?;
        let good: Vec<Island> = all.iter().filter_map(|i| i.clone().try_into().ok()).collect();
        // Nothing but nonsense is not the wish for an empty bar.
        (all.is_empty() || !good.is_empty()).then_some(good)
    };
    let one = |(k, v): (&String, &toml::Value)| {
        let name = Some(k.trim()).filter(|k| !k.is_empty())?;
        Some((
            name.to_owned(),
            Own {
                order: list(v, "order")?,
                left: list(v, "left").unwrap_or_default(),
                right: list(v, "right").unwrap_or_default(),
                without: list(v, "without").unwrap_or_default(),
                free: v.get("free").and_then(|f| f.as_bool()).unwrap_or_default(),
            },
        ))
    };
    Ok(v.as_table().into_iter().flatten().filter_map(one).collect())
}

/// `ALL` has every one of them by itself.
macro_rules! islands {
    ($($i:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum Island {
            $($i),+
        }
        impl Island {
            /// Those that are only there while they have something to show, without anybody having chosen them.
            pub fn visits(self) -> bool {
                matches!(self, Island::Timer | Island::Downloads)
            }
            pub const ALL: &'static [Island] = &[$(Island::$i),+];
        }
    };
}
islands!(Status, Clock, Pill, Timer, Downloads, Apps, Memory, Cpu, Gpu, Disk, Network, Ai, Github, Rates, Battery, Lights, Discord, ScreenTime, Wallpaper, Diary, Tray, ShowDesktop, Ask, Lists);

impl Island {
    /// The pill and the apps are the bar itself; without room for all the rest goes first. The clock is asked for by itself,
    /// and the status leaves its own out then.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status | Island::Clock)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub lyrics: LyricsCfg,
    pub rates: RatesCfg,
    pub hue: HueCfg,
    pub govee: GoveeCfg,
    pub door: DoorCfg,
    pub remote: RemoteCfg,
    pub lights: LightsCfg,
    pub discord: DiscordCfg,
    pub diary: DiaryCfg,
    pub ask: AskCfg,
    pub share: ShareCfg,
    pub ai: Ai,
    /// Lines the user adds to the menus of apps.
    pub actions: Vec<Action>,
}

/// Lists that the computers of a home have in common. What lets a computer in is not in this file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShareCfg {
    pub on: bool,
    /// Who adds something here; empty for the name Windows knows.
    pub name: String,
    /// Say when somebody else has added something.
    pub news: bool,
    /// In the place of the clock, as the questions are, and not as an island of their own.
    pub with_clock: bool,
}
impl Default for ShareCfg {
    fn default() -> Self {
        Self { on: false, name: String::new(), news: true, with_clock: true }
    }
}

/// Questions for the assistant on this computer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AskCfg {
    /// Its island shares the place of the clock, on every screen where both are.
    pub with_clock: bool,
    /// What starts the assistant. Empty: its shortcut on the desktop.
    pub program: String,
}
impl Default for AskCfg {
    fn default() -> Self {
        Self { with_clock: true, program: String::new() }
    }
}

/// `app` is the id of an app or the name of its program, `run` a program or a link. It is started as it is, without a command line in between.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Action {
    pub app: String,
    pub label: String,
    pub run: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub args: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    /// A word in the pill after signing in, once.
    pub greets: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions now and then, without anybody pressing the button. It is written under another name than in the original,
    /// where it is on from the start and so in the files of those who never chose it.
    #[serde(rename = "look_for_updates")]
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    /// The islands of each screen, by the name of the monitor. What is said here goes before everything below, also on the main screen. A screen
    /// that is not connected keeps its place in the list.
    #[serde(deserialize_with = "read_screens")]
    pub screens: BTreeMap<String, Own>,
    /// For the screens other than the main one that are not in `screens`; from before each had its own. `None`: the same as `order`.
    pub other: Option<Vec<Island>>,
    pub other_left: Vec<Island>,
    pub other_right: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    /// Numbers on the icons of apps, and how far they are with something.
    pub badges: bool,
    /// Only apps with a window, without the pins that have none. The arrow beside the apps turns it.
    pub only_open: bool,
    pub labels: bool,
    pub disk: DiskShows,
    pub gpu: GpuShows,
    pub batteries: Beside,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
    /// The menu of an app also has the documents it had open. Off, since anybody looking on can read their names.
    pub menu_recent: bool,
    /// The sign of the volume shows what the sound comes out of, and is pulled up or down for another one.
    pub outputs: bool,
    /// The numbers of those that a pull, and the phone, pass over.
    pub outputs_out: Vec<String>,
}

impl Bar {
    /// Pass over an output from now on, or not any more. Those that are never seen again do not pile up.
    pub fn offer_output(&mut self, id: &str, on: bool) {
        self.outputs_out.retain(|o| o != id);
        if !on {
            self.outputs_out.push(id.into());
            let much = self.outputs_out.len().saturating_sub(32);
            self.outputs_out.drain(..much);
        }
    }
    /// Are the batteries on that screen shown beside the time? Only where there is one.
    pub fn batteries_beside(&self, screen: Screen) -> bool {
        self.batteries != Beside::Off && self.order_for(screen).iter().any(|i| matches!(i, Island::Clock | Island::Status))
    }
    /// Its own islands, if it has any. The main screen is never left without a bar, or nobody would find the settings again.
    fn own_of(&self, s: Screen) -> Option<&Own> {
        self.screens.get(s.key).filter(|o| !s.main || !o.order.is_empty())
    }
    /// The islands of the bar of a screen.
    pub fn order_for(&self, s: Screen) -> &[Island] {
        match (self.own_of(s), &self.other) {
            (Some(own), _) => &own.order,
            (None, Some(other)) if !s.main && self.all_screens => other,
            _ => &self.order,
        }
    }
    /// The edge an island sits at, or `None` in the middle.
    pub fn pin_for(&self, s: Screen, i: Island) -> Option<Pin> {
        let (left, right) = match self.own_of(s) {
            Some(own) => (&own.left, &own.right),
            None if !s.main && self.all_screens && self.other.is_some() => (&self.other_left, &self.other_right),
            None => return None,
        };
        if left.contains(&i) {
            Some(Pin::Left)
        } else {
            right.contains(&i).then_some(Pin::Right)
        }
    }
    /// The islands of this screen alone, to change them. They start as what it shows now.
    fn own(&mut self, s: Screen) -> &mut Own {
        if self.own_of(s).is_none() {
            let order = self.order_for(s).to_vec();
            let at = |p: Pin| order.iter().copied().filter(|i| self.pin_for(s, *i) == Some(p)).collect();
            let own = Own { left: at(Pin::Left), right: at(Pin::Right), order, ..Own::default() };
            self.screens.insert(s.key.to_owned(), own);
        }
        self.screens.entry(s.key.to_owned()).or_default()
    }
    /// With more than one screen each gets a list of its own at once, from what it shows. Otherwise the one that is left when the main one
    /// is unplugged would become the main one and take over what that showed. Says whether anything is new.
    pub fn adopt(&mut self, screens: &[Screen]) -> bool {
        let new: Vec<Screen> = screens.iter().copied().filter(|s| !self.screens.contains_key(s.key)).collect();
        if screens.len() < 2 || new.is_empty() {
            return false;
        }
        for s in &new {
            // With nothing said about the others, they are like the main one.
            let like = screens.iter().copied().find(|m| m.main).filter(|_| self.other.is_none()).unwrap_or(*s);
            let own = self.own(like).clone();
            self.screens.insert(s.key.to_owned(), own);
        }
        true
    }
    pub fn arrange(&mut self, s: Screen, order: Vec<Island>) {
        let own = self.own(s);
        own.order = order;
        own.repair();
    }
    /// Whether an island that nobody has put on this screen comes there by itself.
    pub fn visits(&self, s: Screen, i: Island) -> bool {
        let order = self.order_for(s);
        i.visits() && order.contains(&Island::Pill) && !order.contains(&i) && !self.own_of(s).is_some_and(|o| o.without.contains(&i))
    }
    /// Whether an island is on this screen and may go from there. The main one keeps its last.
    pub fn may_leave(&self, s: Screen, i: Island) -> bool {
        self.seat(s, i) != Seated::Off && (i.visits() || !s.main || self.order_for(s).len() > 1)
    }
    pub fn seat(&self, s: Screen, i: Island) -> Seated {
        match (self.order_for(s).contains(&i), self.pin_for(s, i)) {
            // It comes beside the pill by itself.
            (false, _) if self.visits(s, i) => match self.pin_for(s, Island::Pill) {
                Some(Pin::Left) => Seated::Left,
                None => Seated::Middle,
                Some(Pin::Right) => Seated::Right,
            },
            (false, _) => Seated::Off,
            (true, Some(Pin::Left)) => Seated::Left,
            (true, None) => Seated::Middle,
            (true, Some(Pin::Right)) => Seated::Right,
        }
    }
    /// The last one on the main screen cannot be switched off.
    pub fn put(&mut self, s: Screen, i: Island, to: Seated) {
        if self.seat(s, i) == to || to == Seated::Off && !self.may_leave(s, i) {
            return;
        }
        let own = self.own(s);
        if to == Seated::Off && i.visits() {
            own.without.push(i);
        }
        if to != Seated::Off {
            own.without.retain(|x| *x != i);
        } else if i == Island::ShowDesktop {
            own.free = false;
        }
        for v in [&mut own.left, &mut own.right] {
            v.retain(|x| *x != i);
        }
        match to {
            Seated::Off => own.order.retain(|x| *x != i),
            _ if !own.order.contains(&i) => {
                // The button for the desktop is in its corner because it is the last one, and stays that.
                let end = own.order.len() - (!own.free && own.order.last() == Some(&Island::ShowDesktop)) as usize;
                own.order.insert(end, i);
            }
            _ => {}
        }
        match to {
            Seated::Left => own.left.push(i),
            Seated::Right => own.right.push(i),
            _ => {}
        }
    }
    /// Whether the button for the desktop was pulled out of its corner.
    pub fn free(&self, s: Screen) -> bool {
        self.own_of(s).is_some_and(|o| o.free)
    }
    /// Whether it stands there: it is the last one that is not at an edge, and nobody has pulled it out.
    fn cornered(&self, s: Screen) -> bool {
        let last = self.order_for(s).iter().rfind(|i| **i == Island::ShowDesktop || self.pin_for(s, **i).is_none() && !i.visits());
        last == Some(&Island::ShowDesktop) && self.pin_for(s, Island::ShowDesktop) != Some(Pin::Left) && !self.free(s)
    }
    /// An island was dragged to between two others. It belongs with them then: next to those at an edge it is one of the edge, too.
    /// `lean`: where it is held in the gap between the two, from 0 to 1. Nearer to one of them it goes to where that one is, and in between it
    /// stays as it was; so nobody has to pull an island from an edge past the whole of the next one.
    pub fn carry(&mut self, s: Screen, i: Island, after: Option<Island>, before: Option<Island>, lean: f32) {
        const NEAR: f32 = 0.45;
        let mut corner = self.cornered(s);
        // Something is taken past the button for the desktop: that gives way like any other, and is the next one from the edge then.
        if corner && i != Island::ShowDesktop && after == Some(Island::ShowDesktop) && self.seat(s, i) != Seated::Off {
            self.put(s, Island::ShowDesktop, Seated::Right);
            self.own(s).free = true;
            corner = false;
        }
        let mut own = self.seat(s, i);
        // The button for the desktop stands in its corner whatever is next to it.
        let near = |x: Option<Island>| x.filter(|x| *x != Island::ShowDesktop || !corner).map(|x| self.seat(s, x));
        let (from, to) = (near(after).unwrap_or(Seated::Left), near(before).unwrap_or(Seated::Right));
        if i == Island::ShowDesktop && own != Seated::Off {
            // Behind all the others: it goes back to the corner, or has not left it yet.
            if before.is_none() && (from == Seated::Right || lean > 1.0 - NEAR || corner && lean >= NEAR) {
                if !corner {
                    let own = self.own(s);
                    own.free = false;
                    own.order.retain(|x| *x != i);
                    own.order.push(i);
                    own.left.retain(|x| *x != i);
                }
                return;
            }
            if corner {
                own = Seated::Right;
            }
            self.own(s).free = true;
        }
        let seat = match () {
            _ if own == Seated::Off || from > to => own,
            _ if lean < NEAR => from,
            _ if lean > 1.0 - NEAR => to,
            _ => own.clamp(from, to),
        };
        let mut order = self.order_for(s).to_vec();
        let with = |x: &Option<Island>| x.is_some_and(|x| self.seat(s, x) == seat);
        // The list also has the islands of the other places in between, so only one of the same place says where it goes.
        let next = match (after.filter(|_| with(&after)), before.filter(|_| with(&before))) {
            (Some(a), _) => Some((a, 1)),
            (None, Some(b)) => Some((b, 0)),
            _ => None,
        };
        if let Some((x, by)) = next {
            order.retain(|o| *o != i);
            let at = order.iter().position(|o| *o == x).map_or(order.len(), |n| n + by);
            order.insert(at, i);
        }
        if order != self.order_for(s) {
            self.arrange(s, order);
        }
        self.put(s, i, seat);
    }
    /// Is the island on the bar of any of these? What it shows then has to be kept up to date.
    pub fn shows(&self, screens: &[Screen], i: Island) -> bool {
        screens.iter().any(|s| self.order_for(*s).contains(&i))
    }
    /// `main`: where the tray appears when it is nowhere to be seen.
    pub fn toggle_tray_pin(&mut self, key: &str, main: Screen) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order_for(main).contains(&Island::Tray) {
                let own = if self.own_of(main).is_some() { &mut self.own(main).order } else { &mut self.order };
                let at = own.iter().position(|i| *i == Island::Status).unwrap_or(0);
                own.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    /// Speak to Aeri: like songs, and set its own volume.
    pub aeri: bool,
    /// Get the pictures of the songs that wait there, as far as Aeri has not yet.
    pub covers: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
    /// How high the box with the words of the song is.
    pub words: f32,
    /// Shuffle and repeat are on the pill as well.
    pub mixes: bool,
}
impl Home {
    /// Seven lines, and nearly twice as many.
    pub const WORDS_MIN: f32 = 264.0;
    pub const WORDS_MAX: f32 = 460.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    /// They come in the island of the clock, if every screen has one, and leave the music alone.
    pub with_clock: bool,
    pub codes: bool,
    pub seconds: u32,
    /// A soft sound of our own, and how loud: 0 to 1. See `chime`.
    pub sound: bool,
    pub sound_level: f32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    /// A device whose battery runs low, while its island is on the bar.
    pub battery: bool,
    /// Nothing in the pill while others see the screen.
    pub quiet_shared: bool,
    /// Downloads have an island of their own, while they run and until the file is opened.
    pub downloads: bool,
    /// They share the place of the clock instead, on every screen where both are.
    pub downloads_with_clock: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    /// A table of Excel with what has to be paid. See `payments`.
    pub payments: String,
    pub clipboard: bool,
    /// Text that looks like an access key is not remembered.
    pub skip_secrets: bool,
}

/// The voice channel. Whether it is wanted at all is whether its island is on a bar; what lets us in is in a file of its own, encrypted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiscordCfg {
    /// Of the user's own application at Discord. Not a secret.
    pub client_id: String,
    /// Say who comes, who leaves, and that oneself has come.
    pub joins: bool,
    pub leaves: bool,
    pub own: bool,
    pub seconds: u64,
    /// Who is there, and who speaks.
    pub people: bool,
    /// Whether we share our screen, and a line in the menu to begin or end that. It takes another permission.
    pub stream: bool,
    /// Those one can go to with a click.
    pub rooms: Vec<crate::discord::Door>,
}
impl Default for DiscordCfg {
    fn default() -> Self {
        DiscordCfg { client_id: String::new(), joins: true, leaves: false, own: false, seconds: 4, people: true, stream: false, rooms: vec![] }
    }
}

/// The button for the diaries: whether it stands alone in the corner at the top left, or with the other islands.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiaryCfg {
    pub corner: bool,
}
impl Default for DiaryCfg {
    fn default() -> Self {
        DiaryCfg { corner: true }
    }
}

/// Whose prices the island of prices has, and which of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RatesCfg {
    pub source: crate::rates::Source,
    pub shows: crate::rates::Kind,
}
impl RatesCfg {
    pub fn kind(&self) -> crate::rates::Kind {
        self.source.kind(self.shows)
    }
}

/// The bridge of Philips Hue. The key to it is not here but in a file of its own, encrypted.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HueCfg {
    /// As typed; `hue::Lan` decides whether it is one at home.
    pub address: String,
}

/// The lights of Govee. They have no key; whoever is in the network can switch them, so this only says whether we look for them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GoveeCfg {
    pub on: bool,
    /// Where they are, as typed, if they are not found by themselves; `govee::addresses` reads it.
    pub addresses: String,
    /// While they go with the screen.
    pub bars: Bars,
    /// How many colours each bar shows then, one above the other.
    pub stages: Stages,
    /// The first of them is at the bottom.
    pub flipped: bool,
}

/// What a phone at home may do here. The key is not in this file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DoorCfg {
    pub on: bool,
}
/// The page for the phone. What lets the phone in is not in this file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RemoteCfg {
    pub on: bool,
    /// The songs played before may be seen there.
    pub recent: bool,
    /// What YouTube Music thinks one would like to hear again may be seen there.
    pub again: bool,
    /// What plays in a browser may be seen and turned there too. Shortcuts never do that.
    pub browsers: bool,
    /// What the sound of this computer comes out of may be seen and chosen there.
    pub outputs: bool,
    /// The lights of the panel may be seen there, and switched.
    pub lights: bool,
    /// The computer may be sent to sleep from there, or switched off.
    pub sleep: bool,
    pub off: bool,
}

/// The cards of the panel of lights in their order. They are learned from what the panel finds, and stay when a light is away for a while.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LightsCfg {
    /// The card whose lights the button on the bar turns; empty for all of them.
    pub dial: String,
    pub cards: Vec<Card>,
    pub merged: Vec<crate::hue::Merged>,
    pub screen: LitBy,
    pub pace: Pace,
}
/// A room, a zone or a light of Govee; `hue::ALL` is the card for all of them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub hidden: bool,
}
impl LightsCfg {
    /// Nobody has more rooms than that; the names come from the network.
    const MOST: usize = 64;
    /// Takes in what is new, at the end, and names that have changed.
    pub fn learn<'a>(&mut self, found: impl Iterator<Item = (&'a str, &'a str)>) {
        for (id, name) in found {
            if let Some(c) = self.cards.iter_mut().find(|c| c.id == id) {
                c.name = name.into();
            } else if self.cards.len() < Self::MOST {
                self.cards.push(Card { id: id.into(), name: name.into(), hidden: false });
            }
        }
    }
    /// Put lights together, at the top, or change what was put together before. Fewer than two are not worth it.
    pub fn merge(&mut self, mut m: crate::hue::Merged) {
        m.of.truncate(Self::MOST);
        m.name = m.name.trim().chars().take(64).collect();
        if m.name.is_empty() {
            m.name = "Birleşik ışıklar".into();
        }
        let known = self.merged.iter().position(|x| x.id == m.id);
        if m.of.len() < 2 || known.is_none() && self.merged.len() >= 16 {
            return;
        }
        if known.is_none() {
            m.id = (1..).map(|n| format!("merged-{n}")).find(|id| !self.merged.iter().any(|x| x.id == *id)).unwrap_or_default();
        }
        // The button on the bar goes on turning what it did.
        if m.whole.contains(&self.dial) {
            self.dial = m.id.clone();
        }
        if !self.cards.iter().any(|c| c.id == m.id) {
            self.cards.insert(0, Card { id: m.id.clone(), ..Default::default() });
        }
        self.learn([(m.id.as_str(), m.name.as_str())].into_iter());
        match known {
            Some(n) => self.merged[n] = m,
            None => self.merged.push(m),
        }
    }
    pub fn split(&mut self, id: &str) {
        self.merged.retain(|m| m.id != id);
        self.cards.retain(|c| c.id != id);
        if self.dial == id {
            self.dial.clear();
        }
    }
    pub fn dialled(&self) -> &str {
        if self.dial.is_empty() {
            crate::hue::ALL
        } else {
            &self.dial
        }
    }
    /// The lights that go with the screen, and the ids of their cards: those of the button on the bar, and all that the user has put
    /// together with one of them. Otherwise a lamp of Govee would stay behind when its button is still that of the room of Hue.
    pub fn synced<'a>(&self, groups: impl Iterator<Item = &'a crate::hue::Group> + Clone) -> (Vec<crate::hue::Light>, Vec<String>) {
        use crate::hue::{singles, ALL};
        let id = self.dialled();
        let own = self.merged.iter().find(|m| m.id == id);
        let mut lights: Vec<_> = match own {
            Some(m) => m.group(groups.clone()).map_or(vec![], |g| g.lights),
            None => singles(groups.clone().filter(|g| id == ALL || g.id == id)).into_iter().map(|s| s.1).collect(),
        };
        let mut cards = vec![id.to_string()];
        // Only what was put together with these, not in turn what was put together with that.
        let first: Vec<String> = lights.iter().map(|l| l.id.clone()).collect();
        for m in self.merged.iter().filter(|m| m.id != id && m.of.iter().any(|x| first.contains(x))) {
            let more: Vec<_> = m.group(groups.clone()).map_or(vec![], |g| g.lights).into_iter().filter(|l| !lights.iter().any(|x| x.id == l.id)).collect();
            if !more.is_empty() {
                cards.push(m.id.clone());
                lights.extend(more);
            }
        }
        (lights, cards)
    }
    pub fn first(&mut self, id: &str) {
        if let Some(n) = self.cards.iter().position(|c| c.id == id) {
            self.cards[..=n].rotate_right(1);
        }
    }
    /// Where it belongs; what is not known yet comes last. `None`: it is not to be seen.
    pub fn place(&self, id: &str) -> Option<usize> {
        match self.cards.iter().position(|c| c.id == id) {
            Some(n) => (!self.cards[n].hidden).then_some(n),
            None => Some(usize::MAX),
        }
    }
}

/// The words of the song that is playing. Whoever has them is told what is playing, so nothing is asked unless this is on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LyricsCfg {
    pub on: bool,
    /// The pill shows the line that is being sung.
    pub pill: bool,
    /// Greek, Cyrillic and Korean words are written as they sound.
    pub sounds: bool,
    /// Only for these players, by the names of `song::player`.
    pub apps: Vec<String>,
}
impl LyricsCfg {
    pub fn wants(&self, source: &str) -> bool {
        self.on && self.chosen(source)
    }
    /// Names from before all browsers had one between them still count.
    pub fn chosen(&self, source: &str) -> bool {
        let p = crate::song::player(source);
        self.apps.iter().any(|a| crate::song::player(a) == p)
    }
    pub fn choose(&mut self, source: &str, on: bool) {
        let p = crate::song::player(source);
        self.apps.retain(|a| crate::song::player(a) != p);
        if on {
            self.apps.push(p);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            greets: false,
            welcomed: false,
            updates: false,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai],
            screens: BTreeMap::new(),
            other: None,
            other_left: vec![],
            other_right: vec![],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            badges: true,
            only_open: false,
            labels: true,
            disk: DiskShows::Free,
            gpu: GpuShows::Load,
            batteries: Beside::Off,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
            menu_recent: false,
            outputs: false,
            outputs_out: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, aeri: false, covers: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25, words: Home::WORDS_MIN, mixes: false }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            in_pill: true,
            with_clock: true,
            codes: true,
            seconds: 6,
            sound: false,
            sound_level: 0.4,
            agents: Agents::Off,
            shots: true,
            battery: true,
            quiet_shared: true,
            downloads: true,
            downloads_with_clock: true,
            muted: vec![],
        }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], payments: String::new(), clipboard: true, skip_secrets: true }
    }
}

impl Default for LyricsCfg {
    fn default() -> Self {
        Self { on: false, pill: true, sounds: true, apps: vec![crate::song::AERI.into()] }
    }
}
impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest. A list only loses the entries that do not.
            let one = |k: &str, v: &toml::Value| toml::Value::Table(toml::Table::from_iter([(k.to_string(), v.clone())]));
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let fits = |v: &toml::Value| one(key, v).try_into::<T>().is_ok();
                let mut val = val.clone();
                if !fits(&val) {
                    match &mut val {
                        toml::Value::Array(a) => a.retain(|x| fits(&toml::Value::Array(vec![x.clone()]))),
                        toml::Value::Table(t) => t.retain(|k, x| fits(&one(k, x))),
                        _ => continue,
                    }
                    // With nothing left it says nothing.
                    if val.as_array().is_some_and(|a| a.is_empty()) || !fits(&val) {
                        continue;
                    }
                }
                good.insert(key.clone(), val);
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            lights: section(&t, "lights"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            lyrics: section(&t, "lyrics"),
            rates: section(&t, "rates"),
            hue: section(&t, "hue"),
            govee: section(&t, "govee"),
            door: section(&t, "door"),
            remote: section(&t, "remote"),
            discord: section(&t, "discord"),
            diary: section(&t, "diary"),
            ask: section(&t, "ask"),
            share: section(&t, "share"),
            ai: section(&t, "ai"),
            actions: t.get("actions").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|a| a.clone().try_into().ok()).collect(),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        once(&mut self.bar.order);
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        for v in [self.bar.other.as_mut(), Some(&mut self.bar.other_left), Some(&mut self.bar.other_right)].into_iter().flatten() {
            once(v);
        }
        self.bar.screens.values_mut().for_each(Own::repair);
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        for a in &mut self.actions {
            for s in [&mut a.app, &mut a.label, &mut a.run, &mut a.args] {
                *s = s.replace(|c: char| c.is_control(), " ").trim().to_owned();
            }
        }
        let mut seen = std::collections::HashSet::new();
        self.actions.retain(|a| !a.app.is_empty() && !a.label.is_empty() && !a.run.is_empty() && seen.insert((a.app.to_lowercase(), a.label.clone())));
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.alerts.sound_level = if self.alerts.sound_level.is_finite() { self.alerts.sound_level.clamp(0.0, 1.0) } else { 0.4 };
        self.discord.seconds = self.discord.seconds.clamp(2, 30);
        // Whatever else was put here, such as the secret next to it on Discord's page, is not kept.
        self.discord.client_id = crate::discord::id(&self.discord.client_id).unwrap_or("").to_owned();
        self.discord.rooms = crate::discord::Door::sound(&self.discord.rooms);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.home.words = if self.home.words.is_finite() { self.home.words.clamp(Home::WORDS_MIN, Home::WORDS_MAX).round() } else { Home::WORDS_MIN };
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MAIN: Screen = Screen { key: "G27Q2", number: 2, main: true };
    const SIDE: Screen = Screen { key: "ASUS VG249Q1A", number: 1, main: false };
    const THIRD: Screen = Screen { key: "3", number: 3, main: false };
    fn again(c: &Config) -> Config {
        Config::parse(&toml::to_string_pretty(c).unwrap())
    }
    #[test]
    fn the_words_have_a_height_within_reason() {
        let high = |v: &str| Config::parse(&format!("[home]\nwords = {v}")).home.words;
        assert_eq!([high("300.0"), high("1.0"), high("9000.0"), high("nan")], [300.0, Home::WORDS_MIN, Home::WORDS_MAX, Home::WORDS_MIN]);
        assert_eq!(Config::parse("[home]\ntimer = false").home.words, Home::WORDS_MIN);
    }
    #[test]
    fn actions_of_the_user_are_read_one_by_one() {
        let c = Config::parse("[general]\nname = \"x\"\n[[actions]]\napp = \" Brave \"\nlabel = \"Gizli pencere\"\nrun = \"brave.exe\"\nargs = \"--incognito\"\n[[actions]]\napp = \"brave\"\nlabel = \"Gizli pencere\"\nrun = \"twice.exe\"\n[[actions]]\napp = \"Steam\"\nlabel = 5\nrun = \"a\"\n[[actions]]\napp = \"Steam\"\nlabel = \"No program\"\n[[actions]]\napp = \"Steam\"\nlabel = \"Mağaza\\n2\"\nrun = \"steam://store\"");
        let a = |app: &str, label: &str, run: &str, args: &str| Action { app: app.into(), label: label.into(), run: run.into(), args: args.into() };
        assert_eq!(c.actions, [a("Brave", "Gizli pencere", "brave.exe", "--incognito"), a("Steam", "Mağaza 2", "steam://store", "")]);
        assert_eq!((again(&c), c.general.name.as_str()), (c.clone(), "x"));
        for bad in ["actions = 3", "actions = [1, \"x\"]", "[actions]\napp = \"x\""] {
            assert!(Config::parse(bad).actions.is_empty(), "{bad}");
        }
        assert!(!Config::default().bar.menu_recent);
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        for (said, meant) in [("rings", Beside::Rings), ("cells", Beside::Cells), ("lines", Beside::Lines), ("fill", Beside::Fill)] {
            assert_eq!(Config::parse(&format!("[bar]\nbatteries = \"{said}\"")).bar.batteries, meant);
        }
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1", MAIN);
        c.bar.toggle_tray_pin("guid:2222", MAIN);
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1", MAIN);
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222", MAIN);
        c.bar.toggle_tray_pin("app:chat:1", MAIN);
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn screens_without_their_own_are_as_before() {
        let mut c = Config::parse("");
        // Nothing set: every screen follows the main one.
        assert_eq!((c.bar.order_for(MAIN), c.bar.order_for(SIDE)), (&c.bar.order[..], &c.bar.order[..]));
        c = Config::parse("[bar]\nother = [\"status\", \"cpu\", \"cpu\", \"memory\"]\nother_left = [\"status\", \"status\"]\nother_right = [\"memory\"]");
        assert_eq!((c.bar.order_for(MAIN), c.bar.pin_for(MAIN, Island::Status)), (&c.bar.order[..], None));
        // All of the others alike, whatever their number.
        for s in [SIDE, THIRD] {
            assert_eq!(c.bar.order_for(s), [Island::Status, Island::Cpu, Island::Memory]);
            assert_eq!([Island::Status, Island::Cpu, Island::Memory].map(|i| c.bar.seat(s, i)), [Seated::Left, Seated::Middle, Seated::Right]);
        }
        assert_eq!((again(&c), c.bar.other_left.len()), (c.clone(), 1));
        assert_eq!(Config::parse("[bar]\nother = []").bar.order_for(SIDE), []);
        // With one bar only, the list for the others means nothing.
        c.bar.all_screens = false;
        assert_eq!(c.bar.order_for(SIDE), &c.bar.order[..]);
    }
    #[test]
    fn the_old_lists_move_into_a_screen_with_its_first_change() {
        let old = "[bar]\norder = [\"status\", \"pill\", \"apps\"]\nother = [\"status\", \"cpu\", \"memory\"]\nother_left = [\"status\"]\nother_right = [\"memory\"]";
        let mut c = Config::parse(old);
        c.bar.put(SIDE, Island::Cpu, Seated::Off);
        assert_eq!(c.bar.screens[SIDE.key], Own { order: vec![Island::Status, Island::Memory], left: vec![Island::Status], right: vec![Island::Memory], ..Own::default() });
        // Nobody else notices, and what was there before is still there.
        assert_eq!((c.bar.order_for(THIRD).len(), c.bar.order_for(MAIN).len()), (3, 3));
        c.bar.put(MAIN, Island::Apps, Seated::Right);
        assert_eq!((c.bar.seat(MAIN, Island::Apps), c.bar.pin_for(THIRD, Island::Apps)), (Seated::Right, None));
        let was = Config::parse(old).bar;
        assert_eq!((&c.bar.order, &c.bar.other, &c.bar.other_left), (&was.order, &was.other, &was.other_left));
        assert_eq!(again(&c), c);
    }
    #[test]
    fn a_screen_that_is_away_keeps_its_islands() {
        let mut c = Config::parse("[bar.screens.\"3\"]\norder = [\"github\", \"pill\"]\nleft = [\"github\"]");
        let kept = c.bar.screens["3"].clone();
        // Only 1 and 2 are there, and get changed.
        c.bar.arrange(SIDE, vec![Island::Pill]);
        c.bar.put(MAIN, Island::Disk, Seated::Left);
        assert!(!c.bar.shows(&[SIDE, MAIN], Island::Github), "nobody can see it now");
        let c = again(&c);
        assert_eq!(c.bar.screens["3"], kept);
        assert_eq!((c.bar.seat(THIRD, Island::Github), c.bar.screens.len()), (Seated::Left, 3));
        // It is the same screen when it is the main one.
        assert_eq!(c.bar.order_for(Screen { main: true, ..THIRD }), [Island::Github, Island::Pill]);
    }
    #[test]
    fn every_island_goes_everywhere() {
        for i in Island::ALL.iter().copied() {
            for to in [Seated::Left, Seated::Middle, Seated::Right] {
                for s in [MAIN, SIDE] {
                    let mut c = Config::default();
                    c.bar.arrange(s, vec![Island::ALL[(i as usize + 1) % Island::ALL.len()]]);
                    c.bar.put(s, i, to);
                    let mut c = again(&c);
                    assert!(c.bar.seat(s, i) == to && c.bar.shows(&[s], i), "{i:?} {to:?}");
                    c.bar.put(s, i, Seated::Off);
                    assert!(again(&c).bar.seat(s, i) == Seated::Off, "{i:?}");
                }
            }
        }
        let mut c = Config::default();
        c.bar.arrange(THIRD, Island::ALL.to_vec());
        assert_eq!(again(&c).bar.order_for(THIRD), Island::ALL);
    }
    #[test]
    fn a_dragged_island_joins_those_next_to_it() {
        use Island::{Apps, Battery, Discord, Pill, ShowDesktop, Status};
        let mut b = Bar::default();
        b.arrange(MAIN, vec![Apps, Pill, Discord, Battery, Status, ShowDesktop]);
        [Discord, Battery, Status].iter().for_each(|i| b.put(MAIN, *i, Seated::Right));
        let is = |b: &Bar, i, seat, order: &[Island]| assert_eq!((b.seat(MAIN, i), b.order_for(MAIN)), (seat, order));
        let first = b.clone();
        b.carry(MAIN, Pill, Some(Apps), Some(Discord), 0.5);
        assert_eq!(b, first, "nothing was passed");
        b.carry(MAIN, Pill, Some(Discord), Some(Battery), 0.5);
        is(&b, Pill, Seated::Right, &[Apps, Discord, Pill, Battery, Status, ShowDesktop]);
        // Between the two it stays where it was, and on the far side of the other it is in the middle again.
        b.carry(MAIN, Pill, Some(Apps), Some(Discord), 0.5);
        is(&b, Pill, Seated::Right, &[Apps, Pill, Discord, Battery, Status, ShowDesktop]);
        b.carry(MAIN, Pill, None, Some(Apps), 0.5);
        is(&b, Pill, Seated::Middle, &[Pill, Apps, Discord, Battery, Status, ShowDesktop]);
        // The corner is next to the last one, but no place to go to.
        b.carry(MAIN, Discord, Some(Status), Some(ShowDesktop), 0.5);
        is(&b, Discord, Seated::Right, &[Pill, Apps, Battery, Status, Discord, ShowDesktop]);
        // Without any at the edges everything stays in the middle.
        let mut b = Bar::default();
        b.arrange(MAIN, vec![Apps, Pill, Status]);
        b.carry(MAIN, Pill, Some(Status), None, 0.5);
        is(&b, Pill, Seated::Middle, &[Apps, Status, Pill]);
        b.carry(MAIN, Pill, None, Some(Apps), 0.5);
        is(&b, Pill, Seated::Middle, &[Pill, Apps, Status]);
        b.carry(MAIN, Discord, Some(Apps), None, 0.5);
        assert_eq!(b.seat(MAIN, Discord), Seated::Off);
    }
    #[test]
    fn an_island_leaves_an_edge_as_soon_as_it_is_nearer_to_the_next() {
        use Island::{Lights, Pill, Status};
        let mut b = Bar::default();
        b.arrange(MAIN, vec![Pill, Status, Lights]);
        b.put(MAIN, Lights, Seated::Right);
        // Alone at the edge, pulled towards the middle, and back.
        b.carry(MAIN, Lights, Some(Status), None, 0.5);
        assert_eq!(b.seat(MAIN, Lights), Seated::Right);
        b.carry(MAIN, Lights, Some(Status), None, 0.2);
        assert_eq!((b.seat(MAIN, Lights), b.order_for(MAIN)), (Seated::Middle, &[Pill, Status, Lights][..]));
        b.carry(MAIN, Lights, Some(Status), None, 0.5);
        assert_eq!(b.seat(MAIN, Lights), Seated::Middle);
        b.carry(MAIN, Lights, Some(Status), None, 0.9);
        assert_eq!(b.seat(MAIN, Lights), Seated::Right);
        b.carry(MAIN, Lights, None, Some(Pill), 0.1);
        assert_eq!(b.seat(MAIN, Lights), Seated::Left);
    }
    #[test]
    fn the_button_for_the_desktop_gives_way_in_its_corner() {
        use Island::{Apps, Pill, ShowDesktop, Status};
        let mut b = Bar::default();
        b.arrange(MAIN, vec![Apps, Pill, Status, ShowDesktop]);
        b.put(MAIN, Status, Seated::Right);
        b.carry(MAIN, Pill, Some(ShowDesktop), None, 0.5);
        assert_eq!(b.order_for(MAIN), [Apps, Status, ShowDesktop, Pill]);
        assert!([Status, ShowDesktop, Pill].iter().all(|i| b.seat(MAIN, *i) == Seated::Right) && b.free(MAIN));
        // And back again, one after the other.
        b.carry(MAIN, Pill, Some(Status), Some(ShowDesktop), 0.5);
        assert_eq!(b.order_for(MAIN), [Apps, Status, Pill, ShowDesktop]);
        b.carry(MAIN, Pill, Some(Apps), Some(Status), 0.2);
        assert_eq!((b.seat(MAIN, Pill), b.order_for(MAIN)), (Seated::Middle, &[Apps, Pill, Status, ShowDesktop][..]));
    }
    #[test]
    fn the_button_for_the_desktop_can_leave_its_corner() {
        use Island::{Discord, Pill, ShowDesktop, Status};
        let mut c = Config::default();
        c.bar.arrange(MAIN, vec![Pill, Status, ShowDesktop]);
        let first = c.bar.clone();
        c.bar.carry(MAIN, ShowDesktop, Some(Status), None, 0.5);
        assert_eq!(c.bar, first, "it is still there");
        // To the row, then into the middle of it, to the left edge, and back to the corner.
        c.bar.carry(MAIN, ShowDesktop, Some(Status), None, 0.2);
        assert_eq!((c.bar.free(MAIN), c.bar.seat(MAIN, ShowDesktop), c.bar.order_for(MAIN)), (true, Seated::Middle, &[Pill, Status, ShowDesktop][..]));
        assert_eq!(again(&c), c);
        c.bar.carry(MAIN, ShowDesktop, Some(Pill), Some(Status), 0.5);
        assert_eq!(c.bar.order_for(MAIN), [Pill, ShowDesktop, Status]);
        c.bar.carry(MAIN, ShowDesktop, None, Some(Pill), 0.1);
        assert_eq!(c.bar.seat(MAIN, ShowDesktop), Seated::Left);
        c.bar.carry(MAIN, ShowDesktop, Some(Status), None, 0.9);
        assert_eq!((c.bar.free(MAIN), c.bar.seat(MAIN, ShowDesktop), c.bar.order_for(MAIN)), (false, Seated::Middle, &[Pill, Status, ShowDesktop][..]));
        // With others at the right edge it goes among those, and behind the last of them is the corner.
        c.bar.arrange(MAIN, vec![Pill, Discord, Status, ShowDesktop]);
        [Discord, Status].iter().for_each(|i| c.bar.put(MAIN, *i, Seated::Right));
        c.bar.carry(MAIN, ShowDesktop, Some(Discord), Some(Status), 0.5);
        assert_eq!((c.bar.seat(MAIN, ShowDesktop), c.bar.order_for(MAIN)), (Seated::Right, &[Pill, Discord, ShowDesktop, Status][..]));
        c.bar.carry(MAIN, ShowDesktop, Some(Status), None, 0.0);
        assert!(!c.bar.free(MAIN) && c.bar.order_for(MAIN).last() == Some(&ShowDesktop));
        // Switched off and on again it is where it belongs.
        c.bar.carry(MAIN, ShowDesktop, None, Some(Pill), 0.1);
        c.bar.put(MAIN, ShowDesktop, Seated::Off);
        assert!(!c.bar.free(MAIN));
    }
    #[test]
    fn screens_are_repaired_one_by_one() {
        let text = "[bar]\nicon_size = 20.0\n[bar.screens.1]\norder = [\"cpu\", \"cpu\", \"from-the-future\", 7, \"pill\"]\nleft = [\"cpu\", \"cpu\", \"disk\"]\nright = [\"cpu\", \"pill\"]
[bar.screens.2]\norder = \"all\"\n[bar.screens.\" \"]\norder = [\"cpu\"]\n[bar.screens.left]\norder = [\"cpu\"]\n[bar.screens.5]\norder = []\n[bar.screens.6]\norder = [\"nonsense\"]\n";
        let c = Config::parse(text);
        assert_eq!(c.bar.screens.keys().collect::<Vec<_>>(), ["1", "5", "left"]);
        assert_eq!(c.bar.screens["1"], Own { order: vec![Island::Cpu, Island::Pill], left: vec![Island::Cpu], right: vec![Island::Pill], ..Own::default() });
        assert_eq!((c.bar.icon_size, again(&c)), (20.0, c.clone()));
        for bad in ["screens = 3", "screens = [1, 2]", "screens = { 1 = 2 }", "screens = { 1 = { left = [\"cpu\"] } }"] {
            let c = Config::parse(&format!("[bar]\n{bad}\nicon_size = 20.0"));
            assert!(c.bar.screens.is_empty() && c.bar.icon_size == 20.0, "{bad}");
        }
        // A bar may be empty, but not the one of the main screen.
        let five = |main| Screen { key: "5", number: 5, main };
        assert_eq!((c.bar.order_for(five(false)).len(), c.bar.order_for(five(true))), (0, &c.bar.order[..]));
    }
    #[test]
    fn something_always_stays_on_the_main_screen() {
        let mut c = Config::default();
        for s in [MAIN, SIDE] {
            for i in Island::ALL {
                c.bar.put(s, *i, Seated::Off);
            }
        }
        assert_eq!((c.bar.order_for(MAIN).len(), c.bar.order_for(SIDE).len()), (1, 0));
    }
    #[test]
    fn islands_stay_with_their_monitor() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]\nother = [\"cpu\", \"pill\"]\nother_left = [\"cpu\"]");
        let before = [MAIN, SIDE].map(|s| c.bar.order_for(s).to_vec());
        assert!(!c.bar.adopt(&[MAIN]) && c.bar.screens.is_empty(), "nothing to tell apart");
        assert!(c.bar.adopt(&[MAIN, SIDE]) && !c.bar.adopt(&[MAIN, SIDE]));
        assert_eq!([MAIN, SIDE].map(|s| c.bar.order_for(s).to_vec()), before);
        // The main one is unplugged: the other becomes the main one, with the number of the first, and shows what it did.
        let mut c = again(&c);
        let alone = Screen { number: 1, main: true, ..SIDE };
        assert!(!c.bar.adopt(&[alone]));
        assert_eq!((c.bar.order_for(alone), c.bar.pin_for(alone, Island::Cpu)), (&before[1][..], Some(Pin::Left)));
        // What is changed meanwhile stays with it too, and the first one is back as it was.
        c.bar.put(alone, Island::Disk, Seated::Right);
        assert_eq!((c.bar.order_for(MAIN), c.bar.seat(SIDE, Island::Disk)), (&before[0][..], Seated::Right));
        // One that was never there before is like the others.
        assert!(c.bar.adopt(&[MAIN, SIDE, THIRD]));
        assert_eq!(c.bar.order_for(THIRD), &before[1][..]);
        // Or like the main one, if nothing was ever said about those.
        let mut c = Config::default();
        c.bar.put(MAIN, Island::Github, Seated::Left);
        c.bar.adopt(&[SIDE, MAIN]);
        assert_eq!((c.bar.order_for(SIDE), c.bar.seat(SIDE, Island::Github)), (c.bar.order_for(MAIN), Seated::Left));
    }
    #[test]
    fn monitors_have_names() {
        let keys = |v: &[(&str, &str)]| screen_keys(&v.iter().map(|x| (x.0.to_string(), x.1.to_string())).collect::<Vec<_>>());
        let path = |m: &str, n: u32| format!(r"\\?\DISPLAY#{m}#5&3f&1&UID{n}#{{e6f07b5f}}");
        let (a, b, c) = (path("GBT2744", 1), path("GBT2744", 2), path("BOE0A1B", 3));
        assert_eq!(keys(&[("G27Q2", &a), ("ASUS VG249Q1A ", &c)]), ["G27Q2", "ASUS VG249Q1A"]);
        // Two of a kind are told apart by their paths, in whatever order they come.
        assert_eq!(keys(&[("G27Q2", &a), ("G27Q2", &b)]), ["G27Q2", "G27Q2 (2)"]);
        assert_eq!(keys(&[("G27Q2", &b), ("G27Q2", &a)]), ["G27Q2 (2)", "G27Q2"]);
        // The panel of a laptop often has no name. Nothing at all is nothing.
        assert_eq!(keys(&[("", &c), ("", ""), ("", "x")]), ["BOE0A1B", "", ""]);
        assert!(std::ptr::eq(keep("G27Q2"), keep(&String::from("G27Q2"))));
    }
    #[test]
    fn screens_have_the_numbers_of_windows() {
        let order = |o: &[&str]| o.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (one, two, three) = (r"\\.\DISPLAY1", r"\\.\DISPLAY2", r"\\.\DISPLAY3");
        // The place in the list counts, not the name.
        assert_eq!(screen_numbers(&[two, one], &order(&[two, one])), [1, 2]);
        assert_eq!(screen_numbers(&[one, three], &order(&[three, two, one])), [3, 1]);
        // Two that show the same are one screen with two places. The first counts.
        assert_eq!(screen_numbers(&[one, two], &order(&[two, two, one])), [3, 1]);
        // Without the list, or with one that lacks a screen, the names have to do.
        assert_eq!(screen_numbers(&[two, one, r"\\.\DISPLAY14"], &[]), [2, 1, 14]);
        assert_eq!(screen_numbers(&[one, two], &order(&[two])), [2, 1]);
        assert_eq!(screen_numbers(&["WinDisc", one, one, r"\\.\DISPLAY", r"\\.\DISPLAY0"], &[]), [2, 1, 3, 4, 5]);
        assert!(screen_numbers(&[], &order(&[one])).is_empty());
    }
    #[test]
    fn pinned_tray_icons_appear_on_the_main_screen() {
        let mut c = Config::default();
        c.bar.arrange(MAIN, vec![Island::Pill, Island::Status]);
        c.bar.toggle_tray_pin("a", MAIN);
        assert_eq!(c.bar.order_for(MAIN), [Island::Pill, Island::Tray, Island::Status]);
        assert!(!c.bar.order.contains(&Island::Tray));
    }
    #[test]
    fn whose_prices_are_wanted_is_remembered() {
        use crate::rates::{Kind, Source};
        let mut c = Config::default();
        assert_eq!((c.rates.source, c.rates.kind()), (Source::Market, Kind::Sells));
        c.rates = RatesCfg { source: Source::Tcmb, shows: Kind::CashBuys };
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).rates, c.rates);
        // One that a newer version may know does no harm to the other.
        let odd = Config::parse("[rates]\nsource = \"moon\"\nshows = \"buys\"").rates;
        assert_eq!((odd.source, odd.kind()), (Source::Market, Kind::Buys));
    }
    #[test]
    fn rates_are_only_shown_when_asked_for() {
        // Whoever has the island goes online for it, so it is never there by itself.
        assert!(!Config::default().bar.shows(&[MAIN, SIDE], Island::Rates));
        let c = Config::parse("[bar]\norder = [\"rates\", \"pill\"]");
        assert!(c.bar.shows(&[MAIN, SIDE], Island::Rates));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn devices_are_only_asked_when_wanted() {
        assert!(!Config::default().bar.shows(&[MAIN, SIDE], Island::Lights) && Config::parse("[bar]\norder = [\"lights\"]\n").bar.shows(&[MAIN, SIDE], Island::Lights));
        assert!(!Config::default().bar.shows(&[MAIN, SIDE], Island::Battery) && Config::default().alerts.battery);
        let c = Config::parse("[bar]\norder = [\"pill\"]\nall_screens = true\nother = [\"battery\"]\n[alerts]\nbattery = false");
        assert!(c.bar.shows(&[MAIN, SIDE], Island::Battery) && !c.alerts.battery);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn discord_is_only_there_when_wanted() {
        let c = Config::default();
        assert!(
            !c.bar.shows(&[MAIN, SIDE], Island::Discord)
                && c.discord
                    == DiscordCfg { joins: true, seconds: 4, ..DiscordCfg { client_id: "".into(), joins: false, leaves: false, own: false, seconds: 0, people: true, stream: false, rooms: vec![] } }
        );
        let c = Config::parse("[bar]\norder = [\"discord\", \"pill\"]\n[discord]\nclient_id = \" 192741864418312192 \"\nseconds = 900\nleaves = true");
        assert!(c.bar.shows(&[MAIN, SIDE], Island::Discord) && c.discord.leaves);
        assert_eq!((c.discord.client_id.as_str(), c.discord.seconds), ("192741864418312192", 30));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        // The secret, pasted into the wrong field.
        let c = Config::parse("[[discord.rooms]]\nid = \"199737254929760258\"\nname = \"Şömine\"\n[[discord.rooms]]\nid = \"../x\"\nname = \"a\"");
        assert_eq!(c.discord.rooms.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Şömine"]);
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).discord, c.discord);
        assert_eq!(Config::parse("[discord]\nclient_id = \"nTfK3sPzQ8wVb1Xy7uLm2RcA9eHd5GjO\"").discord.client_id, "");
    }
    #[test]
    fn nobody_hears_what_is_playing_until_asked_to() {
        let mut c = Config::default();
        assert!(!c.lyrics.wants("ytm-rs.exe"));
        c.lyrics.on = true;
        // Aeri only, unless others are chosen as well.
        assert!(c.lyrics.wants("ytm-rs.exe") && !c.lyrics.wants("Brave") && !c.lyrics.wants(""));
        c.lyrics.apps.push("brave".into());
        assert!(c.lyrics.wants("Brave") && c.lyrics.wants("MSEdge") && !c.lyrics.wants("Spotify.exe"));
        c.lyrics.choose("browser", false);
        assert!(!c.lyrics.wants("Brave") && c.lyrics.wants("ytm-rs.exe"));
        c.lyrics.choose("Spotify.exe", true);
        c.lyrics.choose("spotify", true);
        assert_eq!(c.lyrics.apps, ["aeri", "spotify"]);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        assert_eq!(Config::parse("[lyrics]\non = \"maybe\"\npill = false\n").lyrics, LyricsCfg { pill: false, ..Default::default() });
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn one_unknown_entry_does_not_cost_the_list() {
        // An island of a newer version, after going back to this one.
        let c = Config::parse("[bar]\norder = [\"tray\", \"status\", \"from-tomorrow\", \"apps\", \"pill\"]\npins = [\"a\", 7, \"b\"]\n");
        assert_eq!(c.bar.order, [Island::Tray, Island::Status, Island::Apps, Island::Pill]);
        assert_eq!(c.bar.pins, Some(vec!["a".into(), "b".into()]));
        let c = Config::parse("[ai.accounts]\nclaude = \"hidden\"\ncodex = \"somewhere\"\n");
        assert_eq!(c.ai.accounts, BTreeMap::from([("claude".into(), Seat::Hidden)]));
        // Nothing in it makes sense, or it is only whole with all its parts.
        assert_eq!(Config::parse("[bar]\norder = [\"x\", 1]\n").bar.order, Bar::default().order);
        assert_eq!(Config::parse("[weather.town]\nname = \"Rome\"\nregion = \"\"\nlat = \"x\"\nlon = 1.0\n").weather.town, None);
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn rooms_are_learned_and_can_go_first_or_away() {
        let mut l = LightsCfg::default();
        assert_eq!(l.dialled(), crate::hue::ALL);
        l.learn([("all", "Tüm"), ("a", "Salon"), ("b", "Oda")].into_iter());
        l.first("b");
        l.first("yok");
        l.cards[2].hidden = true;
        l.learn([("a", "Oturma"), ("c", "Mutfak")].into_iter());
        assert_eq!(l.cards.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Oda", "Tüm", "Oturma", "Mutfak"]);
        assert_eq!([l.place("b"), l.place("all"), l.place("a"), l.place("x")], [Some(0), Some(1), None, Some(usize::MAX)]);
        (0..100).for_each(|n| l.learn([(n.to_string().as_str(), "x")].into_iter()));
        assert_eq!(l.cards.len(), 64);
    }
    #[test]
    fn what_was_put_together_goes_with_the_screen_together() {
        use crate::hue::{Group, Light, Merged};
        let light = |id: &str| Light { id: id.into(), there: true, ..Default::default() };
        let room = |id: &str, of: &[&str]| Group { id: id.into(), lights: of.iter().map(|l| light(l)).collect(), ..Default::default() };
        // Two rooms of Hue, and two lamps of Govee, which are groups without lights.
        let all = [room("pc", &["h1", "h2", "h3"]), room("hall", &["h4"]), room("g1", &[]), room("g2", &[])];
        let ids = |l: &LightsCfg| l.synced(all.iter()).0.into_iter().map(|l| l.id).collect::<Vec<_>>();
        let mut l = LightsCfg { dial: "pc".into(), ..Default::default() };
        assert_eq!(ids(&l), ["h1", "h2", "h3"]);
        // Not the whole room, so the button stays with the room.
        l.merge(Merged { name: "Masa".into(), of: ["h1", "h2", "g1"].map(String::from).into(), ..Default::default() });
        assert_eq!(l.dialled(), "pc");
        assert_eq!(ids(&l), ["h1", "h2", "h3", "g1"]);
        assert_eq!(l.synced(all.iter()).1, ["pc", "merged-1"]);
        l.dial = "merged-1".into();
        assert_eq!(ids(&l), ["h1", "h2", "g1"]);
        l.dial = "hall".into();
        assert_eq!((ids(&l), l.synced(all.iter()).1.len()), (vec!["h4".to_string()], 1));
        l.dial.clear();
        assert_eq!((ids(&l).len(), l.synced(all.iter()).1), (6, vec![crate::hue::ALL.to_string()]));
    }
    #[test]
    fn lights_are_put_together_and_apart() {
        use crate::hue::Merged;
        let of = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<Vec<_>>();
        let mut l = Config::parse("[lights]\ndial = \"b\"\ncards = [{ id = \"a\", name = \"Oda\" }]\n").lights;
        l.merge(Merged { name: "Tek".into(), of: of(&["a"]), ..Default::default() });
        assert!(l.merged.is_empty(), "one light alone is nothing to put together");
        l.merge(Merged { name: " B odası ".into(), of: of(&["x", "b"]), whole: of(&["b"]), ..Default::default() });
        assert_eq!((l.dialled(), l.place("merged-1"), l.place("a"), l.cards[0].name.as_str()), ("merged-1", Some(0), Some(1), "B odası"));
        l.merge(Merged { id: "merged-1".into(), name: String::new(), of: of(&["x", "y"]), ..Default::default() });
        l.merge(Merged { name: "C".into(), of: of(&["p", "q"]), ..Default::default() });
        assert_eq!(l.merged.iter().map(|m| (m.id.as_str(), m.name.as_str())).collect::<Vec<_>>(), [("merged-1", "Birleşik ışıklar"), ("merged-2", "C")]);
        l.split("merged-1");
        assert_eq!((l.dialled(), l.merged.len(), l.cards.len()), (crate::hue::ALL, 1, 2));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
    #[test]
    fn nothing_is_shared_unless_asked_for() {
        let c = Config::parse("[bar]\norder = [\"pill\"]");
        assert!(!c.share.on && c.share.news && c.share.with_clock && !Config::default().bar.order.contains(&Island::Lists) && !Island::Lists.visits());
    }
    #[test]
    fn questions_are_only_there_when_asked_for() {
        let mut c = Config::parse("[bar]\norder = [\"pill\", \"clock\", \"apps\"]");
        let (a, b) = (Screen { key: "A", main: true, number: 1 }, Screen { key: "B", main: false, number: 2 });
        assert!(!Config::default().bar.order.contains(&Island::Ask) && !Island::Ask.visits());
        assert!(c.ask.with_clock && c.ask.program.is_empty());
        c.bar.put(a, Island::Ask, Seated::Middle);
        assert_eq!((c.bar.seat(a, Island::Ask), c.bar.seat(b, Island::Ask)), (Seated::Middle, Seated::Off));
    }
    #[test]
    fn what_comes_by_itself_can_be_kept_off_one_screen() {
        let (a, b) = (Screen { key: "a", number: 1, main: true }, Screen { key: "b", number: 2, main: false });
        let mut bar = Config::default().bar;
        bar.arrange(a, vec![Island::Apps, Island::Pill]);
        bar.arrange(b, vec![Island::Pill, Island::Clock]);
        bar.put(b, Island::Pill, Seated::Right);
        assert_eq!((bar.seat(a, Island::Downloads), bar.seat(b, Island::Downloads)), (Seated::Middle, Seated::Right));
        bar.put(b, Island::Downloads, Seated::Off);
        assert_eq!((bar.seat(a, Island::Downloads), bar.seat(b, Island::Downloads)), (Seated::Middle, Seated::Off));
        // It is still so after a restart.
        let mut c = Config { bar, ..Config::default() };
        c.repair();
        let mut c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(!c.bar.visits(b, Island::Downloads) && c.bar.visits(a, Island::Downloads));
        c.bar.put(b, Island::Downloads, Seated::Left);
        assert_eq!(c.bar.seat(b, Island::Downloads), Seated::Left);
        c.bar.put(b, Island::Downloads, Seated::Off);
        assert_eq!(c.bar.seat(b, Island::Downloads), Seated::Off);
    }
    #[test]
    fn the_main_screen_keeps_its_last_island() {
        let (a, b) = (Screen { key: "a", number: 1, main: true }, Screen { key: "b", number: 2, main: false });
        let mut bar = Config::default().bar;
        for s in [a, b] {
            bar.arrange(s, vec![Island::Clock]);
        }
        assert!(!bar.may_leave(a, Island::Clock) && bar.may_leave(b, Island::Clock) && !bar.may_leave(b, Island::Cpu));
        bar.put(a, Island::Clock, Seated::Off);
        assert_eq!(bar.seat(a, Island::Clock), Seated::Middle);
    }
}
