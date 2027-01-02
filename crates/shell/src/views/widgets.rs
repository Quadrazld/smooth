//! The panels that open above the smaller islands.
use super::bar::*;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Count, Island, Seat};
use smooth_core::date::{Date, DAY};
use smooth_core::i18n::{capital, plural, span, tr, weekday, weekday_short};
use smooth_core::rates::{lira, percent as change};
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::wins::Win;

const PAD: f32 = 18.0;
const TOP: usize = 6;
/// So many laps of a stopwatch are listed.
const LAPS: usize = 10;
const TRANSPORT: f32 = 44.0;
/// A download in the list.
const ENTRY: f32 = 50.0;
/// So much more for how far it is put in place.
const PLACED: f32 = 18.0;
/// Those that come from the same place are on one card: its name above them, and how many more there are below.
const GROUP: f32 = 44.0;
const MORE: f32 = 26.0;
const APART: f32 = 8.0;
/// So many of a group are listed.
const LISTED: usize = 5;
fn line_height(x: &Fetch) -> f32 {
    ENTRY + if x.to_place > 0 && !x.done && !x.waits { PLACED } else { 0.0 }
}
/// With so many of its downloads.
fn group_height(all: &[&Fetch], shown: usize) -> f32 {
    GROUP + all.iter().take(shown).map(|x| line_height(x)).sum::<f32>() + if shown > 0 { 6.0 } else { 0.0 } + if shown > 0 && shown < all.len() { MORE } else { 0.0 }
}
fn group_key(source: smooth_core::clients::Source, from: Option<&str>) -> String {
    format!("{source:?}/{}", from.unwrap_or_default())
}
fn group_shown(st: &State, g: &(smooth_core::clients::Source, Option<String>, Vec<&Fetch>)) -> usize {
    let key = group_key(g.0, g.1.as_deref());
    if st.fetch_shut.contains(&key) && !folding(st, &key) {
        0
    } else {
        g.2.len().min(LISTED)
    }
}
fn folding(st: &State, key: &str) -> bool {
    st.fetch_folds.as_ref().is_some_and(|f| f.0 == key)
}
/// How much of a group's height there is, while it folds away.
fn group_now(st: &State, g: &(smooth_core::clients::Source, Option<String>, Vec<&Fetch>), whole: f32) -> f32 {
    match &st.fetch_folds {
        Some((key, left)) if *key == group_key(g.0, g.1.as_deref()) => GROUP + (whole - GROUP) * left.value(std::time::Instant::now()).clamp(0.0, 1.0),
        _ => whole,
    }
}
fn downloads_height(st: &State) -> f32 {
    if st.fetched().next().is_none() {
        return 110.0;
    }
    st.fetch_groups().iter().map(|g| group_now(st, g, group_height(&g.2, group_shown(st, g))) + APART).sum::<f32>() - APART
}
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    let (w, h) = wanted(st, ctx, w, max);
    // Whatever there is to list, it stays on the screen.
    (w, h.min(max))
}
/// Narrower than this it would have to leave something out.
pub fn least(w: &What) -> f32 {
    match w {
        What::Weather => 360.0,
        What::Widget(Island::Timer) => 260.0,
        What::Widget(Island::Ask | Island::Lists) => 340.0,
        What::Widget(Island::Downloads | Island::Memory | Island::Cpu | Island::Gpu | Island::Network) => 300.0,
        What::Widget(Island::ScreenTime) => 320.0,
        _ => f32::MAX,
    }
}
fn wanted(st: &State, ctx: Ctx, w: &What, max: f32) -> (f32, f32) {
    match w {
        What::Weather => (400.0, 388.0),
        What::Windows(id) => {
            let n = st.windows_on(id, ctx.monitor).len().max(1);
            let cols = n.min(4) as f32;
            let keys = if preview_player(st, id).is_some() { TRANSPORT } else { 0.0 };
            (cols * 236.0 + 20.0, (n.div_ceil(4) as f32 * 176.0 + 20.0 + keys).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory | Island::Cpu => (340.0, PAD * 2.0 + 30.0 + 92.0 + 34.0 + TOP as f32 * 38.0),
            Island::Timer => (
                300.0,
                PAD * 2.0 + 30.0 + 56.0 + 36.0 + st.timer.as_ref().map_or(0, |t| t.laps.len().min(LAPS)) as f32 * 28.0 + if st.timer.as_ref().is_some_and(|t| !t.laps.is_empty()) { 10.0 } else { 0.0 },
            ),
            Island::Ask => (400.0, PAD * 2.0 + 30.0 + 38.0 + 30.0 + 34.0),
            Island::Lists => (400.0, super::share::height(st).min(max)),
            Island::Downloads => (400.0, (PAD * 2.0 + 30.0 + downloads_height(st)).min(max)),
            Island::Gpu => (340.0, PAD * 2.0 + 30.0 + 92.0 + 80.0 + st.stats.gpus.len().saturating_sub(1) as f32 * 26.0),
            Island::Network => (340.0, PAD * 2.0 + 30.0 + 150.0 + 66.0),
            Island::Disk => (330.0, PAD * 2.0 + 34.0 + st.stats.disks.len().max(1) as f32 * 72.0 + 40.0),
            Island::Ai => (404.0, (PAD * 2.0 + 34.0 + if plans(st).next().is_none() { 210.0 } else { plans_height(st) - 10.0 }).min(max).min(620.0)),
            Island::Github => (400.0, 260.0),
            Island::Rates => (380.0, PAD * 2.0 + 30.0 + 2.0 * 42.0 + if st.cfg.rates.source.has_gold() { 3.0 } else { 2.0 } * 54.0 + 36.0),
            Island::Lights => (360.0, super::lights::height(st).min(max).min(640.0)),
            Island::ScreenTime => (350.0, PAD * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Apps => {
                let n = st.tasks_on(ctx.monitor).len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

pub(super) fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(24.0);
    a.cut_top(6.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false, None);
            }
            return;
        }
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            title(ui, &mut a, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            big(ui, &mut a, v, tr("in use"));
            top(ui, a, true);
        }
        Island::Cpu => {
            title(ui, &mut a, tr("Processor"), "");
            let mut r = a.cut_top(80.0);
            a.cut_top(12.0);
            ui.card(r);
            r = r.inset(14.0, 12.0);
            ui.text(&percent(st.stats.cpu), r.cut_left(86.0), 26.0, 600, c.text);
            let mut h: Vec<f32> = st.cpu.iter().copied().collect();
            while h.len() < 60 {
                h.insert(0, 0.0);
            }
            ui.p.chart(r, &h, 2.0, load_color(&c, st.stats.cpu), true);
            top(ui, a, false);
        }
        Island::Timer => {
            use smooth_core::laps::{exact, laps, Mark};
            let Some(t) = &st.timer else { return };
            title(ui, &mut a, t.name(), &if t.laps.is_empty() { String::new() } else { format!("{} tur", t.laps.len()) });
            ui.center(&t.shown().0, a.cut_top(56.0), 34.0, 600, c.text);
            let row = a.cut_top(36.0);
            let ups = t.counts_up() && t.paused.is_none();
            let cells = row.columns(if ups { 3 } else { 2 }, 8.0);
            ui.button(cells[0], None, "Bitir", Kind::Normal, Act::TimerStop);
            if ups {
                ui.button(cells[1], None, "Tur", Kind::Normal, Act::Lap);
            }
            ui.button(cells[cells.len() - 1], None, if t.paused.is_some() { "Sürdür" } else { "Duraklat" }, Kind::Primary, Act::TimerPause);
            a.cut_top(10.0);
            // The newest first; those before the last few no longer fit.
            for (n, (took, mark)) in laps(&t.laps).into_iter().enumerate().rev().take(LAPS) {
                let mut r = a.cut_top(28.0).inset(4.0, 0.0);
                let col = match mark {
                    Mark::Usual => c.text,
                    Mark::Fastest => c.good,
                    Mark::Slowest => c.bad,
                };
                ui.right(&exact(t.laps[n]), r.cut_right(80.0), 12.0, 400, c.dim);
                ui.right(&exact(took), r.cut_right(90.0), 13.0, 600, col);
                ui.text(&format!("Tur {}", n + 1), r, 13.0, 400, c.text);
            }
        }
        Island::Lists => super::share::draw(ui),
        Island::Ask => {
            title(ui, &mut a, super::bar::ASK, "Yerel asistan");
            ui.field(a.cut_top(38.0), Field::Ask, "Sorunu yaz", None, 13.0);
            let (said, col) = match st.asked {
                Asked::Idle => ("Cevap programda açılır", c.dim),
                Asked::Going => ("Gönderiliyor. Kapalıysa önce program açılır", c.dim),
                Asked::Failed(why) => (why, c.bad),
            };
            ui.text(said, a.cut_top(30.0).inset(2.0, 0.0), 11.5, 400, col);
            let mut keys = a.cut_top(34.0);
            ui.button(keys.cut_right(84.0), None, "Sor", Kind::Primary, Act::Submit(Field::Ask));
            keys.cut_right(8.0);
            ui.button(keys.cut_right(118.0), None, "Programı aç", Kind::Quiet, Act::AskOpen);
        }
        Island::Downloads => {
            let (runs, waits) = st.fetched().fold((0, 0), |n, x| (n.0 + x.runs() as usize, n.1 + (x.waits || x.paused) as usize));
            let said = [(runs, "iniyor"), (waits, "bekliyor")].iter().filter(|n| n.0 > 0).map(|(n, s)| format!("{} {s}", so_many(*n))).collect::<Vec<_>>().join(" · ");
            title(ui, &mut a, "İndirmeler", &said);
            if st.fetched().next().is_none() {
                return ui.empty(a, g::DOWNLOAD, "Şu an aktif bir indirme yok", "Başlayınca burada görünür");
            }
            for g in st.fetch_groups() {
                let mut shown = group_shown(st, &g);
                while shown > 0 && group_now(st, &g, group_height(&g.2, shown)) > a.h + 1.0 {
                    shown -= 1;
                }
                let high = group_now(st, &g, group_height(&g.2, shown));
                if high > a.h + 1.0 {
                    break;
                }
                group(ui, &g, shown, a.cut_top(high));
                a.cut_top(APART);
            }
        }
        Island::Gpu => {
            title(ui, &mut a, "Ekran kartı", "");
            let Some((g, others)) = st.stats.gpus.split_first() else { return ui.empty(a, g::INFO, "Ekran kartı bulunamadı", "") };
            let mut r = a.cut_top(80.0);
            a.cut_top(12.0);
            ui.card(r);
            r = r.inset(14.0, 12.0);
            ui.text(&percent(g.load), r.cut_left(86.0), 26.0, 600, c.text);
            let past = st.gpu.of(g.id);
            let h: Vec<f32> = std::iter::repeat_n(0.0, 60usize.saturating_sub(past.len())).chain(past.iter().copied()).collect();
            ui.p.chart(r, &h, 2.0, load_color(&c, g.load), true);
            let r = a.cut_top(80.0);
            ui.card(r);
            let mut q = r.inset(14.0, 10.0);
            let mut t = q.cut_top(20.0);
            if let Some(v) = g.celsius {
                ui.right(&degrees(st, v), t.cut_right(60.0), 13.0, 600, c.text);
            }
            ui.text(&g.name, t, 13.0, 600, c.text);
            t = q.cut_top(20.0);
            ui.right(&format!("{} / {}", bytes(g.used), bytes(g.total)), t.cut_right(150.0), 12.0, 400, c.dim);
            ui.text("Bellek", t, 12.0, 400, c.dim);
            let (v, b) = (part(g.used, g.total), rect(q.x, q.y + 5.0, q.w, 7.0));
            ui.p.fill(b, 3.5, c.track);
            ui.p.fill(rect(b.x, b.y, (b.w * v.min(1.0)).max(b.h), b.h), 3.5, load_color(&c, v));
            for g in others {
                let mut r = a.cut_top(26.0);
                ui.right(&percent(g.load), r.cut_right(62.0).inset(14.0, 0.0), 12.0, 600, c.dim);
                ui.text(&g.name, r.inset(14.0, 0.0), 12.0, 400, c.dim);
            }
        }
        Island::Network => {
            title(ui, &mut a, tr("Network"), if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name });
            let r = a.cut_top(138.0);
            a.cut_top(12.0);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            for (k, col) in [(0, c.accent), (1, c.good)] {
                let mut h: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                while h.len() < 60 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(r.inset(12.0, 16.0), &h, 2.0, col, k == 0);
            }
            ui.right(&speed(peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), 10.5, 400, c.faint);
            for (r, (l, v, col)) in a.columns(2, 10.0).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)]) {
                ui.card(r);
                ui.p.circle(r.x + 17.0, r.y + 21.0, 4.0, col);
                ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), 12.0, 400, c.dim);
                ui.text(&speed(v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), 15.0, 600, c.text);
            }
        }
        Island::Disk => {
            title(ui, &mut a, tr("Disks"), "");
            a.cut_top(4.0);
            for d in &st.stats.disks {
                let r = a.cut_top(72.0).inset(0.0, 4.0);
                ui.card(r);
                let mut q = r.inset(14.0, 11.0);
                let name = if d.label.is_empty() { format!("{} {}:", tr("Disk"), d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                let mut t = q.cut_top(20.0);
                ui.right(&format!("{} · {}", tr("{} active").replace("{}", &percent(d.busy)), tr("{} free").replace("{}", &bytes(d.free))), t.cut_right(180.0), 12.0, 400, c.dim);
                ui.text(&name, t, 13.0, 600, c.text);
                let b = rect(q.x, q.bottom() - 10.0, q.w, 7.0);
                let v = 1.0 - d.free as f32 / d.total.max(1) as f32;
                ui.p.fill(b, 3.5, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(7.0), b.h), 3.5, load_color(&c, v));
                ui.spot(r, &name, 16.0, Act::Url(format!("{}:\\", d.letter)));
            }
            a.cut_top(6.0);
            ui.button(a.cut_top(34.0), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::Ai => limits(ui, a),
        Island::Github => github(ui, a),
        Island::Rates => rates(ui, a),
        Island::Lights => super::lights::draw(ui, a),
        Island::ScreenTime => screen(ui, a),
        Island::Wallpaper => {
            title(ui, &mut a, tr("Wallpaper"), "");
            a.cut_top(4.0);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
        }
        Island::Apps => {
            let tasks = st.tasks_on(ui.ctx.monitor);
            let rest = &tasks[ui.ctx.apps.min(tasks.len())..];
            for (n, t) in rest.iter().enumerate() {
                let r = rect(12.0 + (n % 5) as f32 * 84.0, 12.0 + (n / 5) as f32 * 86.0, 84.0, 86.0).inset(2.0, 2.0);
                let name = st.app_name(&t.id);
                let s = ui.spot(r, &name, 14.0, Act::App(t.id.clone()));
                s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                ui.picture(&IconRef::App(t.id.clone()), rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0));
                ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
                if !t.windows.is_empty() {
                    let col = if st.alert(t) { c.warn } else { c.accent };
                    ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
                }
            }
        }
        _ => {}
    }
}

fn big(ui: &mut Ui, a: &mut Rect, v: f32, what: &str) {
    let c = ui.c;
    let r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    let mut q = r.inset(16.0, 0.0);
    let ring = q.cut_left(56.0);
    ui.p.ring(ring.cx(), ring.cy(), 24.0, 6.0, v, load_color(&c, v), c.track);
    q.cut_left(16.0);
    ui.text(&percent(v), rect(q.x, q.cy() - 25.0, q.w, 32.0), 26.0, 600, c.text);
    ui.text(what, rect(q.x, q.cy() + 7.0, q.w, 18.0), 12.5, 400, c.dim);
}

/// Small loads with a digit after the point, or everything would be 0%.
fn share(v: f32) -> String {
    let p = v * 100.0;
    let s = if p < 9.95 { format!("{p:.1}") } else { format!("{p:.0}") };
    smooth_core::i18n::percent(if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s })
}
fn top(ui: &mut Ui, mut a: Rect, memory: bool) {
    let (st, c) = (ui.st, ui.c);
    ui.text(if memory { tr("Takes the most memory") } else { tr("Works the hardest") }, a.cut_top(28.0), 12.5, 600, c.dim);
    a.cut_top(6.0);
    for p in st.top.iter().take(TOP) {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&if memory { bytes(p.memory) } else { share(p.cpu) }, r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, 13.0, 400, c.text);
    }
}

/// How high the row is that tells what it is like now.
const NOW: f32 = 38.0;
fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    let b = h.cut_right(26.0);
    h.cut_right(6.0);
    if !st.weather_asked {
        ui.icon_button(rect(b.x, h.y + 8.0, 26.0, 26.0), g::REFRESH, "Hava durumunu yenile", Act::AskWeather).tip = Some("Hava durumunu yenile".into());
    }
    let scene = w.scene(smooth_platform::util::now());
    sky(ui, w.sky, scene.day, h.cut_left(60.0), 42.0, smooth_compose::Align::Left);
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(if st.weather_asked { "Yenileniyor…" } else { sky_name(w.sky) }, rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    ui.out.air = Some(scene);
    a.cut_top(6.0);
    let percent = |v: f32| smooth_core::i18n::percent(v.round());
    let all = [
        (tr("Feels like"), degrees(st, w.feels)),
        ("Yağış şansı", w.hours.first().map_or("–".into(), |h| percent(h.3))),
        (tr("Wind"), format!("{:.0} {}", w.wind, tr("km/h"))),
        (tr("Humidity"), percent(w.humidity)),
    ];
    for (r, (l, v)) in a.cut_top(NOW).columns(4, 4.0).into_iter().zip(all) {
        ui.center(l, rect(r.x, r.y, r.w, 16.0), 11.5, 400, c.dim);
        ui.center(&v, rect(r.x, r.y + 17.0, r.w, 20.0), 14.0, 600, c.text);
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    for (r, (h, t, s, rain, day)) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        sky(ui, *s, *day, rect(r.x, r.y + 18.0, r.w, 24.0), 17.0, smooth_compose::Align::Center);
        ui.center(&degrees(st, *t), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&if *rain >= 10.0 { smooth_core::i18n::percent(rain.round()) } else { String::new() }, rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(10.0);
    let (lo, hi) = w.days.iter().take(5).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    for (n, (d, l, h, s)) in w.days.iter().take(5).enumerate() {
        let mut r = a.cut_top(27.0);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(108.0), 13.0, 400, c.text);
        sky(ui, *s, true, r.cut_left(34.0), 15.0, smooth_compose::Align::Center);
        ui.right(&degrees(st, *l), r.cut_left(38.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, *h), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    }
    .to_string()
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 != Seat::Hidden).map(|x| x.0)
}
const HEAD: f32 = 30.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 20.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| format!("{}: {}", window_name(w), tr("at this pace runs out in {}").replace("{}", &span(s))))
}
fn plan_height(p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0) as u8;
    26.0 + HEAD + p.windows.len() as f32 * LIMIT + lines as f32 * LINE + 10.0
}
fn plans_height(st: &State) -> f32 {
    plans(st).map(|p| plan_height(p, utc(st))).sum()
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let gear = rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0);
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let w = ui.p.measure(tr("AI limits"), 15.0, 600) + 9.0;
    ui.text(what, rect(a.x + w, a.y + 1.0, a.w - w - 30.0, 24.0), 12.5, 400, ui.c.faint);
    title(ui, &mut a, tr("AI limits"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    a.cut_top(4.0);
    if plans(st).next().is_none() {
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    ui.out.body = Some((a, plans_height(st)));
}
fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    ui.card(r);
    let mut q = r.inset(15.0, 13.0);
    let mut h = q.cut_top(HEAD).inset(0.0, 1.0);
    h.h = 22.0;
    // The program of that service lends its icon, if it is here.
    let app = st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(&p.maker)).or_else(|| st.apps.iter().find(|a| a.name.starts_with(&p.maker)));
    let icon = h.cut_left(22.0);
    match app {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), icon),
        None => letter(ui.p, &c, &p.maker, icon),
    }
    h.cut_left(9.0);
    if now - p.seen > 1800 {
        let old = tr("Last seen {} ago").replace("{}", &span(now - p.seen));
        let w = ui.p.measure(&old, 11.5, 400) + 4.0;
        ui.right(&old, h.cut_right(w), 11.5, 400, c.faint);
    }
    let w = ui.p.measure(&p.name, 14.0, 600).min(h.w) + 7.0;
    ui.text(&p.name, h.cut_left(w), 14.0, 600, c.text);
    if p.name != p.maker {
        ui.text(&p.maker, h, 12.0, 400, c.faint);
    }
    for w in &p.windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let v = w.used / 100.0;
        let shown = st.cfg.ai.shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(42.0), 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
        let left = w.resets_at - now;
        let when = match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => tr("resets in {}").replace("{}", &span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, 12.0, 400) + 6.0;
        ui.right(&when, t.cut_right(long), 12.0, 400, c.faint);
        ui.text(&window_name(&w), t, 13.0, 400, c.dim);
        let bar = rect(l.x, l.y + 5.0, l.w, 7.0);
        ui.p.fill(bar, 3.5, load_track(&c, v));
        if shown > 0.0 {
            ui.p.fill(rect(bar.x, bar.y, (bar.w * shown.min(1.0)).max(7.0), 7.0), 3.5, load_color(&c, v));
        }
        // Where an even pace would be by now.
        if let Some(g) = w.gone(now) {
            let x = bar.x + bar.w * st.cfg.ai.shown(g);
            ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, 11.0), 1.0, c.text.alpha(0.55));
        }
    }
    if let Some(t) = trouble(p, now) {
        ui.text(&t, q.cut_top(LINE), 12.0, 400, c.warn);
    }
    if p.spare > 0 {
        ui.text(&plural(p.spare as u64, "reset left to use", "resets left to use"), q.cut_top(LINE), 12.0, 400, c.dim);
    }
}

fn rates(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if !st.rates_asked {
        ui.icon_button(rect(a.right() - 26.0, a.y - 1.0, 26.0, 26.0), g::REFRESH, "Fiyatları yenile", Act::AskRates).tip = Some("Fiyatları yenile".into());
    }
    let mut top = rect(a.x, a.y, a.w - 32.0, a.h);
    title(ui, &mut top, "Kurlar", if st.rates_asked { "Yenileniyor…" } else { "TL" });
    a.cut_top(30.0);
    use smooth_core::rates::Source;
    let (from, kind) = (st.cfg.rates.source, st.cfg.rates.kind());
    let all = Source::ALL.map(|s| (s.name().to_string(), s == from, Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.rates.source = s))));
    ui.segments(a.cut_top(36.0), &all);
    a.cut_top(6.0);
    let kinds: Vec<_> = from.kinds().iter().map(|k| (from.kind_name(*k).to_string(), *k == kind, Act::Set(std::rc::Rc::new(|c: &mut smooth_core::config::Config| c.rates.shows = *k)))).collect();
    ui.segments(a.cut_top(36.0), &kinds);
    a.cut_top(6.0);
    let Some(r) = &st.rates else {
        ui.empty(a, g::GLOBE, "Henüz fiyat yok", if st.rates_failed { "Site yanıt vermedi, yukarıdan yenileyebilirsin" } else { "Bağlantı kurulunca burada görünür" });
        return;
    };
    let today = Date::of(st.now);
    let since = r.since(today);
    let day = match () {
        // Below it says since when.
        _ if since.is_some() => "",
        _ if r.of(today) => "bugün ",
        _ => "o gün ",
    };
    for s in r.all(kind) {
        let row = a.cut_top(54.0).inset(0.0, 3.0);
        ui.card(row);
        let mut q = row.inset(14.0, 0.0);
        let at = q.cut_left(18.0);
        if s.sign.is_empty() {
            coin(ui, at);
        } else {
            ui.center(s.sign, at, 15.0, 600, c.dim);
        }
        q.cut_left(10.0);
        let (way, col) = arrow(&c, &s);
        ui.right(way, q.cut_right(16.0), 10.0, 400, col);
        let mut price = q.cut_right(110.0);
        if !way.is_empty() {
            ui.right(&format!("{day}{}", change(s.moved)), rect(price.x, price.y + 26.0, price.w, 16.0), 11.5, 400, c.faint);
            price = rect(price.x, price.y + 6.0, price.w, 20.0);
        }
        ui.right(&s.value.map_or("–".into(), lira), price, 15.0, 600, c.text);
        ui.text(s.name, q, 13.0, 400, c.text);
    }
    let than = match &since {
        Some(t) => format!("Oklar {t} {} göre", if from == Source::Tcmb { "kuruna" } else { "fiyatına" }),
        None if from == Source::Market => "Oklar sitenin günlük değişimi".into(),
        None => "Oklar, karşılaştıracak eski bir fiyat olunca çıkar".into(),
    };
    ui.text(&than, a.cut_bottom(16.0), 11.5, 400, c.faint);
    let late = if st.rates_failed { ". Site şu an yanıt vermiyor" } else { "" };
    let more = if from.has_gold() { "" } else { " kuru. Altın fiyatı yayınlamaz" };
    ui.text(&format!("{}, {}{more}{late}", from.site(), r.time(today)), a.cut_bottom(16.0), 11.5, 400, c.faint);
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    title(ui, &mut a, "GitHub", user);
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(3, 8.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Today"), sum(1)), (tr("Week"), sum(7)), (tr("Streak"), streak(st, today))]) {
        ui.card(r);
        ui.text(&v.to_string(), rect(r.x + 13.0, r.y + 7.0, r.w - 20.0, 24.0), 18.0, 600, c.text);
        ui.text(l, rect(r.x + 13.0, r.y + 31.0, r.w - 20.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(12.0);
    let weeks = 24;
    let first = today.week_start(st.cfg.general.week_starts_monday).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, Act::Url(format!("https://github.com/{user}"))).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(34.0);
    a.cut_top(6.0);
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => smooth_core::i18n::long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(8.0);
    let first = day.week_start(st.cfg.general.week_starts_monday);
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.p.fill(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), 13.0, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&span(s), r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
    }
}

/// A preview represents the whole app. Never guess between two sessions or use the current player as a fallback.
fn preview_player<'a>(st: &'a State, id: &str) -> Option<&'a Player> {
    if !st.cfg.home.media || st.players.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let mut matches = st.players.iter().filter(|p| smooth_core::tasks::media_owner(&p.app, windows.clone()) == Some(id));
    let p = matches.next()?;
    (matches.next().is_none() && (p.can_prev || p.can_play_pause || p.can_next)).then_some(p)
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let list = st.windows_on(id, ui.ctx.monitor);
    let mut area = ui.p.area();
    let player = preview_player(st, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(TRANSPORT).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        super::home::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)));
    }
    let rows = list.len().div_ceil(4).max(1);
    let step = ((area.h - 20.0) / rows as f32).min(176.0);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % 4) as f32 * 236.0, 13.0 + (n / 4) as f32 * step, PREVIEW.0, step - 6.0);
        let on = w.hwnd == st.active;
        if on {
            ui.p.fill(r, 15.0, c.accent.alpha(0.18));
        }
        ui.spot(r, &w.title, 15.0, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true, player);
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool, player: Option<&Player>) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    let x = h.cut_right(26.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd));
    }
    ui.text(&w.title, h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    if shot.h <= 0.0 {
        return;
    }
    ui.p.fill(shot, 9.0, ui.c.card);
    if !w.minimized {
        ui.out.thumbs.push((w.hwnd, shot));
    } else if let Some(id) = ui.st.owner.get(&w.hwnd) {
        if let (Some(p), Some(t), Some(cover)) = (player, &ui.st.track, &ui.st.cover) {
            if shot.h > 24.0 && p.app.eq_ignore_ascii_case(&t.app) {
                let side = (shot.h - 16.0).min(104.0);
                let tint = music_color(ui.st);
                ui.p.fill_gradient(shot, 9.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.08))], true);
                ui.p.image(&cover.1, shot.center(side, side), 10.0, 1.0);
                return;
            }
        }
        ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Ai) {
        let all: Vec<_> = plans(st).cloned().collect();
        for p in &all {
            let r = a.cut_top(plan_height(p, utc(st)));
            plan(ui, rect(r.x, r.y, r.w, r.h - 10.0), p);
        }
        return;
    }
    if *w == What::Widget(Island::Lights) {
        return super::lights::body(ui);
    }
    if *w == What::Widget(Island::Lists) {
        return super::share::body(ui);
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.p.fill(r, 12.0, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}

/// The downloads from one place, on a card of their own. A click on its name folds them away.
fn group(ui: &mut Ui, (source, from, all): &(smooth_core::clients::Source, Option<String>, Vec<&Fetch>), shown: usize, r: Rect) {
    use smooth_core::clients::Source;
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r;
    let head = a.cut_top(GROUP);
    let (name, thing) = match source {
        Source::Steam => ("Steam".into(), "oyun"),
        Source::Qbit => ("qBittorrent".into(), "torrent"),
        Source::Folder => (from.as_ref().map_or("Tarayıcı".into(), |a| st.program_name(a)), "dosya"),
    };
    let many = format!("{} {thing}", so_many(all.len()));
    let key = group_key(*source, from.as_deref());
    let (open, folds) = (!st.fetch_shut.contains(&key), folding(st, &key));
    ui.spot(head, &name, 16.0, Act::FetchFold(key)).detail = format!("{many}, {}", if open { "açık" } else { "kapalı" });
    let mut q = head.inset(14.0, 0.0);
    super::bar::fetch_door(ui, st, *source, from.as_deref(), q.cut_left(20.0).center(20.0, 20.0));
    q.cut_left(10.0);
    ui.p.icon(if open { g::UP } else { g::DOWN }, q.cut_right(14.0), 11.0, c.dim);
    q.cut_right(8.0);
    ui.right(&many, q.cut_right(80.0), 11.5, 400, c.dim);
    ui.text(&name, q, 13.5, 600, c.text);
    if folds {
        // Going away, it can only be looked at.
        let spots = ui.out.spots.len();
        ui.p.clip(r);
        rows(ui, all, shown, a);
        ui.p.unclip();
        return ui.out.spots.truncate(spots);
    }
    rows(ui, all, shown, a);
}
fn rows(ui: &mut Ui, all: &[&Fetch], shown: usize, mut a: Rect) {
    let c = ui.c;
    for x in all.iter().take(shown) {
        ui.p.fill(rect(a.x + 14.0, a.y, a.w - 28.0, 1.0), 0.0, c.line);
        download(ui, x, a.cut_top(line_height(x)));
    }
    if shown > 0 && shown < all.len() {
        ui.center(&format!("ve {} tane daha", so_many(all.len() - shown)), a.cut_top(MORE), 11.0, 400, c.dim);
    }
}
/// A download in its group. How much has come fills its place, how much is in place has a line of its own.
fn download(ui: &mut Ui, x: &Fetch, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    if let Some(p) = st.fetched_part(x) {
        fill(ui, r.inset(6.0, 3.0), 10.0, p);
    }
    let name = x.name();
    if x.done {
        ui.spot(r.inset(6.0, 3.0), &name, 10.0, Act::Fetched(x.path.clone())).take = st.stashed(&x.path);
    }
    let mut inner = r.inset(14.0, 6.0);
    if line_height(x) > ENTRY {
        let mut line = inner.cut_bottom(PLACED - 4.0);
        let part = part(x.placed, x.to_place).min(1.0);
        ui.right(&percent(part), line.cut_right(34.0), 10.5, 400, c.dim);
        ui.text("Kurulan", line.cut_left(50.0), 10.5, 400, c.dim);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        ui.p.fill(bar, 2.0, c.track);
        if part > 0.0 {
            ui.p.fill(rect(bar.x, bar.y, (bar.w * part).max(4.0), bar.h), 2.0, c.good);
        }
        inner.cut_bottom(4.0);
    }
    for (glyph, label, act) in fetch_buttons(x) {
        let at = inner.cut_right(28.0).center(28.0, 28.0);
        ui.icon_button(at, glyph, label, act).tip = Some(label.into());
    }
    inner.cut_right(6.0);
    ui.text(&name, inner.cut_top(20.0), 13.0, 600, if x.waits { c.dim } else { c.text });
    let full = fetched_fully(st, x, true);
    let fits = ui.p.measure(&full, 11.0, 400) <= inner.w;
    ui.text(&if fits { full } else { fetched_fully(st, x, false) }, inner, 11.0, 400, c.dim);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> State {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.owner.insert(1, "Player".into());
        st.wins.push(Win { hwnd: 1, title: "Other.exe".into(), aumid: "Player.Id".into(), exe: r"C:\Apps\Player.exe".into(), pid: 1, minimized: false, monitor: 1 });
        for (key, app) in [(1, "Other.exe"), (2, "player.EXE")] {
            st.players.push(Player { key, app: app.into(), playing: key == 1, can_play_pause: true, can_prev: false, can_next: false });
        }
        st
    }

    #[test]
    fn shared_executable_does_not_target_another_profile() {
        let mut st = example();
        st.owner.insert(2, "Work".into());
        st.wins.push(Win { hwnd: 2, aumid: "Work.Id".into(), ..st.wins[0].clone() });
        assert!(preview_player(&st, "Player").is_none());
        assert!(preview_player(&st, "Work").is_none());
        st.players[1].app = "Work.Id".into();
        assert!(preview_player(&st, "Player").is_none());
        assert_eq!(preview_player(&st, "Work").unwrap().key, 2);
    }

    #[test]
    fn preview_targets_the_owner_even_when_paused() {
        let mut st = example();
        assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        assert!(preview_player(&st, "Unrelated").is_none());
        for name in ["PLAYER.ID", "player", r"C:\Apps\Player.exe"] {
            st.players[1].app = name.into();
            assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        }
        st.players.pop();
        assert!(preview_player(&st, "Player").is_none());
    }

    #[test]
    fn preview_has_no_controls_for_ambiguous_disabled_or_read_only_sessions() {
        let mut st = example();
        st.players[0].app = "Player.exe".into();
        assert!(preview_player(&st, "Player").is_none());
        st.players.pop();
        st.cfg.home.media = false;
        assert!(preview_player(&st, "Player").is_none());
        st.cfg.home.media = true;
        st.players[0].can_play_pause = false;
        assert!(preview_player(&st, "Player").is_none());
        st.players[0].can_next = true;
        assert!(preview_player(&st, "Player").is_some());
    }

    #[test]
    fn preview_reserves_one_row_per_app_and_respects_screen_height() {
        let mut st = example();
        let mut ctx = Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let height = size(&st, ctx, &what).1;
        st.cfg.home.media = false;
        assert_eq!(height, size(&st, ctx, &what).1 + TRANSPORT);
        st.cfg.home.media = true;
        ctx.h = 300.0;
        assert_eq!(size(&st, ctx, &what).1, 210.0);
    }
}
