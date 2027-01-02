//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use smooth_core::agents::Agent;
use smooth_core::battery::{Heard, Power, Reading};
use smooth_core::color::Color;
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::lyrics::{self, Kept, Lyrics};
use smooth_core::rates::{self, Rates};
use smooth_core::removal::Remove;
use smooth_core::song::Song;
use smooth_core::stash::{is_shot, Picture, StashKind};
use smooth_core::traffic::Why;
use smooth_core::usage::{self, Plan};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    Key(os::keys::Key),
    Track(Option<os::media::Track>),
    Players(Vec<os::media::Player>),
    /// From the connection with that number.
    Aeri(u32, os::aeri::Heard),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    Net(os::net::Net),
    Screens(Vec<os::power::Screen>),
    Schemes((Option<os::power::Mode>, Vec<os::power::Plan>)),
    InUse(os::privacy::InUse),
    Night(smooth_core::night::Sky),
    Notes(os::notify::Event),
    Tray(os::tray::Event),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// Nobody listens to clicks on the notifications of this app.
    Unheard(String),
    /// The numbers on apps from the Store.
    Numbers(os::badges::Numbers),
    Downloaded(os::downloads::Download),
    Clients(Vec<smooth_core::clients::Item>),
    /// The words in a picture.
    Words(Result<String, String>),
    /// The drives that can be pulled out.
    Drives(Vec<os::drives::Drive>),
    /// Whether Windows let go of one.
    Ejected(os::drives::Drive, bool),
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<smooth_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    Files(String, Vec<os::files::Hit>),
    Weather(Option<Weather>),
    Towns(Vec<Town>),
    Events(Vec<Event>),
    /// Of which file, when that was written, and what is in it or wrong with it.
    /// The assistant has the question, or why not.
    Asked(String, Result<(), &'static str>),
    /// Another computer of the home said something about the lists.
    Share(u32, os::share::Heard),
    Payments(String, Option<std::time::SystemTime>, Result<Vec<smooth_core::payments::Payment>, &'static str>),
    Github(Vec<(Date, u8, u32)>),
    /// From whom, and what.
    Rates(rates::Source, Option<Rates>),
    /// From the line to the bridge with that number.
    Hue(u32, os::hue::Heard),
    Govee(u32, os::govee::Heard),
    /// What the screen looks like that lights go with.
    Seen(u32, os::ambient::Seen),
    /// From the door for the phone with that number.
    /// This window has what plays, and is to be minimised.
    PutDown(isize),
    Door(u32, os::door::Heard),
    /// From the page for the phone with that number.
    Remote(u32, os::remote::Heard),
    /// The moving picture of the song with that number.
    Clip(String, Option<String>),
    /// The playlists of Aeri's sidebar.
    Sidebar(Vec<smooth_core::playlist::List>),
    Again(Vec<smooth_core::again::Shelf>),
    /// What is known of a playlist.
    /// Songs by these words, for the phone or for the panel.
    Songs(String, bool, Option<Vec<smooth_core::aeri::Next>>),
    List(String, Option<smooth_core::playlist::List>),
    Discord(u32, os::discord::Heard),
    /// A headset said something by itself.
    Headset(String, smooth_core::battery::Event),
    /// We are known to the bridge now, or why not.
    Paired(Result<smooth_core::hue::Secret, os::hue::NoPair>),
    /// Which diary, whether by the answer to its question, and what was in it if that was right.
    DiaryOpened(u64, bool, Option<Box<(smooth_core::diary::Book, crate::diary::Safe)>>),
    DiarySafe(u64, Option<Box<crate::diary::Safe>>),
    /// And whether somebody wanted to know.
    Batteries(Vec<Reading>, bool),
    Mouse(Reading),
    /// The song that was asked about, under the names it was asked by; `None` if nobody could be reached.
    Lyrics(Vec<Song>, Option<Kept>),
    /// The words Aeri keeps of a video.
    AeriLyrics(String, Lyrics),
    Limits(Vec<Plan>, Found),
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    Updated(Result<(), String>),
    /// The threads of T3 Code, if they could be read.
    Agents(Option<Vec<Agent>>),
    /// A small picture of the desktop, its colour, and blurred ones for glass, by screen.
    Wallpaper(Pixels, Option<Color>, Vec<(isize, Pixels)>),
    Wallpapers(Vec<String>),
    ChosenIcon(String, String),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<(String, Option<isize>)>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<(String, Option<isize>)>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok((key, window)) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key, window);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String, window: Option<isize>) {
        let _ = self.0.send((key, window));
    }
}

pub fn covers_dir() -> PathBuf {
    data_dir().join("covers")
}
/// Gets the small pictures of songs, a few at a time. What cannot be had is not mentioned.
pub fn covers(link: &Link) -> Sender<String> {
    let (tx, rx) = channel::<String>();
    // To look through all of them takes a while once there are many.
    let (rx, got) = (Arc::new(Mutex::new(rx)), Arc::new(std::sync::atomic::AtomicU32::new(0)));
    for _ in 0..4 {
        let (rx, got, link) = (rx.clone(), got.clone(), link.clone());
        thread("covers", move || loop {
            let Ok(key) = rx.lock().unwrap().recv() else { return };
            let Some((url, name)) = key.strip_prefix(crate::icons::SONG).and_then(smooth_core::aeri::small_cover) else { continue };
            let Ok(bytes) = os::web::fetch(Why::Covers, &url, smooth_core::aeri::COVER, |_| {}) else { continue };
            if bytes.len() > smooth_core::aeri::COVER {
                continue;
            }
            let Ok(p) = os::image::decode(&bytes, 96) else { continue };
            let dir = covers_dir();
            let _ = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(name), &bytes));
            link.send(Msg::Icon(key, Some(p)));
            if got.fetch_add(1, SeqCst) % 100 == 0 {
                thin(&dir, smooth_core::aeri::covers_to_drop);
            }
        });
    }
    tx
}
/// Takes away what `drop` picks from the names, the sizes and the times of the files in a folder of ours.
fn thin(dir: &std::path::Path, drop: impl Fn(Vec<(String, u64, std::time::SystemTime)>) -> Vec<String>) {
    let file = |e: std::fs::DirEntry| {
        let m = e.metadata().ok().filter(|m| m.is_file())?;
        Some((e.file_name().into_string().ok()?, m.len(), m.modified().ok()?))
    };
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(file).collect();
    for name in drop(all) {
        let _ = std::fs::remove_file(dir.join(name));
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let mut sequence = 0;
        while rx.recv().is_ok() {
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_changed(0, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, &from),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), &from),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, from: &str) -> Option<Copied> {
    let shot = is_shot(from, os::keys::since_snip());
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = match Some(old).filter(|o| o.exists()).or_else(there) {
        Some(p) => p,
        None => {
            std::fs::create_dir_all(&own).ok()?;
            let what = if shot { tr("Screenshot") } else { tr("Picture") };
            let path = own.join(format!("{what} {}.png", date::stamp(os::util::local_now())));
            let b = png.map_or_else(|| os::image::png(p), |b| Ok(b.to_vec())).ok()?;
            smooth_core::store::write_atomic(&path, &os::vault::seal(b)).ok()?;
            path
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

#[derive(Clone, Copy)]
pub struct StatsAsk {
    pub disks: bool,
    pub disk_activity: bool,
    pub top: Option<bool>,
    /// The graphics card, `Some(true)` with its temperature.
    pub gpu: Option<bool>,
}

/// Measures the computer when asked: `Some(true)` also lists what takes the most memory, `Some(false)` processor.
/// `None`: nobody looks any more.
pub fn stats(link: &Link) -> Sender<Option<StatsAsk>> {
    let (tx, rx) = channel::<Option<StatsAsk>>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut ask) = rx.recv() {
            while let Ok(next) = rx.try_recv() {
                ask = next;
            }
            let Some(ask) = ask else {
                s.rest();
                continue;
            };
            let now = s.sample(ask.disks, ask.disk_activity, ask.gpu);
            let list = match ask.top {
                Some(m) => Some(s.top(6, m)),
                None => {
                    s.clear_top();
                    None
                }
            };
            link.send(Msg::Stats(now, list));
        }
    });
    tx
}

pub fn read_picture(link: &Link, path: String) {
    let link = link.clone();
    thread("words", move || link.send(Msg::Words(os::ocr::read(&path).map(|l| smooth_core::stash::read_text(&l)).map_err(|e| e.message()))));
}
pub fn drives(link: &Link) {
    let link = link.clone();
    thread("drives", move || link.send(Msg::Drives(os::drives::list())));
}
pub fn eject(link: &Link, d: os::drives::Drive) {
    let link = link.clone();
    thread("eject", move || {
        let done = os::drives::eject(&d);
        link.send(Msg::Ejected(d, done));
    });
}

static APPS: AtomicU64 = AtomicU64::new(0);
pub fn apps(link: &Link) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        for g in os::apps::steam() {
            // Keep the Start shortcut and let the manifest supply the game folder.
            if let Some(a) = v.iter_mut().find(|a| smooth_core::tasks::same_steam_game(&a.id, &a.name, &g.id, &g.name)) {
                if a.id == g.id && a.place.is_empty() {
                    a.place = g.place;
                }
            } else {
                v.push(g);
            }
        }
        v.sort_by_key(|a| a.name.chars().flat_map(|c| smooth_core::search::fold(c).to_lowercase()).collect::<String>());
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Apps(v));
        }
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
pub fn files(link: &Link, query: String) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        // Something else may be typed in the meantime.
        let current = || QUERY.load(SeqCst) == turn;
        let mut hits = os::files::search(&query, MAX).unwrap_or_default();
        if current() {
            link.send(Msg::Files(query.clone(), hits.clone()));
        }
        if hits.len() < MAX && current() {
            let more = os::files::elsewhere(&query, MAX - hits.len());
            if !more.is_empty() && current() {
                hits.extend(more);
                link.send(Msg::Files(query, hits));
            }
        }
    });
}

pub fn weather(link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let link = link.clone();
    thread("weather", move || link.send(Msg::Weather(os::web::get(Why::Weather, &url).ok().and_then(|j| feeds::weather(&j)))));
}
pub fn towns(link: &Link, name: &str) {
    // It knows `zh`, but not `zh-tw`.
    let lang = smooth_core::i18n::language_code().split('-').next().unwrap_or("en");
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", smooth_core::search::encode(name));
    let link = link.clone();
    thread("towns", move || link.send(Msg::Towns(os::web::get(Why::Weather, &url).map(|j| feeds::towns(&j)).unwrap_or_default())));
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    let link = link.clone();
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = match os::web::get(Why::Calendars, u) {
                Ok(t) if t.contains("BEGIN:VCALENDAR") => {
                    let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
                    t
                }
                _ => os::util::read(&copy).unwrap_or_default(),
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(all));
    });
}
/// What has to be paid. Nothing comes of it while the file is as it was.
pub fn payments(link: &Link, path: String, seen: Option<std::time::SystemTime>) {
    use smooth_core::payments;
    use std::io::Read;
    let link = link.clone();
    thread("payments", move || {
        let file = std::path::Path::new(&path);
        let fits = file.is_absolute() && file.extension().is_some_and(|e| e.eq_ignore_ascii_case("xlsx"));
        let found = if !fits {
            (None, Err("Bir Excel dosyasının (.xlsx) tam yolu olmalı"))
        } else {
            match std::fs::metadata(file) {
                Ok(m) if m.is_file() && m.len() <= payments::LARGEST => {
                    let at = m.modified().ok();
                    if at.is_some() && at == seen {
                        return;
                    }
                    let mut all = vec![];
                    let read = std::fs::File::open(file).and_then(|f| f.take(payments::LARGEST).read_to_end(&mut all));
                    match read {
                        Ok(_) => (at, payments::read(&all).ok_or("İlk sayfada Ödeme, Tarih ve Durum sütunları bulunamadı")),
                        Err(_) => (None, Err("Dosya şu an okunamıyor, az sonra yeniden denenecek")),
                    }
                }
                Ok(_) => (None, Err("Bu dosya çok büyük ya da bir dosya değil")),
                Err(_) => (None, Err("Dosya bulunamadı")),
            }
        };
        link.send(Msg::Payments(path, found.0, found.1));
    });
}
/// Give the assistant a question, and start it if it does not run.
pub fn ask(link: &Link, text: String, program: String) {
    let link = link.clone();
    thread("ask", move || {
        let said = os::ask::hand(&text, &program);
        link.send(Msg::Asked(text, said));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    thread("github", move || {
        if let Ok(t) = os::web::get(Why::Github, &url) {
            link.send(Msg::Github(feeds::contributions(&t)));
        }
    });
}
/// Wait for somebody to press the button on the bridge.
pub fn pair(link: &Link, at: smooth_core::hue::Lan) {
    let link = link.clone();
    thread("hue", move || link.send(Msg::Paired(os::hue::pair(at))));
}
pub fn rates(link: &Link, from: rates::Source) {
    let link = link.clone();
    thread("rates", move || {
        let file = os::util::data_dir().join(from.file());
        let new = from.ask_since(|u| os::web::get(Why::Rates, u).ok(), smooth_core::store::load(&file));
        if new.is_some() {
            // To have something to show after the next start, whether anybody answers by then or not, and to compare the next ones to.
            let _ = smooth_core::store::save(&file, &new);
        }
        link.send(Msg::Rates(from, new));
    });
}

fn lyrics_file(s: &Song) -> PathBuf {
    data_dir().join("lyrics").join(lyrics::file_name(s))
}
/// The guides are there to be read from the start, and follow the version.
pub fn guides() {
    thread("guides", || {
        for g in smooth_core::guides::Guide::ALL {
            let _ = g.put(&data_dir());
        }
    });
}
/// The words of a song, from the disk if it was asked for before.
pub fn lyrics(link: &Link, guesses: Vec<Song>, sounds: bool) {
    let link = link.clone();
    thread("lyrics", move || {
        let mut kept = guesses.first().and_then(|s| words(s, &guesses));
        // On the disk they stay as they were found.
        if let Some(l) = kept.as_mut().and_then(|k| k.lyrics.as_mut()).filter(|_| sounds) {
            smooth_core::roman::read(l);
        }
        link.send(Msg::Lyrics(guesses, kept));
    });
}
/// The moving picture Aeri has found for a song. The file is only read; Aeri may still be looking.
pub fn clip(link: &Link, id: String) {
    const WAITS: [u64; 3] = [0, 4, 12];
    let Some(dir) = std::env::var_os("APPDATA").map(PathBuf::from) else { return };
    let link = link.clone();
    thread("clip", move || {
        let f = dir.join("ytm-rs").join("data").join("animated_covers2.json");
        for wait in WAITS {
            std::thread::sleep(std::time::Duration::from_secs(wait));
            let fine = std::fs::metadata(&f).is_ok_and(|m| m.len() < 8 << 20);
            if let Some(url) = fine.then(|| std::fs::read(&f).ok()).flatten().and_then(|b| smooth_core::remote::clip(&b, &id)) {
                return link.send(Msg::Clip(id, Some(url)));
            }
        }
    });
}
/// The playlists Aeri has in its sidebar, out of its settings. The file is only read, and nothing else in it is kept.
pub fn sidebar(link: &Link) {
    let Some(dir) = std::env::var_os("APPDATA").map(PathBuf::from) else { return };
    let link = link.clone();
    thread("sidebar", move || {
        let f = dir.join("ytm-rs").join("data").join("app.ron");
        let fine = std::fs::metadata(&f).is_ok_and(|m| m.len() < 8 << 20);
        if let Some(all) = fine.then(|| std::fs::read_to_string(&f).ok()).flatten().and_then(|s| smooth_core::playlist::kept(&s)) {
            link.send(Msg::Sidebar(all));
        }
    });
}
/// What to hear again, out of what Aeri keeps of its first page. The file is only read.
pub fn again(link: &Link) {
    let Some(dir) = std::env::var_os("APPDATA").map(PathBuf::from) else { return };
    let link = link.clone();
    thread("again", move || {
        use smooth_core::again::{read, LONGEST};
        let f = dir.join("ytm-rs").join("data").join("home.json");
        let fine = std::fs::metadata(&f).is_ok_and(|m| m.len() < LONGEST);
        link.send(Msg::Again(fine.then(|| std::fs::read(&f).ok()).flatten().map(|b| read(&b)).unwrap_or_default()));
    });
}
/// Songs by these words.
pub fn songs(link: &Link, words: String, phone: bool) {
    let link = link.clone();
    thread("songs", move || {
        let found = os::web::songs(&words);
        link.send(Msg::Songs(words, phone, found));
    });
}
/// What YouTube tells everybody about these playlists, one after the other.
pub fn playlists(link: &Link, ids: Vec<String>) {
    use smooth_core::playlist::{about, read, LONGEST};
    let link = link.clone();
    thread("playlists", move || {
        for id in ids {
            let found = about(&id).and_then(|u| os::web::fetch(Why::Lists, &u, LONGEST, |_| {}).ok()).and_then(|b| read(&id, &b));
            link.send(Msg::List(id, found));
        }
    });
}
/// The words Aeri has already found for the song it plays, with the times of the words. The file is only read, and nobody is asked.
/// Aeri may still be looking for them itself.
pub fn aeri_lyrics(link: &Link, id: String, sounds: bool) {
    const WAITS: [u64; 4] = [0, 2, 5, 12];
    let Some(dir) = std::env::var_os("APPDATA").map(PathBuf::from) else { return };
    let link = link.clone();
    thread("aeri-lyrics", move || {
        let dir = dir.join("ytm-rs").join("data").join("lyrics_cache");
        for wait in WAITS {
            std::thread::sleep(std::time::Duration::from_secs(wait));
            if let Some(mut l) = [0, 1].iter().find_map(|n| kept_by_aeri(&dir.join(format!("{id}-{n}.json.gz")))) {
                match sounds {
                    true => smooth_core::roman::read(&mut l),
                    false => smooth_core::roman::forget(&mut l),
                }
                return link.send(Msg::AeriLyrics(id, l));
            }
        }
    });
}
fn kept_by_aeri(p: &std::path::Path) -> Option<Lyrics> {
    const FILE: u64 = 2 << 20;
    const MOST: usize = 8 << 20;
    if std::fs::metadata(p).ok()?.len() > FILE {
        return None;
    }
    lyrics::read_aeri(&smooth_core::gzip::read(&std::fs::read(p).ok()?, MOST)?)
}
fn words(s: &Song, guesses: &[Song]) -> Option<Kept> {
    let path = lyrics_file(s);
    let old: Kept = smooth_core::store::load(&path);
    let now = os::util::now();
    if !old.stale(now) {
        // Those that are looked at stay the longest.
        let _ = std::fs::File::options().write(true).open(&path).and_then(|f| f.set_modified(std::time::SystemTime::now()));
        return Some(old);
    }
    let ask = |url: &str| match os::web::get(Why::Lyrics, url) {
        Ok(t) => Ok(Some(t)),
        Err(e) if os::web::missing(&e) => Ok(None),
        Err(e) => Err(e),
    };
    let (found, everybody) = match lyrics::find(guesses, ask) {
        Ok(x) => x,
        // Words without times are better than none.
        Err(_) => return old.lyrics.is_some().then_some(old),
    };
    // A delay set by hand was for the lines of before.
    let wrong = old.lyrics.as_ref().is_some_and(|l| l.outlasts(s.seconds));
    let better = wrong || found.as_ref().is_some_and(Lyrics::by_word);
    let found = found.or(old.lyrics.filter(|_| !wrong));
    let new = Kept { way: Kept::WAY, title: s.title.clone(), artist: s.artist.clone(), seconds: s.seconds, at: now, late: if better { 0 } else { old.late }, lyrics: found };
    // What somebody else may still know is asked for again next time.
    if everybody {
        let _ = smooth_core::store::save(&path, &new);
        // To look through all of them takes a while once there are many.
        static GOT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if let Some(dir) = path.parent().filter(|_| GOT.fetch_add(1, SeqCst) % 100 == 0) {
            let by_hand = |n: &str| smooth_core::store::load::<Kept>(&dir.join(n)).late != 0;
            thin(dir, |all| lyrics::to_drop(all, by_hand));
        }
    }
    Some(new)
}
/// Remember by how much the words of a song are late.
pub fn keep_late(s: &Song, late: i32) -> std::io::Result<()> {
    let path = lyrics_file(s);
    if !path.exists() {
        return Ok(());
    }
    let old: Kept = smooth_core::store::load(&path);
    smooth_core::store::save(&path, &Kept { late, ..old })
}

/// Ask the devices around this computer how much is left in them.
/// The mouse only if somebody wants to know, as it may sleep; otherwise its turn comes with `mouse`.
pub fn batteries(link: &Link, wanted: bool) {
    let link = link.clone();
    thread("batteries", move || {
        let own = os::hid::headsets().into_iter().chain(os::hid::mice(wanted));
        let paired = os::net::paired().into_iter().filter_map(|d| {
            let power = Power { percent: d.battery?, exact: true, charging: false };
            Some(Reading { id: d.id, name: d.name.trim().into(), kind: d.kind, heard: Heard::Power(power), muted: None })
        });
        link.send(Msg::Batteries(own.chain(paired).collect(), wanted))
    });
}
/// Ask the mouse alone, now that it is awake.
pub fn mouse(link: &Link) {
    let link = link.clone();
    thread("mouse", move || {
        for r in os::hid::mice(true) {
            link.send(Msg::Mouse(r));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
fn age(p: &std::path::Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// A change to local sign-in state can mean a different account.
    pub codex_since: Option<i64>,
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// The Claude app writes its limits down here.
    pub claude: bool,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
}

/// Where T3 Code keeps the state of its providers, one file for each.
fn t3_files() -> Option<Vec<PathBuf>> {
    let dir = std::fs::read_dir(os::agents::root()?.join("caches")).ok()?;
    let mut v: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v)
}
pub fn agents(link: &Link) {
    let link = link.clone();
    thread("agents", move || {
        let rows = os::agents::root().and_then(|r| os::agents::read(&r));
        link.send(Msg::Agents(rows.map(|r| smooth_core::agents::agents(&r))));
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name.
pub fn limits(link: &Link, cfg: &smooth_core::config::Ai) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let f = claude_file();
        let app = claude_app_file();
        let claude = app.is_some();
        let mut all = vec![];
        if cfg.claude {
            all.extend(os::util::read(&f).and_then(|t| usage::claude(&t, age(&f)?)));
            all.extend(app.and_then(claude_app));
        }
        let home = cfg.codex.then(codex_home).flatten();
        let codex_since = home.as_ref().and_then(|p| age(&p.join("auth.json")));
        if let Some(home) = &home {
            all.extend(codex(home.join("sessions"), codex_since));
        }
        let files = t3_files();
        let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|f| usage::t3(&os::util::read(f)?)).collect();
        // It reads all accounts together, so one that stayed behind was removed there.
        let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
        t3.retain(|p| p.seen > newest - 86400);
        let mut found = Found { codex_since, t3: files.map(|_| t3.len()), claude, own: vec![] };
        if cfg.t3 {
            all.extend(t3);
        }
        for s in &cfg.sources {
            let own = match s.starts_with("https://") {
                true => usage::own(&fetched(s), s, os::util::now()),
                false => os::util::read(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
            };
            found.own.push(own.len());
            all.extend(own);
        }
        all = usage::merge(all);
        // Claude and Codex first, accounts of one service together.
        let maker: Vec<String> = all.iter().map(|p| p.maker.clone()).collect();
        all.sort_by_key(|p| match p.id.as_str() {
            "claude" => 0,
            "codex" => 1,
            _ => 2 + maker.iter().position(|m| *m == p.maker).unwrap_or(0),
        });
        // A slow custom source may have kept this worker alive across an account switch.
        if home.as_ref().and_then(|p| age(&p.join("auth.json"))) == codex_since {
            link.send(Msg::Limits(all, found));
        }
    });
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == url && k.1.elapsed().as_secs() < 290) {
        return k.2.clone();
    }
    let text = os::web::get(Why::Limits, url).unwrap_or_default();
    // Nobody wants the old ones any more, whatever address they are from.
    kept.retain(|k| k.0 != url && k.1.elapsed().as_secs() < 290);
    kept.push((url.into(), Instant::now(), text.clone()));
    text
}
type Dated = (std::time::SystemTime, PathBuf);
/// In the folder of the Claude app: there is one for each edition of it.
fn claude_app_file() -> Option<Dated> {
    const NAME: &str = "plan-usage-history.json";
    let dir = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let editions = std::fs::read_dir(dir("LOCALAPPDATA")?.join("Claude-Data")).into_iter().flatten().flatten().map(|e| e.path());
    let files = editions.chain(dir("APPDATA").map(|d| d.join("Claude"))).map(|d| d.join(NAME));
    files.filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f))).max_by_key(|f| f.0)
}
fn claude_app(f: Dated) -> Option<Plan> {
    // It is written a few times an hour and looked at more often.
    static KEPT: Mutex<Option<(Dated, String)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if kept.as_ref().is_none_or(|k| k.0 != f) {
        let text = os::util::read(&f.1)?;
        *kept = Some((f, text));
    }
    usage::claude_app(&kept.as_ref()?.1, os::util::now())
}
fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME").filter(|p| !p.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".codex")))
}
fn codex(root: PathBuf, since: Option<i64>) -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.truncate(5);
    usage::newest_codex(&files, since, |f| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.read_to_end(&mut b).ok()?;
        Some(b)
    })
}

/// `screens`: the ones that need a blurred picture, as id, x, y, width, height.
pub fn wallpaper(link: &Link, main: (i32, i32), screens: Vec<(isize, i32, i32, i32, i32)>) {
    let link = link.clone();
    thread("wallpaper", move || {
        let small = os::wallpaper::pixels(&os::wallpaper::current(main.0, main.1), 320, 180);
        let accent = smooth_core::color::accent(&small.rgba());
        let blurred = screens
            .into_iter()
            .map(|(id, x, y, w, h)| {
                let mut p = os::wallpaper::pixels(&os::wallpaper::current(x + w / 2, y + h / 2), (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(9);
                (id, p)
            })
            .collect();
        link.send(Msg::Wallpaper(small, accent, blurred));
    });
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::file() {
            link.send(Msg::ChosenIcon(id, p));
        }
    });
}
