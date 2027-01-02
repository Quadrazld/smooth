//! Everything the interface can show, and everything it can ask for.
use crate::ui::Badge;
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::cache::Cache;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island, Screen};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::jumplist::{Entry, Section};
use smooth_core::lyrics::Lyrics;
use smooth_core::release::{Release, Version};
use smooth_core::song::Song;
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    /// The day: timers, things kept, the calendar. It belongs to the clock.
    Home,
    /// What is playing, with its words.
    Music,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    /// The number of a screen, for a moment.
    Number(u32),
    Settings(Page),
    Welcome(u8),
    /// The diaries.
    Diary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    /// Of an island, about the bar as well.
    Island(smooth_core::config::Island),
    /// All that is due.
    Payments,
    /// One of them, by its name and its day in the table.
    Payment(String, Date),
    /// Of the island of the voice channel.
    Voice,
    /// Somebody in the voice channel.
    Person(smooth_core::discord::Who),
    /// Those there is no room for on the island.
    People,
    Power,
    /// A song of the queue of Aeri: its place there, and which it is.
    Song(usize, String),
    /// The song that Aeri plays.
    Playing,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Islands,
    Search,
    Alerts,
    Home,
    Music,
    Feeds,
    Ai,
    Phone,
    Discord,
    Lights,
    Share,
    Guides,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 17] = [
        Page::General,
        Page::Look,
        Page::Bar,
        Page::Islands,
        Page::Search,
        Page::Alerts,
        Page::Home,
        Page::Music,
        Page::Feeds,
        Page::Ai,
        Page::Phone,
        Page::Discord,
        Page::Lights,
        Page::Share,
        Page::Guides,
        Page::Privacy,
        Page::About,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// The address of the bridge of Philips Hue.
    Hue,
    /// The addresses of lights of Govee.
    Govee,
    /// What lights that are put together are called.
    LightName,
    /// The number of the application at Discord.
    Discord,
    /// The file with what has to be paid.
    Payments,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The search in the settings.
    Settings,
    /// The search for songs.
    Find,
    DiaryTitle,
    DiaryAnswer,
    /// A page of the open diary.
    Leaf(usize),
    /// A question for the assistant, and where that is.
    Ask,
    AskProgram,
    /// Something for a list the home has in common, who writes it, and the code of another computer.
    Share,
    ShareName,
    ShareCode,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hits {
    Songs(Vec<smooth_core::aeri::Next>),
    Failed,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    /// Of all screens whose number is chosen beside it, or of this one if there is nothing to choose.
    Brightness(isize),
    App(String),
    /// The volume Aeri has of its own.
    Aeri,
    /// How loud we hear somebody at Discord.
    Person(smooth_core::discord::Who),
    Light(smooth_core::hue::Target),
    Seek,
    Tint,
    IconSize,
    /// How loud a notification is. It is heard while it is moved.
    Chime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What can share the place of the clock beside the downloads, in the order of the drum.
pub const GUESTS: [Island; 2] = [Island::Ask, Island::Lists];

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    /// Ask the devices for their battery now.
    AskBatteries,
    AskRates,
    /// Open a file that was downloaded and take it off the island.
    Fetched(String),
    /// Take it off without opening; with no path, all that have arrived.
    Unfetch(String),
    /// Stop a torrent, or let it go on.
    FetchPause(String, bool),
    /// Show the downloads of a group, or only its name.
    FetchFold(String),
    /// The program a download comes from, with its own list of them where it has one.
    FetchApp(smooth_core::clients::Source, Option<String>),
    /// An island is no longer to be on this screen.
    LeaveScreen(isize, smooth_core::config::Island),
    /// The whole bar leaves a screen until this is chosen there again.
    PutOff(isize),
    AskWeather,
    /// Bring what is playing to the front, but never start it.
    Player,
    /// Another screen in the settings.
    Screen(u32),
    /// Show on every screen which one it is.
    Numbers,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    /// A line that the app itself or the user has put into its menu.
    Line(Rc<Entry>),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    /// Let the words come so many steps later, or turn so many pages if they have no times.
    Lyrics(i32),
    Timer(i64),
    Focus,
    /// Another tab of what goes by the clock.
    Work(Work),
    /// The drum of the minutes, or that of the hours.
    Drum(bool),
    /// Start what is chosen there, for as long as the drums say.
    Begin,
    /// The computer is not to go off or to sleep by itself.
    OffNever,
    TimerPause,
    TimerStop,
    Lap,
    /// Let go of the drive with that number.
    Eject(u32),
    /// Copy the words in this picture.
    Words(String),
    /// Show or hide the code for a phone's camera.
    Qr(u64),
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    /// Show what is due; that was enough then.
    PaymentsSeen,
    /// The assistant without a question.
    AskOpen,
    /// Lists the home has in common.
    ShareFace(smooth_core::share::Kind),
    ShareSend,
    ShareUndraft(usize),
    ShareDone(String),
    ShareGone(String),
    ShareClear,
    /// Show a code for another computer, or not any more.
    SharePair(bool),
    ShareLeave,
    PaymentsTry,
    /// What the table calls it, its day there, and when it will be paid instead.
    PaymentLater(String, Date, Option<Date>),
    Month,
    Months,
    /// All of the month that day is in.
    InMonth(Date),
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    /// Turn the brightness of this screen, or of all together.
    Lit(Option<isize>),
    Mute,
    MuteApp(String, bool),
    /// The player may be heard again.
    Unhush,
    /// Like the song Aeri plays, or not any more.
    Like(bool),
    /// Go to where this line of the words is sung.
    Verse(usize),
    /// The panel of the music as high as it gets, or as low. Dragged, it takes any height between.
    Stretch,
    /// Hear the sound of a notification.
    Chime,
    /// Keep the panel of the music open, or close it again.
    PinMusic,
    /// Play a song of the queue of Aeri: its place there, and which it is.
    Jump(usize, String),
    /// Have it come right after the one that plays.
    Sooner(usize, String),
    /// It is dragged by this to another place.
    Carry(usize, String),
    /// Put what plays into the queue of Aeri once more: right after this time, or at the end.
    Again(bool),
    Shuffle,
    Repeat(smooth_core::aeri::Repeat),
    /// Show the songs to come instead of the words.
    Queue(bool),
    /// Show the playlists there, and have Aeri play one.
    Lists,
    PlayList(String),
    /// Look for songs there, or not any more; play one that was found, or put it into the queue: after the one that plays, or at the end.
    Find(bool),
    PlaySong(String),
    Enqueue(String, bool),
    /// Switch a light or a group.
    Light(smooth_core::hue::Target, bool),
    /// Show the lights of a group, or not any more.
    LightGroup(String),
    /// Show the colours to choose from for one of them, or not any more.
    /// From now on the button on the bar turns these lights: a group, or all.
    LightDial(String),
    /// Choose lights that are to be one: new, or those of one there is.
    LightMerge(String),
    /// This one belongs to it, or not any more.
    LightPick(String),
    /// Done with choosing; `true` to keep it.
    LightMerged(bool),
    LightSplit(String),
    /// The lights of the button on the bar go with the screen, or not any more.
    LightSync,
    LightTints(smooth_core::hue::Target),
    LightTint(smooth_core::hue::Target, smooth_core::tint::Tint),
    HuePair,
    HueForget,
    /// Show the key for the phone, or hide it.
    DoorKey(bool),
    /// Copy it, so that no history of what was copied has it.
    DoorCopy,
    /// Another key: the one phones have is good for nothing any more.
    DoorNew,
    /// Let a phone in to the page, stop waiting for it, or send it away.
    PhonePair,
    PhoneCancel,
    PhoneForget,
    DiscordAsk,
    DiscordForget,
    /// Go to Discord with this address, or put its window away if one is looking at it.
    DiscordGo(String),
    DiscordSwitch(smooth_core::discord::Switch),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Guide(smooth_core::guides::Guide),
    /// A page of settings with one of its parts open.
    Part(Page, String),
    /// A part of a page of settings opens or closes.
    Fold(Page, String, bool),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    Quit,
    /// End, and begin anew.
    Restart,
    /// The output that is shown is the right one.
    Outlet,
    RestartExplorer,
    Diary(crate::diary::Dia),
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

/// The lights at home.
#[derive(Clone, Debug, Default)]
pub struct Lamps {
    /// There is a key to the bridge.
    pub paired: bool,
    /// Waiting for its button.
    pub pairing: bool,
    /// How that went, for the settings.
    pub said: &'static str,
    /// Known while the panel is open.
    pub home: Option<smooth_core::hue::Home>,
    pub trouble: Option<os::hue::Trouble>,
    /// The one whose colours are to choose from.
    pub tints: Option<smooth_core::hue::Target>,
    /// Those of Govee, each a group without lights in it.
    pub govee: Option<smooth_core::hue::Home>,
    /// Another program is talking to them.
    pub govee_taken: bool,
    /// Nobody was found, and the firewall may be why.
    pub govee_stopped: bool,
    /// What was typed is not an address at home.
    pub govee_odd: bool,
    /// The group whose lights are shown.
    pub open: Option<String>,
    /// Lights are being chosen to be one: its id if there is one already, and those chosen.
    pub merging: Option<(String, Vec<String>)>,
    /// The card whose lights go with the screen.
    pub sync: Option<Vec<String>>,
    /// Their button on the bar is being pulled up or down, or was a moment ago.
    pub dial: Option<smooth_core::hue::Dial>,
    pub last: smooth_core::hue::Last,
}

impl Lamps {
    pub fn groups(&self) -> impl Iterator<Item = &smooth_core::hue::Group> + Clone {
        self.home.iter().chain(&self.govee).flat_map(|h| &h.groups)
    }
    pub fn state(&self, t: &smooth_core::hue::Target) -> Option<(bool, Option<f32>)> {
        if *t == smooth_core::hue::Target::Group(smooth_core::hue::ALL.into()) {
            return smooth_core::hue::together(self.groups()).map(|(_, on, level)| (on, level));
        }
        self.home.iter().chain(&self.govee).find_map(|h| h.state(t))
    }
    /// What is wrong with them, or nothing.
    pub fn lost(&self) -> &'static str {
        use os::hue::Trouble;
        match self.trouble {
            Some(Trouble::Silent) => "Köprüye ulaşılamıyor",
            Some(Trouble::Stranger) => "Köprü tanınmadı",
            Some(Trouble::Refused) => "Köprü bizi tanımıyor",
            Some(Trouble::Busy | Trouble::Odd) => "Köprüden anlaşılır yanıt gelmedi",
            None if self.govee_taken => "Govee meşgul",
            None if self.govee.as_ref().is_some_and(|h| h.groups.is_empty()) => {
                if self.govee_stopped {
                    "Güvenlik duvarı Govee'yi engelliyor olabilir"
                } else {
                    "Govee bulunamadı"
                }
            }
            None => "",
        }
    }
}

impl State {
    /// The lights the user put together that are there now.
    pub fn merged(&self) -> impl Iterator<Item = smooth_core::hue::Group> + '_ {
        self.cfg.lights.merged.iter().filter_map(|m| m.group(self.lamps.groups()))
    }
    /// What the panel shows, in the order the user gave it; `None` is the card for all lights. What is all in one that the user put together
    /// is not shown twice.
    pub fn light_cards(&self) -> Vec<Option<std::borrow::Cow<'_, smooth_core::hue::Group>>> {
        use std::borrow::Cow;
        let all = std::iter::once((smooth_core::hue::ALL, None)).filter(|_| self.lamps.groups().next().is_some());
        let rooms = self.lamps.groups().filter(|g| !self.cfg.lights.merged.iter().any(|m| m.swallows(g)));
        let mut v: Vec<_> = all
            .map(|(id, g)| (id.to_string(), g))
            .chain(self.merged().map(Cow::Owned).chain(rooms.map(Cow::Borrowed)).map(|g| (g.id.clone(), Some(g))))
            .filter_map(|(id, g)| Some((self.cfg.lights.place(&id)?, g)))
            .collect();
        v.sort_by_key(|c| c.0);
        v.into_iter().map(|c| c.1).collect()
    }
    /// The same for the page of the phone: whole cards, as they are here.
    pub fn phone_lamps(&self) -> Vec<smooth_core::remote::Lamp> {
        use smooth_core::hue::{Target, ALL};
        let synced = |id: &str| self.lamps.sync.as_ref().is_some_and(|s| s.iter().any(|x| x == id));
        let row = |id: &str, name: &str, on: bool, level: Option<f32>| smooth_core::remote::Lamp {
            id: id.into(),
            name: name.into(),
            on,
            level: level.map(|l| (l.clamp(0.0, 1.0) * 100.0).round() as u8),
            sync: synced(id),
        };
        let one = |g: Option<std::borrow::Cow<smooth_core::hue::Group>>| match g {
            Some(g) => Some(row(&g.id, &g.name, g.on, g.level)),
            // There is none for a single lamp.
            None => self.lamps.state(&Target::Group(ALL.into())).map(|(on, level)| row(ALL, "Tüm ışıklar", on, level)),
        };
        self.light_cards().into_iter().filter_map(one).take(64).collect()
    }
    /// Why there are none of them.
    pub fn no_lamps(&self) -> &'static str {
        let k = &self.lamps;
        let (hue, govee) = (k.paired && smooth_core::hue::Lan::read(&self.cfg.hue.address).is_some(), self.cfg.govee.on);
        if k.groups().next().is_some() {
            "Bütün odalar gizli. Görünecekleri bilgisayarda Ayarlar > Işıklar'dan seç"
        } else if !hue && !govee {
            "Bilgisayarda bağlı ışık yok. Ayarlar > Işıklar'dan ekle"
        } else if hue && k.home.is_none() && k.trouble.is_none() || govee && k.govee.is_none() && !k.govee_taken {
            "Işıklar aranıyor…"
        } else if k.lost().is_empty() {
            "Işık bulunamadı"
        } else {
            k.lost()
        }
    }
    /// Those of `LightsCfg::synced` that can show a colour, and whom to tell.
    pub fn colourful(&self) -> Vec<(smooth_core::hue::Target, smooth_core::hue::Light)> {
        let all = || self.lamps.groups();
        let lights = self.cfg.lights.synced(all()).0;
        lights.into_iter().filter(|l| l.there && l.can.color).map(|l| (smooth_core::hue::target(all(), &l.id), l)).collect()
    }
    /// The same as `Lamps::state`, also for those.
    pub fn lamp_state(&self, t: &smooth_core::hue::Target) -> Option<(bool, Option<f32>)> {
        let own = |id: &String| self.cfg.lights.merged.iter().find(|m| m.id == *id);
        match t {
            smooth_core::hue::Target::Group(id) if own(id).is_some() => own(id)?.group(self.lamps.groups()).map(|g| (g.on, g.level)),
            _ => self.lamps.state(t),
        }
    }
}

/// The door for a phone at home.
#[derive(Clone, Debug, Default)]
pub struct Phone {
    /// Where it is, while it is open.
    pub at: Option<std::net::SocketAddrV4>,
    /// Only while it is shown in the settings.
    pub key: Option<String>,
    /// Why it is not open, for the settings.
    pub said: &'static str,
    /// What was asked for last, the newest first: when, what, and whether it was done.
    pub last: Vec<(i64, &'static str, bool)>,
}

/// The page for the phone, as the settings show it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remote {
    /// Where it is, while it is served.
    pub address: Option<String>,
    /// A phone was let in.
    pub paired: bool,
    /// How somebody makes sure that the phone was given our certificate.
    pub print: String,
    /// The code that lets one in, and the page that says how.
    pub code: Option<(String, String)>,
    /// What went wrong.
    pub said: &'static str,
}

/// The voice channel one is in at Discord.
#[derive(Clone, Debug, Default)]
pub struct Voice {
    /// There is something that lets us in.
    pub saved: bool,
    /// While there is a line to it, and why there is none any more.
    pub status: Option<smooth_core::discord::Status>,
    /// What was typed is not the number of an application.
    pub odd_id: bool,
    /// Said once, for the settings.
    pub said: &'static str,
    pub room: Option<smooth_core::discord::Room>,
    /// The channels for talking of the server one was in last.
    pub doors: Vec<smooth_core::discord::Door>,
    /// Who is in those one can go to, where there is anybody.
    pub inside: Vec<(smooth_core::discord::Door, Vec<String>)>,
    pub notes: smooth_core::discord::Notes,
    /// The permission is good for sharing the screen.
    pub may_stream: bool,
}

/// How far the search for the words of a song has come.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Search {
    #[default]
    Waiting,
    Asking,
    Nothing,
    Found(Lyrics),
}
/// The words of the song that is playing.
#[derive(Clone, Debug, Default)]
pub struct Words {
    /// What it may be called; empty while nobody wants the words.
    pub song: Vec<Song>,
    pub search: Search,
    /// How often nobody could be reached.
    pub tries: u32,
    /// Tenths of a second by which the words come later.
    pub late: i32,
    /// The video whose words were looked for among those Aeri keeps, and whether they were there.
    pub aeri: Option<(String, bool)>,
}
impl Words {
    pub fn timed(&self) -> Option<&Lyrics> {
        match &self.search {
            Search::Found(l) if l.timed => Some(l),
            _ => None,
        }
    }
}

/// What goes by the clock, in the panel of the clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Stopwatch,
    Timer,
    Focus,
    Off,
    Sleep,
}
impl Work {
    pub const ALL: [Work; 5] = [Work::Stopwatch, Work::Timer, Work::Focus, Work::Off, Work::Sleep];
    pub fn name(self) -> &'static str {
        match self {
            Work::Stopwatch => "Kronometre",
            Work::Focus => "Odaklan",
            Work::Off => "Kapat",
            Work::Sleep => "Uyku",
            Work::Timer => "Sayaç",
        }
    }
    pub fn glyph(self) -> char {
        use crate::ui::g;
        match self {
            Work::Stopwatch => g::TIMER,
            Work::Focus => g::FOCUS,
            Work::Off => g::POWER,
            Work::Sleep => g::MOON,
            Work::Timer => g::CLOCK,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Timer {
    /// In seconds; 0 for a stopwatch.
    pub total: i64,
    /// When it ends, or for a stopwatch when it began.
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
    /// What a stopwatch said at the end of each lap, in milliseconds.
    pub laps: Vec<i64>,
}
impl Timer {
    pub fn new(secs: i64, focus: bool) -> Timer {
        Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus, laps: vec![] }
    }
    /// A stopwatch that has been going for so long.
    pub fn up(gone: Duration) -> Timer {
        let now = Instant::now();
        Timer { total: 0, ends: now.checked_sub(gone).unwrap_or(now), paused: None, focus: false, laps: vec![] }
    }
    pub fn name(&self) -> &'static str {
        match self {
            t if t.focus => "Odak",
            t if t.counts_up() => "Kronometre",
            _ => "Zamanlayıcı",
        }
    }
    pub fn counts_up(&self) -> bool {
        self.total == 0
    }
    pub fn work(&self) -> Work {
        match self {
            t if t.focus => Work::Focus,
            t if t.counts_up() => Work::Stopwatch,
            _ => Work::Timer,
        }
    }
    /// What is left, or what has passed on a stopwatch.
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| if self.counts_up() { self.ends.elapsed() } else { self.ends.saturating_duration_since(Instant::now()) })
    }
    pub fn over(&self) -> bool {
        !self.counts_up() && self.paused.is_none() && self.left().is_zero()
    }
    /// The time to show, and how much of the ring is full.
    pub fn shown(&self) -> (String, f32) {
        let left = self.left().as_secs_f32();
        if self.counts_up() {
            (smooth_core::date::countdown(left as i64), left % 60.0 / 60.0)
        } else {
            (smooth_core::date::countdown(left.ceil() as i64), left / self.total.max(1) as f32)
        }
    }
    /// A lap ends here. A stopwatch that rests has none.
    pub fn lap(&mut self) {
        if self.counts_up() && self.paused.is_none() && self.laps.len() < 999 {
            self.laps.push(self.left().as_millis() as i64);
        }
    }
    pub fn go_on(&mut self) {
        if let Some(t) = self.paused.take() {
            self.ends = if self.counts_up() { Timer::up(t).ends } else { Instant::now() + t };
        }
    }
}
/// So many are kept on the island.
pub const MOST_FETCHES: usize = 6;
/// So many that are not complete. Nobody has more, so more are a mistake somewhere.
pub const MOST_OPEN: usize = 40;
/// The number of them in words.
pub fn so_many(n: usize) -> String {
    if n >= MOST_OPEN {
        format!("{MOST_OPEN}+")
    } else {
        n.to_string()
    }
}
/// Keep the last ones of a list that grows at its end.
fn latest<T>(v: &mut Vec<T>, most: usize) {
    v.drain(..v.len().saturating_sub(most));
}
/// A download, on its way or arrived.
pub struct Fetch {
    pub source: smooth_core::clients::Source,
    /// What tells it from the others of its source.
    pub id: String,
    /// The name the source gives it; the folder gives none.
    pub title: String,
    pub path: String,
    pub bytes: u64,
    /// 0 if nobody knows.
    pub total: u64,
    /// Bytes per second, while it runs.
    pub speed: u64,
    pub paused: bool,
    /// Its turn has not come yet.
    pub waits: bool,
    pub done: bool,
    /// How much of a game is in place, and of how much; 0 for all else.
    pub placed: u64,
    pub to_place: u64,
    /// Whether it can be stopped from here.
    pub stops: bool,
    /// So often in a row nothing had come when somebody looked.
    pub still: u8,
    /// The browser that fetches it, where that can be told: how its app is called here.
    pub from: Option<String>,
    /// When `bytes` was last looked at.
    pub at: Instant,
}
impl Fetch {
    pub fn runs(&self) -> bool {
        !self.done && !self.paused && !self.waits
    }
    /// What runs comes first, what has arrived last.
    pub fn rank(&self) -> u8 {
        match self {
            f if f.runs() => 0,
            f if f.done => 3,
            f => 1 + f.waits as u8,
        }
    }
    /// What to call it.
    pub fn name(&self) -> String {
        if !self.title.is_empty() {
            return self.title.clone();
        }
        let name = std::path::Path::new(&self.path).file_name().unwrap_or_default().to_string_lossy().into_owned();
        if self.done {
            return name;
        }
        smooth_core::downloads::coming(&name).map_or_else(|| "İndiriliyor".into(), str::to_owned)
    }
    pub fn key(&self) -> (smooth_core::clients::Source, String) {
        (self.source, self.id.clone())
    }
}
/// Somebody pulls for another output.
#[derive(Clone, Debug, PartialEq)]
pub struct Outlet {
    pub to: String,
}
/// What a drum in the place of an island is about, in the order it had when it was taken.
#[derive(Clone, Debug, PartialEq)]
pub enum Reels {
    /// Counted from the one that plays.
    Songs,
    Fetches(Vec<(smooth_core::clients::Source, String)>),
    /// Of the outputs the sound can come out of.
    Outlets(Vec<String>),
    /// Of what shares the place of the clock.
    Sides(Vec<Island>),
}
/// How it goes with a question for the assistant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Asked {
    #[default]
    Idle,
    Going,
    Failed(&'static str),
}
#[derive(Clone, Debug)]
pub struct Reel {
    pub of: Reels,
    pub drum: smooth_core::drum::Drum,
}
impl State {
    /// The drum that is in the place of an island on a screen, from when it is pulled until it has come to rest.
    pub fn reel_on(&self, monitor: isize, i: Island) -> Option<&Reel> {
        let here = |r: &&Reel| match r.of {
            Reels::Songs => i == Island::Pill && self.pill() == Pill::Media,
            Reels::Fetches(_) => self.face(monitor, i) == Island::Downloads,
            Reels::Outlets(_) => i == Island::Status && self.face(monitor, i) == i,
            Reels::Sides(ref all) => *all == self.sides(monitor, i),
        };
        self.reel.as_ref().filter(|_| !self.tells(monitor, i)).filter(here)
    }
    /// How long the chosen thing is to take. A stopwatch has no end.
    pub fn length(&mut self) -> Option<&mut smooth_core::drum::Length> {
        (self.work != Work::Stopwatch).then(|| &mut self.lengths[self.work as usize])
    }
    pub fn drum(&mut self, minutes: bool) -> Option<&mut smooth_core::drum::Drum> {
        self.length().map(|l| if minutes { &mut l.minutes } else { &mut l.hours })
    }
    /// The panel of the clock opens with the focus, unless something runs or the computer is about to go off.
    pub fn open_work(&mut self, now: i64) {
        self.lengths[Work::Focus as usize] = smooth_core::drum::Length::new(self.cfg.home.focus_minutes);
        let soon = self.off.filter(|p| p.minutes(now) <= 5).map(|p| if p.sleep { Work::Sleep } else { Work::Off });
        self.work = soon.or(self.timer.as_ref().map(Timer::work)).unwrap_or(Work::Focus);
    }
    /// The outputs to choose from, without those that are passed over.
    pub fn outlets(&self) -> impl Iterator<Item = &smooth_platform::audio::Device> {
        self.sound.devices.iter().filter(|d| !self.cfg.bar.outputs_out.contains(&d.id)).take(24)
    }
    /// The one the place of the volume is about just now.
    pub fn outlet_shown(&self) -> Option<&smooth_platform::audio::Device> {
        let to = &self.outlet.as_ref()?.to;
        self.sound.devices.iter().find(|d| d.id == *to)
    }
    /// All that there is to show. A torrent that also lies in the folder is told of once.
    pub fn fetched(&self) -> impl Iterator<Item = &Fetch> {
        use smooth_core::clients::Source;
        let twice = |f: &Fetch| f.source == Source::Folder && !f.done && self.fetches.iter().any(|o| o.source == Source::Qbit && o.title == f.name());
        self.fetches.iter().filter(move |f| !self.fetches_hidden && !twice(f))
    }
    /// The one the island is about: the one that was chosen, or else what still runs, or else the last to arrive.
    pub fn fetch(&self) -> Option<&Fetch> {
        let chosen = self.fetch_chosen.as_ref();
        self.fetched().find(|f| chosen.is_some_and(|c| *c == f.key())).or_else(|| self.fetched().min_by_key(|f| f.rank()))
    }
    /// The island whose place they share on a screen, if they have none of their own there.
    pub fn fetch_host(&self, monitor: isize) -> Option<Island> {
        let screen = self.screen_of(monitor);
        let with = self.cfg.alerts.downloads_with_clock && self.cfg.bar.seat(screen, Island::Downloads) != smooth_core::config::Seated::Off;
        with.then(|| crate::overlay::clock_on(self, monitor)).filter(|i| *i != Island::Pill)
    }
    /// Whether anything is said about downloads at all, be it that there are none.
    pub fn fetches_told(&self) -> bool {
        self.cfg.alerts.downloads && !self.fetches_hidden
    }
    /// What the place of an island is about on a screen: itself, or the downloads.
    pub fn face(&self, monitor: isize, i: Island) -> Island {
        if !self.fetch_face && self.guest.is_none() || self.tells(monitor, i) {
            return i;
        }
        let sides = self.sides(monitor, i);
        let front = [self.fetch_face.then_some(Island::Downloads), self.guest];
        front.into_iter().flatten().find(|f| sides[1..].contains(f)).unwrap_or(i)
    }
    /// The island whose place one of the `GUESTS` shares on a screen, as the downloads do.
    pub fn guest_host(&self, monitor: isize, guest: Island) -> Option<Island> {
        let wanted = match guest {
            Island::Ask => self.cfg.ask.with_clock,
            Island::Lists => self.cfg.share.with_clock,
            _ => false,
        };
        let with = wanted && self.cfg.bar.seat(self.screen_of(monitor), guest) != smooth_core::config::Seated::Off;
        with.then(|| crate::overlay::clock_on(self, monitor)).filter(|i| *i != Island::Pill)
    }
    /// Whether anything else can be in the place of this island.
    pub fn hosts(&self, monitor: isize, i: Island) -> bool {
        self.fetch_host(monitor) == Some(i) || GUESTS.iter().any(|g| self.guest_host(monitor, *g) == Some(i))
    }
    /// All that the place of an island can be turned to, itself first.
    pub fn sides(&self, monitor: isize, i: Island) -> Vec<Island> {
        let fetches = self.fetches_told() && self.fetch_host(monitor) == Some(i);
        let guests = GUESTS.into_iter().filter(|g| self.guest_host(monitor, *g) == Some(i));
        [i].into_iter().chain(fetches.then_some(Island::Downloads)).chain(guests).collect()
    }
    /// This one is in front from now on.
    pub fn face_to(&mut self, to: Island) {
        (self.fetch_face, self.guest) = (to == Island::Downloads, Some(to).filter(|t| GUESTS.contains(t)));
    }
    /// So many sides further. They go round.
    pub fn turn_side(&mut self, monitor: isize, i: Island, by: i32) {
        let (all, now) = (self.sides(monitor, i), self.face(monitor, i));
        let at = all.iter().position(|s| *s == now).unwrap_or(0) as i32;
        self.face_to(all[(at + by).rem_euclid(all.len() as i32) as usize]);
    }
    /// How many programs are fetching something right now.
    pub fn fetching_apps(&self) -> usize {
        self.fetched().filter(|f| f.runs()).map(|f| (f.source, &f.from)).collect::<HashSet<_>>().len()
    }
    /// They come to the front of the clock, or leave it to what was there before.
    pub fn turn_face(&mut self, by: i32) {
        self.fetch_face = !self.fetch_face;
        self.fetch_aside = false;
        self.fetch_turn.turn(by);
    }
    /// Has a download begun that nobody has seen here? It falls into its island from above, also over another one that is there. Where the
    /// clock is in front it only looks in: `brief`.
    pub fn fetches_come(&mut self) -> bool {
        let runs: Vec<_> = self.fetched().filter(|f| f.runs()).map(|f| f.key()).collect();
        let fresh = runs.iter().find(|k| !self.fetch_seen.contains(k)).cloned();
        self.fetch_seen.retain(|k| self.fetches.iter().any(|f| f.source == k.0 && f.id == k.1));
        for k in &runs {
            if !self.fetch_seen.contains(k) {
                self.fetch_seen.push(k.clone());
            }
        }
        if let Some(k) = fresh {
            let hosted = self.displays.iter().any(|d| self.fetch_host(d.0).is_some());
            let brief = hosted && !self.fetch_face || self.fetch_brief.as_ref().is_some_and(|b| b.1);
            self.fetch_face |= hosted;
            (self.fetch_chosen, self.fetch_brief) = (Some(k.clone()), Some((k, brief)));
            self.fetch_aside = false;
            self.fetch_turn.turn(-1);
            return true;
        }
        // Nobody has chosen it, so it does not stay in front of what still runs.
        if self.fetch_brief.as_ref().is_some_and(|b| self.fetch_chosen.as_ref() == Some(&b.0) && !runs.is_empty() && !runs.contains(&b.0)) {
            self.fetch_chosen = None;
        }
        false
    }
    /// It has looked in for long enough.
    pub fn fetch_leaves(&mut self) {
        if self.fetch_brief.take().is_some_and(|b| self.fetch_chosen == Some(b.0)) {
            self.fetch_chosen = None;
        }
        self.turn_face(1);
    }
    /// No list grows for ever, whatever goes wrong with what fills it: this is looked at before every picture. What people have written
    /// themselves is not among it, that is only not taken in any more.
    pub fn within_limits(&mut self) {
        let mut arrived = 0;
        self.fetches.retain(|f| {
            arrived += f.done as usize;
            !f.done || arrived <= MOST_FETCHES
        });
        let mut open: Vec<_> = self.fetches.iter().filter(|f| !f.done).map(|f| (f.rank(), f.key())).collect();
        if open.len() > MOST_OPEN {
            open.sort_by_key(|f| f.0);
            let out: HashSet<_> = open.drain(MOST_OPEN..).map(|f| f.1).collect();
            self.fetches.retain(|f| f.done || !out.contains(&f.key()));
        }
        latest(&mut self.added, 50);
        latest(&mut self.ended, 50);
        latest(&mut self.ejecting, 32);
        self.notes.truncate(200);
        self.results.truncate(200);
        self.recent.truncate(200);
        self.tray.truncate(100);
        self.gauges.truncate(12);
        self.top.truncate(50);
        if let Some(a) = &mut self.agents {
            a.truncate(50);
        }
        if self.names.len() > 1000 {
            let used: HashSet<_> = self.tasks.iter().map(|t| &t.id).chain(self.owner.values()).collect();
            self.names.retain(|id, _| used.contains(id));
        }
    }
    /// All of them by where they come from, in the order of the list.
    pub fn fetch_groups(&self) -> Vec<(smooth_core::clients::Source, Option<String>, Vec<&Fetch>)> {
        let mut out: Vec<(_, _, Vec<&Fetch>)> = vec![];
        let mut all: Vec<_> = self.fetched().collect();
        all.sort_by_key(|f| f.rank());
        for f in all {
            match out.iter_mut().find(|g| (g.0, &g.1) == (f.source, &f.from)) {
                Some(g) => g.2.push(f),
                None => out.push((f.source, f.from.clone(), vec![f])),
            }
        }
        out
    }
    /// The app downloads come from, for its name and its picture.
    pub fn fetch_app(&self, source: smooth_core::clients::Source, from: Option<&str>) -> Option<String> {
        use smooth_core::clients::Source;
        let exe = match source {
            Source::Folder => return from.map(str::to_owned),
            Source::Steam => "steam.exe",
            Source::Qbit => "qbittorrent.exe",
        };
        let is = |p: &str| p.rsplit(['\\', '/']).next().is_some_and(|f| f.eq_ignore_ascii_case(exe));
        self.apps.iter().find(|a| is(&a.target)).map(|a| a.id.clone()).or_else(|| self.wins.iter().find(|w| is(&w.exe)).map(|w| w.exe.clone()))
    }
    /// Whose download a file on its way is. The folder does not say, but often only one browser is open that names them like that.
    pub fn fetching_browser(&self, path: &str) -> Option<String> {
        let firefox = |exe: &str| ["firefox", "zen", "librewolf", "waterfox"].iter().any(|b| os::util::file_stem(exe).to_lowercase().starts_with(b));
        let part = path.to_lowercase().ends_with(".part");
        let known = path.to_lowercase().ends_with(".crdownload") || part;
        let mut all: Vec<_> = self.wins.iter().filter(|w| smooth_core::song::browser(&w.exe) && (!known || firefox(&w.exe) == part)).collect();
        if let Some(w) = all.iter().copied().find(|w| self.progress.contains_key(&w.hwnd)) {
            all = vec![w];
        }
        all.sort_by_key(|w| w.exe.to_lowercase());
        all.dedup_by(|a, b| a.exe.eq_ignore_ascii_case(&b.exe));
        match all[..] {
            [w] => Some(self.owner.get(&w.hwnd).cloned().unwrap_or_else(|| w.exe.clone())),
            _ => None,
        }
    }
    /// How far a download is, from 0 to 1. For the folder only the browser knows, and it says it on its button for all of them together.
    pub fn fetched_part(&self, f: &Fetch) -> Option<f32> {
        use smooth_core::clients::Source;
        if f.done {
            return None;
        }
        // Steam only writes down how much there is when it stops.
        if f.source == Source::Steam && f.bytes == 0 {
            return None;
        }
        if f.total > 0 {
            return Some((f.bytes as f32 / f.total as f32).min(1.0));
        }
        if f.source != Source::Folder || self.fetches.iter().filter(|f| !f.done && f.source == Source::Folder).count() != 1 {
            return None;
        }
        self.wins.iter().filter(|w| smooth_core::song::browser(&w.exe)).find_map(|w| self.progress.get(&w.hwnd)).map(|p| p.percent.min(100) as f32 / 100.0)
    }
    /// The entry of a file in the list of what was copied; only from there can it be dragged away.
    pub fn stashed(&self, path: &str) -> Option<u64> {
        self.stash.items.iter().find(|i| matches!(&i.kind, smooth_core::stash::StashKind::Files(f) if f.len() == 1 && f[0] == path)).map(|i| i.id)
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// Nowhere, it was only said.
    Nobody,
    /// Our own panel.
    Home,
    /// There as well, at the day of the first one.
    Payments,
    /// The lists of the home.
    Lists,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}
/// So long a code is offered, and so long it goes before everything else.
pub const CODE: Duration = Duration::from_secs(45);
const LEADS: Duration = Duration::from_secs(8);
impl Code {
    /// Until when nothing else is shown.
    pub fn leads(&self) -> Instant {
        self.until - (CODE - LEADS)
    }
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

pub const STEAM_DOWNLOADS: &str = "steam://open/downloads";
/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    /// The screens with a bar, with what the system calls them. The main one is `main`.
    /// From left to right.
    pub displays: Vec<(isize, Screen)>,
    /// From the table of the user, and what is wrong with that.
    pub payments: Vec<smooth_core::payments::Payment>,
    pub payments_said: &'static str,
    /// What is due and was not looked at yet, and whether its sign is lit just now.
    pub payments_due: Option<smooth_core::payments::Notice>,
    pub payments_lit: bool,
    /// The number of the one the settings are about, and of none if it has not been chosen.
    pub screen_tab: u32,
    /// How far the settings were dragged from the middle, until the program ends.
    pub sheet_by: (f32, f32),
    /// The panel of the music is being dragged higher or lower, so it stays right under the pointer.
    pub stretching: bool,
    /// How high the words in the pinned panel are. It begins as high as it gets, and is not kept.
    pub pinned_high: f32,
    /// The panel of the music stays until the pin is taken out.
    pub pinned: bool,
    /// It was taken to another place along the bar, together with its pill: the screen, and where its middle is.
    pub away: Option<(isize, f32)>,
    /// That is being done now, so both stay right under the pointer.
    pub towing: bool,
    /// A song of the queue that is being dragged to another place.
    pub lifted: Option<smooth_core::queue::Lift>,
    pub desk: crate::diary::Desk,
    /// Screens where a window has the corner at the top left.
    pub corner_taken: Vec<isize>,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    /// What the app whose menu is open has in it, and what the user has added.
    pub lines: (Vec<Section>, Vec<Entry>),
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    /// `None` while one is on its way, or if there is none.
    /// What programs put on their taskbar buttons, by window.
    pub badges: HashMap<isize, Badge>,
    /// As the programs painted them, for when the colours change.
    pub painted_badges: os::tray::Badges,
    pub progress: HashMap<isize, os::tray::Progress>,
    /// The numbers of apps from the Store, by their ids in small letters.
    pub numbers: os::badges::Numbers,
    pub icons: RefCell<Cache<Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    /// The picture of the song, and its colours.
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, [Color; 2])>,
    pub words: Words,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    /// The one the brightness is turned for; all of them together if none is chosen.
    pub lit: Option<isize>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,
    /// The night light, as the button that shows the desktop has it; `None` where Windows keeps it in a way we do not know.
    pub sky: Option<smooth_core::night::Sky>,
    /// The song is being wound: from where and when it was left, and where it has got to.
    pub wind: Option<(f64, Instant, smooth_core::song::Wind)>,
    /// The way somebody has just turned to another song.
    pub turned: Option<(smooth_core::song::Turn, Instant)>,
    /// The island of Discord is pulled up or down, or was a moment ago.
    pub logo: Option<smooth_core::discord::Logo>,
    /// It is the browser that comes or goes, over the pill, and not Discord.
    pub logo_web: bool,
    /// The pill shows the name of another song than the one that plays.
    pub peek: Option<smooth_core::queue::Peek>,
    /// What is turned in the place of an island just now.
    pub reel: Option<Reel>,
    pub heard: smooth_core::queue::Heard,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub gpu: smooth_core::gpu::Past,
    /// The drives that can be pulled out, and the numbers of those that somebody wants to.
    pub drives: Vec<os::drives::Drive>,
    pub ejecting: Vec<u32>,
    /// The link in the list that stands there as a code.
    pub qr: Option<u64>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// What came while another was shown.
    pub toasts: smooth_core::line::Line<Toast>,
    /// How many were shown so far: one after another they pass by.
    pub toast_no: i32,
    /// The longest of those shown since the island was a clock. It keeps the height that one needed until all are through.
    pub toast_past: String,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    /// How wide the pill of each screen stays while the wheel is turned over it: were it to shrink, the pointer would be over
    /// what lies behind, and the wheel would go there.
    pub kept_wide: Vec<(isize, f32)>,
    /// Whose volume the pill shows; `None` for that of the computer.
    pub volume_of: Option<String>,
    /// Is the player on show muted in the mixer?
    pub hushed: bool,
    /// How much of the sign for that is seen.
    pub hush_seen: f32,
    pub lamps: Lamps,
    pub phone: Phone,
    pub remote: Remote,
    pub voice: Voice,
    /// What Aeri says, while we are connected to it.
    pub aeri: Option<smooth_core::aeri::Snapshot>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub rates: Option<smooth_core::rates::Rates>,
    /// On the way, or the last try was in vain.
    pub rates_asked: bool,
    pub weather_asked: bool,
    /// What was asked for online, as it was when the settings last looked.
    pub asked_online: smooth_core::traffic::Log,
    pub rates_failed: bool,
    /// The devices whose battery is known.
    pub gauges: Vec<smooth_core::battery::Gauge>,
    pub off: Option<smooth_core::shutdown::Plan>,
    pub work: Work,
    /// How long each of `Work::ALL` is to take.
    pub lengths: [smooth_core::drum::Length; 5],
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,
    /// What is being downloaded and what has arrived, the newest first.
    pub fetches: Vec<Fetch>,
    /// The groups of them that show only their name.
    pub fetch_shut: HashSet<String>,
    /// Others see the screen, so no names of files.
    pub fetches_hidden: bool,
    /// The download the island was last turned to.
    /// It was turned aside and not up or down.
    pub fetch_aside: bool,
    /// The island they share with the clock is about them just now.
    pub fetch_face: bool,
    /// It is about one of the `GUESTS`.
    pub guest: Option<Island>,
    pub asked: Asked,
    pub share: crate::share::Share,
    /// Those that have run while anybody looked, so that each one shows itself only once.
    pub fetch_seen: Vec<(smooth_core::clients::Source, String)>,
    /// A group that is being folded away: how much of it is still there.
    pub fetch_folds: Option<(String, smooth_motion::Animated)>,
    /// How the island was turned to it: it goes up and down like the songs that are looked at.
    pub fetch_turn: smooth_core::queue::Peek,
    pub fetch_chosen: Option<(smooth_core::clients::Source, String)>,
    /// One that has just begun shows itself: the island was turned to it by itself, and whether it goes back to the clock soon.
    pub fetch_brief: Option<((smooth_core::clients::Source, String), bool)>,
    /// The same for what the sound comes out of, and the one that is turned to while that is shown.
    pub outlet_turn: smooth_core::queue::Peek,
    pub outlet: Option<Outlet>,

    // The interface itself.
    pub tab: Tab,
    /// The panel of the music shows the songs to come, not the words.
    pub queue: bool,
    /// Or the playlists, which are read when they are first looked at.
    pub on_lists: bool,
    /// Or songs that are looked for, and what was found for which words.
    pub finding: bool,
    pub hits: Option<(String, Hits)>,
    /// The words that are being asked about. What was found before stays in sight meanwhile.
    pub seeking: Option<String>,
    /// Songs that were put into the queue from there.
    pub added: Vec<String>,
    /// And those that were put at its end.
    pub ended: Vec<String>,
    pub lists: Option<Vec<smooth_core::playlist::List>>,
    /// Songs to hear again, read anew whenever somebody looks where they are shown.
    pub again: Vec<smooth_core::again::Shelf>,
    pub day: Date,
    pub month: bool,
    /// The twelve months are there to choose from, in place of the days.
    pub months: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    /// The parts of the settings somebody has opened or closed, and whether they are open.
    pub folds: std::collections::BTreeMap<String, bool>,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    /// Screens the bar was sent away from by hand. Not kept: after a start it is everywhere again.
    pub put_off: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    /// The screens the brightness is turned for in a panel on the screen `at`. With one that can be turned there is nothing to
    /// choose, and it is only offered on that one itself.
    pub fn lit_from(&self, at: isize) -> Vec<&os::power::Screen> {
        match (&self.screens[..], self.lit) {
            ([_, _, ..], Some(m)) if self.screens.iter().any(|s| s.monitor == m) => self.screens.iter().filter(|s| s.monitor == m).collect(),
            ([_, _, ..], _) => self.screens.iter().collect(),
            _ => self.screens.iter().filter(|s| s.monitor == at).collect(),
        }
    }
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            lines: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            // Only the pixels here; the graphics have them once more.
            icons: RefCell::new(Cache::new(|b: &Option<Rc<Bitmap>>| b.as_ref().map_or(0, |b| b.bgra.len()))),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            words: Words::default(),
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            lit: None,
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            sky: None,
            wind: None,
            turned: None,
            logo: None,
            logo_web: false,
            peek: None,
            reel: None,
            heard: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            gpu: Default::default(),
            drives: vec![],
            ejecting: vec![],
            qr: None,
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            toasts: Default::default(),
            toast_no: 0,
            toast_past: String::new(),
            code: None,
            shot: None,
            volume_until: None,
            kept_wide: vec![],
            volume_of: None,
            hushed: false,
            hush_seen: 0.0,
            displays: vec![],
            payments: vec![],
            payments_said: "",
            payments_due: None,
            payments_lit: false,
            screen_tab: 0,
            sheet_by: (0.0, 0.0),
            stretching: false,
            pinned_high: smooth_core::config::Home::WORDS_MAX,
            pinned: false,
            away: None,
            towing: false,
            lifted: None,
            desk: Default::default(),
            corner_taken: vec![],
            lamps: Lamps::default(),
            phone: Phone::default(),
            remote: Remote::default(),
            voice: Voice::default(),
            aeri: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            badges: Default::default(),
            painted_badges: Default::default(),
            progress: Default::default(),
            numbers: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            rates: None,
            rates_asked: false,
            weather_asked: false,
            asked_online: Default::default(),
            rates_failed: false,
            gauges: vec![],
            off: None,
            work: Work::Focus,
            lengths: [0, 5, 25, 60, 30].map(smooth_core::drum::Length::new),
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            fetches: vec![],
            fetch_shut: Default::default(),
            fetches_hidden: false,
            fetch_aside: false,
            fetch_face: false,
            guest: None,
            asked: Asked::Idle,
            share: Default::default(),
            fetch_seen: vec![],
            fetch_folds: None,
            fetch_turn: Default::default(),
            fetch_chosen: None,
            fetch_brief: None,
            outlet_turn: Default::default(),
            outlet: None,
            tab: Tab::Stash,
            queue: false,
            on_lists: false,
            finding: false,
            hits: None,
            seeking: None,
            added: vec![],
            ended: vec![],
            lists: None,
            again: vec![],
            day: Date::of(now),
            month: false,
            months: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            folds: Default::default(),
            wifi_ask: None,
            switch: vec![],
            put_off: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    pub fn screen_of(&self, monitor: isize) -> Screen {
        self.displays.iter().find(|s| s.0 == monitor).map_or(Screen { key: "", number: 1, main: monitor == self.main }, |s| s.1)
    }
    pub fn main_screen(&self) -> Screen {
        self.screen_of(self.main)
    }
    /// The screen the settings are about: the main one, unless another was chosen that is still there.
    pub fn chosen_screen(&self) -> Screen {
        self.displays.iter().map(|s| s.1).find(|s| s.number == self.screen_tab).unwrap_or_else(|| self.main_screen())
    }
    /// Is this island on any bar there is now?
    pub fn shows(&self, i: Island) -> bool {
        self.displays.iter().any(|s| self.cfg.bar.order_for(s.1).contains(&i))
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        let mut all = self.all_tasks_on(monitor);
        if self.cfg.bar.only_open {
            all.retain(|t| !t.windows.is_empty());
        }
        all
    }
    /// Those the arrow beside them can bring back included.
    pub fn all_tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// The windows that a click on an app button of that screen is about. One that is watched on another screen is not put away,
    /// even where the button stands for all; it comes forward with the one here (`tasks::beside`).
    pub fn windows_near(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let mut all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        if all.iter().any(|w| w.monitor == monitor) {
            all.retain(|w| w.monitor == monitor);
        }
        all
    }
    /// The side the next song comes from. By itself a song is followed by the next one.
    pub fn way(&self) -> smooth_core::song::Turn {
        // A player that asks its server takes a while.
        self.turned.filter(|t| t.1.elapsed() < Duration::from_secs(4)).map_or(smooth_core::song::Turn::Next, |t| t.0)
    }
    /// The message there is to be read: a code for the first moments, then the notifications, then the code again.
    pub fn told(&self) -> Option<Pill> {
        let now = Instant::now();
        let code = self.code.as_ref().filter(|c| c.until > now);
        if code.is_some_and(|c| c.copied || c.leads() > now) {
            Some(Pill::Code)
        } else if self.toast.as_ref().is_some_and(|t| t.until > now) {
            Some(Pill::Toast)
        } else {
            code.map(|_| Pill::Code)
        }
    }
    /// Whether messages have the place of the clock. If one screen has no clock they stay in the pill, on all of them.
    pub fn beside_music(&self) -> bool {
        self.cfg.alerts.with_clock && self.displays.iter().all(|d| crate::overlay::clock_on(self, d.0) != Island::Pill)
    }
    /// Whether this island is the one that shows a message instead of what it is there for. The pill has its own way: `pill`.
    pub fn tells(&self, monitor: isize, i: Island) -> bool {
        matches!(i, Island::Clock | Island::Status) && self.told().is_some() && self.beside_music() && crate::overlay::clock_on(self, monitor) == i
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let told = self.told().filter(|_| !self.beside_music());
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now && told.is_some());
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        let what = if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if let Some(told) = told {
            told
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        };
        // A song has room for the volume beside its words.
        if self.volume_until.is_some_and(|t| t > now) && what != Pill::Media {
            Pill::Volume
        } else {
            what
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// What an app wears on its icon: the picture of its first window that has one, or else its number.
    pub fn badge(&self, t: &Task) -> Option<Badge> {
        if !self.cfg.bar.badges {
            return None;
        }
        let number = |id: &str| self.numbers.get(&id.to_lowercase()).cloned();
        let of_window = || self.wins.iter().filter(|w| t.windows.contains(&w.hwnd)).find_map(|w| number(&w.aumid));
        let picture = t.windows.iter().find_map(|w| self.badges.get(w)).cloned();
        picture.or_else(|| number(&t.id).or_else(of_window).map(Badge::Number))
    }
    /// Put the badges that programs have painted into the colours of the bar.
    pub fn dress_badges(&mut self) {
        let dress = |p: &os::image::Pixels| match smooth_core::badge::sign(&p.bgra, p.w, p.h) {
            Some(s) if s.w == 0 => Badge::Number(String::new()),
            Some(s) => Badge::Sign(Bitmap::new(s.w, s.h, s.mask.iter().flat_map(|m| [*m; 4]).collect())),
            None => Badge::Picture(Bitmap::new(p.w, p.h, p.bgra.clone())),
        };
        self.badges = self.painted_badges.iter().map(|(w, p)| (*w, dress(p))).collect();
    }
    /// How far an app is with something; of several windows the one that will take longest.
    pub fn progress(&self, t: &Task) -> Option<os::tray::Progress> {
        t.windows.iter().filter_map(|w| self.progress.get(w)).filter(|_| self.cfg.bar.badges).min_by_key(|p| p.percent).copied()
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        let today = self.today();
        v.extend(self.payments.iter().filter(|p| p.is_on(day)).map(|p| (a, b, p.name.clone(), p.said(day, today), None)));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    /// The browser that plays what the pill shows, if it is one and has a window.
    pub fn browser_plays(&self) -> Option<String> {
        let source = &self.track.as_ref().filter(|t| smooth_core::song::browser(&t.app))?.app;
        match crate::views::home::player_target(self, source) {
            Some(Act::App(id)) => Some(id),
            _ => None,
        }
    }
    /// What the current player has in the volume mixer, if that is certain. Known only while somebody looks at the mixer.
    pub fn player_session(&self) -> Option<&os::audio::Session> {
        let source = &self.track.as_ref().filter(|_| !self.sound.sessions.is_empty())?.app;
        let windows = self.wins.iter().filter_map(|w| Some((self.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
        let apps: Vec<(&str, &str)> = self.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let all: Vec<&str> = self.sound.sessions.iter().map(|s| s.exe.as_str()).collect();
        let exe = smooth_core::tasks::media_session(source, windows, &apps, &all)?;
        self.sound.sessions.iter().find(|s| s.exe == exe)
    }
    /// Is Aeri the player on show, and may we speak to it?
    pub fn aeri_plays(&self) -> bool {
        self.cfg.home.aeri && self.track.as_ref().is_some_and(|t| smooth_core::song::player(&t.app) == smooth_core::song::AERI)
    }
    /// How loud it is by its own account.
    pub fn aeri_volume(&self) -> Option<f32> {
        self.aeri.as_ref().filter(|_| self.aeri_plays())?.volume
    }
    /// The program that plays, by its file if the mixer knows it: that has the better picture.
    pub fn player_file(&self) -> Option<&str> {
        self.player_session().map(|s| s.exe.as_str()).or(self.track.as_ref().map(|t| t.app.as_str()))
    }
    /// Does it like the song on show? Unknown unless it means the same one.
    pub fn aeri_likes(&self) -> Option<bool> {
        let t = self.track.as_ref().filter(|_| self.aeri_plays())?;
        self.aeri.as_ref().filter(|a| a.is(&t.title, &t.artist))?.liked
    }
    /// What it says of itself, while it is the player.
    /// How wide the pill has to stay on this screen.
    pub fn wide_on(&self, monitor: isize) -> Option<f32> {
        // Below its pinned panel it is always as wide as with everything on it.
        let pinned = self.pinned.then(|| crate::views::bar::pinned_width(self));
        self.kept_wide.iter().find(|k| k.0 == monitor).map(|k| k.1).into_iter().chain(pinned).reduce(f32::max)
    }
    pub fn aeri_says(&self) -> Option<&smooth_core::aeri::Snapshot> {
        self.aeri.as_ref().filter(|_| self.aeri_plays())
    }
    /// Aeri tells where the song is that plays, which is good to know once it is over.
    pub fn place_song(&mut self) {
        let Some(t) = self.track.as_ref().filter(|_| self.aeri_plays()) else { return };
        if let Some(own) = self.aeri.as_ref().filter(|a| a.is(&t.title, &t.artist)).and_then(|a| a.own.as_ref()) {
            self.heard.placed(&t.app, own);
        }
    }
    /// How many songs are known before the one that plays, and after it. Only Aeri tells what comes next.
    pub fn around(&self) -> (usize, usize) {
        let back = self.track.as_ref().map_or(0, |t| self.heard.before(&t.app).count());
        (back, self.aeri_says().map_or(0, |a| a.next.len()))
    }
    /// The song the pill shows in place of the one that plays: its title, a line below that, and its place in the queue if it can be played.
    pub fn peeked(&self) -> Option<(String, String, Option<&smooth_core::aeri::Next>)> {
        self.song_at(self.peek.map(|p| p.by).filter(|b| *b != 0)?)
    }
    /// The same for the one so many further on, or back.
    pub fn song_at(&self, by: i32) -> Option<(String, String, Option<&smooth_core::aeri::Next>)> {
        let t = self.track.as_ref()?;
        let n = by.unsigned_abs() as usize;
        let line = |place: String, artist: &str| if artist.is_empty() { place } else { format!("{place} · {artist}") };
        Some(if by == 0 {
            (t.title.clone(), line("Çalıyor".into(), &t.artist), None)
        } else if by > 0 {
            match self.aeri_says().map(|a| a.next.get(n - 1)) {
                Some(Some(s)) => (s.title.clone(), line(if n == 1 { "Sıradaki".into() } else { format!("{n}. sırada") }, &s.artist), Some(s)),
                Some(None) => ("Sırada şarkı yok".into(), "Liste burada bitiyor".into(), None),
                None => ("Sıradaki belli değil".into(), format!("{} söylemiyor", self.program_name(&t.app)), None),
            }
        } else {
            match self.heard.before(&t.app).nth(n - 1) {
                Some(p) => (p.title.clone(), line(if n == 1 { "Önceki".into() } else { format!("{n} şarkı önce") }, &p.artist), p.place.as_ref().filter(|_| self.aeri_says().is_some())),
                None => ("Önceki şarkı yok".into(), "Bundan önce çalan olmadı".into(), None),
            }
        })
    }
    /// Whether songs are mixed and played again, by whoever may change it: Aeri itself, or Windows for the other players.
    pub fn order(&self) -> (Option<bool>, Option<smooth_core::aeri::Repeat>) {
        match (self.aeri_says(), &self.track) {
            (Some(a), _) => (a.shuffle, a.repeat),
            (_, Some(t)) => (t.shuffle, t.repeat),
            _ => (None, None),
        }
    }
    /// The name of a program, as the app it belongs to.
    pub fn program_name(&self, exe: &str) -> String {
        let apps: Vec<(&str, &str)> = self.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        smooth_core::tasks::match_app("", exe, &apps).map_or_else(|| self.app_name(exe), |i| self.apps[i].name.clone())
    }
    /// Where the song is for its words, in seconds.
    pub fn sung(&self) -> f64 {
        self.track.as_ref().map_or(0.0, |t| t.now()) - self.words.late as f64 / 10.0
    }
    /// The words for the pill: those with times, if it is to show them.
    pub fn pill_words(&self) -> Option<&Lyrics> {
        self.words.timed().filter(|_| self.cfg.lyrics.pill)
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_stopwatch_counts_up_and_never_ends() {
        let mut t = Timer::up(Duration::from_secs(75));
        assert_eq!((t.shown().0.as_str(), t.over()), ("1:15", false));
        t.lap();
        t.paused = Some(Duration::from_secs(90));
        t.lap();
        assert_eq!(t.laps.len(), 1, "none while it rests");
        t.go_on();
        assert_eq!((t.shown().0.as_str(), t.paused), ("1:30", None));
        assert!(Timer { ends: Instant::now(), ..Timer::new(60, false) }.over());
    }
    #[test]
    fn a_heart_needs_the_same_song_and_the_right_player() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let track = |app: &str, title: &str| {
            Some(os::media::Track {
                app: app.into(),
                title: title.into(),
                artist: "Artist".into(),
                cover: None,
                playing: true,
                position: 0.0,
                duration: 0.0,
                at: Instant::now(),
                can_next: false,
                can_prev: false,
                can_seek: false,
                shuffle: None,
                repeat: None,
                sources: 1,
            })
        };
        st.track = track("ytm-rs.exe", "Song");
        st.aeri = smooth_core::aeri::Snapshot::read(r#"{"title":"Song","artist":"Artist","liked":true,"volume":0.4}"#);
        assert_eq!((st.aeri_likes(), st.aeri_volume()), (None, None), "off from the start");
        st.cfg.home.aeri = true;
        assert_eq!((st.aeri_likes(), st.aeri_volume()), (Some(true), Some(0.4)));
        st.track = track("ytm-rs.exe", "Next");
        assert_eq!((st.aeri_likes(), st.aeri_volume()), (None, Some(0.4)));
        st.track = track("Brave", "Song");
        assert_eq!((st.aeri_likes(), st.aeri_volume()), (None, None));
        (st.track, st.aeri) = (track("ytm-rs.exe", "Song"), None);
        assert_eq!((st.aeri_likes(), st.aeri_volume()), (None, None));
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
    #[test]
    fn no_list_grows_for_ever() {
        let mut st = State::new(Default::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let one = |n: usize, waits, done| Fetch {
            source: smooth_core::clients::Source::Steam,
            id: format!("{n}{done}"),
            title: String::new(),
            path: String::new(),
            bytes: 1,
            total: 2,
            speed: 0,
            paused: false,
            waits,
            done,
            placed: 0,
            to_place: 0,
            stops: false,
            still: 0,
            from: None,
            at: Instant::now(),
        };
        st.fetches = (0..500).map(|n| one(n, n != 499, false)).chain((0..90).map(|n| one(n, false, true))).collect();
        st.added = (0..500).map(|n| n.to_string()).collect();
        st.names = (0..5000).map(|n| (n.to_string(), String::new())).collect();
        st.within_limits();
        let open = st.fetches.iter().filter(|f| !f.done).count();
        assert_eq!((open, st.fetches.len() - open, st.added.len(), st.names.len()), (MOST_OPEN, MOST_FETCHES, 50, 0));
        assert!(st.fetches.iter().any(|f| f.runs()), "what runs is the last to go");
        assert_eq!(st.added.last().map(String::as_str), Some("499"), "the newest stay");
        assert_eq!((so_many(3).as_str(), so_many(500).as_str()), ("3", "40+"));
    }
}
