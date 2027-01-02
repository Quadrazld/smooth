//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg, StatsAsk};
use crate::overlay::{in_the_middle, stays, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::{self, topic};
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::battery::{Heard, Held, Kind, Reading, Warned};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Beside, Config, DiskShows, Edge, Glass, GpuShows, Hide, Island, MotionSpeed, MotionStyle, Screen, Seat, Theme};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::jumplist::{self, Entry, Section};
use smooth_core::line::Due;
use smooth_core::release::{Memory, News, Version};
use smooth_core::shutdown;
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Lights that go with the screen.
struct Sync {
    lamps: Vec<Synced>,
    /// `None` once it is to end and only the last word of the eye is waited for.
    eye: Option<os::ambient::Eye>,
    /// What somebody did by hand meanwhile, which counts more than what was before.
    then: Vec<(smooth_core::hue::Target, smooth_core::hue::Change)>,
    /// What was seen last, for a lamp that joins while nothing moves.
    last: Option<Box<os::ambient::Shades>>,
}
impl Sync {
    /// Somebody turns a light by hand: `t`, which may be a room of these lights. Until the end its level is how bright it may become,
    /// switched off it stays dark while the others go on, and anything else takes it out. `false` when none is left.
    fn hears(&mut self, t: &smooth_core::hue::Target, room: &[String], c: smooth_core::hue::Change) -> bool {
        use smooth_core::hue::{Change, Target};
        let meant = |l: &Synced| l.to == *t || matches!(&l.to, Target::Light(id) if room.contains(id));
        match c {
            Change::On(_) | Change::Level(..) => {
                for l in self.lamps.iter_mut().filter(|l| meant(l)) {
                    match c {
                        Change::On(on) => l.out = !on,
                        // One that is off is not lit by the level of its room.
                        Change::Level(_, lit) if l.out && !lit => continue,
                        Change::Level(v, _) => (l.out, l.top) = (false, v),
                        _ => {}
                    }
                    self.eye.iter().for_each(|e| e.top(&l.was.id, l.most()));
                }
            }
            // The bridge lets go of all of them or of none.
            _ if self.lamps.iter().any(|l| l.quick && meant(l)) => {
                self.lamps.retain(|l| !meant(l));
                return false;
            }
            _ => self.lamps.retain(|l| !meant(l)),
        }
        self.lamps.iter().any(|l| !l.out)
    }
}
struct Synced {
    to: smooth_core::hue::Target,
    was: smooth_core::hue::Light,
    /// As bright as it may become while it goes with the screen. Afterwards it has the level it `was` at.
    top: f32,
    /// It hears its colours from the eye itself.
    quick: bool,
    /// It is off, and stays so until somebody lights it.
    out: bool,
    /// It said itself that it is as it was before.
    right: bool,
}
impl Synced {
    /// How it was, as it is told at once, or `again` a moment later. Orders get lost, most of all just after the bridge has let go of
    /// a lamp, and then it had its colour back but not its level.
    fn back(&self, again: bool) -> Vec<smooth_core::hue::Change> {
        use smooth_core::hue::{Change, Target};
        let level = self.was.level;
        match (&self.to, self.was.tint) {
            _ if again && self.out => vec![Change::On(false)],
            // Colour and level are for the next time. A lamp of Govee might be lit by them.
            (Target::Light(_), Some(t)) if self.out && level.is_some() => vec![Change::On(false), Change::Both(t, level.unwrap_or(1.0))],
            _ if self.out => self.pair().then_some(Change::Sides(None)).into_iter().chain([Change::On(false)]).collect(),
            (Target::Light(_), Some(t)) if level.is_some() => {
                // A bridge that takes the lamp to be there already may keep the order to itself, so it is a different one.
                let v = level.unwrap_or(1.0) - if again { 0.0 } else { 0.01 };
                vec![Change::Both(t, v.max(0.01))]
            }
            (_, tint) => {
                let end = (self.pair() && !again).then_some(Change::Sides(None));
                let tint = tint.filter(|_| !again || matches!(self.to, Target::Light(_))).map(|t| Change::Tint(t, false));
                end.into_iter().chain(tint).chain(level.map(|v| Change::Level(v, false))).collect()
            }
        }
    }
    fn most(&self) -> f32 {
        if self.out {
            0.0
        } else {
            self.top
        }
    }
    /// Two bars that are one lamp.
    fn pair(&self) -> bool {
        matches!(self.to, smooth_core::hue::Target::Group(_)) && smooth_core::govee::pair(&self.was.name).is_some()
    }
}

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    /// A drive was plugged in or pulled out.
    Drives,
    Minute,
    /// Aeri has not put a song into its queue.
    Lined,
    /// Nobody types on: look for the songs.
    Songs,
    /// Nothing is fetched any more: the clock is back in its place.
    Tuck,
    /// The island has caught a new download.
    Caught,
    /// The volume is back where the output was shown.
    Outlet,
    /// A word after signing in.
    Greet,
    /// A group of downloads folds away a little further.
    Fold,
    /// Nobody pulls at the button of the lights any more.
    Dial,
    /// Lights that were off before they went with the screen go off again.
    Unlit,
    /// Keep how bright they are.
    Lamps,
    /// The one that shows the desktop does not say any more when the night ends.
    Sky,
    /// The sun and the moon go on.
    Rise,
    /// So does the logo of Discord.
    Logo,
    Spin,
    /// It has been seen for long enough.
    Sink,
    /// The table of payments may have changed.
    Payments,
    /// Call the other computers with the same lists.
    Share,
    /// What they have added may be told.
    ShareSay,
    /// The code for another computer is too old.
    ShareCode,
    /// The sign of the payments catches the eye.
    Blink,
    Second,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    /// The pill shows a little more of the song as over.
    Song,
    /// The player is held aside: the song is wound a little further.
    Wind,
    /// The songs make way for one that is dragged.
    Carry,
    /// The pinned panel is back over its place, and closes.
    Unpin,
    /// Aeri had time enough for the song from the phone.
    Sent,
    /// The music stops, as the phone has asked for.
    Sleep,
    /// The code for a phone is over.
    Code,
    /// The pill goes back to the song that plays.
    Peek,
    /// Nobody turns the volume of the player any more.
    Mixer,
    /// By now it is known whether the player is muted.
    Hush,
    /// The sign for that is on its way.
    HushMoves,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// A program was told of a click and should have come to the front by now.
    Answer,
    /// The windows of an app on the other screens are back by now.
    Beside,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Icons of what is being started hop again.
    Hop,
    /// The numbers of the screens go again.
    Numbers,
    /// Something to say or do about switching the computer off.
    Off,
    /// What the island of Discord says for a moment is over.
    Voice,
    /// Who speaks there now.
    Voices,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    Weather,
    Calendars,
    Github,
    Rates,
    Batteries,
    /// Look for the words of the song.
    Lyrics,
    /// The next line of them begins.
    Line,
    Limits,
    Agents,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    /// What swung in the window of the diaries is there.
    Diary,
    Save,
    Restyle,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// How often painting is tried again after it failed, with twice the time in between each time: a minute in all. After
/// that it waits for something that has everything painted.
const PAINT_AGAIN: u32 = 8;
/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// Where the key to the lights is, encrypted by Windows.
const HUE_KEY: &str = "hue.bin";
const DISCORD_KEY: &str = "discord.bin";
const DOOR_KEY: &str = "door.bin";
/// So many of the last things a phone asked for are shown.
const ASKED: usize = 5;
/// Who speaks is painted at most this often.
const VOICES: Duration = Duration::from_millis(200);
/// For so long what was changed here counts more than what the bridge says.
const HUE_LATE: Duration = Duration::from_millis(2500);
/// How long a login code is offered.
/// How long prices are good for. The source works them out about every ten minutes.
/// And not sooner again than this, however often somebody asks.
const RATES_LEAST: Duration = Duration::from_secs(5);
/// The weather changes there every quarter of an hour.
const WEATHER_LEAST: Duration = Duration::from_secs(20);
/// How often devices are asked for their battery.
const BATTERIES: Duration = Duration::from_secs(5 * 60);
/// And the least time between two times, however often somebody wants to know.
const BATTERIES_LEAST: Duration = Duration::from_secs(10);
/// A song is asked about once it has played for so long: whoever skips through a list wants none of them, and
/// players tell the length a moment after the title.
const SETTLED: Duration = Duration::from_millis(800);
/// A picture that could not be had is left alone for so long.
const COVER_REST: Duration = Duration::from_secs(300);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub share: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
    /// What stands on the shelf of the diaries, the open one, and what is ready to be written.
    pub shelf: bool,
    pub book: bool,
    pub diaries: Vec<(PathBuf, Vec<u8>)>,
    /// By how much the words of a song are late.
    pub late: Option<(smooth_core::song::Song, i32)>,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    pub badges: Option<Sender<notify::Cmd>>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<Option<StatsAsk>>,
    pub clips: Sender<()>,
    pub loader: Loader,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    /// When the prices are to be asked for again, if somebody can see them then.
    rates_due: Instant,
    rates_last: Option<Instant>,
    weather_last: Option<Instant>,
    /// So many in a row were in vain.
    rates_tries: usize,
    /// There were some since the start; those of before do not count.
    rates_new: bool,
    /// Somebody wants to hear what came of it.
    tell_rates: bool,
    /// The same for the batteries of devices.
    batteries_due: Instant,
    mutes: smooth_core::battery::Mutes,
    ears: Option<os::hid::Ears>,
    /// Somebody asked, so the answer is said aloud, even if nothing has changed.
    tell_batteries: bool,
    batteries_asked: Option<Instant>,
    /// What they said last.
    readings: Vec<Reading>,
    /// Waiting for the mouse to move, to ask it while it is awake.
    awaited: bool,
    held: Held,
    warned: Warned,
    /// When the words of the song are to be looked for, if somebody can see them then.
    words_due: Instant,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    /// Steps for the volume of the player that wait for the mixer to be read.
    pub player_steps: i32,
    /// The player that is to be muted, or not any more, once the mixer is read.
    hushing: Option<(String, bool)>,
    /// The player whose volume the phone changes, once it is known how loud it is.
    level: Option<(String, smooth_core::door::Do)>,
    hush_at: Instant,
    /// Where a song of the queue is being dragged: the window, the surface, how high the pointer is there, and when it last moved.
    pub lift_at: Option<(isize, Slot, f32, Instant)>,
    /// The last program whose volume was turned: what Windows says of it is late for a moment.
    pub player_turned: Option<(String, Instant)>,
    /// The line to the bridge of the lights, and its number.
    hue: Option<os::hue::Line>,
    hue_number: u32,
    govee: Option<os::govee::Line>,
    govee_number: u32,
    sync: Option<Sync>,
    sync_number: u32,
    /// They were off before, and are to be off again in a moment.
    /// What went with the screen and still has to be told once more how it was.
    unlit: Vec<Synced>,
    /// How often they were told so.
    unlit_told: u8,
    /// The page for the phone.
    pub page: crate::remote::Page,
    pub common: crate::share::Common,
    /// The door for the phone, and its number.
    door: Option<os::door::Line>,
    door_number: u32,
    /// It could not be opened, and nothing has changed since.
    door_stuck: bool,
    /// When somebody last knocked.
    door_heard: Option<Instant>,
    /// A song from the phone on its way to Aeri, and how far that is.
    sent: Option<(String, Sent)>,
    /// Songs on their way into the queue, the first of them told to Aeri, with whether it was there before and who wants to know.
    lining: std::collections::VecDeque<(String, bool, Option<std::sync::mpsc::Sender<smooth_core::remote::Said>>)>,
    /// What was changed here, and when: what the bridge says of that is late for a moment.
    hue_turned: Vec<(smooth_core::hue::Target, Instant)>,
    /// The line to Discord, and its number.
    discord: Option<os::discord::Line>,
    discord_number: u32,
    discord_keep: os::discord::Keep,
    /// The user is being asked by Discord. That goes on without the island, too.
    discord_asks: bool,
    /// Trying again would not help until something is changed.
    discord_over: bool,
    /// Its island was on a bar, and it had a window.
    discord_shown: bool,
    discord_runs: bool,
    discord_people: bool,
    /// When the table of payments was written that we know, and what was said of it last.
    payments_seen: Option<std::time::SystemTime>,
    payments_told: smooth_core::payments::Told,
    /// Somebody wants to see how it looks.
    payments_trial: bool,
    /// So many times more the sign changes.
    payments_blinks: u32,
    discord_doors: Vec<smooth_core::discord::Door>,
    /// Who speaks was shown just now, so the next change waits here.
    discord_next: Option<smooth_core::discord::Room>,
    discord_drawn: Instant,
    /// The line to Aeri, and the number of it, so that nothing late is heard from the one before.
    aeri: Option<os::aeri::Line>,
    aeri_number: u32,
    /// It could not be reached, and nobody tries any more.
    aeri_gone: bool,
    /// Gets the pictures of songs, once there is one to get, and when each was asked for.
    covers: Option<std::sync::mpsc::Sender<String>>,
    covers_asked: HashMap<String, Instant>,
    /// Its volume before it was told a lower one, so that its program can be at its full in the mixer once it has obeyed.
    aeri_before: Option<(String, f32)>,
    /// Its card was on the screen at the last look.
    aeri_card: bool,
    /// When its volume was last changed here: what it says of it is late for a moment.
    pub aeri_turned: Option<Instant>,
    /// When the sky was last moved on.
    pub sky_at: Instant,
    pub logo_at: Instant,
    /// When the hand last moved the drum in the place of an island.
    pub reel_at: Instant,
    /// When the drums last went on.
    pub spin_at: Instant,
    /// A wheel over what turns one at a time.
    pub notches: smooth_core::queue::Notches,
    /// Where the island that is dragged was taken, or last went to another place.
    pub held_from: f32,
    /// The windows that were put away from the bar, the last one at the end.
    pub away: Vec<isize>,
    pub grab: crate::input::Grab,
    /// The top of the settings was clicked then; a second click puts them back in the middle.
    pub sheet_click: Option<Instant>,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The last key pressed what has the focus, so the letter it makes is not for the field.
    pub key_used: bool,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// The panel of the music was pinned, and is again once it closes: it only looks for songs meanwhile.
    pub repin: Option<(Panel, Option<(isize, f32)>)>,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    /// The settings had the keyboard when something was opened over them.
    typed: bool,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    pub game: bool,
    /// The taskbar of Explorer that knows of us.
    explorer: isize,
    visible: bool,
    /// Since when nobody can see anything, and whether the computer was asleep meanwhile; for `greet`.
    left: (Option<i64>, bool),
    /// Somebody has come back and is to be greeted.
    back: bool,
    /// The player whose sound moves the bars.
    listening: Option<String>,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// How many times in a row the screens could not be set up.
    failed: u32,
    /// How often in a row not everything could be painted.
    unpainted: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// What Windows shows the volume in, and whether the pill does it instead.
    bubble: (isize, smooth_core::bubble::Bubble),
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// Who fetched the file that is just being given its name.
    pub fetched_by: Option<(String, Instant)>,
    /// Whether Steam and qBittorrent are being looked at.
    follows: bool,
    /// Who was told of a click, and what was in front then.
    pub unanswered: Option<(String, isize)>,
    /// The window that was shown last, and those on the other screens that came with it.
    pub beside: Option<(isize, Vec<isize>)>,
    /// The thread that measures may hold something open.
    measuring: bool,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    quit: bool,
    /// Another copy is to follow this one.
    anew: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

/// The last prices there were from them.
fn kept_rates(from: smooth_core::rates::Source) -> Option<smooth_core::rates::Rates> {
    store::load::<Option<smooth_core::rates::Rates>>(&file(from.file())).filter(|r| r.sound())
}
fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}

/// How far a song from the phone has come.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sent {
    Waiting,
    Queued,
    Called,
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load(&file("config.toml"));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        // Before 1.4.6 anybody could read it.
        let (sealed, open) = (file("stash.sealed"), file("stash.json"));
        st.stash = if sealed.exists() { store::load_with(&sealed, os::vault::unseal) } else { store::load(&open) };
        st.screen = store::load(&file("screen.json"));
        st.folds = store::load(&file("folds.json"));
        st.rates = kept_rates(st.cfg.rates.source);
        let rates_due = Instant::now() + st.rates.as_ref().and_then(|r| st.cfg.rates.source.rests(r, util::now(), false)).unwrap_or_default();
        st.battery = power::battery();
        st.lamps.paired = file(HUE_KEY).exists();
        st.lamps.last = store::load(&file("lamps.json"));
        st.voice.saved = file(DISCORD_KEY).exists();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        jobs::guides();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            badges: st.cfg.bar.badges.then(|| os::badges::start(link.post(Msg::Numbers))),
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            rates_due,
            rates_last: None,
            weather_last: None,
            rates_tries: 0,
            rates_new: false,
            tell_rates: false,
            batteries_due: Instant::now(),
            mutes: Default::default(),
            ears: None,
            tell_batteries: false,
            batteries_asked: None,
            readings: vec![],
            awaited: false,
            held: Held::default(),
            warned: Warned::default(),
            words_due: Instant::now(),
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            key_used: false,
            turned: 0,
            player_steps: 0,
            hushing: None,
            level: None,
            hush_at: Instant::now(),
            lift_at: None,
            player_turned: None,
            hue: None,
            hue_number: 0,
            govee: None,
            govee_number: 0,
            sync: None,
            sync_number: 0,
            unlit: vec![],
            unlit_told: 0,
            door: None,
            page: Default::default(),
            common: Default::default(),
            door_number: 0,
            door_stuck: false,
            door_heard: None,
            sent: None,
            lining: Default::default(),
            hue_turned: vec![],
            discord: None,
            discord_number: 0,
            discord_keep: Default::default(),
            discord_asks: false,
            discord_over: false,
            discord_shown: false,
            discord_runs: false,
            discord_people: false,
            payments_seen: None,
            payments_told: store::load(&file("payments.json")),
            payments_trial: false,
            payments_blinks: 0,
            discord_doors: vec![],
            discord_next: None,
            discord_drawn: Instant::now(),
            aeri: None,
            aeri_number: 0,
            aeri_before: None,
            aeri_gone: false,
            covers: None,
            covers_asked: Default::default(),
            aeri_card: false,
            aeri_turned: None,
            sky_at: Instant::now(),
            logo_at: Instant::now(),
            reel_at: Instant::now(),
            spin_at: Instant::now(),
            notches: Default::default(),
            held_from: 0.0,
            away: vec![],
            grab: crate::input::Grab::None,
            sheet_click: None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            repin: None,
            typed: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            revealed: None,
            game: false,
            explorer: taskbar::main_bar(),
            visible: true,
            left: (None, false),
            back: false,
            listening: None,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            unpainted: 0,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            bubble: Default::default(),
            sketch: None,
            fetched_by: None,
            follows: false,
            unanswered: None,
            beside: None,
            measuring: false,
            taking: None,
            reveal: false,
            apps_at: None,
            apps_again: vec![],
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            quit: false,
            anew: false,
        };
        a.tidy();
        if a.st.stash.forget_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        crate::clips::sweep(&a.st.stash);
        a.look();
        a.windows();
        a.build()?;
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        if a.st.cfg.alerts.downloads {
            os::downloads::watch(a.link.post(Msg::Downloaded));
        }
        jobs::drives(&a.link);
        os::night::watch(a.link.post(Msg::Night));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Payments, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.arrived();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    /// How long the prices there are still do, or that long if new ones may be there any time.
    fn rates_rest(&self, or: Duration) -> Duration {
        self.st.rates.as_ref().and_then(|r| self.st.cfg.rates.source.rests(r, util::now(), false)).unwrap_or(or)
    }
    /// Ask for the prices that much later, unless nobody can see them.
    fn rates_again(&mut self, wait: Duration) {
        self.rates_due = Instant::now() + wait;
        if self.waiting(Tick::Rates) {
            self.cancel(Tick::Rates);
            self.at(Tick::Rates, self.rates_due);
        }
    }
    /// The bridge is asked only while the panel of the lights is open.
    /// Somebody looks at the lights, here or on the phone, or something is still being done to them.
    fn lamps_wanted(&self) -> bool {
        self.sync.is_some()
            || !self.unlit.is_empty()
            || self.visible && (self.st.lamps.dial.is_some() || self.shown.panel.as_ref().is_some_and(|p| p.what == What::Widget(Island::Lights)))
            || self.page_lights()
    }
    fn follow_hue(&mut self) {
        let open = self.lamps_wanted();
        if !open {
            self.st.lamps.tints = None;
            // What was asked for last is still sent.
            if self.hue.take().is_some() || self.st.lamps.trouble.is_some() {
                self.hue_turned.clear();
                (self.st.lamps.home, self.st.lamps.trouble) = (None, None);
            }
            return;
        }
        if self.hue.is_some() || !self.st.lamps.paired || self.st.lamps.trouble.is_some() {
            return;
        }
        let Some(at) = smooth_core::hue::Lan::read(&self.st.cfg.hue.address) else { return };
        let Some(secret) = store::read_kept(&file(HUE_KEY)).and_then(|b| os::hue::unlock(&b)) else {
            // From another computer or user, or broken.
            self.st.lamps.trouble = Some(os::hue::Trouble::Refused);
            self.dirty |= topic::LAMPS;
            return;
        };
        self.hue_number = self.hue_number.wrapping_add(1);
        let (n, link) = (self.hue_number, std::sync::Mutex::new(self.link.clone()));
        self.hue = Some(os::hue::open(at, secret, std::sync::Arc::new(move |h| link.lock().unwrap().send(Msg::Hue(n, h)))));
    }
    /// The door for the phone is open as long as the settings say so, and at the address this computer has now.
    fn follow_door(&mut self) {
        if self.st.phone.key.is_some() && !matches!(self.panel(), Some(What::Settings(_))) {
            self.st.phone.key = None;
        }
        if !self.st.cfg.door.on {
            if self.door.take().is_some() || self.door_stuck {
                (self.st.phone, self.door_stuck, self.sent) = (Phone::default(), false, None);
                self.dirty |= topic::VIEW;
            }
        } else if self.door.is_none() && !self.door_stuck {
            let opened = self.open_door();
            self.door_stuck = opened.is_err();
            self.st.phone.said = opened.err().unwrap_or("");
            self.st.phone.at = self.door.as_ref().map(|d| std::net::SocketAddrV4::new(d.at.own, d.at.port));
            self.dirty |= topic::VIEW;
        }
    }
    fn open_door(&mut self) -> std::result::Result<(), &'static str> {
        let at = os::door::place().ok_or("Ev ağı bulunamadı")?;
        let key = self.door_key().ok_or("Anahtar okunamadı ya da saklanamadı. Yeni anahtar yap")?;
        self.door_number = self.door_number.wrapping_add(1);
        let (n, link) = (self.door_number, std::sync::Mutex::new(self.link.clone()));
        let post = std::sync::Arc::new(move |h| link.lock().unwrap().send(Msg::Door(n, h)));
        self.door = Some(os::door::open(at, key, post).ok_or("Kapı açılamadı, başka bir program bu adresi kullanıyor olabilir")?);
        Ok(())
    }
    /// The one that is kept, or a first one. One that cannot be read stays, so that nobody wonders why the phone is not let in any more.
    fn door_key(&self) -> Option<String> {
        match std::fs::read(file(DOOR_KEY)) {
            Ok(b) => os::door::unlock(&b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let k = os::door::new_key()?;
                store::write_atomic(&file(DOOR_KEY), &os::door::lock(&k)?).ok()?;
                Some(k)
            }
            Err(_) => store::read_kept(&file(DOOR_KEY)).and_then(|b| os::door::unlock(&b)),
        }
    }
    pub fn show_key(&mut self, show: bool) {
        self.st.phone.key = if show { self.door_key() } else { None };
        self.dirty |= topic::VIEW;
    }
    pub fn copy_key(&mut self) {
        let done = self.door_key().is_some_and(|k| self.run.hands_off || os::clipboard::write_quietly(self.link_host(), &k));
        let (title, body) = if done { ("Anahtar kopyalandı", "Kopyalama geçmişine yazılmadı") } else { ("Anahtar kopyalanamadı", "Yeniden dene") };
        self.say(title, body);
    }
    pub fn new_key(&mut self) {
        // The old one ends first: it is not to be good for anything if the new one cannot be kept.
        self.door = None;
        let gone = std::fs::remove_file(file(DOOR_KEY));
        if gone.is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound) {
            (self.door_stuck, self.st.phone.at, self.st.phone.said) = (true, None, "Eski anahtar silinemedi, yeniden dene");
            self.dirty |= topic::VIEW;
            return;
        }
        self.door_stuck = false;
        self.show_key(true);
        self.follow_door();
    }
    /// The computer may be in another network now, or in one at last.
    fn move_door(&mut self) {
        if self.st.cfg.door.on && os::door::place().map(|p| (p.own, p.port)) != self.door.as_ref().map(|d| (d.at.own, d.at.port)) {
            self.door = None;
            self.door_stuck = false;
        }
    }
    fn door_said(&mut self, h: os::door::Heard) {
        use os::door::Heard;
        let (what, ok) = match h {
            Heard::Asked(d, back) => {
                let a = self.phone_asks(&d, false);
                let ok = a.ok;
                let _ = back.send(a);
                (d.name(), ok)
            }
            Heard::Refused(no) => (no.said(), false),
            Heard::Closed => {
                (self.door, self.door_stuck) = (None, true);
                (self.st.phone.at, self.st.phone.said) = (None, "Kapı kapandı. Kapatıp yeniden aç");
                self.dirty |= topic::VIEW;
                return;
            }
        };
        self.door_heard = Some(Instant::now());
        self.st.phone.last.insert(0, (util::now(), what, ok));
        self.st.phone.last.truncate(ASKED);
        if matches!(self.panel(), Some(What::Settings(_))) {
            self.dirty |= topic::VIEW;
        }
    }
    /// `browsers`: whether one may be meant too.
    pub fn phone_asks(&mut self, d: &smooth_core::door::Do, browsers: bool) -> smooth_core::door::Answer {
        use smooth_core::door::{elsewhere, Answer, Do, Song};
        const NONE: &str = "Spotify, Aeri ya da Apple Music çalmıyor";
        let yes = |s: &str| Answer::said(true, s);
        match d {
            Do::Status => {
                let Some(t) = self.st.track.as_ref().filter(|t| !smooth_core::song::browser(&t.app)) else { return Answer::said(false, NONE) };
                let id = self.st.aeri_says().filter(|a| a.is(&t.title, &t.artist)).and_then(|a| a.id.as_deref());
                let say = [t.artist.as_str(), t.title.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" - ");
                Answer { ok: true, say, title: t.title.clone(), artist: t.artist.clone(), url: elsewhere(&t.app, id, &t.title, &t.artist) }
            }
            Do::Toggle | Do::Play | Do::Pause | Do::Next | Do::Previous => {
                let shown = self.st.track.as_ref().map(|t| t.app.clone());
                let all: Vec<_> = self.st.players.iter().map(|p| (p.app.as_str(), p.playing)).collect();
                let Some(p) = smooth_core::door::meant(shown.as_deref(), &all, browsers).map(|i| self.st.players[i].clone()) else { return Answer::said(false, NONE) };
                let ours = shown.as_ref() == Some(&p.app);
                // What is on show is known sooner than what Windows says of all of them.
                let playing = self.st.track.as_ref().filter(|_| ours).map_or(p.playing, |t| t.playing);
                use media::Button;
                let (cmd, button, say) = match d {
                    Do::Play if playing => return yes("Zaten çalıyor"),
                    Do::Pause if !playing => return yes("Zaten duruyor"),
                    Do::Next if !p.can_next => return Answer::said(false, "Sonraki şarkı yok"),
                    Do::Previous if !p.can_prev => return Answer::said(false, "Önceki şarkı yok"),
                    Do::Next => (media::Cmd::Next, Button::Next, "Sonraki şarkı"),
                    Do::Previous => (media::Cmd::Prev, Button::Previous, "Önceki şarkı"),
                    _ if playing => (media::Cmd::Toggle, Button::Pause, "Duraklatıldı"),
                    _ => (media::Cmd::Toggle, Button::Play, "Çalıyor"),
                };
                if ours {
                    self.media(cmd);
                } else {
                    // The pill goes on with what the phone has just turned.
                    let _ = self.to.media.send(media::Cmd::Show(p.key));
                    let _ = self.to.media.send(media::Cmd::Preview(p.key, button));
                }
                yes(say)
            }
            // The music alone, not everything one hears.
            Do::Louder | Do::Quieter | Do::Volume(_) => {
                let shown = self.st.track.as_ref().map(|t| t.app.clone());
                let all: Vec<_> = self.st.players.iter().map(|p| (p.app.as_str(), p.playing)).collect();
                let Some(p) = smooth_core::door::meant(shown.as_deref(), &all, browsers).map(|i| self.st.players[i].clone()) else { return Answer::said(false, NONE) };
                if shown.as_ref() != Some(&p.app) {
                    let _ = self.to.media.send(media::Cmd::Show(p.key));
                }
                self.level = Some((p.app, d.clone()));
                // Nobody may have looked at the mixer until now, and Aeri may have to be called first.
                self.later(Tick::Mixer, 2500);
                self.watch_mixer();
                self.follow_aeri();
                self.set_level(false);
                match d {
                    Do::Volume(v) => yes(&format!("Şarkının sesi %{v}")),
                    _ => yes(d.name()),
                }
            }
            Do::Mute => {
                let shown = self.st.track.as_ref().map(|t| t.app.clone());
                let all: Vec<_> = self.st.players.iter().map(|p| (p.app.as_str(), p.playing)).collect();
                let Some(p) = smooth_core::door::meant(shown.as_deref(), &all, browsers).map(|i| self.st.players[i].clone()) else { return Answer::said(false, NONE) };
                let ours = shown.as_ref() == Some(&p.app);
                if !ours {
                    let _ = self.to.media.send(media::Cmd::Show(p.key));
                }
                let on = !(ours && self.st.hushed);
                self.hush(p.app, on);
                yes(if on { "Şarkı susturuldu" } else { "Şarkının sesi açıldı" })
            }
            Do::Song(Song::YouTube(id)) if self.st.cfg.home.aeri => {
                self.sent = Some((id.clone(), Sent::Waiting));
                self.later(Tick::Sent, 8000);
                // It had given up before; the song is a reason to try once more.
                if self.aeri_gone {
                    self.aeri = None;
                }
                self.send_song();
                yes("Aeri'ye gönderildi")
            }
            Do::Song(s) => match s.address() {
                Some((kind, to)) if util::takes(kind) => {
                    util::thread("open", move || _ = util::open(&to));
                    yes("Bilgisayarda açılıyor")
                }
                Some(("spotify", _)) => Answer::said(false, "Bilgisayarda Spotify yok"),
                Some(_) => Answer::said(false, "Bilgisayarda Apple Music yok"),
                None => Answer::said(false, "Aeri ayarlardan kapalı"),
            },
        }
    }
    /// A song goes into the queue of Aeri after the one that plays, and once it is there Aeri goes to it.
    fn send_song(&mut self) {
        let (Some((id, how)), Some(a)) = (&self.sent, &self.st.aeri) else { return };
        if a.id.as_ref() == Some(id) {
            self.sent = None;
            self.cancel(Tick::Sent);
            return;
        }
        let row = a.next.iter().find(|n| n.id == *id).map(|n| n.index);
        let (say, now) = match (how, row) {
            (Sent::Waiting, _) => (smooth_core::aeri::enqueue(id, true), Sent::Queued),
            (Sent::Queued, Some(i)) => (smooth_core::aeri::jump(i, id), Sent::Called),
            _ => return,
        };
        self.tell_aeri(say);
        if let Some(s) = &mut self.sent {
            s.1 = now;
        }
    }
    /// Put a song into the queue, once: right after the one that plays, or at the end.
    pub fn add_song(&mut self, id: String, end: bool, back: Option<std::sync::mpsc::Sender<smooth_core::remote::Said>>) {
        if end {
            // Aeri tells only of the first fifty, so whether it is there cannot be seen.
            let new = !self.st.ended.contains(&id);
            if new {
                self.tell_aeri(smooth_core::aeri::enqueue(&id, false));
                self.st.ended.push(id);
                self.dirty |= topic::VIEW;
            }
            if let Some(b) = back {
                let _ = b.send(smooth_core::remote::Said::new(true, if new { "" } else { "Zaten sırada" }));
            }
            return;
        }
        if self.st.added.contains(&id) {
            if let Some(b) = back {
                let _ = b.send(smooth_core::remote::Said::new(true, "Zaten sırada"));
            }
            return;
        }
        if self.lining.len() >= 50 {
            if let Some(b) = back {
                let _ = b.send(smooth_core::remote::Said::new(false, "Çok fazla şarkı bekliyor"));
            }
            return;
        }
        self.st.added.push(id.clone());
        self.lining.push_back((id, false, back));
        self.dirty |= topic::VIEW;
        if self.lining.len() == 1 {
            self.line_next();
        }
    }
    fn line_next(&mut self) {
        self.cancel(Tick::Lined);
        let Some((id, had, _)) = self.lining.front_mut() else { return };
        let next = self.st.aeri.as_ref().map(|a| a.next.as_slice()).unwrap_or_default();
        *had = next.iter().any(|n| n.id == *id);
        let (first, say) = (next.first().is_some_and(|n| n.id == *id), smooth_core::aeri::enqueue(id, true));
        self.later(Tick::Lined, 6000);
        if first {
            return self.lined();
        }
        self.tell_aeri(say);
    }
    /// Aeri has said what its queue is: is the song there that was sent?
    fn lined(&mut self) {
        let Some(a) = &self.st.aeri else { return };
        let on_way = |id: &String| self.lining.iter().any(|l| l.0 == *id);
        self.st.ended.retain(|i| a.id.as_ref() != Some(i));
        self.st.added.retain(|i| on_way(i) || a.next.iter().any(|n| n.id == *i));
        let Some((id, had, _)) = self.lining.front() else { return };
        let first = a.next.first().is_some_and(|n| n.id == *id);
        if !first && (*had || a.next.iter().all(|n| n.id != *id)) {
            return;
        }
        self.lined_up(true);
    }
    fn lined_up(&mut self, ok: bool) {
        let Some((id, _, back)) = self.lining.pop_front() else { return };
        let why = "Aeri şarkıyı sıraya almadı";
        if !ok {
            self.st.added.retain(|i| *i != id);
        }
        match back {
            Some(b) => _ = b.send(smooth_core::remote::Said::new(ok, if ok { "" } else { why })),
            None if !ok => self.say("Sıraya eklenemedi", why),
            None => {}
        }
        self.dirty |= topic::VIEW | topic::MEDIA;
        self.line_next();
    }
    /// Aeri is not there, or did not take it. One that is in its queue stays there; no browser opens in its place.
    fn song_not_taken(&mut self) {
        self.cancel(Tick::Sent);
        let Some((_, how)) = self.sent.take() else { return };
        self.say("Şarkı açılamadı", if how == Sent::Waiting { "Aeri açık değil" } else { "Aeri şarkıyı çalmadı" });
    }
    /// The same for the lights of Govee, which are looked for each time.
    fn follow_govee(&mut self) {
        let open = self.lamps_wanted();
        if !open || !self.st.cfg.govee.on {
            if self.govee.take().is_some() {
                (self.st.lamps.govee, self.st.lamps.govee_taken, self.st.lamps.govee_stopped) = (None, false, false);
            }
        } else if self.govee.is_none() {
            self.govee_number = self.govee_number.wrapping_add(1);
            let typed = smooth_core::govee::addresses(&self.st.cfg.govee.addresses).unwrap_or_default();
            let (n, link) = (self.govee_number, std::sync::Mutex::new(self.link.clone()));
            self.govee = Some(os::govee::open(typed, std::sync::Arc::new(move |h| link.lock().unwrap().send(Msg::Govee(n, h)))));
        }
    }
    fn govee_said(&mut self, h: os::govee::Heard) {
        match h {
            os::govee::Heard::Home(mut new) => {
                self.unlit_hears(&new);
                self.keep_turned(self.st.lamps.govee.clone(), &mut new);
                if self.st.lamps.govee.as_ref() == Some(&new) {
                    return;
                }
                let more = self.st.lamps.govee.as_ref().map_or(0, |h| h.groups.len()) < new.groups.len();
                self.st.lamps.govee = Some(new);
                self.learn_lights();
                if more {
                    self.dial_heard();
                }
            }
            os::govee::Heard::Taken => self.st.lamps.govee_taken = true,
            os::govee::Heard::Stopped => self.st.lamps.govee_stopped = true,
        }
        self.dirty |= topic::LAMPS;
    }
    /// What was changed a moment ago, or is being dragged, stays as it was asked for.
    fn keep_turned(&mut self, old: Option<smooth_core::hue::Home>, new: &mut smooth_core::hue::Home) {
        self.hue_turned.retain(|t| t.1.elapsed() < HUE_LATE);
        let grabbed = match &self.grab {
            crate::input::Grab::Slide(Slide::Light(t), ..) => Some(t.clone()),
            _ => None,
        };
        let synced = self.sync.iter().flat_map(|s| &s.lamps).map(|l| &l.to);
        if let Some(old) = old {
            for t in self.hue_turned.iter().map(|t| &t.0).chain(&grabbed).chain(synced) {
                new.keep(&old, t);
            }
        }
    }
    /// The settings can only offer rooms that somebody has seen.
    fn learn_lights(&mut self) {
        let mut cards = self.st.cfg.lights.clone();
        let all = (smooth_core::hue::ALL, "Tüm ışıklar");
        cards.learn(std::iter::once(all).chain(self.st.lamps.groups().map(|g| (g.id.as_str(), g.name.as_str()))));
        if cards != self.st.cfg.lights {
            self.set(|c| c.lights = cards);
        }
    }
    fn hue_said(&mut self, h: os::hue::Heard) {
        use os::hue::{Heard, Trouble};
        match h {
            Heard::Home(mut new) => {
                self.unlit_hears(&new);
                self.keep_turned(self.st.lamps.home.clone(), &mut new);
                if self.st.lamps.home.as_ref() != Some(&new) || self.st.lamps.trouble.is_some() {
                    self.st.lamps.trouble = None;
                    let more = self.st.lamps.home.replace(new).is_none();
                    self.learn_lights();
                    if more {
                        self.dial_heard();
                    }
                    self.dirty |= topic::LAMPS;
                }
            }
            Heard::Trouble(t) => {
                if matches!(t, Trouble::Stranger | Trouble::Refused) {
                    self.sync_ends();
                    self.st.lamps.home = None;
                }
                self.st.lamps.trouble = Some(t);
                self.dirty |= topic::LAMPS;
            }
        }
    }
    /// More lights have answered while their button is pulled: those follow as well, if they are among the chosen.
    fn dial_heard(&mut self) {
        let Some(mut d) = self.st.lamps.dial else { return };
        let id = self.st.cfg.lights.dialled();
        let one = || self.st.lamps.groups().next().filter(|_| id == smooth_core::hue::ALL).map(|g| (g.on, g.level));
        let Some((on, level)) = self.st.lamp_state(&smooth_core::hue::Target::Group(id.into())).or_else(one) else { return };
        d.learn(on, level);
        self.st.lamps.dial = Some(d);
        self.dial_says();
    }
    pub fn dial_says(&mut self) {
        let t = smooth_core::hue::Target::Group(self.st.cfg.lights.dialled().into());
        let on = self.st.lamp_state(&t).is_some_and(|s| s.0);
        if let Some(c) = self.st.lamps.dial.and_then(|d| d.says(on)) {
            self.light(t, c);
        }
        self.dirty |= topic::LAMPS;
    }
    /// The button of the lights is pressed. They are asked at once, as they have to say how bright they are before it can be turned.
    pub fn dial_starts(&mut self) {
        if self.st.lamps.paired || self.st.cfg.govee.on {
            self.cancel(Tick::Dial);
            self.st.lamps.dial = Some(Default::default());
            self.dial_heard();
            self.dirty |= topic::LAMPS;
        }
    }
    /// Change a light or a group; it shows at once.
    pub fn light(&mut self, t: smooth_core::hue::Target, c: smooth_core::hue::Change) {
        use smooth_core::hue::{Change, Target};
        let own = |id: &str| self.st.cfg.lights.merged.iter().find(|m| m.id == id);
        if let smooth_core::hue::Target::Group(id) = &t {
            if let Some(m) = own(id) {
                return m.each(self.st.lamps.groups(), c).into_iter().for_each(|(t, c)| self.light(t, c));
            }
        }
        if let Some(all) = smooth_core::hue::spread(self.st.lamps.groups(), &t, c) {
            return all.into_iter().for_each(|(t, c)| self.light(t, c));
        }
        if !self.unlit.is_empty() {
            // Before this, not after it.
            self.cancel(Tick::Unlit);
            self.unlit();
        }
        let going = |s: &&Sync| s.eye.is_some();
        // Each by itself, as the bridge does not hear of those that the eye tells.
        if let (true, Change::On(_), Target::Group(id)) = (self.sync.as_ref().is_some_and(|s| going(&s)), c, &t) {
            let room: Vec<_> = self.st.lamps.groups().filter(|g| g.id == *id).flat_map(|g| &g.lights).filter(|l| l.there).map(|l| Target::Light(l.id.clone())).collect();
            if !room.is_empty() {
                return room.into_iter().for_each(|t| self.light(t, c));
            }
        }
        let out = |s: Option<&Sync>| s.map_or(0, |s| s.lamps.iter().filter(|l| l.out).count());
        let before = out(self.sync.as_ref());
        if !self.stays_synced(&t, c) {
            self.sync_ends();
        }
        let sync = self.sync.as_ref().filter(going);
        if c == Change::On(false) && sync.is_some_and(|s| s.lamps.iter().any(|l| l.to == t && l.quick)) {
            // The eye keeps it dark, and it really goes off when the bridge has it back.
            self.st.lamps.home.iter_mut().for_each(|h| h.apply(&t, c));
            self.dirty |= topic::LAMPS;
            return;
        }
        let joins = sync.is_some() && out(sync) < before;
        if let Some(s) = self.sync.as_mut().filter(|s| s.eye.is_none()) {
            s.then.push((t.clone(), c));
        }
        self.tell_lamp(t, c);
        if joins {
            self.shade();
        }
    }
    fn tell_lamp(&mut self, t: smooth_core::hue::Target, c: smooth_core::hue::Change) {
        let k = &mut self.st.lamps;
        match (&self.hue, &mut k.home, &self.govee, &mut k.govee) {
            (_, _, Some(line), Some(home)) if home.state(&t).is_some() => {
                home.apply(&t, c);
                line.say(t.clone(), c);
            }
            (Some(line), Some(home), ..) => {
                home.apply(&t, c);
                line.say(t.clone(), c);
            }
            _ => return,
        }
        self.hue_turned.retain(|x| x.0 != t);
        self.hue_turned.push((t, Instant::now()));
        if !matches!(c, smooth_core::hue::Change::Show(..) | smooth_core::hue::Change::Sides(_)) {
            self.dirty |= topic::LAMPS;
        }
    }
    pub fn sync(&mut self) {
        use smooth_core::hue::Target;
        if let Some(s) = &self.sync {
            // It may be on its way out already.
            return if s.eye.is_some() {
                self.sync_ends()
            };
        }
        let lamps = self.st.colourful();
        if lamps.is_empty() {
            return;
        }
        if !lamps.iter().any(|l| l.1.on) {
            return self.say("Açık ışık yok", "Önce ekrana uyacak ışıkları aç");
        }
        // Some may still be on their way off from the last time.
        self.cancel(Tick::Unlit);
        let before = std::mem::take(&mut self.unlit);
        self.sync_number = self.sync_number.wrapping_add(1);
        let (n, link) = (self.sync_number, self.link.clone());
        let main = self.st.cfg.lights.screen == smooth_core::config::LitBy::Main;
        let lamps: Vec<_> = lamps
            .into_iter()
            .map(|(to, now)| {
                // One that is not quite back yet was not as it is now.
                let was = before.iter().find(|b| b.to == to).map_or_else(|| now.clone(), |b| b.was.clone());
                Synced { to, top: was.level.unwrap_or(1.0).max(0.05), quick: false, out: !now.on, right: false, was }
            })
            .collect();
        let lights: std::collections::HashMap<_, _> = lamps.iter().filter(|l| matches!(l.to, Target::Light(_))).map(|l| (l.was.id.clone(), l.most())).collect();
        let secret = || store::read_kept(&file(HUE_KEY)).and_then(|b| os::hue::unlock(&b));
        let quick = smooth_core::hue::Lan::read(&self.st.cfg.hue.address).filter(|_| !lights.is_empty()).zip(secret()).map(|(at, secret)| os::ambient::Quick { at, secret, lights });
        let close = self.st.cfg.govee.bars != smooth_core::config::Bars::One && lamps.iter().any(Synced::pair);
        self.sync = Some(Sync { lamps, eye: Some(os::ambient::open(main, self.st.cfg.lights.pace, close, quick, move |s| link.send(Msg::Seen(n, s)))), then: vec![], last: None });
        self.st.lamps.sync = Some(self.st.cfg.lights.synced(self.st.lamps.groups()).1);
        self.dirty |= topic::LAMPS;
    }
    fn seen(&mut self, s: os::ambient::Seen) {
        use os::ambient::Seen;
        use os::hue::NoStream;
        use smooth_core::hue::Target;
        let Some(sync) = &mut self.sync else { return };
        match s {
            Seen::Over => self.give_back(),
            _ if sync.eye.is_none() => {}
            Seen::Shade(all) => {
                sync.last = Some(all);
                self.shade();
            }
            Seen::Quick(Ok(ids)) => sync.lamps.iter_mut().for_each(|l| l.quick = matches!(l.to, Target::Light(_)) && ids.contains(&l.was.id)),
            Seen::Quick(Err(why)) => {
                let why = match why {
                    NoStream::NoKey => "Hızlısı için ayarlarda köprüyü yeniden eşleştir",
                    NoStream::NoArea => "Hızlısı için Hue uygulamasında eğlence alanı oluştur",
                    NoStream::Busy => "Hue Sync ışıkları kullanıyor, önce orada durdur",
                    NoStream::Trouble => "Köprü hızlı bağlantıyı açmadı",
                };
                self.say("Hue yavaş yoldan senkron", why);
            }
            Seen::Blind => {
                self.sync_ends();
                self.say("Senkron başlamadı", "Windows bu ekranın rengini vermedi");
            }
        }
    }
    /// The lamps that nobody else tells hear what was seen last.
    fn shade(&mut self) {
        use smooth_core::hue::{Change, Target};
        let Some((sync, all)) = self.sync.as_ref().and_then(|s| Some((s, s.last.as_ref()?))) else { return };
        let s = all.whole;
        use smooth_core::{ambient::Shade, config::Bars, govee::Parts};
        // On those that are known the right one comes first; whoever has them the other way round says so.
        let g = &self.st.cfg.govee;
        let (first, second) = if g.bars == Bars::Swapped { (0, 1) } else { (1, 0) };
        let bytes = |s: Shade| s.dimmed(1.0).map(|v| (v * 255.0).round() as u8);
        let (sides, rows) = ([first, second].map(|n| [bytes(all.sides[n])]), [first, second].map(|n| all.rows[n].map(bytes)));
        let two = |l: &Synced| {
            let parts = smooth_core::govee::pair(&l.was.name).filter(|_| l.pair() && g.bars != Bars::One)?;
            Some(match g.stages.count() {
                None => Parts::new([&sides[0], &sides[1]], parts / 2, false),
                Some(each) => Parts::new([&rows[0], &rows[1]], each, g.flipped),
            })
        };
        // A lamp of Govee keeps the brightness it has, and is only told a darker colour.
        let level = |l: &Synced| if matches!(l.to, Target::Light(_)) { (s.level * l.top).max(0.01) } else { s.level };
        let all: Vec<_> = sync.lamps.iter().filter(|l| !l.quick && !l.out).map(|l| (l.to.clone(), two(l).map_or(Change::Show(s.bytes(), level(l), false), |c| Change::Sides(Some(c))))).collect();
        all.into_iter().for_each(|(t, c)| self.tell_lamp(t, c));
    }
    /// `Sync::hears`, while they go with the screen.
    fn stays_synced(&mut self, t: &smooth_core::hue::Target, c: smooth_core::hue::Change) -> bool {
        let Some(sync) = self.sync.as_mut().filter(|s| s.eye.is_some()) else { return true };
        let room: Vec<String> = self.st.lamps.groups().filter(|g| matches!(t, smooth_core::hue::Target::Group(id) if *id == g.id)).flat_map(|g| &g.lights).map(|l| l.id.clone()).collect();
        sync.hears(t, &room, c)
    }
    /// They are let go first, as until then they listen to nobody else.
    fn sync_ends(&mut self) {
        if let Some(s) = &mut self.sync {
            s.eye = None;
            self.st.lamps.sync = None;
            self.dirty |= topic::LAMPS;
        }
    }
    /// They get back what they had.
    fn give_back(&mut self) {
        let Some(sync) = self.sync.take() else { return };
        self.st.lamps.sync = None;
        self.dirty |= topic::LAMPS;
        for l in &sync.lamps {
            l.back(false).into_iter().for_each(|c| self.tell_lamp(l.to.clone(), c));
        }
        // What somebody did by hand is not taken back.
        let (by_hand, lit) = (!sync.then.is_empty(), sync.then.iter().any(|x| x.1 != smooth_core::hue::Change::On(false)));
        sync.then.into_iter().for_each(|(t, c)| self.tell_lamp(t, c));
        self.unlit = sync.lamps.into_iter().filter(|l| !by_hand || !lit && l.out).collect();
        self.unlit_told = 0;
        if !self.unlit.is_empty() {
            self.after(Tick::Unlit, 1200);
        }
    }
    /// Once more, for those that do not say that they are as before. The first time for all, as the bridge may only think so.
    fn unlit(&mut self) {
        let first = self.unlit_told == 0;
        for l in std::mem::take(&mut self.unlit).into_iter().filter(|l| first || !l.right) {
            l.back(true).into_iter().for_each(|c| self.tell_lamp(l.to.clone(), c));
        }
    }
    /// The same, and then it is listened to what they say of it.
    fn unlit_heard(&mut self) {
        let first = self.unlit_told == 0;
        self.unlit.retain(|l| first || !l.right);
        if self.unlit_told == 4 {
            self.unlit.clear();
        }
        let all: Vec<_> = self
            .unlit
            .iter_mut()
            .flat_map(|l| {
                l.right = false;
                l.back(true).into_iter().map(|c| (l.to.clone(), c)).collect::<Vec<_>>()
            })
            .collect();
        all.into_iter().for_each(|(t, c)| self.tell_lamp(t, c));
        self.unlit_told += 1;
        if !self.unlit.is_empty() {
            self.after(Tick::Unlit, 2000);
        }
    }
    fn unlit_hears(&mut self, home: &smooth_core::hue::Home) {
        for l in self.unlit.iter_mut().filter(|l| home.state(&l.to).is_some()) {
            l.right = home.is(&l.to, !l.out, l.was.level);
        }
    }
    pub fn pair_hue(&mut self) {
        if self.st.lamps.pairing {
            return;
        }
        self.dirty |= topic::LAMPS;
        let Some(at) = smooth_core::hue::Lan::read(&self.st.cfg.hue.address) else {
            self.st.lamps.said = "Ev ağından bir IP adresi yaz, örneğin 192.168.1.20";
            return;
        };
        (self.st.lamps.pairing, self.st.lamps.said) = (true, "");
        jobs::pair(&self.link, at);
    }
    fn paired(&mut self, r: std::result::Result<smooth_core::hue::Secret, os::hue::NoPair>) {
        use os::hue::{NoPair, Trouble};
        let k = &mut self.st.lamps;
        k.pairing = false;
        self.dirty |= topic::LAMPS;
        k.said = match r {
            Ok(s) => {
                k.paired = os::hue::lock(&s).is_some_and(|b| store::write_atomic(&file(HUE_KEY), &b).is_ok());
                if k.paired {
                    ""
                } else {
                    "Anahtar bu bilgisayara kaydedilemedi"
                }
            }
            Err(NoPair::Late) => "30 saniyede düğmeye basılmadı, yeniden dene",
            Err(NoPair::Trouble(Trouble::Silent)) => "Bu adreste köprü yanıt vermiyor",
            Err(NoPair::Trouble(Trouble::Stranger)) => "Sertifika deneme sırasında değişti, eşleşmedi",
            Err(NoPair::Trouble(_)) => "Bu adresteki cihaz bir Hue köprüsü gibi yanıt vermedi",
        };
    }
    /// The key and the certificate; the address can stay.
    pub fn forget_hue(&mut self) {
        if let Some(eye) = self.sync.as_mut().and_then(|s| s.eye.take()) {
            eye.finish();
        }
        self.give_back();
        let gone = match std::fs::remove_file(file(HUE_KEY)) {
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
            Ok(()) => true,
        };
        self.hue = None;
        self.st.lamps = Lamps { paired: !gone, said: if gone { "Bağlantı kaldırıldı" } else { "Anahtar silinemedi, yeniden dene" }, ..Default::default() };
        self.dirty |= topic::LAMPS;
    }
    /// The line to Discord is there while its island is on a bar, or while Discord asks the user. Its thread sleeps until something happens.
    fn follow_discord(&mut self) {
        let shown = self.st.shows(Island::Discord);
        if shown != self.discord_shown {
            self.discord_shown = shown;
            if !self.discord_asks {
                (self.discord_over, self.st.voice.status) = (false, None);
            }
        }
        let wanted = self.discord_asks || shown && self.st.voice.saved && !self.discord_over;
        let id = smooth_core::discord::id(&self.st.cfg.discord.client_id).map(str::to_owned);
        let Some(id) = id.filter(|_| wanted) else {
            if self.discord.take().is_some() {
                self.st.voice.status = self.st.voice.status.filter(|_| self.discord_over);
                self.no_voice();
            }
            return;
        };
        let people = self.st.cfg.discord.people;
        if let Some(d) = &self.discord {
            if self.discord_doors != self.st.cfg.discord.rooms {
                self.discord_doors.clone_from(&self.st.cfg.discord.rooms);
                d.watch(self.discord_doors.clone());
            }
            if self.discord_people != people {
                self.discord_people = people;
                d.show_people(people);
            }
            return;
        }
        self.discord_number = self.discord_number.wrapping_add(1);
        let (n, link) = (self.discord_number, std::sync::Mutex::new(self.link.clone()));
        let with = if self.discord_asks { os::discord::With::Ask { stream: self.st.cfg.discord.stream } } else { os::discord::With::Kept };
        let post = std::sync::Arc::new(move |h| link.lock().unwrap().send(Msg::Discord(n, h)));
        self.discord_runs = false;
        self.discord = os::discord::open(&id, with, file(DISCORD_KEY), self.discord_keep.clone(), post);
        self.discord_people = people;
        self.discord_doors.clone_from(&self.st.cfg.discord.rooms);
        self.st.voice.inside.clear();
        if let Some(d) = &self.discord {
            d.watch(self.discord_doors.clone());
            d.show_people(people);
        } else {
            (self.discord_asks, self.discord_over) = (false, true);
        }
        self.st.voice.status = Some(smooth_core::discord::Status::Linking);
        self.dirty |= topic::VOICE;
    }
    fn show_voice(&mut self, r: smooth_core::discord::Room) {
        self.cancel(Tick::Voices);
        (self.st.voice.room, self.discord_next, self.discord_drawn) = (Some(r), None, Instant::now());
        self.dirty |= topic::VOICE;
    }
    fn no_voice(&mut self) {
        self.st.voice.room = None;
        self.discord_next = None;
        self.cancel(Tick::Voices);
        self.st.voice.notes.clear();
        self.cancel(Tick::Voice);
        self.dirty |= topic::VOICE;
    }
    fn voice_ends(&mut self) {
        self.cancel(Tick::Voice);
        if let Some(t) = self.st.voice.notes.until() {
            self.at(Tick::Voice, t);
        }
    }
    fn discord_said(&mut self, h: os::discord::Heard) {
        use os::discord::Heard;
        use smooth_core::discord::{Heard as Said, Move, Status};
        if !matches!(h, Heard::Said(Said::Room(_))) {
            self.dirty |= topic::VOICE;
        }
        match h {
            Heard::Saved => self.st.voice.saved = true,
            Heard::Over => {
                // Asked for more than before in vain: what there was still holds.
                let still = self.discord_asks && self.st.voice.saved && self.st.cfg.discord.stream;
                (self.discord, self.discord_asks, self.discord_over) = (None, false, !still);
                self.no_voice();
                if still {
                    self.st.voice.said = "Yayın izni alınamadı, eski yetkiyle devam ediliyor";
                    self.follow_discord();
                }
            }
            Heard::Said(Said::Status(s)) => {
                self.st.voice.status = Some(s);
                if s == Status::Linked {
                    // It says so next, if it is so.
                    self.st.voice.may_stream = false;
                    // A new line says it anew, but not that there is nobody.
                    self.st.voice.inside.clear();
                    self.discord_asks = false;
                    self.follow_discord();
                }
            }
            Heard::Said(Said::Refused) => self.say("Discord izin vermedi", "Butonlar için Ayarlar'dan yetkiyi silip yeniden yetkilendir"),
            Heard::Said(Said::NoEntry) => self.say("Discord odayı değiştirmedi", "Oda dolu ya da silinmiş olabilir, ya da girme iznin yok"),
            Heard::Said(Said::NoStream) => self.say("Discord yayını değiştirmedi", "Yayını Discord'un kendisinden açıp kapatabilirsin"),
            Heard::Said(Said::MayStream) => self.st.voice.may_stream = true,
            Heard::Said(Said::Inside(all)) => self.st.voice.inside = all,
            Heard::Said(Said::Doors(all)) => {
                // They may have another name by now.
                let named = |d: &smooth_core::discord::Door| all.iter().find(|n| n.is(d) && n.name != d.name).cloned();
                if self.st.cfg.discord.rooms.iter().any(|d| named(d).is_some()) {
                    let new = self.st.cfg.discord.rooms.iter().map(|d| named(d).unwrap_or_else(|| d.clone())).collect::<Vec<_>>();
                    self.set(|c| c.discord.rooms = new);
                }
                self.st.voice.doors = all;
            }
            Heard::Said(Said::Room(None)) => self.no_voice(),
            Heard::Said(Said::Room(Some(r))) => {
                let soon = self.discord_drawn + VOICES;
                if soon > Instant::now() && self.st.voice.room.as_ref().is_some_and(|was| r.only_voices(was)) {
                    self.discord_next = Some(r);
                    self.at(Tick::Voices, soon);
                } else {
                    self.show_voice(r);
                }
            }
            Heard::Said(Said::Moved { name, came, own }) => {
                let c = &self.st.cfg.discord;
                let (what, wanted) = match (came, own) {
                    (_, true) => (Move::Own, c.own),
                    (true, _) => (Move::Came, c.joins),
                    _ => (Move::Left, c.leaves),
                };
                if own {
                    // Who came to the channel before this one is no news here.
                    self.st.voice.notes.clear();
                }
                if wanted {
                    self.st.voice.notes.push(what, &name, Instant::now(), Duration::from_secs(c.seconds));
                }
                self.voice_ends();
            }
        }
    }
    /// The number of the application is another one now.
    pub fn leave_discord(&mut self) {
        (self.discord, self.discord_asks, self.discord_over) = (None, false, false);
        (self.st.voice.status, self.st.voice.said) = (None, "");
        self.st.voice.doors.clear();
        self.no_voice();
    }
    pub fn ask_discord(&mut self) {
        if self.st.cfg.discord.client_id.is_empty() || self.st.voice.odd_id {
            return;
        }
        self.leave_discord();
        self.discord_asks = true;
        self.follow_discord();
    }
    pub fn switch_discord(&self, s: smooth_core::discord::Switch) {
        if let Some(d) = &self.discord {
            d.switch(s);
        }
    }
    pub fn forget_discord(&mut self) {
        self.leave_discord();
        let gone = std::mem::take(&mut self.discord_keep).forget(&file(DISCORD_KEY)).is_ok();
        self.st.voice.saved = !gone;
        self.discord_over = !gone;
        self.st.voice.said = if gone { "Yetki bu bilgisayardan silindi" } else { "Yetki dosyası silinemedi, yeniden dene" };
    }
    /// We are connected to Aeri only while it is the player and can be seen as that, in the pill or in its card, or
    /// somebody turns its volume: as long as anybody listens, it says every second where the song is.
    pub fn follow_aeri(&mut self) {
        let there = |s: &Overlay| matches!(s.side, Side::Here | Side::Pill) && s.surface(Slot::Bar(Island::Pill)).is_some();
        let pill = self.visible && self.st.pill() == Pill::Media && self.screens.iter().any(there);
        let card = self.visible && self.sees_music();
        let wanted = self.st.aeri_plays() && (pill || card || self.page.watched || self.waiting(Tick::Mixer)) || self.sent.is_some();
        // Opening the card is a reason to try once more.
        if card && !std::mem::replace(&mut self.aeri_card, card) && self.aeri_gone {
            self.aeri = None;
        }
        self.aeri_card = card;
        if wanted && self.aeri.is_none() {
            self.aeri_gone = false;
            self.aeri_number = self.aeri_number.wrapping_add(1);
            let n = self.aeri_number;
            let link = std::sync::Mutex::new(self.link.clone());
            self.aeri = Some(os::aeri::open(std::sync::Arc::new(move |h| link.lock().unwrap().send(Msg::Aeri(n, h)))));
        } else if !wanted && self.aeri.take().is_some() && self.st.aeri.take().is_some() {
            self.dirty |= topic::MEDIA | topic::SOUND;
        }
    }
    /// Aeri keeps the picture of a song once it has shown it itself, so those that were not there are looked for again.
    pub fn covers_again(&mut self) {
        let Some(a) = self.st.aeri_says() else { return };
        let mut icons = self.st.icons.borrow_mut();
        let missing: Vec<String> = a.next.iter().map(|n| format!("{}{}", crate::icons::SONG, n.cover)).filter(|k| matches!(icons.get(k), Some(None))).collect();
        missing.iter().for_each(|k| {
            icons.remove(k);
        });
        if !missing.is_empty() {
            self.dirty |= topic::VIEW;
        }
    }
    /// It does, or nobody knows better yet.
    pub fn aeri_answers(&self) -> bool {
        self.aeri.is_some() && !self.aeri_gone
    }
    fn mixer_full(&mut self, exe: String) {
        self.slide_to(&Slide::App(exe.clone()), 1.0);
        self.player_turned = Some((exe, Instant::now()));
    }
    /// Windows remembers a volume for the program from when Aeri could not be reached, and its own would only count within that.
    /// Aeri gets quieter first, and the mixer goes up when it has said so: the other way round it would be loud for a moment.
    pub fn one_volume(&mut self) {
        let looking = self.sees_music() || self.waiting(Tick::Mixer);
        if !looking || !self.aeri_answers() || self.aeri_before.is_some() || !matches!(self.grab, crate::input::Grab::None) {
            return;
        }
        let Some(own) = self.st.aeri_volume() else { return };
        let Some((exe, mixer)) = self.st.player_session().filter(|s| !s.muted).map(|s| (s.exe.clone(), s.volume)) else { return };
        let Some(v) = smooth_core::aeri::alone(own, mixer) else { return };
        if (v - own).abs() <= 0.004 {
            return self.mixer_full(exe);
        }
        self.aeri_before = Some((exe, own));
        self.slide_to(&Slide::Aeri, v);
    }
    /// Have a song of its queue come so many rows down the list.
    pub fn move_song(&mut self, from: usize, to: usize) {
        let Some(ask) = self.st.aeri_says().and_then(|a| a.moved(from, to)) else { return };
        self.tell_aeri(ask);
        if let Some(a) = &mut self.st.aeri {
            a.reorder(from, to);
        }
        self.dirty |= topic::MEDIA;
    }
    pub fn tell_aeri(&self, what: String) {
        if let Some(a) = &self.aeri {
            a.say(what);
        }
    }
    fn aeri_said(&mut self, h: os::aeri::Heard) {
        use os::aeri::Heard;
        let new = match h {
            Heard::State(mut s) => {
                self.aeri_gone = false;
                if let Some((exe, old)) = self.aeri_before.take() {
                    if s.volume.is_some_and(|v| (v - old).abs() > 0.004) {
                        self.mixer_full(exe);
                    } else {
                        self.aeri_before = Some((exe, old));
                    }
                }
                let turning = matches!(&self.grab, crate::input::Grab::Slide(Slide::Aeri, ..)) || self.aeri_turned.is_some_and(|t| t.elapsed() < Duration::from_millis(400));
                if let Some(own) = self.st.aeri.as_ref().filter(|_| turning) {
                    s.volume = own.volume;
                }
                Some(*s)
            }
            Heard::Reply(r) => {
                match r {
                    smooth_core::aeri::Reply::Lists(all) => self.lists_came(all),
                    smooth_core::aeri::Reply::Added(how) => self.list_has(how),
                    smooth_core::aeri::Reply::Other => {}
                }
                return;
            }
            // The line stays when it has given up, so that nobody tries again before the card is opened anew.
            Heard::Lost | Heard::GaveUp => {
                self.aeri_gone = h == Heard::GaveUp;
                if self.sent.is_some() {
                    self.song_not_taken();
                }
                // Nobody knows whether it obeyed. Rather too quiet than too loud.
                self.aeri_before = None;
                None
            }
        };
        if self.st.lifted.is_some() && new.as_ref().map(|a| &a.next) != self.st.aeri.as_ref().map(|a| &a.next) {
            // The list is another one now, so nobody knows where it should go.
            self.drop_lift();
        }
        if new != self.st.aeri {
            self.st.aeri = new;
            self.st.place_song();
            self.dirty |= topic::MEDIA | topic::SOUND | if self.st.volume_of.is_some() { topic::PILL } else { 0 };
            self.words_of_aeri();
        }
        self.lined();
        self.send_song();
        self.one_volume();
        self.set_level(false);
        // The wheel was turned before anything was known.
        if self.player_steps != 0 && (self.aeri_gone || self.st.aeri_volume().is_some()) {
            let steps = std::mem::take(&mut self.player_steps);
            self.player_volume(steps);
        }
    }
    /// Another song may be playing, or its words may be wanted now.
    fn song_changed(&mut self) {
        let t = self.st.track.as_ref().filter(|t| self.st.cfg.lyrics.wants(&t.app) && smooth_core::song::likely(&t.app, t.duration));
        let song = t.map(|t| smooth_core::song::guesses_from(&t.app, &t.title, &t.artist, t.duration)).unwrap_or_default();
        let known = matches!(self.st.words.search, Search::Asking | Search::Found(_));
        if song != self.st.words.song && !(known && smooth_core::song::only_cut(&self.st.words.song, &song)) {
            // The length may still come.
            let wait = if song.first().is_some_and(|s| s.seconds == 0) { SETTLED * 3 } else { SETTLED };
            self.st.words = Words { song, ..Default::default() };
            self.words_due = Instant::now() + wait;
            self.cancel(Tick::Lyrics);
            self.dirty |= topic::LYRICS | topic::PILL;
        }
        self.words_of_aeri();
    }
    /// Aeri knows when each word is sung, and it has the words before anybody else could be asked.
    fn words_of_aeri(&mut self) {
        let Some(t) = self.st.track.as_ref().filter(|_| self.st.aeri_plays() && !self.st.words.song.is_empty()) else { return };
        let Some(id) = self.st.aeri.as_ref().filter(|a| a.is(&t.title, &t.artist)).and_then(|a| a.id.clone()) else { return };
        if self.st.words.aeri.as_ref().is_none_or(|a| a.0 != id) {
            self.st.words.aeri = Some((id.clone(), false));
            jobs::aeri_lyrics(&self.link, id, self.st.cfg.lyrics.sounds);
        }
    }
    /// The words are only looked for, and only move on, where somebody can read them.
    /// A game covers one screen; on the others the pill goes on.
    fn follow_words(&mut self, home: bool, playing: bool) {
        let pill = || {
            let there = |s: &Overlay| matches!(s.side, Side::Here | Side::Pill) && s.surface(Slot::Bar(Island::Pill)).is_some();
            self.st.cfg.lyrics.pill && playing && self.visible && self.st.pill() == Pill::Media && self.screens.iter().any(there)
        };
        let read = !self.st.words.song.is_empty() && (home || self.page.watched || pill());
        if read && self.st.words.search == Search::Waiting {
            self.at(Tick::Lyrics, self.words_due);
        } else {
            self.cancel(Tick::Lyrics);
        }
        self.cancel(Tick::Line);
        // The pill turns to a line a little before it is sung, and shows a long one in parts.
        let pill = (read && playing).then(|| crate::views::bar::next_words(&self.st, &self.gfx.shared)).flatten();
        let list = (read && playing && home).then(|| crate::views::home::next_line(&self.st)).flatten();
        if let Some(s) = pill.into_iter().chain(list).reduce(f64::min) {
            // A little late, or the clock could still be in front of it.
            self.after(Tick::Line, (s * 1000.0) as u64 + 10);
        }
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    /// What the button of the lights shows.
    fn lamps_last(&mut self) {
        let (k, of) = (&self.st.lamps, self.st.cfg.lights.dialled());
        let last = k.last.now(of, k.dial, self.st.lamp_state(&smooth_core::hue::Target::Group(of.into())));
        if last != k.last {
            self.st.lamps.last = last;
            self.dirty |= topic::LAMPS;
            // Not at every step of a pull.
            self.later(Tick::Lamps, 1500);
        }
    }

    /// Where downloads share the place of the clock, a new one looks in there for a moment. If they were turned to the front they stay
    /// until nothing runs any more.
    fn face_fetches(&mut self) {
        let st = &mut self.st;
        if st.fetches.is_empty() && st.fetch_seen.is_empty() && !st.fetch_face && st.guest.is_none() {
            return;
        }
        if st.fetches_come() {
            self.dirty |= topic::TIMER;
            self.catch_fetch(true);
            self.later(Tick::Caught, 170);
            if self.st.fetch_brief.as_ref().is_some_and(|b| b.1) {
                self.later(Tick::Tuck, 4500);
            }
        }
        let st = &mut self.st;
        if st.fetch_face && !st.fetches_told() {
            st.fetch_leaves();
            self.dirty |= topic::TIMER;
        }
        let st = &self.st;
        if st.fetch_face && st.fetch_brief.as_ref().is_some_and(|b| b.1) {
            return;
        }
        if st.guest.is_some() && !st.fetch_face {
            // Nobody asks anything, so it is the clock again.
            if !self.waiting(Tick::Tuck) {
                self.after(Tick::Tuck, 10_000);
            }
        } else if !st.fetch_face || st.fetched().any(|f| f.runs()) {
            self.cancel(Tick::Tuck);
        } else if !self.waiting(Tick::Tuck) {
            // That there is none is soon read.
            self.after(Tick::Tuck, if st.fetched().next().is_none() { 5000 } else { 10_000 });
        }
    }
    /// The island gives way as something falls into it, and springs back.
    fn catch_fetch(&mut self, down: bool) {
        for n in 0..self.screens.len() {
            let i = self.st.fetch_host(self.screens[n].m.id).unwrap_or(Island::Downloads);
            // A finger on it has it already.
            if !down || matches!(self.grab, crate::input::Grab::None) {
                self.squeeze(n, Slot::Bar(i), down);
            }
        }
    }
    pub fn follows(&self) -> bool {
        self.follows
    }
    /// Steam and qBittorrent are only looked at while there is a screen to show it on.
    fn follow_clients(&mut self) {
        let i = Island::Downloads;
        let on = self.st.cfg.alerts.downloads && self.st.displays.iter().any(|s| self.st.cfg.bar.seat(s.1, i) != smooth_core::config::Seated::Off);
        if on == std::mem::replace(&mut self.follows, on) {
            return;
        }
        if on {
            return os::clients::watch(self.link.post(Msg::Clients));
        }
        os::clients::stop();
        self.st.fetches.retain(|f| f.source == smooth_core::clients::Source::Folder);
        self.dirty |= topic::TIMER;
    }
    fn settle(&mut self) -> Option<Instant> {
        self.lamps_last();
        if self.dirty != 0 {
            self.face_fetches();
            self.aside();
            self.follow_clients();
            self.st.within_limits();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        // A list that is scrolled is painted without a refresh.
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.load(wanted);
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn load(&mut self, wanted: Vec<String>) {
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
    }
    fn refresh(&mut self, dirty: u32) {
        // However the window was closed: nothing of a diary stays open without it.
        if !self.shown.staying().is_some_and(|p| p.what == What::Diary) {
            self.shut_diary();
        }
        let mut failed = false;
        let mut whole = dirty == topic::ALL;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            (failed, whole) = (false, true);
            for s in &mut self.screens {
                failed |= s.refresh(&self.st, self.motion, &self.shown, topic::ALL).is_err();
            }
        }
        if !failed {
            // Others may have been painted while the one that failed was not asked.
            if whole {
                self.unpainted = 0;
            }
        } else if self.unpainted < PAINT_AGAIN {
            // What has changed is forgotten by now, and a page may be half done, so everything starts over.
            self.after(Tick::Restyle, 250 << self.unpainted);
            self.unpainted += 1;
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        self.show_page(dirty);
        self.load(wanted);
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network);
        let stats = widget.is_some_and(|i| measured(&i)) || bar && Island::ALL.iter().any(|i| measured(i) && self.st.shows(*i));
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
            if std::mem::take(&mut self.measuring) {
                let _ = self.to.stats.send(None);
            }
        }
        // Prices are asked for only while their island is on a screen. Coming back early does not ask again.
        let here = |s: &Overlay| s.side == Side::Here && s.surface(Slot::Bar(Island::Rates)).is_some();
        if self.visible && !self.game && self.screens.iter().any(here) {
            self.at(Tick::Rates, self.rates_due);
        } else {
            self.cancel(Tick::Rates);
        }
        // So are devices for their battery. With nothing to show the island is not there, although it is wanted.
        let wanted = |s: &Overlay| {
            let mine = self.st.cfg.bar.order_for(self.st.screen_of(s.ctx.monitor)).contains(&Island::Battery);
            let rings = self.st.cfg.bar.batteries != Beside::Off && (s.surface(Slot::Bar(Island::Clock)).is_some() || s.surface(Slot::Bar(Island::Status)).is_some());
            s.side == Side::Here && (rings || mine && (self.st.gauges.is_empty() || s.surface(Slot::Bar(Island::Battery)).is_some()))
        };
        let seen = self.visible && self.screens.iter().any(wanted);
        if seen && !self.game {
            self.at(Tick::Batteries, self.batteries_due);
        } else {
            self.cancel(Tick::Batteries);
            self.listen(false);
        }
        // The button of the microphone is heard as long as somebody sees the sign for it, during a game as well.
        if !seen {
            self.ears = None;
        } else if self.ears.is_none() && self.readings.iter().any(|r| r.kind == Kind::Headset) {
            let link = std::sync::Mutex::new(self.link.clone());
            self.ears = os::hid::Ears::open(std::sync::Arc::new(move |(id, e)| link.lock().unwrap().send(Msg::Headset(id, e))));
            // It may have been pressed while nobody listened.
            if self.batteries_asked.is_some_and(|t| t.elapsed() > BATTERIES_LEAST) {
                self.batteries_due = Instant::now();
                if self.waiting(Tick::Batteries) {
                    self.cancel(Tick::Batteries);
                    self.at(Tick::Batteries, self.batteries_due);
                }
            }
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.sees_music();
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let part = left.subsec_millis() as u64;
            let ms = if self.st.timer.as_ref().is_some_and(Timer::counts_up) { 1002 - part } else { part + 2 };
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else {
            // A file that rests is only looked at now and then, to see whether it goes on.
            let mut files = self.st.fetches.iter().filter(|f| self.follows && !f.done && f.source == smooth_core::clients::Source::Folder).map(|f| f.paused).peekable();
            if home && playing || files.peek().is_some() {
                let rests = !(home && playing) && files.all(|p| p);
                self.after(Tick::Second, if rests { 5000 } else { 1000 });
            }
        }
        self.follow_words(home, playing);
        self.cancel(Tick::Song);
        let seen = playing && self.visible && self.screens.iter().any(|s| s.has_wave());
        let t = self.st.track.as_ref().filter(|_| seen);
        if let Some(s) = t.and_then(|t| smooth_core::song::next_step(t.now(), t.duration, crate::views::bar::SONG_STEPS)) {
            self.after(Tick::Song, (s * 1000.0) as u64 + 5);
        }
        self.follow_aeri();
        self.follow_hue();
        self.follow_govee();
        self.follow_door();
        self.follow_remote();
        self.follow_share();
        self.follow_discord();
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.code.as_ref().map(|c| c.leads()), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let dance = playing && (self.visible && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave()) || self.page_dances());
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                self.show_bars();
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; os::audio::BANDS], time, true);
                }
            }
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.remind_payments();
                if self.panel() == Some(&What::Settings(Page::Privacy)) {
                    self.st.asked_online = smooth_platform::web::log();
                    self.dirty |= topic::VIEW;
                }
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Song => self.dirty |= topic::SONG,
            Tick::Wind => self.wind(),
            Tick::Carry => self.carry_song(),
            Tick::Unpin => self.unpin(),
            Tick::Sent => self.song_not_taken(),
            Tick::Lined => self.lined_up(false),
            Tick::Sleep => self.good_night(),
            Tick::Code => self.end_code(),
            Tick::Share => self.share_tick(),
            Tick::ShareSay => self.share_news(),
            Tick::ShareCode => self.share_pair(false),
            Tick::Peek => {
                self.st.peek = None;
                self.dirty |= topic::PILL;
            }
            Tick::Off => self.look_off(),
            Tick::Drives => jobs::drives(&self.link),
            Tick::Second => {
                self.look_at_fetches();
                if self.st.timer.as_ref().is_some_and(Timer::over) {
                    self.timer_done();
                }
                // Somebody may be scrolling through the queue in Aeri meanwhile.
                if self.sees_music() && self.st.now % 5 == 0 && crate::views::home::queue(&self.st) {
                    self.covers_again();
                }
                self.dirty |= topic::TIMER | if self.sees_music() { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(i)) => Some(*i),
                    _ => None,
                };
                let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
                let disk_bar = bar && self.st.shows(Island::Disk);
                let ask = StatsAsk {
                    disks: widget == Some(Island::Disk) || disk_bar,
                    disk_activity: widget == Some(Island::Disk) || disk_bar && self.st.cfg.bar.disk == DiskShows::Activity,
                    top: match widget {
                        Some(Island::Memory) => Some(true),
                        Some(Island::Cpu) => Some(false),
                        _ => None,
                    },
                    gpu: (widget == Some(Island::Gpu) || bar && self.st.shows(Island::Gpu)).then(|| widget == Some(Island::Gpu) || self.st.cfg.bar.gpu == GpuShows::Temperature),
                };
                self.measuring = true;
                let _ = self.to.stats.send(Some(ask));
            }
            Tick::Mixer => {
                self.player_steps = 0;
                self.set_level(true);
                if self.level.take().is_some() {
                    self.say("Şarkının sesi değişmedi", "Önce şarkıyı başlat, sonra yeniden dene");
                }
                self.watch_mixer();
                self.follow_aeri();
            }
            Tick::Hush => {
                self.watch_mixer();
                if self.hushing.take().is_some() {
                    self.say("Şarkı susturulamadı", "Ses karıştırıcısında bulunamadı");
                }
            }
            Tick::HushMoves => self.hush_moves(),
            Tick::Pill => {
                let now = Instant::now();
                self.loosen_pill(matches!(self.hover, Some((_, Slot::Bar(Island::Pill | Island::Status), _))));
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    // Who points at it is still reading, unless the mouse just lies there.
                    let tells = |i| if self.st.beside_music() { self.st.displays.iter().any(|d| self.st.tells(d.0, i)) || matches!(i, Island::Clock | Island::Status) } else { i == Island::Pill };
                    let read = matches!(&self.hover, Some((_, Slot::Bar(i), _)) if tells(*i)) && util::idle_seconds() < 10;
                    match &mut self.st.toast {
                        Some(t) if read => t.until = now + Duration::from_secs(1),
                        _ => self.next_toast(),
                    }
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Answer => {
                if let Some((id, _)) = self.unanswered.take().filter(|u| u.1 == wins::foreground()) {
                    self.show(&id);
                }
            }
            Tick::Beside => {
                if let Some((w, _)) = self.beside.take().filter(|b| b.1.contains(&wins::foreground())) {
                    wins::front(w);
                }
            }
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                self.look_around();
                // Explorer does not always say so when a strip is gone.
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
                self.after(Tick::Look, self.pause());
            }
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Numbers => {
                self.shown.numbers = false;
                self.dirty |= topic::VIEW;
            }
            Tick::Voice => {
                let time = Duration::from_secs(self.st.cfg.discord.seconds);
                if self.st.voice.notes.tick(Instant::now(), time) {
                    self.dirty |= topic::VOICE;
                }
                self.voice_ends();
            }
            Tick::Voices => {
                if let Some(r) = self.discord_next.take() {
                    self.show_voice(r);
                }
            }
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Songs => self.submit(Field::Find),
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                let cmd = match self.panel() {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    Some(What::Quick(Quick::Bluetooth)) => net::Cmd::Devices,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.weather_last = Some(Instant::now());
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Blink => {
                self.payments_blinks = self.payments_blinks.saturating_sub(1);
                self.st.payments_lit = self.payments_blinks % 2 == 1;
                if self.payments_blinks > 0 {
                    self.after(Tick::Blink, 500);
                }
                self.dirty |= topic::PAYMENTS;
            }
            Tick::Payments => {
                let path = self.st.cfg.feeds.payments.clone();
                if !path.is_empty() {
                    jobs::payments(&self.link, path, self.payments_seen);
                    self.after(Tick::Payments, 5 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Batteries => {
                let now = Instant::now();
                jobs::batteries(&self.link, std::mem::take(&mut self.tell_batteries));
                (self.batteries_asked, self.batteries_due) = (Some(now), now + BATTERIES);
                self.at(Tick::Batteries, self.batteries_due);
            }
            Tick::Rates => {
                let from = self.st.cfg.rates.source;
                jobs::rates(&self.link, from);
                (self.rates_last, self.rates_due) = (Some(Instant::now()), Instant::now() + from.every());
                self.at(Tick::Rates, self.rates_due);
                self.st.rates_asked = true;
                self.dirty |= topic::RATES;
            }
            Tick::Lyrics => {
                self.st.words.search = Search::Asking;
                self.dirty |= topic::LYRICS;
                jobs::lyrics(&self.link, self.st.words.song.clone(), self.st.cfg.lyrics.sounds);
            }
            Tick::Line => self.dirty |= topic::LYRICS | if self.st.cfg.lyrics.pill { topic::PILL } else { 0 },
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.shows(Island::Ai) { 60_000 } else { 600_000 });
            }
            Tick::Agents if self.st.cfg.alerts.agents != Agents::Off => {
                let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, self.pause());
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Update => {
                if self.st.cfg.general.updates && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Rise => self.sky_moves(),
            Tick::Tuck => {
                let brief = self.st.fetch_brief.as_ref().is_some_and(|b| b.1);
                let guest = self.st.guest.filter(|_| !self.st.fetch_face);
                let looked_at = self.panel() == Some(&What::Widget(guest.unwrap_or(Island::Downloads)))
                    || self.hover.as_ref().is_some_and(|h| matches!(h.1, Slot::Bar(i) if self.st.displays.iter().any(|d| self.st.hosts(d.0, i))));
                if (brief || guest.is_some()) && looked_at || matches!(self.grab, crate::input::Grab::Fetches(..) | crate::input::Grab::Reel(..)) {
                    self.after(Tick::Tuck, if guest.is_some() { 3000 } else { 1000 });
                } else if guest.is_some() {
                    self.st.guest = None;
                    self.st.fetch_aside = false;
                    self.st.fetch_turn.turn(1);
                    self.dirty |= topic::TIMER;
                } else if self.st.fetch_face && (brief || !self.st.fetched().any(|f| f.runs())) {
                    self.st.fetch_leaves();
                    self.dirty |= topic::TIMER;
                }
            }
            Tick::Caught => self.catch_fetch(false),
            Tick::Outlet => self.outlet_goes(),
            Tick::Greet => self.greet(),
            Tick::Fold => {
                self.dirty |= topic::VIEW;
                if self.st.fetch_folds.as_ref().is_some_and(|f| f.1.settled(Instant::now())) {
                    self.st.fetch_folds = None;
                } else if self.st.fetch_folds.is_some() {
                    self.after(Tick::Fold, 8);
                }
            }
            Tick::Logo => self.logo_moves(),
            Tick::Spin => self.drums_move(),
            Tick::Sink => {
                self.st.logo.iter_mut().for_each(|l| _ = l.leave());
                self.logo_goes();
            }
            Tick::Sky => {
                self.st.sky.iter_mut().for_each(|s| s.tell = false);
                self.sky_goes();
            }
            Tick::Lamps => _ = store::save(&file("lamps.json"), &self.st.lamps.last),
            Tick::Unlit => self.unlit_heard(),
            Tick::Dial => {
                self.st.lamps.dial = None;
                self.dirty |= topic::LAMPS;
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Diary => self.diary_landed(),
            Tick::Restyle => self.restyle(),
            Tick::Display => self.rebuild(),
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    // Large ones that only panels show. A few stay, for the one that is opened again.
                    self.st.icons.borrow_mut().shrink(crate::icons::MOST, crate::icons::RESTING, |k| ["preview:", "wall:"].iter().any(|p| k.starts_with(p)));
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // The first click on an icon may bring its program forward; the second one still needs the icon.
                if !on && self.tray_click.is_some() {
                    return;
                }
                // Clicking anywhere else closes what is open. If it is on another screen, the keyboard has only gone there.
                let here = |p: &Option<Panel>| p.as_ref().is_some_and(|p| self.screen(p.monitor).is_none_or(|s| s.input == h));
                // What is in the middle of the screen is a window of its own, and stays next to the others.
                if !on && !self.soft && here(&self.shown.panel) && !self.panel().is_some_and(in_the_middle) {
                    self.close(false);
                } else if !on {
                    if here(&self.shown.menu) {
                        self.close_menu();
                    }
                    if self.panel().is_some_and(stays) {
                        // What is typed now goes elsewhere.
                        self.set_field(None);
                    }
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Stirred => {
                // Some more of these may still be under way.
                if self.awaited {
                    self.listen(false);
                    jobs::mouse(&self.link);
                }
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Plugged => self.after(Tick::Drives, 500),
            Ev::Resumed => {
                self.look_off();
                self.left.1 = true;
                self.welcome();
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                if self.st.cfg.share.on {
                    // What the others did meanwhile.
                    self.later(Tick::Share, 8000);
                }
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                // The network needs a moment.
                self.rates_again(self.rates_rest(Duration::from_secs(8)).max(Duration::from_secs(8)));
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.ring_remote();
                if !on {
                    self.guard_diary();
                }
                self.dirty |= topic::CLOCK;
                if !on {
                    self.left.0.get_or_insert_with(util::now);
                } else {
                    self.welcome();
                    self.after(Tick::Display, 1500);
                    self.after(Tick::Look, 0);
                    if self.st.cfg.alerts.agents != Agents::Off {
                        self.after(Tick::Agents, 0);
                    }
                }
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Explorer => {
                // Each of our windows hears this, and also when the tray asks programs for their icons. Every strip that is
                // given back and asked for again moves maximised windows and the icons of the desktop.
                let now = taskbar::main_bar();
                if now != 0 && std::mem::replace(&mut self.explorer, now) != now {
                    // A new taskbar knows nothing about the old one, nor about our strips.
                    if !self.run.trial {
                        taskbar::cover_again();
                    }
                    for s in &mut self.screens {
                        s.forget_strip();
                    }
                    self.reserve();
                }
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        /// The title or the icon of a window is another one.
        const REDRAW: u32 = 6;
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        // Some programs count in their title, many times a second. A window that is not known yet cannot wait: it may have
        // had no title until now.
        let only_words = code == REDRAW && self.st.owner.contains_key(&h);
        self.after(Tick::Windows, if only_words { 500 } else { 40 });
    }
    /// How long until the next look at something that does not say when it changes. While nobody can see the screen that
    /// is seldom, but not never.
    fn pause(&self) -> u64 {
        if self.visible {
            2000
        } else {
            30_000
        }
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(mut t) => {
                // While it is wound it is where the hand has got to, unless it is over.
                if st.wind.is_some() {
                    match (&mut t, &st.track) {
                        (Some(t), Some(old)) if (&t.app, &t.title) == (&old.app, &old.title) => (t.position, t.at) = (old.position, old.at),
                        _ => st.wind = None,
                    }
                }
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::colors(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                // The clock alone was put right: only the words notice.
                self.dirty |= if st.track != t {
                    topic::MEDIA
                } else if st.words.song.is_empty() {
                    0
                } else {
                    topic::LYRICS | topic::PILL
                };
                if let Some(t) = &t {
                    st.heard.hears(&t.app, &t.title, &t.artist);
                }
                // What was looked at is counted from the song that played.
                // Windows remembers it for a program, also from before Smooth was started.
                let look = t.as_ref().is_some_and(|t| st.track.as_ref().is_none_or(|o| o.app != t.app || t.playing && !o.playing));
                if t.as_ref().map(|t| &t.app) != st.track.as_ref().map(|t| &t.app) {
                    (st.hushed, st.hush_seen) = (false, 0.0);
                }
                if t.as_ref().map(|t| (&t.app, &t.title)) != st.track.as_ref().map(|t| (&t.app, &t.title)) {
                    st.peek = None;
                    st.reel.take_if(|r| r.of == Reels::Songs);
                }
                st.track = t;
                st.place_song();
                self.song_changed();
                if look {
                    self.look_hushed();
                }
                self.set_level(false);
            }
            Msg::Lyrics(song, kept) => {
                if st.words.song != song {
                    return;
                }
                match kept {
                    // Those of Aeri are better.
                    _ if st.words.aeri.as_ref().is_some_and(|a| a.1) => {}
                    Some(k) => {
                        st.words.late = k.late;
                        st.words.search = k.lyrics.map_or(Search::Nothing, Search::Found);
                    }
                    // Perhaps there is no network yet, or they were asked too often.
                    None => {
                        st.words.search = Search::Waiting;
                        self.words_due = Instant::now() + Duration::from_secs([10, 30].get(st.words.tries as usize).copied().unwrap_or(60));
                        st.words.tries += 1;
                    }
                }
                self.dirty |= topic::LYRICS | topic::PILL;
            }
            Msg::AeriLyrics(id, l) => {
                let Some(a) = st.words.aeri.as_mut().filter(|a| a.0 == id) else { return };
                a.1 = true;
                (st.words.search, st.words.late) = (Search::Found(l), 0);
                self.dirty |= topic::LYRICS | topic::PILL;
            }
            Msg::Hue(n, h) => {
                if self.hue.is_some() && n == self.hue_number {
                    self.hue_said(h);
                }
            }
            Msg::Seen(n, s) if n == self.sync_number => self.seen(s),
            Msg::Seen(..) => {}
            Msg::Govee(n, h) => {
                if self.govee.is_some() && n == self.govee_number {
                    self.govee_said(h);
                }
            }
            Msg::PutDown(w) => self.put_down(w),
            Msg::Door(n, h) => {
                if self.door.is_some() && n == self.door_number {
                    self.door_said(h);
                }
            }
            Msg::Remote(n, h) => self.remote_said(n, h),
            Msg::Share(n, h) => self.share_said(n, h),
            Msg::Clip(id, url) => self.clip_found(id, url),
            Msg::Sidebar(all) => self.sidebar_came(all),
            Msg::Again(all) => {
                if self.st.again != all {
                    self.st.again = all;
                    self.dirty |= topic::MEDIA | topic::VIEW;
                }
            }
            Msg::Songs(words, phone, found) => self.songs_found(words, phone, found),
            Msg::List(id, l) => self.list_found(id, l),
            Msg::Discord(n, h) => {
                if self.discord.is_some() && n == self.discord_number {
                    self.discord_said(h);
                }
            }
            Msg::Paired(r) => self.paired(r),
            Msg::DiaryOpened(id, by_answer, r) => self.diary_opened(id, by_answer, r),
            Msg::DiarySafe(id, s) => self.diary_safe(id, s),
            Msg::Aeri(n, h) => {
                if self.aeri.is_some() && n == self.aeri_number {
                    self.aeri_said(h);
                }
            }
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, os::audio::PACE * 2, self.motion.reduced);
                }
                self.show_bars();
            }
            Msg::Sound(mut s) => {
                if let Some((exe, _)) = self.player_turned.as_ref().filter(|t| t.1.elapsed() < Duration::from_millis(400)) {
                    if let Some(own) = st.sound.sessions.iter().find(|x| x.exe == *exe) {
                        s.sessions.iter_mut().filter(|x| x.exe == *exe).for_each(|x| (x.volume, x.muted) = (own.volume, own.muted));
                    }
                }
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
                self.hear_hushed();
                self.one_volume();
                self.set_level(false);
                if self.player_steps != 0 && !self.st.sound.sessions.is_empty() {
                    let steps = std::mem::take(&mut self.player_steps);
                    self.player_volume(steps);
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
                self.move_door();
                self.move_remote();
                self.move_share();
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Schemes((mode, plans)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::Night(sky) => self.night(sky),
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Numbers(all) => {
                self.st.numbers = all;
                self.dirty |= topic::APPS;
            }
            Msg::Downloaded(d) => self.downloaded(d),
            Msg::Clients(all) => self.clients(all),
            Msg::Words(found) => self.words(found),
            Msg::Drives(d) => {
                if st.drives != d {
                    st.drives = d;
                    self.dirty |= topic::POWER;
                }
            }
            Msg::Ejected(d, done) => {
                st.ejecting.retain(|n| *n != d.number);
                self.dirty |= topic::POWER;
                if done {
                    st.drives.retain(|x| x.number != d.number);
                    self.say("Güvenle çıkarabilirsin", &d.name());
                } else {
                    self.say("Çıkarılamadı", &format!("{} üzerinde bir şey hâlâ açık olabilir", d.name()));
                }
                self.after(Tick::Drives, 500);
            }
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => {
                self.tray_foreground(false);
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Steam(h)) => {
                let on = self.screens.iter().find(|s| s.side == Side::Here && s.m.id == wins::monitor(h));
                if let Some(s) = on.filter(|_| self.st.cfg.bar.edge == Edge::Bottom) {
                    wins::lift_note(h, s.area(&self.st).1);
                }
            }
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble();
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                let was = views::bar::meters(st);
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                st.gpu.next(s.gpus.iter().map(|g| (g.id, g.load)), 60);
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                // The curves always move on, and a panel shows more than the bar.
                let moves = matches!(self.shown.panel.as_ref().map(|p| &p.what), Some(What::Widget(_))) || self.screens.iter().any(|s| s.bar.iter().any(|b| matches!(b.0, Island::Cpu | Island::Gpu)));
                if moves || views::bar::meters(st) != was {
                    self.dirty |= topic::STATS;
                }
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Unheard(id) => {
                self.unanswered = None;
                self.show(&id);
            }
            Msg::Icon(k, p) => {
                if k.starts_with(crate::icons::SONG) {
                    if p.is_some() {
                        self.covers_asked.remove(&k);
                    } else if st.cfg.home.aeri && st.cfg.home.covers && self.covers_asked.get(&k).is_none_or(|t| t.elapsed() > COVER_REST) {
                        self.covers_asked.retain(|_, t| t.elapsed() <= COVER_REST);
                        self.covers_asked.insert(k.clone(), Instant::now());
                        let _ = self.covers.get_or_insert_with(|| jobs::covers(&self.link)).send(k.clone());
                    }
                }
                let mut icons = st.icons.borrow_mut();
                icons.insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                // Those on the bar are not asked for again and again, and the tray's cannot be.
                icons.shrink(crate::icons::MOST, crate::icons::BYTES, |k| !k.starts_with("tray:") && !st.tasks.iter().any(|t| t.id == k));
                drop(icons);
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                // The pill may know only now whose music it is.
                self.dirty |= topic::APPS | topic::SEARCH | topic::MEDIA;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => {
                let asked = std::mem::take(&mut st.weather_asked);
                self.dirty |= topic::WEATHER;
                match w {
                    Some(w) => st.weather = Some(w),
                    // Perhaps there is no network yet.
                    None => {
                        self.later(Tick::Weather, 60_000);
                        if asked {
                            self.say("Hava durumu yenilenemedi", "Bir dakika sonra kendisi yeniden dener");
                        }
                    }
                }
            }
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Payments(path, at, all) if path == st.cfg.feeds.payments => {
                self.payments_seen = at;
                match all {
                    Ok(v) => {
                        (st.payments, st.payments_said) = (v, "");
                        let left = smooth_core::payments::put_off(&mut st.payments, &self.payments_told.later);
                        if left != self.payments_told.later {
                            self.payments_told.later = left;
                            let _ = store::save(&file("payments.json"), &self.payments_told);
                        }
                    }
                    // What was known stays: Excel takes the file away for a moment while it saves.
                    Err(e) => st.payments_said = e,
                }
                self.dirty |= topic::AGENDA | topic::VIEW;
                self.remind_payments();
            }
            Msg::Payments(..) => {}
            Msg::Asked(text, said) => {
                self.dirty |= topic::VIEW | topic::EDIT;
                if let Err(why) = said {
                    st.asked = Asked::Failed(why);
                    return;
                }
                st.asked = Asked::Idle;
                if smooth_core::ask::line(st.draft(Field::Ask)).as_ref() == Some(&text) {
                    st.drafts.insert(Field::Ask, TextBox::default());
                }
                if self.panel() == Some(&What::Widget(Island::Ask)) {
                    self.close(false);
                }
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            // Somebody has chosen another one meanwhile.
            Msg::Rates(from, _) if from != st.cfg.rates.source => {}
            Msg::Rates(from, Some(r)) => {
                let rests = from.rests(&r, util::now(), true);
                let said = r.said(st.cfg.rates.kind());
                (st.rates, st.rates_asked, st.rates_failed) = (Some(r), false, false);
                (self.rates_tries, self.rates_new) = (0, true);
                if let Some(w) = rests {
                    self.rates_again(w);
                }
                self.dirty |= topic::RATES;
                if std::mem::take(&mut self.tell_rates) {
                    self.say("Kurlar yenilendi", &said);
                }
            }
            Msg::Rates(_, None) => {
                (st.rates_asked, st.rates_failed) = (false, true);
                // Old prices will do for a while.
                if let Some(w) = smooth_core::rates::wait(self.rates_tries).filter(|_| !self.rates_new) {
                    self.rates_again(w);
                }
                self.rates_tries += 1;
                self.dirty |= topic::RATES;
                if std::mem::take(&mut self.tell_rates) {
                    self.say("Kurlar alınamadı", "Site yanıt vermedi, biraz sonra yeniden yenile");
                }
            }
            Msg::Batteries(all, wanted) => {
                self.readings = all;
                // A receiver may have been plugged in again.
                if self.ears.as_ref().is_some_and(|e| e.over()) {
                    self.ears = None;
                }
                self.dirty |= topic::BATTERIES;
                self.take_batteries();
                // It sleeps, or was not asked, not to wake it.
                self.listen(self.waiting(Tick::Batteries) && self.readings.iter().any(|r| r.kind == Kind::Mouse && r.heard == Heard::Silence));
                if wanted {
                    let all: Vec<_> = self.st.gauges.iter().map(|g| g.said()).collect();
                    self.say("Şarjlar", &if all.is_empty() { "Pili bilinen cihaz yok".to_string() } else { all.join(", ") });
                } else {
                    self.warn_batteries();
                }
            }
            Msg::Headset(id, e) => {
                if let Some(r) = self.readings.iter_mut().find(|r| r.id == id) {
                    // What the last answer said about it is over.
                    r.muted = None;
                    self.mutes.hear(&id, e);
                    self.take_batteries();
                }
            }
            Msg::Mouse(r) => {
                if let Some(old) = self.readings.iter_mut().find(|o| o.id == r.id) {
                    *old = r;
                    self.take_batteries();
                    self.warn_batteries();
                }
            }
            Msg::Limits(accounts, found) => {
                if st.found.codex_since != found.codex_since {
                    // A new account's lower usage is not a reset of the previous plan.
                    self.used_up.retain(|(id, _, _), _| id != "codex");
                }
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_later();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Picked(p) => self.picked(p),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            c => Color::parse(c),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.pal = Palette::new(dark, accent, cfg.look.tint);
        self.st.dress_badges();
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    /// Which screen is which: its number and its monitor. Says whether that is different from before.
    fn tell_apart(&mut self) -> bool {
        use smooth_core::config::{keep, screen_keys, screen_numbers};
        let (order, found): (Vec<_>, Vec<_>) = power::in_order().into_iter().map(|s| (s.name, (s.monitor, s.path))).unzip();
        let names: Vec<&str> = self.screens.iter().map(|s| s.m.name.as_str()).collect();
        let (numbers, keys) = (screen_numbers(&names, &order), screen_keys(&found));
        let key = |name: &str| order.iter().position(|o| o == name).map(|i| keys[i].as_str()).filter(|k| !k.is_empty()).map_or_else(|| keep(name), keep);
        let mut now: Vec<_> = self.screens.iter().zip(numbers).map(|(s, number)| (s.m.id, Screen { key: key(&s.m.name), number, main: s.m.id == self.st.main })).collect();
        // From left to right, as they stand on the desk.
        now.sort_by_key(|n| self.screens.iter().find(|s| s.m.id == n.0).map(|s| (s.m.x, s.m.y)));
        if now == self.st.displays {
            return false;
        }
        self.st.displays = now;
        let all: Vec<Screen> = self.st.displays.iter().map(|s| s.1).collect();
        if self.st.cfg.bar.adopt(&all) {
            self.unsaved.config = true;
            self.after(Tick::Save, 400);
        }
        true
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        self.tell_apart();
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k| k.starts_with("tray:"));
        }
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.tell_apart() {
                self.dirty |= topic::ALL;
            }
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            for s in &mut self.screens {
                s.check_strip(&self.st);
                s.settle();
            }
            return;
        }
        self.start_over();
        // The screens may still be waking up.
        self.after(Tick::Display, 2000);
    }
    pub fn start_over(&mut self) {
        let kept = self.shown.staying().cloned();
        let pinned = self.shown.pinned.take();
        (self.st.away, self.st.towing) = (None, false);
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
            self.shown.pinned = pinned.map(|p| Panel { monitor: self.screen(p.monitor).map_or(self.st.main, |s| s.m.id), ..p });
            self.st.pinned = self.shown.pinned.is_some();
            if let Some(mut p) = kept {
                // Its screen may be gone.
                if self.screen(p.monitor).is_none() {
                    p.monitor = self.st.main;
                }
                self.shown.put(p);
            }
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Something other than the keys has changed the volume, and Windows is about to say so.
    fn instead_of_bubble(&mut self) {
        // Whoever leaves the volume keys to Windows wants its bubble, and in a game nothing of ours is in the way.
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown();
        }
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial && !self.game;
        let win_only = !self.run.trial && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        let alt_tab = !self.run.trial && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        if win_only || alt_tab || on && (g.win_key || g.media_keys || clips) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
            self.st.badges.clear();
            self.st.painted_badges.clear();
            self.st.progress.clear();
        }
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    pub fn reserve(&mut self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(c.bar.hide == Hide::Covered, Relaxed);
        let on = c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial;
        for s in &mut self.screens {
            s.reserve(&self.st, on && !self.st.put_off.contains(&s.m.id));
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        if self.discord.is_some() || self.discord_over {
            // It has just been started, so there is no need to wait for the next try, or another one makes sense again.
            let runs = list.iter().any(|w| w.exe.rsplit('\\').next().is_some_and(|n| n.get(..7).is_some_and(|n| n.eq_ignore_ascii_case("discord"))));
            if runs && !self.discord_runs {
                match &self.discord {
                    Some(d) => d.try_now(),
                    None => self.discord_over = false,
                }
                self.dirty |= topic::VOICE;
            }
            self.discord_runs = runs;
        }
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.activated();
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        if game != self.game {
            self.game = game;
            if game {
                self.close_all();
                self.take_keys();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        let taken: Vec<isize> = if self.st.shows(Island::Diary) && crate::layout::cornered(&self.st) {
            let corner = |s: &crate::overlay::Overlay| {
                let q = ((crate::layout::MARGIN + crate::views::bar::PILL_H) * s.scale) as i32;
                (s.m.x, s.m.y, s.m.x + q, s.m.y + q)
            };
            self.screens.iter().filter(|s| self.st.wins.iter().any(|w| !w.minimized && wins::reaches(w.hwnd, s.m.id, corner(s)))).map(|s| s.m.id).collect()
        } else {
            vec![]
        };
        if taken != self.st.corner_taken {
            self.st.corner_taken = taken;
            self.dirty |= topic::VIEW;
        }
        // The settings stay open next to other windows, but not on top of a video.
        if self.shown.staying().is_some_and(|p| matches!(p.what, What::Settings(_) | What::Diary) && wins::fullscreen(front) == Some(p.monitor)) {
            self.close_all();
        }
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id) || self.game && self.covered.is_empty();
            self.screens[n].keep_off(&self.st, full);
            let s = &self.screens[n];
            let off = self.st.put_off.contains(&id);
            let away = full || off || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && !off && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            let under = self.shown.under.as_ref().is_some_and(|p| p.monitor == id) || !full && self.shown.pinned.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                // In the island of the clock a message brings the whole bar.
                used: panel == Some(false) && !shot || panel.is_none() && menu || !full && !off && self.st.beside_music() && self.tells_now(),
                middle: panel == Some(true) || under || cargo || self.shown.numbers || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full || off),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let shot = st.shot.is_some_and(|s| s.until > now);
        st.volume_until.is_some_and(|t| t > now) || !full && (shot || !st.beside_music() && self.tells_now())
    }
    fn tells_now(&self) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        st.toast.as_ref().is_some_and(|t| t.until > now) || code
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        power_source_changed(before, b)
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        if matches!(what, What::Settings(_)) && self.st.drafts.remove(&Field::Settings).is_some() {
            // What was looked for has been found.
            self.dirty |= topic::EDIT;
        }
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            // Above the clock, where they share its place.
            What::Widget(Island::Downloads) => self.st.fetch_host(monitor).unwrap_or(Island::Downloads),
            What::Widget(i) if GUESTS.contains(i) => self.st.guest_host(monitor, *i).unwrap_or(*i),
            What::Widget(i) => *i,
            What::Weather | What::Quick(_) => Island::Status,
            What::Home => crate::overlay::clock_on(&self.st, monitor),
            What::Start => Island::Apps,
            What::Windows(_) => Island::Apps,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            if !crate::overlay::floats(&self.st, &what) {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let bar = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        // On a bar without that island, from the middle of the edge.
        let from = from.or_else(|| {
            let c = self.screen(monitor)?.ctx;
            Some(rect(c.w / 2.0, if self.st.cfg.bar.edge == Edge::Bottom { c.h } else { 0.0 }, 0.0, 0.0))
        });
        if self.game && matches!(what, What::Start | What::Switcher) {
            if let Some(screen) = self.screen(monitor) {
                screen.vanish(false);
            }
        }
        // There is only one of these: asked for on another screen, the pinned one goes there.
        if let (What::Music, Some(p)) = (&what, &mut self.shown.pinned) {
            (p.monitor, p.from) = (monitor, from.unwrap_or(p.from));
            self.st.away = None;
            self.dirty |= topic::VIEW;
            return;
        }
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        let ours = self.screens.iter().any(|s| s.input == wins::foreground());
        self.typed = ours && !was && if self.panel().is_some_and(stays) { true } else { self.typed };
        self.shown.put(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        // A game can keep recentering the pointer until it loses foreground focus.
        let switcher = what == What::Switcher;
        if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
                if switcher && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
                }
            }
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.put(Panel { what, monitor, from });
        self.st.monitor = monitor;
        self.shown.tip = None;
        self.soft = true;
        if self.sees_mixer() {
            let _ = self.to.audio.send(audio::Cmd::Watch(true));
        }
        self.dirty |= topic::VIEW;
    }
    /// Whether the player is muted has to be known for its sign, and that somebody turned it on again elsewhere.
    pub fn watch_mixer(&self) {
        let on = self.sees_mixer() || self.page.watched || self.st.hushed || self.waiting(Tick::Hush) || self.waiting(Tick::Mixer);
        let _ = self.to.audio.send(audio::Cmd::Watch(on));
    }
    fn look_hushed(&mut self) {
        self.later(Tick::Hush, 2500);
        self.watch_mixer();
    }
    /// Mute the player alone, or not any more.
    pub fn hush(&mut self, app: String, on: bool) {
        self.hushing = Some((app, on));
        self.look_hushed();
        self.hear_hushed();
    }
    /// The player gets as loud as the phone asks, once everything needed for it is known. Aeri has a volume of its own, and is
    /// not in the mixer while it is paused; others can only be turned there. With `now` nothing more is waited for.
    fn set_level(&mut self, now: bool) {
        let Some((_, d)) = self.level.as_ref().filter(|l| self.st.track.as_ref().is_some_and(|t| t.app == l.0)).cloned() else { return };
        let session = self.st.player_session().map(|s| (s.exe.clone(), s.volume, s.muted));
        let aeri = self.st.aeri_plays() && self.aeri_answers();
        if aeri && !now && (self.st.aeri_volume().is_none() || self.st.sound.sessions.is_empty()) {
            return;
        }
        if aeri && self.st.aeri_volume().is_some() {
            let muted = session.filter(|s| s.2);
            let silent = muted.is_some();
            if let Some((exe, ..)) = muted {
                self.act_mute(exe, false);
            }
            self.one_volume();
            let own = self.st.aeri_volume().filter(|_| !silent).unwrap_or(0.0);
            self.slide_to(&Slide::Aeri, smooth_core::door::loudness(own, &d));
            self.level_shown(smooth_core::song::AERI.into());
        } else if let Some((exe, volume, muted)) = session {
            self.slide_to(&Slide::App(exe.clone()), smooth_core::door::loudness(if muted { 0.0 } else { volume }, &d));
            self.player_turned = Some((exe.clone(), Instant::now()));
            self.level_shown(exe);
        }
    }
    fn level_shown(&mut self, of: String) {
        self.level = None;
        if !self.sees_music() {
            self.volume_shown();
            self.st.volume_of = Some(of);
        }
    }
    /// The mixer was read.
    pub fn hear_hushed(&mut self) {
        let Some(app) = self.st.track.as_ref().filter(|_| !self.st.sound.sessions.is_empty()).map(|t| t.app.clone()) else { return };
        let found = self.st.player_session().map(|s| (s.exe.clone(), s.muted));
        if let Some((exe, on)) = found.as_ref().and_then(|f| Some((f.0.clone(), self.hushing.take_if(|h| h.0 == app)?.1))) {
            self.player_turned = Some((exe.clone(), Instant::now()));
            return self.act_mute(exe, on);
        }
        let on = found.is_some_and(|f| f.1);
        if self.st.hushed != on {
            self.st.hushed = on;
            self.watch_mixer();
            self.dirty |= topic::PILL;
            if !self.waiting(Tick::HushMoves) {
                self.hush_at = Instant::now();
                self.after(Tick::HushMoves, 0);
            }
        }
    }
    fn hush_moves(&mut self) {
        let dt = std::mem::replace(&mut self.hush_at, Instant::now()).elapsed().as_secs_f32();
        let (now, to) = (self.st.hush_seen, self.st.hushed);
        self.st.hush_seen = if self.motion.reduced { to as u8 as f32 } else { smooth_core::song::on_its_way(now, to, dt) };
        if self.st.hush_seen != to as u8 as f32 {
            self.after(Tick::HushMoves, 10);
        }
        self.dirty |= topic::PILL;
    }
    pub fn act_mute(&mut self, exe: String, on: bool) {
        for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
            s.muted = on;
        }
        let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
        self.dirty |= topic::SOUND;
        self.hear_hushed();
    }
    /// Does the panel show how loud programs are?
    fn sees_mixer(&self) -> bool {
        match self.panel() {
            _ if self.sees_music() => true,
            Some(What::Quick(Quick::Sound)) => true,
            Some(What::Quick(Quick::Main)) => self.st.mixer,
            _ => false,
        }
    }
    /// Is the panel of the music open or pinned, where it can be seen?
    pub fn sees_music(&self) -> bool {
        self.panel() == Some(&What::Music) || self.shown.pinned.as_ref().is_some_and(|p| !self.covered.contains(&p.monitor))
    }
    /// Keep the open panel of the music where it is, whatever else is clicked, or close the one that is kept.
    pub fn pin_music(&mut self) {
        if self.shown.pinned.is_some() {
            if self.waiting(Tick::Unpin) {
                return;
            }
            // From another place it first goes back to where it was, with its pill.
            if self.st.away.take().is_some() && !self.motion.reduced {
                (self.st.pinned, self.st.towing) = (false, false);
                self.after(Tick::Unpin, 420);
                self.dirty |= topic::VIEW;
                return;
            }
            self.shown.pinned = None;
        } else {
            let Some(mut p) = self.shown.panel.clone().filter(|p| p.what == What::Music) else { return };
            // Right above where it is now.
            if let Some(r) = self.screen(p.monitor).filter(|_| !crate::overlay::floats(&self.st, &p.what)).and_then(|s| s.island(Island::Pill)) {
                p.from = r;
            }
            self.close(true);
            self.st.pinned_high = smooth_core::config::Home::WORDS_MAX;
            self.shown.pinned = Some(p);
        }
        self.st.pinned = self.shown.pinned.is_some();
        self.watch_mixer();
        self.dirty |= topic::VIEW;
    }
    fn unpin(&mut self) {
        (self.shown.pinned, self.st.pinned) = (None, false);
        self.watch_mixer();
        self.dirty |= topic::VIEW;
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        self.st.mixer = false;
        let watch = matches!(w, What::Quick(Quick::Sound)) || *w == What::Music || self.sees_music() || self.st.hushed || self.waiting(Tick::Hush);
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Diary => self.diary_ready(),
            What::Music => self.covers_again(),
            What::Home => {
                self.st.months = false;
                self.st.day = self.st.today();
                // The whole month, if the screen is high enough for it.
                self.st.month = true;
                self.st.month = self.screen(self.st.monitor).is_none_or(|s| crate::views::home::fits(&self.st, s.ctx));
                self.st.open_work(util::now());
                self.st.now = util::local_now();
                self.later(Tick::Payments, 0);
            }
            What::Quick(q) => {
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ask) => {
                // What was not sent yet is still there.
                if self.st.asked != Asked::Going {
                    self.st.asked = Asked::Idle;
                }
                self.set_field(Some(Field::Ask));
            }
            What::Widget(Island::Lists) => self.set_field(Some(Field::Share)),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                self.move_door();
                self.move_remote();
                self.st.asked_online = smooth_platform::web::log();
                let c = &self.st.cfg;
                for (f, t) in [
                    (Field::Name, &c.general.name),
                    (Field::Font, &c.look.font),
                    (Field::Github, &c.feeds.github),
                    (Field::Hue, &c.hue.address),
                    (Field::Govee, &c.govee.addresses),
                    (Field::Discord, &c.discord.client_id),
                    (Field::Payments, &c.feeds.payments),
                    (Field::AskProgram, &c.ask.program),
                    (Field::ShareName, &c.share.name),
                ] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                (self.st.voice.odd_id, self.st.voice.said) = (false, "");
                self.st.lamps.govee_odd = false;
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
            }
            _ => {}
        }
    }
    /// Something else is wanted now, such as a program. What belongs to the bar closes; the settings stay, as any window would.
    pub fn make_way(&mut self) {
        if !self.panel().is_some_and(stays) {
            return self.close(false);
        }
        self.clear_tray_menu();
        self.close_menu();
        self.commit_field();
        self.set_field(None);
        self.shown.tip = None;
        self.focus = None;
        self.dirty |= topic::VIEW;
    }
    /// The settings too.
    fn close_all(&mut self) {
        while self.shown.panel.is_some() {
            self.close(false);
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.take() else { return };
        if p.what == What::Switcher {
            self.clear_switch();
        }
        if p.what == What::Music {
            self.st.finding = false;
            if let Some((p, away)) = self.repin.take() {
                (self.shown.pinned, self.st.pinned, self.st.away) = (Some(p), true, away);
            }
        }
        self.st.lamps.merging = None;
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(self.sees_music()));
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        let typed = std::mem::take(&mut self.typed);
        if back && typed && self.screens.iter().any(|s| s.input == mine) {
            if let Some(h) = self.shown.panel.as_ref().and_then(|p| self.screen(p.monitor)).map(|s| s.input) {
                // Back to the settings, and from there to the same window as before.
                return win::focus(h);
            }
        }
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
        if self.game {
            if let Some(screen) = self.screen(p.monitor) {
                screen.vanish(true);
            }
        }
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.st.lines = match &what {
            What::Menu(Menu::App(id)) => self.lines(id, monitor),
            _ => Default::default(),
        };
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// What the app and the user have for its menu. The menu waits for it, since growing under the pointer would be worse, but not for long.
    fn lines(&self, id: &str, monitor: isize) -> (Vec<Section>, Vec<Entry>) {
        let st = &self.st;
        let program = st.app(id).map(|a| a.target.clone()).unwrap_or_default();
        let wins: Vec<_> = st.wins.iter().filter(|w| st.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let mut ids = vec![id.to_string()];
        ids.extend(wins.iter().map(|w| w.aumid.clone()));
        let name = st.app_name(id);
        let known: Vec<&str> = ids.iter().map(String::as_str).chain([name.as_str()]).collect();
        let programs: Vec<&str> = wins.iter().map(|w| w.exe.as_str()).chain([program.as_str(), id]).collect();
        let own = jumplist::own(&st.cfg.actions, &known, &programs);
        // An app without a name of its own goes by its program.
        for p in wins.iter().filter(|w| w.aumid.is_empty()).map(|w| w.exe.as_str()).chain([program.as_str(), id]) {
            if p.contains(":\\") {
                ids.extend(os::jumplist::ids_of(p));
            }
        }
        let mut seen = std::collections::HashSet::new();
        ids.retain(|i| !i.is_empty() && seen.insert(i.to_lowercase()));
        let Some(a) = os::jumplist::ask(os::jumplist::Ask { ids, recent: st.cfg.bar.menu_recent, own }) else { return Default::default() };
        let high = self.screen(monitor).map_or(0.0, |s| s.ctx.h);
        (jumplist::arrange(a.parts, crate::views::menu::room(high, a.own.len())), a.own)
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            // Read before they were switched off.
            return;
        }
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                // One for all that came at once, and none while they are to wait quietly.
                let shown = self.st.toast.is_some();
                if !fresh.is_empty() && self.st.toasts.rings(Instant::now(), shown) && self.st.cfg.alerts.sound && !self.quiet() {
                    os::audio::chime(self.st.cfg.alerts.sound_level);
                }
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none()) || self.seen_by_others()
    }
    /// Do others see the screen? Asked when there is something to tell, so nobody has to watch for it. Discord says it itself
    /// if it lets us in, as it takes the picture in a way that Windows does not notice.
    pub fn seen_by_others(&self) -> bool {
        let streams = || self.st.voice.room.as_ref().is_some_and(|r| r.stream == smooth_core::discord::Stream::On);
        self.st.cfg.alerts.quiet_shared && (streams() || os::privacy::shared())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let twin = |t: &Toast| t.note.aumid != n.aumid && t.note.title == n.title && t.note.body == n.body;
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4) || self.st.toast.iter().chain(self.st.toasts.iter()).any(twin);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) || smooth_core::door::echo(&n.aumid, self.door_heard.map(|t| t.elapsed().as_secs_f32())) {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                if self.seen_by_others() {
                    return;
                }
                let code = Code { digits: d, from, copied: false, until: Instant::now() + CODE };
                // It goes first; what it covers gets its time afterwards.
                if let Some(t) = &mut self.st.toast {
                    t.until = t.until.max(code.leads() + Duration::from_secs(3));
                }
                self.st.code = Some(code);
                self.dirty |= topic::PILL | topic::NOTES;
                return;
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            let t = Toast { note: n, until: Instant::now(), to: To::Sender };
            if self.st.toast.is_some() {
                self.st.toasts.add(t);
            } else {
                self.show_toast(t);
            }
            self.dirty |= topic::NOTES;
        }
    }
    fn show_toast(&mut self, mut t: Toast) {
        let wished = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        let letters = t.note.title.chars().count() + t.note.body.chars().count();
        let from = self.st.code.as_ref().map_or(Instant::now(), |c| c.leads().max(Instant::now()));
        t.until = from + smooth_core::line::stay(letters, wished, self.st.toasts.left() > 0);
        self.st.toast_no = self.st.toast_no.wrapping_add(1);
        self.st.toast = Some(t);
        self.dirty |= topic::NOTES;
    }
    /// The one that is shown is done with. What waited must not be seen any more if others look on by now.
    pub fn next_toast(&mut self) {
        if let Some(t) = self.st.toast.take().filter(|t| t.note.body.len() > self.st.toast_past.len()) {
            self.st.toast_past = t.note.body;
        }
        self.dirty |= topic::NOTES;
        if self.st.toasts.left() > 0 && self.quiet() {
            self.st.toasts.clear();
        }
        match self.st.toasts.turn() {
            Some(Due::One(t)) => self.show_toast(t),
            Some(Due::More(n)) => {
                self.say(&format!("{n} bildirim daha geldi"), "Hepsi ana panelde, görmek için tıkla");
                if let Some(t) = &mut self.st.toast {
                    t.to = To::Home;
                }
            }
            None => self.st.toast_past.clear(),
        }
    }
    /// What is due has a sign on the bar until somebody clicks it or has paid. A message says it once, only while somebody is there to see it.
    fn remind_payments(&mut self) {
        use smooth_core::payments::{notice, Round};
        if self.payments_trial {
            return;
        }
        let today = self.st.today();
        let minute = smooth_core::date::minutes(self.st.now);
        let round = Round::at(minute);
        let due = round.and_then(|r| notice(&self.st.payments, today, r, &self.payments_told.seen));
        if due != self.st.payments_due {
            self.st.payments_due = due;
            self.dirty |= topic::PAYMENTS;
        }
        let (Some(round), Some(due)) = (round, &self.st.payments_due) else { return };
        let urgent = due.urgent;
        if self.game || util::idle_seconds() > 60 {
            return;
        }
        if urgent && minute % 20 == 0 {
            self.blink_payments();
        }
        if self.st.toast.is_some() {
            return;
        }
        if let Some(n) = notice(&self.st.payments, today, round, &self.payments_told.said) {
            self.payments_told.said = round.key(today);
            let _ = store::save(&file("payments.json"), &self.payments_told);
            self.say_payments(&n);
        }
    }
    fn say_payments(&mut self, n: &smooth_core::payments::Notice) {
        self.say(&n.title, &n.body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Payments;
            t.until += Duration::from_secs(10);
        }
        if n.urgent {
            self.blink_payments();
        }
    }
    fn blink_payments(&mut self) {
        if self.st.look.animations {
            self.payments_blinks = 24;
            self.later(Tick::Blink, 0);
        }
    }
    pub fn put_off_payment(&mut self, name: String, day: Date, to: Option<Date>) {
        let mut list = self.payments_told.later.clone();
        list.retain(|l| l.name != name || l.day != day);
        let said = to.map(|t| (format!("{name} ertelendi"), format!("{} günü yeniden hatırlatırım", smooth_core::i18n::long_date(t))));
        list.extend(to.map(|to| smooth_core::payments::Later { name, day, to }));
        self.payments_told.later = smooth_core::payments::put_off(&mut self.st.payments, &list);
        let _ = store::save(&file("payments.json"), &self.payments_told);
        self.dirty |= topic::AGENDA | topic::VIEW;
        self.payments_trial = false;
        self.remind_payments();
        if let Some((title, body)) = said {
            self.say(&title, &body);
        }
    }
    /// The same as when something is due, with what is, or else with an example.
    pub fn try_payments(&mut self) {
        use smooth_core::payments::{notice, Notice, Round};
        let today = self.st.today();
        let n = notice(&self.st.payments, today, Round::FIRST, "").filter(|n| n.urgent).unwrap_or_else(|| Notice::example(today));
        self.payments_trial = true;
        self.st.payments_due = Some(n.clone());
        self.say_payments(&n);
        self.dirty |= topic::PAYMENTS;
    }
    /// The user has looked. Returns the day to show.
    pub fn saw_payments(&mut self) -> Option<Date> {
        let day = self.st.payments_due.take().map(|n| n.day);
        (self.payments_blinks, self.st.payments_lit) = (0, false);
        self.cancel(Tick::Blink);
        // A trial changes nothing about the real ones.
        if !std::mem::take(&mut self.payments_trial) {
            if let Some(r) = smooth_core::payments::Round::at(smooth_core::date::minutes(self.st.now)) {
                self.payments_told.seen = r.key(self.st.today());
                let _ = store::save(&file("payments.json"), &self.payments_told);
            }
        }
        self.dirty |= topic::PAYMENTS;
        day
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, click: None, source: None };
        // Whoever is interrupted has another turn.
        if let Some(t) = self.st.toast.take().filter(|t| t.note.id != 0 && t.until > Instant::now()) {
            self.st.toasts.back(t);
        }
        self.st.toast_no = self.st.toast_no.wrapping_add(1);
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Hear of the next move of the mouse, or not any more.
    fn listen(&mut self, on: bool) {
        if self.awaited != on {
            self.awaited = on;
            os::hid::listen(self.host, on);
        }
    }
    fn take_batteries(&mut self) {
        self.mutes.fill(&mut self.readings);
        let now = self.held.take(self.readings.clone(), util::now());
        if self.st.gauges != now {
            self.st.gauges = now;
            self.dirty |= topic::BATTERIES;
        }
    }
    /// Look now instead of within the next minutes.
    pub fn ask_batteries(&mut self) {
        self.tell_batteries = true;
        let now = Instant::now();
        self.batteries_due = self.batteries_asked.map_or(now, |t| now.max(t + BATTERIES_LEAST));
        self.cancel(Tick::Batteries);
        self.at(Tick::Batteries, self.batteries_due);
    }
    /// The same for the weather.
    pub fn ask_weather(&mut self) {
        if self.st.weather_asked || self.st.cfg.weather.town.is_none() {
            return;
        }
        let now = Instant::now();
        self.cancel(Tick::Weather);
        self.at(Tick::Weather, self.weather_last.map_or(now, |t| now.max(t + WEATHER_LEAST)));
        self.st.weather_asked = true;
        self.dirty |= topic::WEATHER;
    }
    /// The same for the prices. In their panel one sees what comes of it.
    pub fn ask_rates(&mut self) {
        if self.st.rates_asked {
            return;
        }
        self.tell_rates = self.panel() != Some(&What::Widget(Island::Rates));
        let now = Instant::now();
        self.rates_due = self.rates_last.map_or(now, |t| now.max(t + RATES_LEAST));
        self.cancel(Tick::Rates);
        self.at(Tick::Rates, self.rates_due);
        self.st.rates_asked = true;
        self.dirty |= topic::RATES;
    }
    /// Say once which devices are about to run out. While nobody wants to be disturbed it waits.
    fn warn_batteries(&mut self) {
        if !self.st.cfg.alerts.battery || self.quiet() {
            return;
        }
        let low: Vec<_> = self.warned.look(&self.st.gauges).into_iter().map(|g| (g.warning(), g.said())).collect();
        match &low[..] {
            [] => {}
            [(title, body)] => self.say(title, body),
            all => self.say("Pili azalanlar", &all.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(", ")),
        }
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    /// Is the menu of a tray icon open, or about to be? The bar does not leave from under it.
    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Badges(all) => {
                self.st.painted_badges = all;
                self.st.dress_badges();
                self.dirty |= topic::APPS;
            }
            tray::Event::Progress(all) => {
                self.st.progress = all;
                self.dirty |= topic::APPS | if self.st.fetches.is_empty() { 0 } else { topic::TIMER };
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, click: None, source: None });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        if self.used_up.len() > 200 {
            self.used_up.clear();
        }
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = views::widgets::window_name(&w);
                let limit = |used| views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => self.say(
                        &format!("{name}: {}", tr("limit nearly used up")),
                        &format!("{what}: {}, {}", limit(w.used), tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))),
                    ),
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let (off, timer) = crate::later::take();
        if let Some((t, ms)) = timer.and_then(|t| t.now(util::now()).map(|ms| (t, ms))) {
            let left = Duration::from_millis(ms as u64);
            let mut timer = Timer { total: t.total, ends: Instant::now(), paused: Some(left), focus: t.focus, laps: t.laps };
            if !t.paused {
                timer.go_on();
            }
            self.st.timer = Some(timer);
        }
        if let Some(at) = off {
            let (at, sleep) = at;
            self.st.off = Some(shutdown::Plan::at(at, util::now(), sleep));
            self.look_off();
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        // By then the bar has come out and the pill has settled.
        if self.st.cfg.general.greets && !self.run.hands_off {
            self.after(Tick::Greet, 3000);
        }
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("Smooth is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("Smooth {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// The screen is on again, or the computer awake. While it is locked nobody would see a greeting: unlocking comes here once more.
    fn welcome(&mut self) {
        if !self.visible || !os::door::unlocked() {
            return;
        }
        let (dark, slept) = std::mem::take(&mut self.left);
        if self.st.cfg.general.greets && !self.run.hands_off && smooth_core::logon::returns(slept, dark, util::now()) {
            self.back = true;
            // The screens need a moment to be there again.
            self.after(Tick::Greet, 3000);
        }
    }
    /// Once for every time somebody signs in or comes back, and not when Smooth itself starts again.
    fn greet(&mut self) {
        let (at, kept) = (util::signed_in().unwrap_or(0), file("greeted.json"));
        if !self.back && !smooth_core::logon::greets(at, util::now(), store::load(&kept)) {
            return;
        }
        // What has something to tell goes first.
        if self.st.toast.is_some() || self.st.code.is_some() {
            return self.after(Tick::Greet, 2000);
        }
        self.back = false;
        let _ = store::save(&kept, &at);
        if self.quiet() {
            return;
        }
        self.say(&crate::views::bar::greeting(&self.st), &smooth_core::i18n::long_date(self.st.today()));
        if let Some(t) = &mut self.st.toast {
            (t.to, t.until) = (To::Nobody, Instant::now() + Duration::from_millis(4500));
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Smooth {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    /// A timer and the time to switch off go on in the next copy. `true`: there is one of them.
    fn keep_later(&self) -> bool {
        let timer = |t: &Timer| KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus, laps: t.laps.clone() };
        crate::later::keep(self.st.off.as_ref(), self.st.timer.as_ref().map(timer))
    }

    // Switching the computer off, or sending it to sleep.

    pub fn plan_off(&mut self, plan: Option<shutdown::Plan>) {
        self.st.off = plan;
        self.cancel(Tick::Off);
        self.look_off();
        self.dirty |= topic::TIMER;
    }
    /// It can be called off with a click.
    pub fn warn_off(&mut self, said: &str) {
        self.say(said, "İptal etmek için tıkla");
        if let Some(t) = &mut self.st.toast {
            t.to = To::Home;
        }
    }
    fn go_off(&mut self, sleep: bool) {
        self.dirty |= topic::TIMER;
        // A copy that is only tried out leaves the computer alone.
        if self.run.hands_off {
            return self.say("Deneme", shutdown::instead(sleep));
        }
        self.close(false);
        if sleep {
            return util::session::sleep();
        }
        self.save();
        // Not by force: a program with something unsaved may still object, and Windows asks about it.
        util::session::shut_down();
    }
    fn look_off(&mut self) {
        let now = util::now();
        let Some(p) = &mut self.st.off else { return };
        match p.look(now) {
            shutdown::Now::Wait => {}
            shutdown::Now::Warn(m) => {
                let said = p.warning(m);
                self.warn_off(&said);
            }
            shutdown::Now::Missed => {
                let said = p.missed();
                self.st.off = None;
                if let Some([title, body]) = said {
                    self.say(title, body);
                }
            }
            shutdown::Now::Off => {
                let sleep = p.sleep;
                self.st.off = None;
                return self.go_off(sleep);
            }
        }
        self.dirty |= topic::TIMER;
        if let Some(p) = &self.st.off {
            self.later(Tick::Off, p.next(now).max(1) * 1000);
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        if self.panel() == Some(&What::Widget(Island::Timer)) {
            self.close(true);
        }
        let len = smooth_core::i18n::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.lyrics.sounds != now.lyrics.sounds {
            // They are read again from the disk, in the other letters.
            self.st.words = Words::default();
            self.song_changed();
        }
        if was.rates != now.rates {
            self.dirty |= topic::RATES;
        }
        if was.rates.source != now.rates.source {
            (self.st.rates, self.st.rates_failed) = (kept_rates(now.rates.source), false);
            (self.rates_tries, self.rates_new, self.tell_rates) = (0, false, false);
            self.rates_again(self.rates_rest(Duration::ZERO));
        }
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.all_screens != now.bar.all_screens {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.home.notifications, c.bar.reserve_space, c.bar.hide)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.lyrics != now.lyrics {
            self.song_changed();
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if was.feeds.payments != now.feeds.payments {
            self.st.payments.clear();
            (self.st.payments_said, self.payments_seen) = ("", None);
            self.later(Tick::Payments, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        if was.bar.badges != now.bar.badges {
            if let Some(old) = self.to.badges.take() {
                let _ = old.send(notify::Cmd::Stop);
            }
            self.st.numbers.clear();
            self.to.badges = now.bar.badges.then(|| os::badges::start(self.link.post(Msg::Numbers)));
            self.dirty |= topic::APPS;
        }
        if was.alerts.downloads != now.alerts.downloads {
            os::downloads::stop();
            self.st.fetches.clear();
            self.dirty |= topic::TIMER;
            if now.alerts.downloads {
                os::downloads::watch(self.link.post(Msg::Downloaded));
            }
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if (was.bar.order != now.bar.order || was.bar.other != now.bar.other || was.bar.screens != now.bar.screens || was.bar.disk != now.bar.disk) && self.st.shows(Island::Disk) {
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        self.pack_diary();
        let mut u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.share {
            ok &= self.write_share();
        }
        let st = &self.st;
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            let done = store::save_with(&file("stash.sealed"), &st.stash, os::vault::seal).is_ok();
            if done {
                let _ = std::fs::remove_file(file("stash.json"));
            }
            ok &= done;
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        u.diaries.retain(|(p, b)| store::write_atomic(p, b).is_err());
        ok &= u.diaries.is_empty();
        if u.shelf {
            ok &= self.write_shelf();
        }
        if let Some((song, late)) = &u.late {
            ok &= jobs::keep_late(song, *late).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    /// End, and begin anew.
    pub fn restart(&mut self) {
        (self.quit, self.anew) = (true, true);
    }
    fn leave(&mut self) {
        // The lights do not stay as the screen was. Their lines need a moment to say so.
        let synced = self.sync.as_ref().map_or(0, |s| s.lamps.len() as u64) + self.unlit.len() as u64;
        if synced > 0 {
            if let Some(eye) = self.sync.as_mut().and_then(|s| s.eye.take()) {
                eye.finish();
            }
            self.give_back();
            self.unlit();
            (self.hue, self.govee) = (None, None);
            std::thread::sleep(Duration::from_millis((synced * 250).min(1200)));
        }
        self.screen_time();
        self.save();
        // After an update the next copy is on its way already.
        if self.st.update.stage != Stage::Ready && self.keep_later() && !self.anew {
            crate::later::start();
        }
        audio::stop_listening();
        keys::stop();
        tray::stop();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
        if self.anew && self.st.update.stage != Stage::Ready {
            // It waits until we are gone.
            crate::guard::spawn(if self.run.trial { "--anew-try" } else { "--anew" }, std::process::id());
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Whether Smooth should step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening Smooth's bar and Start menu underneath it.
fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_lamp_gets_its_level_back_with_its_colour() {
        use smooth_core::hue::{Change, Light, Target};
        use smooth_core::tint::Tint;
        let lamp = |to: Target, name: &str, on: bool| Synced {
            to,
            // Turned up by hand while it went with the screen: that was only for then.
            top: 1.0,
            quick: true,
            out: !on,
            right: false,
            was: Light { name: name.into(), on, level: Some(0.47), tint: Some(Tint::White(2700)), ..Default::default() },
        };
        let hue = |on| lamp(Target::Light("a".into()), "Abajur", on);
        assert_eq!((hue(true).back(false), hue(true).back(true)), (vec![Change::Both(Tint::White(2700), 0.46)], vec![Change::Both(Tint::White(2700), 0.47)]));
        assert_eq!((hue(false).back(false), hue(false).back(true)), (vec![Change::On(false), Change::Both(Tint::White(2700), 0.47)], vec![Change::On(false)]));
        let bars = lamp(Target::Group("b".into()), "H6056", true);
        assert_eq!(bars.back(false), [Change::Sides(None), Change::Tint(Tint::White(2700), false), Change::Level(0.47, false)]);
        assert_eq!(bars.back(true), [Change::Level(0.47, false)]);
        assert_eq!(lamp(Target::Group("b".into()), "H6056", false).back(false), [Change::Sides(None), Change::On(false)]);
    }
    #[test]
    fn a_light_can_be_switched_off_while_the_others_go_with_the_screen() {
        use smooth_core::hue::{Change, Light, Target};
        use smooth_core::tint::Tint;
        let t = |id: &str| Target::Light(id.into());
        let lamp = |id: &str, out| Synced { to: t(id), top: 0.8, quick: true, out, right: false, was: Light { id: id.into(), ..Default::default() } };
        let mut s = Sync { lamps: vec![lamp("a", false), lamp("b", true)], eye: None, then: vec![], last: None };
        let room = ["a".to_string(), "b".to_string()];
        let most = |s: &Sync| s.lamps.iter().map(Synced::most).collect::<Vec<_>>();
        assert_eq!(most(&s), [0.8, 0.0], "one that was off is not lit");
        assert!(s.hears(&Target::Group("g".into()), &room, Change::Level(0.5, false)));
        assert_eq!(most(&s), [0.5, 0.0]);
        assert!(s.hears(&t("b"), &[], Change::On(true)) && s.hears(&t("a"), &[], Change::On(false)));
        assert_eq!(most(&s), [0.0, 0.8]);
        assert!(s.hears(&t("a"), &[], Change::Level(0.3, true)));
        assert_eq!(most(&s), [0.3, 0.8]);
        assert!(!s.hears(&Target::Group("g".into()), &room, Change::On(false)), "none is left");
        assert!(!s.hears(&t("a"), &[], Change::Tint(Tint::White(2700), true)));
    }

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside_game(true, false, true, true, false));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, true, false, true));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, false, false, true));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.5; os::audio::BANDS];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }
}
