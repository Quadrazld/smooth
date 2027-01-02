//! Draws any view into a file, without touching the screen: `smooth --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Agents, Beside, Config, Island};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [spots] [light] [en|pl|ru|…] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb]`
/// `spots` lights everything that can be pressed, as the pointer would, and tells which of these lights touch each other or the edge.
/// With an accent the picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_language(args.iter().find(|a| smooth_core::i18n::find(a).is_some()).map_or("en", |a| a.as_str()));
        let gfx = Gfx::new()?;
        gfx.shared.set_locale(smooth_core::i18n::tag());
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        let name = args.first().map_or("bar", |s| s.as_str());
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && smooth_core::i18n::find(a).is_none() && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::colors(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            gfx.shared.cut();
            let (w, h, px) = paint(&gfx, &st, &list, scale, has("spots"))?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        for s in gfx.shared.cut() {
            eprintln!("does not fit: {s}");
        }
        Ok(())
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => {
            st.code = None;
            return Some(vec![]);
        }
        // A message in the place of the clock: `news-long`, `news-many` with others that wait, `news-code`.
        _ if name.split('-').next() == Some("news") => {
            let soon = Instant::now() + Duration::from_secs(60);
            let long = "Yarınki toplantıyı saat on dörde aldık, sunumun son hâlini akşama kadar gönderebilir misin? Kahveler benden, görüşürüz.";
            let mut note = st.notes[0].clone();
            if name != "news-code" {
                st.code = None;
            }
            if matches!(name, "news-long" | "news-many") {
                note.body = long.into();
            }
            let t = Toast { note, until: soon, to: To::Sender };
            if name == "news-past" {
                st.toast_past = long.into();
            }
            (0..if name == "news-many" { 99 } else { 0 }).for_each(|_| st.toasts.add(t.clone()));
            st.toast = (name != "news-code").then_some(t);
            return Some(vec![]);
        }
        "home" => What::Home,
        "music" => What::Music,
        "payments-soon" | "payments-due" | "payments-lit" => {
            use smooth_core::payments::Notice;
            st.payments_due = Some(Notice { urgent: name != "payments-soon", ..Notice::example(st.today()) });
            st.payments_lit = name == "payments-lit";
            What::Island(Island::Status)
        }
        "payments" | "menu-payment" | "menu-payments" => {
            use smooth_core::payments::Payment;
            let today = st.today();
            let of = |name: &str, days, paid| Payment { name: name.into(), day: today.add(days), paid, note: String::new(), later: None };
            st.payments = vec![of("Ev Kirası", -1, true), of("Kart", 0, false), of("Sigorta", 0, true), of("Dükkan Kirası", 2, false)];
            st.payments[1].later = Some(today.add(6));
            match name {
                "menu-payment" => What::Menu(Menu::Payment("Kart".into(), today)),
                "menu-payments" => What::Menu(Menu::Payments),
                _ => What::Home,
            }
        }
        "months" => {
            st.months = true;
            What::Home
        }
        "month" => {
            st.month = true;
            st.tab = Tab::Todo;
            What::Home
        }
        "home-off" | "home-sleep" => {
            st.off = Some(smooth_core::shutdown::Plan::new(smooth_platform::util::now(), 4 * 3600 - 30, name == "home-sleep"));
            st.work = if name == "home-sleep" { Work::Sleep } else { Work::Off };
            What::Home
        }
        "home-clock" | "home-wait" | "home-stopwatch" | "home-stopwatch-wait" => {
            (st.month, st.work) = (true, if name.starts_with("home-stopwatch") { Work::Stopwatch } else { Work::Timer });
            st.timer = match name {
                "home-clock" => Some(Timer::new(5000, false)),
                "home-stopwatch" => Some(Timer { laps: vec![13_400, 31_900], ..Timer::up(Duration::from_millis(73_400)) }),
                _ => None,
            };
            What::Home
        }
        // On its way from one number to another.
        "home-turning" => {
            let l = &mut st.lengths[Work::Focus as usize];
            l.minutes.turn(6);
            l.step(0.12, false);
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "privacy" | "privacy-below" => {
            use smooth_core::traffic::Why;
            let now = smooth_platform::util::now();
            for (why, host, ago, times, answered) in
                [(Why::Weather, "api.open-meteo.com", 900, 14, true), (Why::Rates, "finans.truncgil.com", 240, 31, true), (Why::Lyrics, "lrclib.net", 60, 9, false)]
            {
                let s = st.asked_online.entry(why).or_default();
                (0..times).for_each(|_| s.sent(host, now - ago));
                if answered {
                    s.heard(host);
                }
            }
            st.cfg.bar.order.push(Island::Rates);
            (st.cfg.lyrics.on, st.cfg.lyrics.apps) = (true, vec!["spotify".into()]);
            st.now = smooth_platform::util::local_now();
            What::Settings(Page::Privacy)
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "windows" => What::Windows("Notes".into()),
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "tray-quick" | "tray-pins" | "tray-bar" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id, None) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    let main = st.main_screen();
                    st.cfg.bar.toggle_tray_pin(id, main);
                }
            }
            match name {
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github | Island::Ai));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray-quick" => What::Quick(Quick::Main),
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" | "wifi-refreshing" => {
            st.net.scanning = name == "wifi-refreshing";
            What::Quick(Quick::Wifi)
        }
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" | "weather-asked" => {
            st.weather_asked = name == "weather-asked";
            What::Weather
        }
        "bar-open" => {
            st.cfg.bar.only_open = true;
            return Some(vec![]);
        }
        "weather-clear"
        | "weather-partly"
        | "weather-cloudy"
        | "weather-rain"
        | "weather-snow"
        | "weather-storm"
        | "weather-night"
        | "weather-partly-night"
        | "weather-cloudy-night"
        | "weather-rain-night"
        | "weather-snow-night"
        | "weather-storm-night"
        | "weather-rain-little"
        | "weather-rain-lot"
        | "weather-snow-lot" => {
            use smooth_core::feeds::Sky::*;
            if let Some(w) = &mut st.weather {
                let all = [("clear", Clear), ("night", Clear), ("partly", Partly), ("cloudy", Cloudy), ("rain", Rain), ("snow", Snow), ("storm", Storm)];
                w.sky = all.into_iter().find(|s| name[8..].starts_with(s.0)).map_or(w.sky, |s| s.1);
                w.day = !name.ends_with("night");
                (w.force, w.wind) = if name.ends_with("lot") { (2, 42.0) } else { (!name.ends_with("little") as u8, w.wind) };
            }
            What::Weather
        }
        "fog" | "fog-panel" => {
            use smooth_core::feeds::Sky;
            if let Some(w) = &mut st.weather {
                w.sky = Sky::Fog;
                w.hours.iter_mut().step_by(4).for_each(|h| h.2 = Sky::Fog);
                w.days[1].3 = Sky::Fog;
            }
            if name == "fog" {
                What::Island(Island::Status)
            } else {
                What::Weather
            }
        }
        "clock" => What::Island(Island::Clock),
        // On the first three apps: a dot, a number of ours, and one that a program has painted.
        "badges" => {
            let ids: Vec<_> = st.tasks.iter().map(|t| t.id.to_lowercase()).take(3).collect();
            for (id, n) in ids.iter().zip(["", "3", "12"]) {
                st.numbers.insert(id.clone(), n.into());
            }
            // Small, as they come, with a bar that is not in the middle.
            let spot = |x: u32, y: u32| match (x as f32 - 7.5).hypot(y as f32 - 7.5) < 8.0 {
                true if (8..10).contains(&x) && (4..11).contains(&y) => [255; 4],
                true => [69, 66, 237, 255],
                false => [0; 4],
            };
            let px = Pixels { w: 16, h: 16, bgra: (0..256).flat_map(|i| spot(i % 16, i / 16)).collect() };
            let other = st.tasks.iter().skip(3).find_map(|t| t.windows.first().copied());
            st.painted_badges.extend(other.map(|w| (w, std::sync::Arc::new(px))));
            st.dress_badges();
            st.cfg.bar.order = vec![Island::Apps, Island::Pill];
            return Some(vec![]);
        }
        "status-lines" | "status-fill" | "status-full" => {
            st.cfg.bar.batteries = if name == "status-fill" { Beside::Fill } else { Beside::Lines };
            if name == "status-full" {
                st.gauges.iter_mut().for_each(|g| (g.power.percent, g.power.charging) = (90, false));
            }
            What::Island(Island::Status)
        }
        "status-ears" | "status-ears-low" | "status-screen" | "status-outlet" | "status-outlet-screen" => {
            st.cfg.bar.outputs = true;
            st.cfg.bar.batteries = Beside::Rings;
            st.sound.devices.push(os::audio::Device { id: "c".into(), name: "G27Q2 (NVIDIA High Definition Audio)".into(), headphones: false, screen: true });
            st.sound.devices[0].name = "Kulaklıklar (Arctis Nova 7 Gen 2)".into();
            let to = if name.ends_with("screen") { "c" } else { "a" };
            st.sound.device = to.into();
            if name == "status-ears-low" {
                st.sound.volume = 0.1;
            }
            st.outlet = name.starts_with("status-outlet").then(|| Outlet { to: to.into() });
            What::Island(Island::Status)
        }
        "status-rings" => {
            st.cfg.bar.batteries = Beside::Rings;
            What::Island(Island::Status)
        }
        "clock-rings" | "clock-cells" | "clock-lines" | "clock-fill" => {
            st.cfg.bar.batteries = match name {
                "clock-rings" => Beside::Rings,
                "clock-cells" => Beside::Cells,
                "clock-lines" => Beside::Lines,
                _ => Beside::Fill,
            };
            What::Island(Island::Clock)
        }
        "gpu" => What::Island(Island::Gpu),
        "timer" | "timer-laps" | "timer-widget" => {
            let mut t = Timer::up(Duration::from_millis(73_400));
            if name != "timer" {
                t.laps = vec![13_400, 31_900, 47_000, 70_200];
            }
            st.timer = Some(t);
            if name == "timer-widget" {
                What::Widget(Island::Timer)
            } else {
                What::Island(Island::Timer)
            }
        }
        "downloads" | "downloads-done" | "downloads-widget" | "downloads-clock" | "downloads-status" | "downloads-behind" | "downloads-none" | "downloads-none-status" | "downloads-none-widget" => {
            let one = |name: &str, bytes, done| Fetch {
                source: smooth_core::clients::Source::Folder,
                id: name.into(),
                title: String::new(),
                path: format!(r"C:\Downloads\{name}"),
                bytes,
                total: 0,
                speed: if done { 0 } else { 2_400_000 },
                paused: false,
                waits: false,
                placed: 0,
                to_place: 0,
                stops: false,
                still: 0,
                from: None,
                done,
                at: Instant::now(),
            };
            st.fetches = vec![one("kurulum.exe", 84_000_000, true), one("rapor-2026.pdf", 1_300_000, true)];
            if name == "downloads-done" {
                st.fetches[0].from = Some("Brave".into());
            } else {
                let torrent = Fetch { source: smooth_core::clients::Source::Qbit, total: 1_400_000_000, title: "Bir Film 2160p".into(), ..one("film", 512_000_000, false) };
                st.fetches.insert(0, one("arsiv.zip.part", 40_000_000, false));
                let game = |name: &str| Fetch { source: smooth_core::clients::Source::Steam, title: name.into(), total: 53_568_311_696, to_place: 57_796_299_355, ..one(name, 4_991_835_248, false) };
                st.fetches.insert(0, Fetch { waits: true, speed: 0, ..game("Gunfire Reborn") });
                st.fetches.insert(0, Fetch { placed: 6_012_677_737, speed: 19_900_000, ..game("007 First Light") });
                st.fetches.insert(0, Fetch { stops: true, ..torrent });
            }
            if name.starts_with("downloads-none") {
                st.fetches.clear();
                st.code = None;
            }
            if let "downloads-clock" | "downloads-status" | "downloads-behind" | "downloads-none" | "downloads-none-status" = name {
                let i = if name.ends_with("status") { Island::Status } else { Island::Clock };
                st.cfg.bar.order.retain(|o| !matches!(o, Island::Clock | Island::Status));
                st.cfg.bar.order.push(i);
                st.cfg.bar.batteries = Beside::Rings;
                st.fetch_face = name != "downloads-behind";
                What::Island(i)
            } else if name.ends_with("widget") {
                What::Widget(Island::Downloads)
            } else {
                What::Island(Island::Downloads)
            }
        }
        "ask" | "ask-clock" | "ask-status" | "ask-widget" | "ask-going-widget" | "ask-failed-widget" | "ask-reel" | "lists-reel" => {
            st.code = None;
            let i = if name == "ask-status" { Island::Status } else { Island::Clock };
            st.cfg.bar.order.retain(|o| !matches!(o, Island::Clock | Island::Status));
            st.cfg.bar.order.extend([i, Island::Ask]);
            st.cfg.bar.batteries = Beside::Off;
            (st.cfg.ask.with_clock, st.guest) = (name != "ask", Some(Island::Ask));
            match name {
                "ask" => What::Island(Island::Ask),
                "ask-reel" | "lists-reel" => {
                    st.cfg.bar.order.extend([Island::Downloads, Island::Lists]);
                    let all = st.sides(1, i);
                    let mut drum = smooth_core::drum::Drum::line(0, all.len() as i32 - 1, if name == "ask-reel" { 1 } else { 3 });
                    drum.grab();
                    st.reel = Some(Reel { of: Reels::Sides(all), drum });
                    What::Island(i)
                }
                _ if name.ends_with("widget") => {
                    st.field = Some(Field::Ask);
                    st.drafts.insert(Field::Ask, TextBox::new(if name == "ask-widget" { "" } else { "KDV dahil fiyattan KDV nasıl ayrılır?" }));
                    st.asked = match name {
                        "ask-widget" => Asked::Idle,
                        "ask-going-widget" => Asked::Going,
                        _ => Asked::Failed("Program bulunamadı, ayarlardan yerini seç"),
                    };
                    What::Widget(Island::Ask)
                }
                _ => What::Island(i),
            }
        }
        "gpu-widget" => What::Widget(Island::Gpu),
        "quick-screens" => {
            st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }, os::power::Screen { monitor: 2, level: 0.7 }];
            What::Quick(Quick::Main)
        }
        "quick-drives" => {
            let disk = |letter, label: &str| os::stats::Disk { letter, label: label.into(), free: 28 << 30, total: 64 << 30, busy: 0.0 };
            st.drives = vec![os::drives::Drive { number: 2, disks: vec![disk('E', "Tatil")] }];
            What::Quick(Quick::Main)
        }
        "rates" => What::Island(Island::Rates),
        "battery" => What::Island(Island::Battery),
        "battery-muted" => {
            st.gauges[0].muted = true;
            What::Island(Island::Battery)
        }
        "battery-kinds" => {
            use smooth_core::battery::Kind;
            for (g, k) in st.gauges.iter_mut().zip([Kind::Keyboard, Kind::Gamepad, Kind::Other]) {
                g.kind = k;
            }
            What::Island(Island::Battery)
        }
        "discord" | "discord-muted" | "discord-deaf" | "discord-usual" | "discord-two" | "discord-four" | "discord-stream" | "discord-crowd" | "discord-wide" | "discord-long" | "discord-call"
        | "discord-news" | "discord-doors" | "discord-new" | "discord-asks" | "discord-linked" | "discord-trouble" => {
            st.cfg.discord.stream = name == "discord-stream";
            talk(st, name);
            match name {
                "discord-new" | "discord-asks" | "discord-linked" | "discord-trouble" => What::Settings(Page::Discord),
                _ => What::Island(Island::Discord),
            }
        }
        "remote-settings" | "remote-paired" => {
            (st.cfg.remote.on, st.cfg.remote.recent, st.cfg.remote.lights) = (true, true, true);
            st.remote.address = Some("https://bilgisayar.local:26560".into());
            st.remote.print = smooth_core::remote::fingerprint(&std::array::from_fn(|i| i as u8 * 7));
            st.remote.paired = name == "remote-paired";
            st.remote.code = (!st.remote.paired).then(|| ("482 061".into(), "http://192.168.1.20:26561".into()));
            st.folds.insert(crate::views::settings::part(Page::Phone, "Kumanda sayfası"), true);
            What::Settings(Page::Phone)
        }
        "alerts-settings" => {
            st.cfg.alerts.sound = true;
            st.folds.insert(crate::views::settings::part(Page::Alerts, tr("Notifications")), true);
            What::Settings(Page::Alerts)
        }
        "lists"
        | "lists-clock"
        | "lists-status"
        | "lists-empty"
        | "lists-widget"
        | "lists-empty-widget"
        | "lists-draft-widget"
        | "lists-full-widget"
        | "lists-settings"
        | "lists-code-settings"
        | "lists-off-settings" => {
            use smooth_core::share::{Kept, Kind, Mate};
            let me = "a".repeat(32);
            let mut k = Kept { key: Some([0; 32]), id: me.clone(), ..Default::default() };
            let all = [("Süt", "Ayşe", false), ("Çamaşır deterjanı, büyük boy olanından ve yanında bir de yumuşatıcı", "Mehmet", false), ("Ekmek", "Ali", true), ("Yumurta", "Ali", false)];
            let more = if name == "lists-full-widget" { 9 } else { 1 };
            if !name.contains("empty") {
                for (n, (t, by, done)) in all.iter().cycle().take(all.len() * more).enumerate() {
                    let id = format!("{n:032x}");
                    k.book.add(id.clone(), Kind::Need, t, by, &me, 1000 - n as i64);
                    k.book.change(&id, &me, 2000, |x| x.done = *done);
                }
                k.book.add(format!("{:032x}", 99), Kind::Food, "Mantı", "Ayşe", &me, 1);
                k.mates = vec![Mate { id: me, name: "Ayşe".into(), at: smooth_platform::util::now() * 1000 - 120_000 }];
            }
            if name == "lists-draft-widget" {
                k.drafts = [(Kind::Need, "Domates"), (Kind::Need, "Zeytinyağı")].map(|d| (d.0, d.1.into())).into();
                k.book.things.iter_mut().for_each(|t| t.done = false);
            }
            st.cfg.share.on = !name.contains("off");
            st.code = None;
            let i = if name == "lists-status" { Island::Status } else { Island::Clock };
            st.cfg.bar.order.retain(|o| !matches!(o, Island::Clock | Island::Status));
            st.cfg.bar.order.extend([i, Island::Lists]);
            st.cfg.bar.batteries = Beside::Off;
            (st.cfg.share.with_clock, st.guest) = (!matches!(name, "lists" | "lists-empty"), Some(Island::Lists));
            st.share.code = (name == "lists-code-settings").then(|| "042817".into());
            st.share.kept = k;
            for s in ["Ortak listeler", "Bilgisayarlar"] {
                st.folds.insert(crate::views::settings::part(Page::Share, s), true);
            }
            match name {
                _ if name.ends_with("settings") => What::Settings(Page::Share),
                _ if name.ends_with("widget") => {
                    st.field = Some(Field::Share);
                    What::Widget(Island::Lists)
                }
                "lists-clock" | "lists-status" => What::Island(i),
                _ => What::Island(Island::Lists),
            }
        }
        "ask-settings" => {
            st.cfg.bar.order.push(Island::Ask);
            (st.cfg.bar.all_screens, st.displays) = (true, vec![(1, st.screen_of(1))]);
            st.folds.insert(crate::views::settings::part(Page::Home, "Soru sor"), true);
            What::Settings(Page::Home)
        }
        "outputs-settings" => {
            (st.cfg.bar.outputs, st.sound.devices[1].name) = (true, "G27Q2 (NVIDIA High Definition Audio)".into());
            for (group, open) in [("Temel", false), ("Bilgisayar", false), ("Takip", false), ("Bağlantılar", false), ("Ayrıntılar", true)] {
                st.folds.insert(crate::views::settings::part(Page::Islands, group), open);
            }
            What::Settings(Page::Islands)
        }
        "phone-settings" => {
            st.cfg.door.on = true;
            st.phone.at = Some(std::net::SocketAddrV4::new([192, 168, 1, 20].into(), smooth_core::door::PORT));
            st.phone.key = Some(smooth_core::door::key(&std::array::from_fn(|i| i as u8 * 7)));
            st.phone.last = vec![(st.now, "Sonraki", true), (st.now - 60, "Anahtar yanlış", false)];
            What::Settings(Page::Phone)
        }
        "logo-20" | "logo-50" | "logo-100" => {
            talk(st, "discord-two");
            let mut l = smooth_core::discord::Logo::new(true, None);
            l.pull(50.0);
            let up = name[5..].parse::<f32>().unwrap_or(0.0) / 100.0;
            while l.seen < 1.0 || l.up() < up {
                l.step(if l.seen < 1.0 { 0.002 } else { 0.01 });
            }
            st.logo = Some(l);
            What::Island(Island::Discord)
        }
        "lights" => What::Island(Island::Lights),
        "sky-0" | "sky-moon" | "sky-30" | "sky-60" | "sky-100" => {
            let up = name[4..].parse::<f32>().unwrap_or(99.99) / 100.0;
            let mut sky = smooth_core::night::Sky::new(up > 0.5, Some(480));
            sky.up = up;
            sky.told = (up == 1.0) as u8 as f32;
            st.sky = Some(sky);
            What::Island(Island::ShowDesktop)
        }
        "lights-35" | "lights-90" => {
            st.lamps.last.percent = name[7..].parse().ok();
            What::Island(Island::Lights)
        }
        "lights-panel" | "lights-merged" | "lights-merging" | "lights-sync" | "lights-open" | "lights-lost" | "lights-stranger" | "lights-new" | "lights-both" | "lights-tints" | "lights-govee"
        | "lights-none" | "lights-stopped" | "lights-taken" | "hue" | "hue-pairing" | "hue-paired" | "hue-merged" => {
            shine(st, name);
            match name.starts_with("hue") {
                true => What::Settings(Page::Lights),
                false => What::Widget(Island::Lights),
            }
        }
        "player-app" | "player-browser" | "pill-player" => {
            let (exe, id) = if name == "player-browser" { (r"C:\Edge\msedge.exe", "MSEdge") } else { (r"C:\Program Files\Notes\notes.exe", "Notes") };
            if let Some(a) = st.apps.iter_mut().find(|a| a.id == id) {
                a.target = exe.into();
            }
            if let Some(t) = &mut st.track {
                t.app = id.into();
            }
            st.sound.sessions.push(os::audio::Session { exe: exe.into(), volume: 0.7, muted: false, playing: true });
            if name == "pill-player" {
                (st.volume_until, st.volume_of) = (Some(Instant::now() + Duration::from_secs(60)), Some(exe.into()));
                What::Island(Island::Pill)
            } else {
                What::Music
            }
        }
        // Shuffle and repeat on the pill, and the volume in the place of the buttons.
        "pill-mixes" | "pill-mixes-pinned" | "pill-loud" | "pill-loud-web" => {
            (st.code, st.pinned, st.cfg.home.mixes) = (None, name == "pill-mixes-pinned", name.starts_with("pill-mixes"));
            if let Some(t) = &mut st.track {
                (t.shuffle, t.repeat) = (Some(true), Some(smooth_core::aeri::Repeat::Off));
                if name == "pill-loud-web" {
                    (t.app, t.can_prev, t.can_next) = ("Brave".into(), false, false);
                }
            }
            if name.starts_with("pill-loud") {
                st.volume_until = Some(Instant::now() + Duration::from_secs(60));
            }
            What::Island(Island::Pill)
        }
        "music-wordless" => {
            (st.words.search, st.cfg.lyrics.on) = (crate::state::Search::Nothing, true);
            What::Music
        }
        // What a browser plays with one of the two buttons, or none.
        "pill-web" | "pill-web-next" | "pill-greets" => {
            st.code = None;
            if let Some(t) = &mut st.track {
                (t.app, t.can_prev, t.can_next) = ("Brave".into(), false, name == "pill-web-next");
            }
            if name == "pill-greets" {
                let note = os::notify::Note {
                    app: smooth_core::APP.into(),
                    title: crate::views::bar::greeting(st),
                    body: smooth_core::i18n::long_date(st.today()),
                    aumid: String::new(),
                    ..st.notes.first()?.clone()
                };
                st.toast = Some(Toast { note: os::notify::Note { face: None, ..note }, until: Instant::now() + Duration::from_secs(60), to: To::Nobody });
            }
            What::Island(Island::Pill)
        }
        // Below the pinned panel: always as wide, whatever plays.
        "pill-pinned" | "pill-pinned-web" | "pill-pinned-idle" => {
            (st.code, st.pinned) = (None, true);
            if name == "pill-pinned-idle" {
                st.track = None;
            } else if let (Some(t), true) = (&mut st.track, name == "pill-pinned-web") {
                (t.app, t.can_prev, t.can_next) = ("Brave".into(), false, false);
            }
            What::Island(Island::Pill)
        }
        "web-50" | "web-100" => {
            st.code = None;
            let win = st.wins.iter().find(|w| st.owner.contains_key(&w.hwnd)).map(|w| w.hwnd);
            if let (Some(w), Some(t)) = (win.and_then(|h| st.wins.iter_mut().find(|w| w.hwnd == h)), &mut st.track) {
                (w.aumid, t.app) = ("Brave".into(), "Brave".into());
            }
            let mut l = smooth_core::discord::Logo::new(true, None);
            l.pull(50.0);
            while l.seen < 1.0 || l.up() < if name == "web-50" { 0.5 } else { 1.0 } {
                l.step(0.01);
            }
            (st.logo, st.logo_web) = (Some(l), true);
            What::Island(Island::Pill)
        }
        "pill-hushed" | "pill-hushing" => {
            st.code = None;
            (st.hushed, st.hush_seen) = (true, if name == "pill-hushed" { 1.0 } else { 0.5 });
            What::Island(Island::Pill)
        }
        "pill-reel" | "pill-reel-end" | "status-reel" | "downloads-reel" => {
            use smooth_core::drum::Drum;
            let (of, count, island) = match name {
                "status-reel" => {
                    (st.cfg.bar.outputs, st.code) = (true, None);
                    st.sound.devices.push(os::audio::Device { id: "c".into(), name: "G27Q2 (NVIDIA High Definition Audio)".into(), headphones: false, screen: true });
                    (Reels::Outlets(st.outlets().map(|d| d.id.clone()).collect()), 3, Island::Status)
                }
                "downloads-reel" => {
                    pick(st, "downloads");
                    (Reels::Fetches(st.fetched().map(|f| f.key()).collect()), 5, Island::Downloads)
                }
                _ => {
                    aeri(st, false);
                    (Reels::Songs, 1, Island::Pill)
                }
            };
            let mut drum = if of == Reels::Songs { Drum::line(-1, st.around().1 as i32, 1) } else { Drum::line(0, count - 1, 1) };
            drum.grab();
            drum.pull(if name.ends_with("end") { 99.0 } else { 0.3 }, 1.0);
            if island != Island::Pill {
                drum.end(1.0);
                drum.step(0.0, true);
            }
            st.reel = Some(Reel { of, drum });
            What::Island(island)
        }
        "aeri" | "aeri-liked" | "pill-aeri" => {
            aeri(st, name == "aeri-liked");
            if name == "pill-aeri" {
                (st.volume_until, st.volume_of) = (Some(Instant::now() + Duration::from_secs(60)), Some(smooth_core::song::AERI.into()));
                What::Island(Island::Pill)
            } else {
                What::Music
            }
        }
        "aeri-queue" | "aeri-carried" | "aeri-lists" | "aeri-find" | "aeri-again" | "aeri-lyrics" | "music-pinned" | "music-pinned-bare" => {
            sing(st, name);
            st.pinned = name.starts_with("music-pinned");
            aeri(st, true);
            // The same height with nothing to show in it.
            if name == "music-pinned-bare" {
                (st.aeri, st.words.search) = (None, Search::Nothing);
            }
            st.on_lists = name == "aeri-lists";
            if name == "aeri-again" {
                st.finding = true;
                let songs = st.aeri_says().map(|a| a.next[..3].to_vec()).unwrap_or_default();
                st.again = [false, true].map(|forgotten| smooth_core::again::Shelf { forgotten, songs: songs.clone() }).into();
            }
            if name == "aeri-find" {
                st.finding = true;
                st.drafts.insert(Field::Find, TextBox::new("gece"));
                let all = st.aeri_says().map(|a| a.next.clone()).unwrap_or_default();
                st.added = all.get(1).map(|n| n.id.clone()).into_iter().collect();
                st.hits = Some(("gece".into(), Hits::Songs(all)));
            }
            let l = |id: &str, title: &str, song: &str| smooth_core::playlist::List { id: id.into(), title: title.into(), song: song.into(), ..Default::default() };
            st.lists = Some(vec![l("LM", "Liked Music", ""), l("PLabcdefgh", "Yol şarkıları", "abcdefghijk"), l("PLabcdefgi", "Gece", "abcdefghijk"), l("PLabcdefgj", "Gizli liste", "")]);
            st.queue = name == "aeri-queue" || name == "aeri-carried";
            if name == "aeri-carried" {
                let mut l = smooth_core::queue::Lift::new(3, st.aeri_says()?.next.len(), crate::views::home::SONG, 140.0);
                l.follow(70.0);
                l.step(0.0, true);
                st.lifted = Some(l);
            }
            What::Music
        }
        "lyrics" | "lyrics-read" | "lyrics-start" | "lyrics-plain" | "lyrics-none" | "lyrics-pill" | "lyrics-pill-short" | "lyrics-pill-long" | "lyrics-pill-aeri" | "lyrics-settings" => {
            sing(st, name);
            if name == "lyrics-pill-aeri" {
                aeri(st, true);
            }
            match name {
                "lyrics-pill" | "lyrics-pill-short" | "lyrics-pill-long" | "lyrics-pill-aeri" => What::Island(Island::Pill),
                "lyrics-settings" => What::Settings(Page::Music),
                _ => What::Music,
            }
        }
        "menu" => What::Menu(Menu::App("Notes".into())),
        // With what the app has put there itself, and a line of the user.
        "menu-lines" => {
            use smooth_core::jumplist::{Entry, Section};
            let exe = r"C:\Windows\System32\shell32.dll";
            let e = |title: &str, i| Entry { title: title.into(), target: exe.into(), icon: (exe.into(), i), ..Default::default() };
            let l = |title: &str, args: &str| Entry { args: args.into(), ..e(title, 0) };
            let s = |title: &str, entries| Section { title: title.into(), entries };
            st.lines = (
                vec![
                    s(
                        "Görevler",
                        vec![
                            e("Yeni not", 1),
                            e("Yeni pencere", 2),
                            l("Mağaza", "steam://store"),
                            l("Kütüphane", "steam://open/games"),
                            l("Topluluk", "steam://url/CommunityHome"),
                            l("Arkadaşlar", "steam://open/friends"),
                            l("VR", "steam://startsteamvr"),
                            l("Komut İstemi", "-p {0caa0dad-35be-5f56-a8ff-afceeeaa6101}"),
                            l("Bulut", "-p {b453ae62-4e3d-5e58-b989-0a998ec441b8}"),
                        ],
                    ),
                    s("Sık kullanılanlar", vec![e("Alışveriş", 3), e("Çok uzun bir başlık, menünün enine sığmadığı için sonu kesilen", 4)]),
                ],
                vec![e("Gizli pencere", 0)],
            );
            What::Menu(Menu::App("Notes".into()))
        }
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-person" | "menu-hushed" | "menu-people" => {
            talk(st, "discord-four");
            let room = st.voice.room.as_mut()?;
            room.rest = room.people.split_off(2);
            let who = room.rest[(name == "menu-person") as usize].who.clone()?;
            What::Menu(if name == "menu-people" { Menu::People } else { Menu::Person(who) })
        }
        "menu-stream" => {
            st.cfg.discord.stream = true;
            talk(st, "discord-stream");
            What::Menu(Menu::Voice)
        }
        "menu-voice" => What::Menu(Menu::Voice),
        "menu-battery" => What::Menu(Menu::Island(smooth_core::config::Island::Battery)),
        "menu-off" => {
            st.put_off = vec![1];
            What::Menu(Menu::Island(smooth_core::config::Island::Clock))
        }
        "menu-rates" => What::Menu(Menu::Island(smooth_core::config::Island::Rates)),
        "rates-asked" | "rates-failed" => {
            (st.rates_asked, st.rates_failed) = (name == "rates-asked", name == "rates-failed");
            What::Widget(Island::Rates)
        }
        "rates-tcmb" | "rates-tcmb-bar" | "rates-altinkaynak" => {
            use smooth_core::rates::{Kind, Source};
            let bank = name != "rates-altinkaynak";
            st.cfg.rates = smooth_core::config::RatesCfg { source: if bank { Source::Tcmb } else { Source::Altinkaynak }, shows: Kind::CashSells };
            if let Some(r) = &mut st.rates {
                for p in [&mut r.dollar, &mut r.euro].into_iter().chain(&mut r.gram) {
                    (p.today, p.cash_buys, p.cash_sells) = (0.0, Some(p.sells * 0.994), Some(p.sells * 1.002));
                }
                if bank {
                    (r.gram, r.stamp) = (None, "2026-05-14".into());
                }
                let mut b = r.clone();
                b.stamp = if bank { "2026-05-13" } else { "2026-05-13 17:58" }.into();
                b.dollar.cash_sells = b.dollar.cash_sells.map(|p| p * 0.997);
                b.euro.cash_sells = b.euro.cash_sells.map(|p| p * 1.002);
                b.dollar.sells *= 0.997;
                b.euro.sells *= 1.002;
                r.base = Some(Box::new(b));
            }
            if name == "rates-tcmb-bar" {
                What::Island(Island::Rates)
            } else {
                What::Widget(Island::Rates)
            }
        }
        "rates-none" => {
            (st.rates, st.rates_failed) = (None, true);
            What::Widget(Island::Rates)
        }
        "menu-song" => {
            aeri(st, true);
            let n = st.aeri_says()?.next.get(3)?.clone();
            What::Menu(Menu::Song(n.index, n.id))
        }
        "menu-playing" => What::Menu(Menu::Playing),
        "menu-language" => What::Menu(Menu::Language),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        // The settings of the bar with more than one screen, and what those say of themselves.
        "screens" | "number" => {
            use smooth_core::config::{Screen, Seated};
            (st.main, st.displays) = (1, vec![(2, Screen { key: "ASUS VG249Q1A", number: 2, main: false }), (1, Screen { key: "G27Q2", number: 1, main: true })]);
            st.cfg.bar.put(st.main_screen(), Island::Status, Seated::Right);
            if name == "number" {
                What::Number(1)
            } else {
                What::Settings(Page::Islands)
            }
        }
        n if n.starts_with("diary") => {
            diaries(st, n.strip_prefix("diary").unwrap_or(""));
            What::Diary
        }
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("looking", words)) => {
                st.drafts.insert(Field::Settings, TextBox::new(words));
                st.field = Some(Field::Settings);
                What::Settings(Page::General)
            }
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                st.cfg.alerts.with_clock = false;
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true, laps: vec![] }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

fn talk(st: &mut State, how: &str) {
    use smooth_core::discord::{Face, Move, Off, Room, Status, Who, Why};
    let v = &mut st.voice;
    let long = how == "discord-long";
    v.room = Some(Room {
        door: None,
        server: (how != "discord-call").then(|| {
            if matches!(how, "discord-usual" | "discord-wide") {
                "Kahve Molası Sunucu".into()
            } else if long {
                "Perşembe Akşamı Oyun ve Sohbet Topluluğu".into()
            } else {
                "Oyun Gecesi".into()
            }
        }),
        channel: if matches!(how, "discord-usual" | "discord-wide") {
            "Gece Sohbet Odası 24".into()
        } else if long {
            "Uzun adlı genel sohbet kanalı 🎮".into()
        } else {
            "Genel".into()
        },
        muted: matches!(how, "discord-muted" | "discord-long" | "discord-deaf"),
        deaf: how == "discord-deaf",
        silenced: false,
        stream: if how == "discord-stream" { smooth_core::discord::Stream::On } else { Default::default() },
        rest: vec![],
        people: match how {
            "discord-two" => vec![("Sen", false), ("Ali", true)],
            "discord-four" | "discord-crowd" | "discord-stream" => vec![("Sen", false), ("Veli -", false), ("Ayşe =", false), ("Can", true)],
            "discord-wide" => vec![("Karanlık Şövalye 34", true), ("Uykucu Kaplumbağa -", false), ("Mehmet Can Yılmaz 1", false), ("xX_GeceKuşu_06_Xx", true)],
            _ => vec![],
        }
        .into_iter()
        .map(|(n, speaks)| {
            let off = match n.chars().last() {
                Some('-') => Off::Mic,
                Some('=') => Off::Ears,
                _ => Off::Nothing,
            };
            Face {
                name: n.trim_end_matches([' ', '-', '=']).into(),
                speaks,
                off,
                link: None,
                who: Who::new(&(20_000_000_000_000_000u64 + n.len() as u64).to_string()).filter(|_| n != "Sen"),
                volume: if n == "Can" { 140 } else { 100 },
                hushed: n.starts_with("Ayşe"),
            }
        })
        .collect(),
        more: if how == "discord-crowd" { 3 } else { 0 },
        link: None,
    });
    if how == "discord-news" {
        for n in ["Ali", "Veli", "Ayşe"] {
            v.notes.push(Move::Came, n, Instant::now(), Duration::from_secs(60));
        }
    }
    if matches!(how, "discord-doors" | "discord-linked") {
        let named = |(i, n): (u64, &str)| smooth_core::discord::Door::new(&(20_000_000_000_000_000 + i).to_string(), n);
        let all: Vec<_> = [(1, "Şömine"), (2, "Oyun"), (3, "Müzik"), (4, "Sessiz oda")].into_iter().filter_map(named).collect();
        st.cfg.discord.rooms.clone_from(&all);
        v.inside = vec![(all[0].clone(), vec!["Ali".into(), "Veli".into()]), (all[3].clone(), vec!["Can".into()])];
        (v.room, v.doors) = (None, all);
    }
    st.cfg.discord.client_id = if how == "discord-new" { "".into() } else { "192741864418312192".into() };
    v.saved = how == "discord-linked";
    v.status = match how {
        "discord-asks" => Some(Status::Asking),
        "discord-linked" | "discord-doors" => Some(Status::Linked),
        "discord-trouble" => Some(Status::Trouble(Why::Denied)),
        _ => None,
    };
}
/// A home with five lights, or what is said without them.
fn shine(st: &mut State, how: &str) {
    use smooth_core::hue::{Group, Home, Light};
    let (can, warm) = (smooth_core::tint::Can { white: true, color: true }, smooth_core::tint::Tint::White(2700));
    let light = |name: &str, on, level, there| Light { id: name.into(), name: name.into(), on, level, there, can: if level.is_some() { can } else { Default::default() }, tint: Some(warm) };
    let group = |name: &str, zone, on, level, lights: &[&Light]| Group {
        id: name.into(),
        name: name.into(),
        zone,
        on,
        level,
        lights: lights.iter().map(|l| (*l).clone()).collect(),
        can: if level.is_some() { can } else { Default::default() },
        tint: Some(warm),
    };
    let [a, b, c, d, e] = [
        light("Abajur", true, Some(0.4), true),
        light("Kitaplığın arkasındaki uzun ışık şeridi", true, Some(0.7), false),
        light("Tavan", true, Some(0.8), true),
        light("Priz", true, None, true),
        light("Tezgâh", false, Some(0.6), true),
    ];
    st.cfg.hue.address = "192.168.1.20".into();
    st.lamps.paired = !matches!(how, "lights-new" | "lights-govee" | "lights-none" | "lights-stopped" | "lights-taken" | "hue" | "hue-pairing");
    st.lamps.pairing = how == "hue-pairing";
    match how {
        "lights-stranger" => st.lamps.trouble = Some(os::hue::Trouble::Stranger),
        "lights-new" | "lights-govee" | "lights-none" | "lights-stopped" | "lights-taken" => {}
        _ => {
            st.lamps.home = Some(Home {
                groups: vec![group("Mutfak", false, true, None, &[&d, &e]), group("Salon", false, true, Some(0.6), &[&a, &b, &c]), group("Okuma köşesi", true, false, Some(0.4), &[&e])],
            })
        }
    }
    if how == "lights-lost" {
        st.lamps.trouble = Some(os::hue::Trouble::Silent);
    }
    if how == "lights-tints" {
        st.lamps.tints = Some(smooth_core::hue::Target::Group(smooth_core::hue::ALL.into()));
    }
    if matches!(how, "lights-both" | "lights-merged" | "lights-merging" | "lights-sync" | "hue-merged" | "lights-tints" | "lights-govee" | "lights-none" | "lights-stopped" | "lights-taken") {
        st.cfg.govee.on = true;
        st.lamps.govee_taken = how == "lights-taken";
        let mut both = [group("H6076", false, true, Some(0.55), &[]), group("H619A", false, false, Some(1.0), &[])].to_vec();
        both[1].tint = Some(smooth_core::tint::Tint::Color([170, 0, 255]));
        both.retain(|_| !matches!(how, "lights-none" | "lights-stopped"));
        st.lamps.govee_stopped = how == "lights-stopped";
        st.lamps.govee = (how != "lights-taken").then_some(Home { groups: both });
    }
    if matches!(how, "lights-merged" | "hue-merged") {
        st.folds.insert(crate::views::settings::part(Page::Lights, "Ekranla senkron"), true);
        (st.cfg.govee.bars, st.cfg.govee.stages) = (smooth_core::config::Bars::Sides, smooth_core::config::Stages::Five);
        let of = ["Abajur", "Kitaplığın arkasındaki uzun ışık şeridi", "Tavan", "H6076"].map(String::from).to_vec();
        st.cfg.lights.merge(smooth_core::hue::Merged { name: "Çalışma odası".into(), of, whole: vec!["H6076".into()], ..Default::default() });
        st.lamps.open = Some("merged-1".into());
    }
    if how == "lights-sync" {
        st.lamps.sync = Some(vec![smooth_core::hue::ALL.into()]);
        st.lamps.open = Some("Salon".into());
    }
    if how == "lights-merging" {
        st.lamps.merging = Some((String::new(), vec!["Abajur".into(), "H6076".into()]));
        st.drafts.insert(Field::LightName, TextBox::new("Çalışma odası"));
    }
    if how == "lights-open" {
        st.lamps.open = Some("Salon".into());
    }
}

/// Aeri plays the song.
fn aeri(st: &mut State, liked: bool) {
    st.cfg.home.aeri = true;
    if let Some(t) = &mut st.track {
        t.app = "ytm-rs.exe".into();
        let songs = [
            ("Paper Boats", "Harbour Lane", 201),
            ("Kuzey Işıkları", "Sessiz Saatler", 184),
            ("Slow Morning", "The Quiet Hours", 245),
            ("A Rather Long Name for a Song That Does Not Fit Beside Its Length", "Somebody", 0),
        ];
        let next = (3..15).map(|index| {
            let (title, artist, seconds) = songs[index % 4];
            smooth_core::aeri::Next { index, id: format!("song{index}"), title: title.into(), artist: artist.into(), seconds, cover: String::new() }
        });
        let next = next.collect();
        st.aeri = Some(smooth_core::aeri::Snapshot {
            id: None,
            title: t.title.clone(),
            artist: t.artist.clone(),
            liked: Some(liked),
            volume: Some(0.62),
            shuffle: Some(liked),
            repeat: Some(smooth_core::aeri::Repeat::All),
            own: None,
            next,
        });
    }
}

/// Words for the song that is playing, made up like the song.
fn sing(st: &mut State, how: &str) {
    use smooth_core::lyrics::{lrc, Lyrics};
    const WORDS: &str = "[01:10.00]Şehrin ışıkları sönüyor\n[01:16.00]\n[01:20.50]Kuzeyden bir ışık geliyor, sessizce dolaşıyor evlerin üstünde, kimse uyanmadan\n[01:27.00]Ve biz hâlâ uyumadık\n[01:31.00]Sabaha kadar\n[01:36.00]Şarkı söyleriz";
    st.cfg.lyrics.on = true;
    st.code = None;
    st.words.song = vec![smooth_core::song::Song { title: "Northern Lights".into(), artist: "The Quiet Hours".into(), seconds: 214 }];
    let mut l = Lyrics::synced(lrc(WORDS), "LRCLIB").unwrap_or_default();
    match how {
        "lyrics-none" => return st.words.search = Search::Nothing,
        "lyrics-plain" => {
            l = Lyrics::plain(&[1, 2, 3, 4, 5, 6, 7].map(|n| format!("Zamanı olmayan satır {n}")).join("\n"), "Unison").unwrap_or_default();
            (l.by, l.link) = ("omnyx".into(), "https://unison.betterlyrics.org".into());
        }
        "aeri-lyrics" => {
            let more: String = (0..8)
                .map(|i| {
                    format!("\n[{:02}:{:02}.00]Gece uzun, yol kısa\n[{:02}:{:02}.00]Bir tek biz kaldık bu şehirde", 1 + (40 + i * 8) / 60, (40 + i * 8) % 60, 1 + (44 + i * 8) / 60, (44 + i * 8) % 60)
                })
                .collect();
            l = Lyrics::synced(lrc(&format!("{WORDS}{more}")), "Aeri").unwrap_or_default();
            st.words.late = -200;
        }
        "lyrics-read" => {
            for (i, t) in ["За мною гори, яке там горе", "Она хорошо говорит, любовь моя", "Στην αγκαλιά σου μπορώ να ζω", "사랑해요 너를 좋아해"].into_iter().enumerate()
            {
                l.lines[i].text = t.into();
            }
            smooth_core::roman::read(&mut l);
            st.words.late = -5;
        }
        "lyrics-start" => st.words.late = 150,
        "lyrics" => st.words.late = -5,
        "lyrics-pill-short" => st.words.late = -90,
        "lyrics-pill-long" => l.lines[2].text += ", ve hiç kimse sabaha kadar bu ışığın nereden geldiğini sormuyor",
        _ => {}
    }
    st.words.search = Search::Found(l);
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => {
                st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false, laps: vec![] }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t })
            }
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                for (k, i) in &icons {
                    st.icons.borrow_mut().insert(k.clone(), i.clone());
                }
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.as_ref().map(|(r, c)| serde_json::json!({ "at": four(*r), "colours": c.iter().map(|c| hex(*c)).collect::<Vec<_>>() })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

/// A shelf with a few books, or one of them.
fn diaries(st: &mut State, what: &str) {
    use crate::diary::{Room, Step, Tool};
    use smooth_core::diary::*;
    st.cfg.general.name = "Deniz".into();
    let d = &mut st.desk;
    if what == "-empty" {
        return;
    }
    let book = |id, title: &str, color, lock, sealed, memories| Cover { id, title: title.into(), color, lock, sealed, memories, last: "2026-05-12".into(), ..Default::default() };
    d.shelf.books = vec![
        book(1, "Günlüğüm", 8, Lock::Heart, true, 4),
        book(2, "Yaz tatili", 5, Lock::Buckle, false, 12),
        book(3, "Rüya defteri", 7, Lock::Star, true, 3),
        book(4, "Fikirler", 1, Lock::None, false, 0),
        book(5, "Okul", 4, Lock::Digits, true, 1),
        book(6, "Uzun isimli bir günlük denemesi", 9, Lock::Padlock, false, 1),
        book(7, "Kırmızı", 0, Lock::Round, true, 1),
    ];
    let today = Date::of(st.now);
    if what != "-ask" {
        d.shelf.moods.insert(today.key(), 1);
    }
    d.id = 1;
    d.draft = d.shelf.books[0].clone();
    st.drafts.insert(Field::DiaryTitle, TextBox::new("Günlüğüm"));
    let old = |back: i64, text: &str, mood| Leaf {
        day: today.add(-back).key(),
        mood: Some(mood),
        text: text.into(),
        font: 0,
        ink: 1,
        size: 1,
        touched: st.now - back * 86400,
        kept: st.now - back * 86400 - 3000 * back,
        ..Default::default()
    };
    match what {
        "-new" => (d.room, d.draft) = (Room::Edit, Cover { color: 10, lock: Lock::Star, ..Default::default() }),
        "-edit" => d.room = Room::Edit,
        "-vault" => d.room = Room::Vault(Step::Enter),
        "-wrong" => (d.room, d.said, d.bad) = (Room::Vault(Step::Enter), "Şifre yanlış".into(), true),
        "-choose" => d.room = Room::Vault(Step::Choose),
        "-question" => d.room = Room::Vault(Step::Question),
        "-forgot" => (d.room, d.asked) = (Room::Vault(Step::Answer), QUESTIONS[0].into()),
        "-first" | "-open" | "-stickers" | "-memories" => {
            (d.room, d.open) = (Room::Open, true);
            d.book.leaves = vec![
                old(40, "Bugün yeni bir deftere başladım.\n\nSahilde uzun uzun yürüdük, akşam da çay içtik. Çok güzel bir gündü!", 0),
                old(3, "Sabah erkenden kalktım. Şarkı dinleyerek kahvaltı hazırladım, sonra kitabımın son bölümünü okudum.\n\nÖğleden sonra yağmur yağdı.", 3),
                Leaf { font: 3, ink: 9, size: 2, ..old(1, "Süslü yazıyla bir sayfa: ğüşıöç İĞÜŞÖÇ.\n\nYarın erken kalkılacak.", 2) },
            ];
            d.book.leaves[1].stickers = vec![Sticker { kind: 0, x: 850, y: 420, size: 44 }, Sticker { kind: 28, x: 220, y: 700, size: 70 }];
            d.spread = (what != "-first") as usize;
            d.leaf = if what == "-first" { 0 } else { 1 };
            d.tool = match what {
                "-stickers" => Tool::Stickers,
                "-memories" => Tool::Memories,
                _ => Tool::Letters,
            };
            if what == "-stickers" {
                d.picked = Some((1, 1));
            }
            if what == "-open" {
                let mut t = TextBox::page(&d.book.leaves[1].text);
                t.place(30, false);
                t.place(120, true);
                st.drafts.insert(Field::Leaf(1), t);
                st.field = Some(Field::Leaf(1));
            }
        }
        _ => {}
    }
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("Smooth updates itself: the pill tells when there is a new version, one click brings it."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

fn glass(p: &mut Painter, st: &State, r: Rect, radius: f32) {
    for i in (1..=14).rev() {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(if st.pal.dark { 0.018 } else { 0.007 }));
    }
    p.fill_gradient(r, radius, &[(0.0, st.pal.tint.0), (1.0, st.pal.tint.1)], false);
    p.stroke(r, radius, 1.0, st.pal.rim);
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        if *w == What::Weather {
            if let Some(a) = st.weather.as_ref().map(|w| w.scene(0)) {
                views::air::picture(ui.p, a, st.pal.dark);
            }
        }
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, &s.draw, s.r);
        }
        for (s, b) in out.sprites.iter().filter_map(|s| Some((s, s.badge.as_ref()?))) {
            let at = b.place(s.r);
            p.inner(at, |p| b.draw(p, p.area(), &st.pal));
        }
        if let Some((r, c)) = &out.wave {
            for (i, h) in [0.45, 0.8, 0.6, 1.0, 0.7, 0.5, 0.3].iter().enumerate() {
                let h = r.h * h;
                p.fill(rect(r.x + i as f32 * 4.0, r.cy() - h / 2.0, 2.0, h), 1.0, c[i % c.len()]);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        for v in out.verse.iter().chain(&out.said) {
            v.rows.iter().for_each(|(r, t)| p.text(t, *r, v.style));
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            // Where it would have gone by itself, and its bar.
            let mut at = 0.0;
            if out.bar && h > r.h {
                p.inner(rect(r.x, r.y - 1e5, r.w, h), |p| {
                    let mut ui = Ui::new(p, st, ctx);
                    views::body(&mut ui, w);
                    at = ui.out.follow.map_or(0.0, |f| f.cy() - r.h * 0.5).clamp(0.0, h - r.h);
                });
                let t = bar_track(r);
                let k = t.h * r.h / h;
                p.fill(rect(t.x, t.y + (t.h - k) * at / (h - r.h), t.w, k), 3.0, st.pal.dim);
            }
            p.clip(r);
            p.inner(rect(r.x, r.y - at, r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                for v in o.verse.iter().chain(&o.said) {
                    v.rows.iter().for_each(|(r, t)| p.text(t, *r, v.style));
                }
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
/// The lights of what can be pressed. One that holds others, like a whole island, is left out.
fn lit(p: &mut Painter, st: &State, r: Rect, out: &Out) {
    let holds = |a: Rect, b: Rect| a.x <= b.x && a.y <= b.y && a.right() >= b.right() && a.bottom() >= b.bottom();
    let all: Vec<_> = out.spots.iter().enumerate().filter(|(i, s)| !out.spots.iter().enumerate().any(|(k, o)| k != *i && holds(s.r, o.r))).map(|(_, s)| s).collect();
    p.inner(r, |p| {
        for (i, s) in all.iter().enumerate() {
            p.fill(s.r, s.glow.unwrap_or(0.0), st.pal.glow);
            p.stroke(s.r, s.glow.unwrap_or(0.0), 0.5, st.pal.warn);
            if s.r.x < 0.0 || s.r.y < 0.0 || s.r.right() > r.w || s.r.bottom() > r.h {
                eprintln!("over the edge: {}", s.label);
            }
            for o in all[i + 1..].iter().filter(|o| s.r.x.max(o.r.x) + 0.1 < s.r.right().min(o.r.right()) && s.r.y.max(o.r.y) + 0.1 < s.r.bottom().min(o.r.bottom())) {
                eprintln!("on each other: {} / {}", s.label, o.label);
            }
        }
    });
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32, spots: bool) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    let (w, h) = match list.first() {
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                for (i, r) in all {
                    let r = r.offset(0.0, h - ctx.h);
                    let what = What::Island(i);
                    glass(p, st, r, views::radius(&what, r.h));
                    let out = view(p, st, ctx, &what, r);
                    if spots {
                        lit(p, st, r, &out);
                    }
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, st, r, views::radius(x, r.h));
                let out = view(p, st, ctx, x, r);
                if spots {
                    lit(p, st, r, &out);
                }
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Disk, Island::ShowDesktop];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, language: "en", accent: None });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::colors(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        shuffle: Some(true),
        repeat: Some(smooth_core::aeri::Repeat::All),
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h, screen: name.contains("(NVIDIA") };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery, ..Default::default() };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        scanning: false,
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
    };
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats = os::stats::Stats {
        cpu: 0.41,
        mem_used: 27 * GB,
        mem_total: 32 * GB,
        disks: vec![disk('C', "", 296, 953, 0.23), disk('D', "Games", 120, 1862, 0.04)],
        down: 1.4e6,
        up: 9.2e4,
        gpus: vec![os::gpu::Gpu { id: 1, name: "NVIDIA GeForce RTX 4070".into(), load: 0.37, used: 5 * GB, total: 12 * GB, celsius: Some(54.0) }],
    };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        click: None,
        source: None,
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        force: 1,
        suns: vec![],
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0, (7..18).contains(&((16 + i) % 24)))).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { t3: Some(2), claude: true, ..Default::default() };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    let gauge = |name: &str, kind, percent, exact, charging| {
        let power = smooth_core::battery::Power { percent, exact, charging };
        smooth_core::battery::Gauge { id: name.into(), name: name.into(), kind, power, muted: false }
    };
    use smooth_core::battery::Kind as Device;
    st.gauges = vec![gauge("Headphones", Device::Headset, 64, true, true), gauge("Mouse", Device::Mouse, 38, false, false), gauge("Phone", Device::Phone, 12, true, false)];
    let price = |sells: f64, today| smooth_core::rates::Price { buys: Some(sells * 0.995), sells, today, ..Default::default() };
    st.rates = Some(smooth_core::rates::Rates { dollar: price(51.62, 0.08), euro: price(55.3, -0.2), gram: Some(price(6018.3, -0.4)), stamp: "2026-05-14 16:26:01".into(), base: None });
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}
