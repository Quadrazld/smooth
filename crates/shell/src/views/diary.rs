//! The window of the diaries: a shelf of books, their covers, the safe, and an open book.
use crate::diary::{Desk, Dia, Room, Step, Swing, Tool};
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::{Script, Shared};
use smooth_compose::{Align, Painter, TextStyle};
use smooth_core::color::{rgb, Color};
use smooth_core::date::Date;
use smooth_core::diary::*;
use smooth_core::i18n::{long_date, month, weekday_short};
use smooth_core::{rect, Rect};
use std::time::Duration;

pub const SIZE: (f32, f32) = (1184.0, 704.0);
const HEAD: f32 = 58.0;
const FOOT: f32 = 66.0;
const PANEL: f32 = 218.0;
/// A page at its full size, and the text on it.
const PAGE: (f32, f32) = (396.0, 540.0);
const TEXT: (f32, f32) = (34.0, 54.0);
pub const TEXT_W: f32 = 332.0;
pub const LINE: f32 = 25.0;
const LINES: usize = 18;
/// How far the cover stands out around the pages.
const RIM: f32 = 9.0;

const PAPER: Color = rgb(0xfbf6ea);
const RULE: Color = rgb(0xcfd8e2);
const FAINT: Color = rgb(0x8d8370);
const GOLD: Color = rgb(0xe3b94f);
const BRASS: Color = rgb(0x8a6420);

pub fn size(ctx: Ctx) -> (f32, f32) {
    (SIZE.0.min(ctx.w - 24.0), SIZE.1.min(ctx.h - 90.0))
}
/// How long something swings.
pub fn time(s: Swing) -> Duration {
    Duration::from_millis(match s {
        Swing::Cover(..) => 950,
        Swing::Leaf(..) => 560,
        Swing::Door => 760,
    })
}

/// Where an open book and what belongs to it are in the window.
pub struct Places {
    pub k: f32,
    pub left: Rect,
    pub right: Rect,
    door: Rect,
}
impl Places {
    pub fn new(w: f32, h: f32) -> Places {
        let (sides, top) = (54.0, HEAD);
        let (room, high) = (w - PANEL - 20.0 - 2.0 * sides, h - HEAD - FOOT);
        let k = (room / (2.0 * (PAGE.0 + RIM))).min(high / (PAGE.1 + 2.0 * RIM)).min(1.0);
        let (pw, ph) = ((PAGE.0 * k).round(), (PAGE.1 * k).round());
        let mid = (sides + room / 2.0).round();
        let y = (top + (high - ph) / 2.0).round();
        let (left, right) = (rect(mid - pw, y, pw, ph), rect(mid, y, pw, ph));
        let d = (ph * 0.8).min(pw * 0.92);
        Places { k, left, right, door: rect(left.x + pw * 0.04, left.cy() - ph * 0.44, d, ph * 0.88) }
    }
    /// Half of the open book with its cover: the left or the right one.
    fn half(&self, left: bool) -> Rect {
        let q = RIM * self.k;
        if left {
            rect(self.left.x - q, self.left.y - q, self.left.w + q, self.left.h + 2.0 * q)
        } else {
            rect(self.right.x, self.right.y - q, self.right.w + q, self.right.h + 2.0 * q)
        }
    }
}

pub fn script(l: &Leaf, k: f32) -> Script<'static> {
    let f = FONTS[l.font.min(FONTS.len() - 1)];
    Script { family: f.0, size: SIZES[l.size.min(SIZES.len() - 1)] * f.2 * k, line: LINE * k }
}
/// How many characters of it have room on a page.
pub fn fits(sh: &Shared, l: &Leaf) -> usize {
    sh.script_fits(&l.text, &script(l, 1.0), TEXT_W, LINES)
}

fn put(p: &Painter, s: &str, r: Rect, size: f32, weight: u16, color: Color, align: Align) {
    p.text(s, r, Ui::style(size, weight, color, align));
}
fn emoji(p: &Painter, s: &str, x: f32, y: f32, size: f32) {
    // The picture is wider than its size says.
    let a = size * 1.7;
    put(p, s, rect(x - a / 2.0, y - a / 2.0, a, a), size, 400, Color::BLACK, Align::Center);
}
fn shade(p: &Painter, r: Rect, q: f32, k: f32) {
    for i in (1..=6).rev() {
        let g = i as f32 * 2.2 * k;
        p.fill(rect(r.x - g, r.y - g + 4.0 * k, r.w + 2.0 * g, r.h + 2.0 * g), q + g, Color::BLACK.alpha(0.035));
    }
}

// The cover.

fn color(b: &Cover) -> Color {
    rgb(COVERS[b.color.min(COVERS.len() - 1)].0)
}
/// A shut book.
fn cover(p: &Painter, r: Rect, b: &Cover) {
    let (c, k) = (color(b), r.h / 558.0);
    let q = 14.0 * k;
    // The pages stand out a little at the side and below.
    p.fill(rect(r.x + 4.0 * k, r.y + 6.0 * k, r.w - 5.0 * k, r.h - 4.0 * k), q * 0.7, rgb(0xe9e1cd));
    let r = rect(r.x, r.y, r.w - 4.0 * k, r.h - 5.0 * k);
    p.fill_gradient(r, q, &[(0.0, c.mix(Color::WHITE, 0.13)), (0.55, c), (1.0, c.mix(Color::BLACK, 0.17))], false);
    let spine = rect(r.x, r.y, r.w * 0.085, r.h);
    p.fill(spine, q * 0.8, Color::BLACK.alpha(0.17));
    p.fill(rect(spine.right(), r.y, (2.0 * k).max(1.0), r.h), 0.0, Color::WHITE.alpha(0.14));
    let seam = rect(spine.right() + 14.0 * k, r.y + 16.0 * k, r.w - spine.w - 30.0 * k, r.h - 32.0 * k);
    p.stroke(seam, 9.0 * k, (1.6 * k).max(0.8), Color::WHITE.alpha(0.28));
    // The label with its name.
    let label = rect(seam.x + seam.w * 0.12, r.y + r.h * 0.2, seam.w * 0.76, r.h * 0.2);
    p.fill(label, 8.0 * k, PAPER);
    p.stroke(label.inset(4.0 * k, 4.0 * k), 5.0 * k, 1.0_f32.max(k), c.mix(Color::BLACK, 0.1).alpha(0.6));
    let title = if b.title.is_empty() { "Günlüğüm" } else { &b.title };
    let style = |size: f32| TextStyle { size, weight: 600, align: Align::Center, color: rgb(0x3a332a), wrap: true };
    let inner = label.inset(12.0 * k, 8.0 * k);
    // Long names get smaller letters.
    let size =
        [27.0, 22.0, 18.0, 15.0].into_iter().map(|s| s * k).find(|s| p.height(title, *s, 600, inner.w) <= inner.h && title.split(' ').all(|w| p.measure(w, *s, 600) <= inner.w)).unwrap_or(13.0 * k);
    let h = p.height(title, size, 600, inner.w).min(inner.h);
    p.text(title, rect(inner.x, inner.cy() - h / 2.0, inner.w, h + 1.0), style(size));
    lock(p, b.lock, r, k, c, b.sealed);
}
/// The lock at the open side of a cover.
fn lock(p: &Painter, l: Lock, r: Rect, k: f32, c: Color, shut: bool) {
    let (x, y, dark) = (r.right() - 44.0 * k, r.y + r.h * 0.6, rgb(0x3b2a0c));
    let hole = |x: f32, y: f32, s: f32| {
        p.circle(x, y - 2.5 * s, 3.6 * s, dark);
        p.fill(rect(x - 1.7 * s, y - 1.0 * s, 3.4 * s, 8.5 * s), 1.2 * s, dark);
    };
    // What holds it to the cover.
    let strap = |h: f32| {
        let a = rect(x - 44.0 * k, y - h * k / 2.0, r.right() - x + 44.0 * k, h * k);
        p.fill(a, 7.0 * k, c.mix(Color::BLACK, 0.38));
        p.stroke(a.inset(3.0 * k, 3.0 * k), 5.0 * k, k.max(0.7), Color::WHITE.alpha(0.2));
    };
    let gold = |a: Rect, q: f32| {
        p.fill(rect(a.x, a.y + 3.0 * k, a.w, a.h), q, Color::BLACK.alpha(0.3));
        p.fill_gradient(a, q, &[(0.0, rgb(0xf6dc8d)), (0.5, GOLD), (1.0, rgb(0xb98a2e))], false);
        p.stroke(a, q, k.max(0.7), BRASS);
    };
    match l {
        Lock::None => {}
        Lock::Padlock => {
            strap(26.0);
            // Its bow hangs loose as long as nothing is locked.
            let up = if shut { 0.0 } else { 9.0 * k };
            let top = rect(x - 14.0 * k, y - 34.0 * k - up, 28.0 * k, 44.0 * k);
            p.stroke(top, 14.0 * k, 6.0 * k, rgb(0x9aa0a8));
            gold(rect(x - 24.0 * k, y - 12.0 * k, 48.0 * k, 40.0 * k), 9.0 * k);
            hole(x, y + 8.0 * k, 1.35 * k);
        }
        Lock::Heart => {
            strap(26.0);
            let a = rect(x - 40.0 * k, y - 40.0 * k, 80.0 * k, 80.0 * k);
            p.icon(g::HEART[1], a.offset(0.0, 3.0 * k), 64.0 * k, Color::BLACK.alpha(0.3));
            p.icon(g::HEART[1], a, 64.0 * k, BRASS);
            p.icon(g::HEART[1], a, 58.0 * k, GOLD);
            hole(x, y - 1.0 * k, 1.35 * k);
        }
        Lock::Round => {
            strap(26.0);
            gold(rect(x - 27.0 * k, y - 27.0 * k, 54.0 * k, 54.0 * k), 27.0 * k);
            p.stroke(rect(x - 20.0 * k, y - 20.0 * k, 40.0 * k, 40.0 * k), 20.0 * k, 2.0 * k, BRASS.alpha(0.7));
            hole(x, y - 1.0 * k, 1.5 * k);
        }
        Lock::Digits => {
            strap(30.0);
            let a = rect(x - 40.0 * k, y - 21.0 * k, 72.0 * k, 42.0 * k);
            p.fill(a.offset(0.0, 3.0 * k), 9.0 * k, Color::BLACK.alpha(0.3));
            p.fill_gradient(a, 9.0 * k, &[(0.0, rgb(0xdfe3e8)), (1.0, rgb(0x868d97))], false);
            for (i, d) in ["4", "0", "7"].iter().enumerate() {
                let w = rect(a.x + (7.0 + 20.0 * i as f32) * k, a.y + 7.0 * k, 18.0 * k, 28.0 * k);
                p.fill(w, 3.0 * k, rgb(0x20242a));
                put(p, d, w, 17.0 * k, 600, Color::WHITE, Align::Center);
            }
        }
        Lock::Buckle => {
            let a = rect(r.x + r.w * 0.085, y - 19.0 * k, r.w * 0.915, 38.0 * k);
            p.fill(a, 0.0, c.mix(Color::BLACK, 0.42));
            for dy in [4.0, 33.0] {
                p.fill(rect(a.x, a.y + dy * k, a.w, k.max(0.7)), 0.0, Color::WHITE.alpha(0.25));
            }
            p.stroke(rect(x - 28.0 * k, y - 27.0 * k, 48.0 * k, 54.0 * k), 9.0 * k, 7.0 * k, GOLD);
            p.fill(rect(x - 26.0 * k, y - 3.0 * k, 34.0 * k, 6.0 * k), 3.0 * k, rgb(0xf6dc8d));
        }
        Lock::Star => {
            strap(26.0);
            let a = rect(x - 40.0 * k, y - 40.0 * k, 80.0 * k, 80.0 * k);
            p.icon('\u{E735}', a.offset(0.0, 3.0 * k), 66.0 * k, Color::BLACK.alpha(0.3));
            p.icon('\u{E735}', a, 66.0 * k, BRASS);
            p.icon('\u{E735}', a, 59.0 * k, GOLD);
            hole(x, y + 1.0 * k, 1.25 * k);
        }
    }
}

// The pages.

fn day_of(l: &Leaf) -> Option<Date> {
    Date::parse(&l.day)
}
/// One page, with everything on it. `None`: the inside of the cover.
fn page(p: &Painter, st: &State, i: Option<usize>, r: Rect, k: f32, written: bool) {
    let d = &st.desk;
    let left = i.is_none_or(|i| i % 2 == 1);
    let b = d.cover().cloned().unwrap_or_default();
    let Some(i) = i else {
        p.fill(r, 3.0, color(&b).mix(PAPER, 0.72));
        let a = r.center(r.w * 0.66, r.h * 0.3);
        p.fill(a, 12.0 * k, PAPER);
        p.stroke(a.inset(6.0 * k, 6.0 * k), 8.0 * k, k.max(0.8), color(&b).alpha(0.7));
        let line = |s: &str, y: f32, size: f32, weight, c| put(p, s, rect(a.x + 14.0 * k, a.y + y * a.h - 14.0 * k, a.w - 28.0 * k, 28.0 * k), size * k, weight, c, Align::Center);
        line("Bu günlük", 0.22, 13.0, 400, FAINT);
        line(&owner(st), 0.45, 21.0, 600, rgb(0x3a332a));
        line("sahibine aittir", 0.66, 13.0, 400, FAINT);
        let n = d.book.memories().len();
        line(&if n == 0 { "İlk sayfa seni bekliyor".into() } else { format!("{n} anı") }, 0.85, 12.0, 400, FAINT);
        return fold(p, r, left, k);
    };
    p.fill(r, 3.0, PAPER);
    let blank = Leaf::default();
    let l = d.book.leaves.get(i).unwrap_or(&blank);
    let (x, y, w) = (r.x + TEXT.0 * k, r.y + TEXT.1 * k, TEXT_W * k);
    let line = |x0: f32, y0: f32, x1: f32, y1: f32| p.fill(rect(x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0)), 0.0, RULE);
    let bottom = y + LINES as f32 * LINE * k;
    match b.paper {
        Paper::Lines => (1..=LINES).for_each(|n| line(x - 8.0 * k, y + n as f32 * LINE * k - 2.0 * k, x + w + 8.0 * k, 0.0)),
        Paper::Squares => {
            let step = LINE * k;
            (0..=LINES).for_each(|n| line(x - 8.0 * k, y + n as f32 * step - 2.0 * k, x + w + 8.0 * k, 0.0));
            let across = ((w + 16.0 * k) / step) as usize;
            (0..=across).for_each(|n| line(x - 8.0 * k + n as f32 * step, y - 2.0 * k, 0.0, bottom - 2.0 * k));
        }
        Paper::Dots => {
            for n in 1..=LINES {
                for m in 0..=13 {
                    p.circle(x + m as f32 * w / 13.0, y + n as f32 * LINE * k - 2.0 * k, 1.1 * k, RULE.mix(Color::BLACK, 0.12));
                }
            }
        }
        Paper::Plain => {}
    }
    // Whose day it was, and how.
    let head = rect(x, r.y + 20.0 * k, w, 22.0 * k);
    let day = day_of(l).or_else(|| (i == d.leaf).then(|| st.today()));
    if let Some(day) = day {
        let at = if l.kept != 0 { l.kept } else { l.touched };
        let time = if at > 1 && !l.day.is_empty() { format!(" · {}", st.clock(smooth_core::date::minutes(at))) } else { String::new() };
        put(p, &format!("{}{time}", long_date(day)), head, 12.0 * k, 600, FAINT, Align::Left);
    }
    if let Some(m) = l.mood {
        emoji(p, MOODS[m].0, head.right() - 9.0 * k, head.cy(), 16.0 * k);
    }
    if written {
        p.script(&l.text, rect(x, y, w, r.h), &script(l, k), rgb(INKS[l.ink.min(INKS.len() - 1)].0));
    }
    for s in &l.stickers {
        emoji(p, STICKERS[s.kind], r.x + r.w * s.x as f32 / 1000.0, r.y + r.h * s.y as f32 / 1000.0, s.size as f32 * k);
    }
    put(p, &(i + 1).to_string(), rect(r.x, r.bottom() - 26.0 * k, r.w, 18.0 * k), 11.0 * k, 400, FAINT, Align::Center);
    fold(p, r, left, k);
}
/// It gets darker towards the middle of the book.
fn fold(p: &Painter, r: Rect, left: bool, k: f32) {
    let w = 34.0 * k;
    let (from, to) = (Color::BLACK.alpha(0.0), Color::BLACK.alpha(0.13));
    if left {
        p.fill_gradient(rect(r.right() - w, r.y, w, r.h), 0.0, &[(0.0, from), (1.0, to)], true);
    } else {
        p.fill_gradient(rect(r.x, r.y, w, r.h), 0.0, &[(0.0, to), (1.0, from)], true);
    }
}
/// Half of an open book at `r`, with the board of the cover around it.
fn half(p: &Painter, st: &State, r: Rect, k: f32, left: bool, at: usize, written: bool) {
    let c = st.desk.cover().map_or(PAPER, color);
    let q = RIM * k;
    p.fill(r, 8.0 * k, c.mix(Color::BLACK, 0.12));
    let inner = rect(if left { r.x + q } else { r.x }, r.y + q, r.w - q, r.h - 2.0 * q);
    // Square towards the middle, and the other pages below.
    p.fill(rect(if left { r.right() - q } else { r.x }, r.y, q, r.h), 0.0, c.mix(Color::BLACK, 0.12));
    if !left || at > 0 {
        for n in [2.0, 1.0] {
            let dx = if left { -n } else { n } * 1.6 * k;
            p.fill(inner.offset(dx, n * 1.4 * k), 3.0, PAPER.mix(Color::BLACK, 0.07 * n));
        }
    }
    let (l, r) = pages(at);
    page(p, st, if left { l } else { Some(r) }, inner, k, written);
}

// The safe.

/// Where its keys are, on a door of that size.
fn keys(r: Rect) -> Vec<(Rect, char)> {
    let k = r.h / 475.0;
    let pad = rect(r.cx() - 126.0 * k, r.y + 166.0 * k, 222.0 * k, 256.0 * k);
    "123456789<0?".chars().enumerate().map(|(i, c)| (rect(pad.x + (i % 3) as f32 * 77.0 * k, pad.y + (i / 3) as f32 * 65.0 * k, 68.0 * k, 56.0 * k), c)).collect()
}
fn door(p: &Painter, r: Rect, d: &Desk) {
    let k = r.h / 475.0;
    let steel =
        |a: Rect, q: f32, t: f32| p.fill_gradient(a, q, &[(0.0, rgb(0x7b8492).mix(Color::BLACK, t)), (0.5, rgb(0x5b6370).mix(Color::BLACK, t)), (1.0, rgb(0x3d434d).mix(Color::BLACK, t))], false);
    steel(r, 18.0 * k, 0.0);
    p.stroke(r, 18.0 * k, 2.0 * k, Color::WHITE.alpha(0.18));
    let plate = r.inset(17.0 * k, 17.0 * k);
    steel(plate, 12.0 * k, 0.22);
    p.stroke(plate, 12.0 * k, 1.5 * k, Color::BLACK.alpha(0.35));
    for (x, y) in [(r.x, r.y), (r.right(), r.y), (r.x, r.bottom()), (r.right(), r.bottom())] {
        let (x, y) = (x + if x < r.cx() { 10.0 } else { -10.0 } * k, y + if y < r.cy() { 10.0 } else { -10.0 } * k);
        p.circle(x, y, 3.6 * k, rgb(0xaab2be));
    }
    // What it hangs on, and what it is pulled by.
    for y in [0.17, 0.75] {
        let a = rect(r.x - 9.0 * k, r.y + r.h * y, 20.0 * k, 44.0 * k);
        steel(a, 6.0 * k, 0.1);
        p.stroke(a, 6.0 * k, k, Color::BLACK.alpha(0.4));
    }
    let grip = rect(plate.right() - 35.0 * k, r.y + 226.0 * k, 17.0 * k, 136.0 * k);
    p.fill(grip.offset(3.0 * k, 5.0 * k), 8.0 * k, Color::BLACK.alpha(0.35));
    p.fill_gradient(grip, 8.0 * k, &[(0.0, rgb(0xf4f6f9)), (0.5, rgb(0xb4bcc8)), (1.0, rgb(0x7f8794))], true);
    let green = rgb(0x6ee7a0);
    let lamp = match () {
        _ if d.swing.is_some_and(|s| s.2 == Swing::Door) => green,
        _ if d.busy => rgb(0xf5c14f),
        _ if d.bad && !d.said.is_empty() => rgb(0xf26d6d),
        _ => rgb(0x4d5560),
    };
    p.circle(plate.cx(), plate.y + 22.0 * k, 5.0 * k, lamp);
    // The digits that were put in are only counted.
    let screen = rect(plate.cx() - 130.0 * k, plate.y + 40.0 * k, 260.0 * k, 84.0 * k);
    p.fill(screen, 11.0 * k, rgb(0x0e1512));
    p.stroke(screen, 11.0 * k, 1.5 * k, Color::BLACK.alpha(0.6));
    let n = if d.busy || lamp == green { DIGITS } else { d.typed() };
    for (i, c) in screen.inset(14.0 * k, 15.0 * k).columns(DIGITS, 7.0 * k).into_iter().enumerate() {
        p.fill(c, 6.0 * k, green.alpha(if i < n { 0.2 } else { 0.07 }));
        if i < n {
            p.circle(c.cx(), c.cy(), 6.0 * k, green);
        } else {
            p.fill(rect(c.cx() - 7.0 * k, c.bottom() - 11.0 * k, 14.0 * k, 2.5 * k), 1.0, green.alpha(0.4));
        }
    }
    for (a, c) in keys(r) {
        if c == '?' && d.room != Room::Vault(Step::Enter) {
            continue;
        }
        p.fill(a.offset(0.0, 3.0 * k), 11.0 * k, Color::BLACK.alpha(0.35));
        p.fill_gradient(a, 11.0 * k, &[(0.0, rgb(0xeef1f5)), (1.0, rgb(0xbfc6d0))], false);
        match c {
            '<' => p.icon('\u{E750}', a, 19.0 * k, rgb(0x2a3038)),
            _ => put(p, &c.to_string(), a, 23.0 * k, 600, rgb(0x2a3038), Align::Center),
        }
    }
}
/// What is behind the door.
fn inside(p: &Painter, r: Rect, b: &Cover) {
    let k = r.h / 475.0;
    p.fill(r, 18.0 * k, rgb(0x2c3037));
    let a = r.inset(20.0 * k, 20.0 * k);
    p.fill_gradient(a, 10.0 * k, &[(0.0, rgb(0xffe3a3)), (0.35, rgb(0xa77a3a)), (1.0, rgb(0x2a1e12))], false);
    cover(p, rect(a.cx() - 88.0 * k, a.cy() - 106.0 * k, 176.0 * k, 248.0 * k), b);
    p.fill(rect(a.x, a.cy() + 142.0 * k, a.w, 9.0 * k), 0.0, rgb(0x5a4326));
}

// What swings.

#[derive(Clone, Copy)]
pub enum Face {
    Cover,
    Half(usize, bool),
    Leaf(usize, bool),
    Door,
    Steel,
}
pub fn face(p: &Painter, st: &State, k: f32, f: Face) {
    let r = p.area();
    match f {
        Face::Cover => cover(p, r, &st.desk.cover().cloned().unwrap_or_default()),
        Face::Half(at, left) => half(p, st, r, k, left, at, true),
        Face::Leaf(at, left) => page(p, st, if left { pages(at).0 } else { Some(pages(at).1) }, r, k, true),
        Face::Door => door(p, r, &st.desk),
        Face::Steel => {
            p.fill(r, 12.0, rgb(0x565e6a));
            p.stroke(r.inset(18.0, 18.0), 10.0, 3.0, Color::BLACK.alpha(0.25));
        }
    }
}
/// How something swings: where it lies on the right, from and to how many degrees, its two sides,
/// and a page that stays where it was until the other one has landed on it.
pub struct Way {
    pub r: Rect,
    pub turn: (f32, f32),
    pub faces: [Face; 2],
    pub stays: Option<(Rect, Face)>,
    pub k: f32,
}
pub fn way(s: Swing, (w, h): (f32, f32)) -> Way {
    let a = Places::new(w, h);
    let k = a.k;
    match s {
        Swing::Cover(open, at) => Way { r: a.half(false), turn: if open { (0.0, 180.0) } else { (180.0, 0.0) }, faces: [Face::Cover, Face::Half(at, true)], stays: None, k },
        Swing::Leaf(from, to) if to > from => Way { r: a.right, turn: (0.0, 180.0), faces: [Face::Leaf(from, false), Face::Leaf(to, true)], stays: Some((a.left, Face::Leaf(from, true))), k },
        Swing::Leaf(from, to) => Way { r: a.right, turn: (180.0, 0.0), faces: [Face::Leaf(to, false), Face::Leaf(from, true)], stays: Some((a.right, Face::Leaf(from, false))), k },
        Swing::Door => Way { r: a.door, turn: (0.0, 104.0), faces: [Face::Door, Face::Steel], stays: None, k },
    }
}

// The window.

fn owner(st: &State) -> String {
    let name = &st.cfg.general.name;
    if name.is_empty() {
        st.user.split(' ').next().unwrap_or("").into()
    } else {
        name.clone()
    }
}
fn act(d: Dia) -> Act {
    Act::Diary(d)
}

pub fn draw(ui: &mut Ui) {
    let a = ui.p.area();
    let close = rect(a.right() - 48.0, 14.0, 32.0, 32.0);
    match ui.st.desk.room {
        Room::Shelf => shelf(ui, a),
        Room::Edit => edit(ui, a),
        Room::Vault(s) => vault(ui, a, s),
        Room::Open => open(ui, a),
    }
    ui.icon_button(close, g::CLOSE, "Kapat", Act::Close);
}
fn said(ui: &Ui, r: Rect, align: Align) {
    let d = &ui.st.desk;
    let c = if d.bad {
        if ui.c.dark {
            rgb(0xff8f8f)
        } else {
            rgb(0xb3261e)
        }
    } else {
        ui.c.accent
    };
    put(ui.p, if d.busy { "Bir saniye…" } else { &d.said }, r, 13.0, 600, if d.busy { ui.c.dim } else { c }, align);
}

fn shelf(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let d = &st.desk;
    // How the day is comes first.
    let mood = d.shelf.mood(st.today());
    let ask = rect(20.0, 16.0, 330.0, 76.0);
    ui.p.fill(ask, 18.0, c.card);
    if mood.is_none() {
        ui.p.stroke(ask, 18.0, 1.5, c.accent.alpha(0.7));
    }
    let title = mood.map_or("Bugün nasıl hissediyorsun?".to_string(), |m| format!("Bugün: {}", MOODS[m].1));
    ui.text(&title, rect(ask.x + 16.0, ask.y + 8.0, ask.w - 30.0, 20.0), 13.0, 600, c.text);
    for (i, r) in rect(ask.x + 10.0, ask.y + 32.0, ask.w - 20.0, 38.0).columns(MOODS.len(), 2.0).into_iter().enumerate() {
        let on = mood == Some(i);
        if on {
            ui.p.fill(r, 11.0, c.accent.alpha(0.3));
        }
        emoji(ui.p, MOODS[i].0, r.cx(), r.cy(), 20.0);
        let s = ui.spot(r, MOODS[i].1, 11.0, act(Dia::Mood(i)));
        (s.role, s.tip) = (Role::Radio(on), Some(MOODS[i].1.into()));
    }
    let head = rect(24.0, 112.0, a.w - 48.0, 40.0);
    ui.text(&super::bar::greeting(st), head, 27.0, 600, c.text);
    let sub = if d.shelf.books.is_empty() {
        "Burası senin köşen. İlk günlüğünü ekle, kapağını seç, istersen kilitle."
    } else {
        "Bugün neler oldu? Bir günlük seç, kaldığın yerden devam et."
    };
    ui.text(sub, rect(24.0, 150.0, a.w - 260.0, 22.0), 13.5, 400, c.dim);
    if !d.shelf.books.is_empty() {
        ui.button(rect(a.w - 184.0, 120.0, 160.0, 38.0), Some(g::ADD), "Günlük ekle", Kind::Primary, act(Dia::Add));
    }
    said(ui, rect(a.w - 560.0, 20.0, 500.0, 24.0), Align::Right);
    let foot = rect(24.0, a.h - 34.0, a.w - 48.0, 20.0);
    ui.p.icon(g::SHIELD, rect(foot.x, foot.y, 16.0, 20.0), 13.0, c.faint);
    ui.text("Yalnızca bu bilgisayarda durur, hiçbir yere gönderilmez.", rect(foot.x + 22.0, foot.y, foot.w - 22.0, 20.0), 12.0, 400, c.faint);
    let area = rect(14.0, 186.0, a.w - 28.0, a.h - 186.0 - 42.0);
    if d.shelf.books.is_empty() {
        let r = area.center(330.0, 280.0);
        ui.p.fill(r, 22.0, c.card);
        let b = Cover { color: 8, lock: Lock::Heart, ..Default::default() };
        cover(ui.p, rect(r.cx() - 58.0, r.y + 26.0, 116.0, 163.0), &b);
        ui.button(rect(r.cx() - 82.0, r.bottom() - 62.0, 164.0, 40.0), Some(g::ADD), "Günlük ekle", Kind::Primary, act(Dia::Add));
        return;
    }
    let rows = d.shelf.books.len().div_ceil(across(area.w));
    ui.out.body = Some((area, rows as f32 * CELL.1 + 6.0));
}
const CELL: (f32, f32) = (186.0, 268.0);
fn across(w: f32) -> usize {
    ((w / CELL.0) as usize).max(1)
}

pub fn body(ui: &mut Ui) {
    match ui.st.desk.room {
        Room::Shelf => books(ui),
        Room::Open => memories(ui),
        _ => {}
    }
}
fn books(ui: &mut Ui) {
    let (st, c, w) = (ui.st, ui.c, ui.p.area().w);
    let n = across(w);
    for (i, b) in st.desk.shelf.books.iter().enumerate() {
        let r = rect((i % n) as f32 * CELL.0, (i / n) as f32 * CELL.1, CELL.0, CELL.1).inset(8.0, 6.0);
        let pic = rect(r.cx() - 66.0, r.y + 10.0, 136.0, 190.0);
        if ui.p.sees(r) {
            shade(ui.p, rect(pic.x, pic.y, pic.w - 4.0, pic.h - 2.0), 5.0, 0.6);
            cover(ui.p, pic, b);
        }
        let last = Date::parse(&b.last).map(|d| format!("{} {}", d.d, month(d.m)));
        let sub = match (b.memories, last) {
            (0, None) => "Boş".to_string(),
            (0, Some(d)) => d,
            (n, Some(d)) => format!("{n} anı · {d}"),
            (n, None) => format!("{n} anı"),
        };
        let sub = if b.sealed { format!("Kilitli · {sub}") } else { sub };
        ui.text(&b.title, rect(r.x + 12.0, r.bottom() - 46.0, r.w - 50.0, 20.0), 13.5, 600, c.text);
        ui.text(&sub, rect(r.x + 12.0, r.bottom() - 26.0, r.w - 44.0, 18.0), 11.5, 400, c.dim);
        ui.spot(r, &b.title, 16.0, act(Dia::Open(b.id))).detail = sub;
        let pen = rect(r.right() - 38.0, r.bottom() - 40.0, 30.0, 30.0);
        ui.icon_button(pen, g::EDIT, &format!("{}: kapak ve kilit", b.title), act(Dia::Edit(b.id))).tip = Some("Kapak ve kilit".into());
    }
}

fn edit(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let d = &st.desk;
    let new = d.draft.id == 0;
    ui.text(if new { "Yeni günlük" } else { "Kapak ve kilit" }, rect(26.0, 14.0, 500.0, 34.0), 20.0, 600, c.text);
    // The book as it will be.
    let sealed = (d.draft.sealed && !d.bare) || d.fresh.is_some();
    let shown = Cover { title: st.draft(Field::DiaryTitle).trim().into(), sealed, ..d.draft.clone() };
    let h = (a.h - HEAD - 60.0).min(520.0);
    let pic = rect(48.0, HEAD + (a.h - HEAD - h) / 2.0 - 12.0, h * 0.716, h);
    shade(ui.p, pic, 12.0, 1.6);
    cover(ui.p, pic, &shown);
    let x = pic.right() + 52.0;
    let mut q = rect(x, HEAD + 6.0, (a.w - x - 40.0).min(620.0), a.h - HEAD - 20.0);
    let gap = ((a.h - 600.0) / 6.0).clamp(4.0, 16.0);
    let label = |ui: &Ui, q: &mut Rect, s: &str| ui.text(s, q.cut_top(24.0), 12.5, 600, c.dim);
    label(ui, &mut q, "Adı");
    ui.field(q.cut_top(40.0), Field::DiaryTitle, "Günlüğüm", None, 14.0);
    q.cut_top(gap);
    label(ui, &mut q, "Kapak rengi");
    let row = q.cut_top(40.0);
    for (i, r) in rect(row.x, row.y, row.w.min(48.0 * 12.0), row.h).columns(COVERS.len(), 6.0).into_iter().enumerate() {
        let on = d.draft.color == i;
        swatch(ui, r, rgb(COVERS[i].0), COVERS[i].1, on, act(Dia::Color(i)));
    }
    q.cut_top(gap);
    label(ui, &mut q, "Kilit");
    let row = q.cut_top(78.0);
    for ((l, name), r) in Lock::ALL.into_iter().zip(row.columns(Lock::ALL.len(), 7.0)) {
        let on = d.draft.lock == l;
        ui.p.fill(r, 13.0, if on { c.raised } else { c.well });
        if on {
            ui.p.stroke(r, 13.0, 2.0, c.accent);
        }
        let k = 0.72;
        let at = rect(r.cx() + 44.0 * k - 90.0, r.y + 31.0 - 0.6 * 100.0, 90.0, 100.0);
        ui.p.clip(rect(r.x + 3.0, r.y + 3.0, r.w - 6.0, 56.0));
        lock(ui.p, l, at, k, color(&d.draft), true);
        ui.p.unclip();
        if l == Lock::None {
            ui.p.icon(g::CLOSE, rect(r.x, r.y + 8.0, r.w, 44.0), 18.0, c.faint);
        }
        ui.center(name, rect(r.x, r.bottom() - 22.0, r.w, 18.0), 11.0, 400, if on { c.text } else { c.dim });
        ui.spot(r, name, 13.0, act(Dia::Lock(l))).role = Role::Radio(on);
    }
    q.cut_top(gap);
    label(ui, &mut q, "Sayfalar");
    let items: Vec<_> = Paper::ALL.iter().map(|(p, n)| (n.to_string(), d.draft.paper == *p, act(Dia::Paper(*p)))).collect();
    let row = q.cut_top(38.0);
    ui.segments(rect(row.x, row.y, row.w.min(400.0), row.h), &items);
    q.cut_top(gap);
    label(ui, &mut q, "Şifre");
    let row = q.cut_top(58.0);
    ui.p.fill(row, 15.0, c.card);
    let mut r = row.inset(14.0, 0.0);
    // Whoever does not know the old one must not be able to set another.
    let shut = d.draft.sealed && !d.locked();
    let (one, two) = match () {
        _ if d.fresh.is_some() => ("Şifre hazır", "Kaydet'e basınca günlük kilitlenir"),
        _ if d.bare => ("Şifre kaldırılacak", "Kaydet'e basınca günlük açık durur"),
        _ if shut => ("Kilitli", "Şifreyi değiştirmek için önce günlüğü aç"),
        _ if d.draft.sealed => ("Kilitli", "6 haneli şifreyle açılıyor"),
        _ => ("Açık", "İstersen 6 haneli bir şifreyle kilitle"),
    };
    if !shut {
        if (d.draft.sealed && !d.bare) || d.fresh.is_some() {
            ui.button(r.cut_right(100.0).center(100.0, 34.0), None, if d.fresh.is_some() { "Vazgeç" } else { "Kaldır" }, Kind::Quiet, act(Dia::Unsecure));
            r.cut_right(6.0);
        }
        let name = if sealed { "Değiştir" } else { "Şifre ekle" };
        ui.button(r.cut_right(130.0).center(130.0, 34.0), Some(g::KEY), name, if sealed { Kind::Normal } else { Kind::Primary }, act(Dia::Secure));
    }
    ui.p.icon(g::LOCK, r.cut_left(24.0), 16.0, if sealed { c.accent } else { c.faint });
    r.cut_left(8.0);
    ui.text(one, rect(r.x, r.y + 9.0, r.w, 20.0), 13.5, 600, c.text);
    ui.text(two, rect(r.x, r.y + 29.0, r.w, 18.0), 12.0, 400, c.dim);
    let mut foot = rect(x, a.h - 58.0, q.w, 40.0);
    ui.button(foot.cut_right(150.0), None, if new { "Oluştur ve aç" } else { "Kaydet" }, Kind::Primary, act(Dia::Save));
    foot.cut_right(8.0);
    ui.button(foot.cut_right(100.0), None, "Vazgeç", Kind::Quiet, act(Dia::Cancel));
    if !new {
        let label = if d.sure { "Evet, kalıcı olarak sil" } else { "Günlüğü sil" };
        ui.button(foot.cut_left(if d.sure { 200.0 } else { 130.0 }), Some(g::DELETE), label, if d.sure { Kind::Normal } else { Kind::Quiet }, act(Dia::Delete));
        foot.cut_left(8.0);
        if d.sure && d.said.is_empty() {
            ui.text("Geri alınamaz", foot, 12.5, 600, c.dim);
        }
    }
    said(ui, foot, Align::Left);
}
fn swatch(ui: &mut Ui, r: Rect, col: Color, name: &str, on: bool, a: Act) {
    let q = (r.w.min(r.h) / 2.0 - 4.0).min(15.0);
    if on {
        ui.p.stroke(rect(r.cx() - q - 4.0, r.cy() - q - 4.0, 2.0 * q + 8.0, 2.0 * q + 8.0), q + 4.0, 2.0, ui.c.accent);
    }
    ui.p.circle(r.cx(), r.cy(), q, col);
    ui.p.stroke(rect(r.cx() - q, r.cy() - q, 2.0 * q, 2.0 * q), q, 1.0, ui.c.text.alpha(0.25));
    let s = ui.spot(r.center(2.0 * q + 8.0, 2.0 * q + 8.0), name, q + 4.0, a);
    (s.role, s.tip) = (Role::Radio(on), Some(name.into()));
}

fn vault(ui: &mut Ui, a: Rect, step: Step) {
    let (st, c) = (ui.st, ui.c);
    let d = &st.desk;
    let at = Places::new(a.w, a.h);
    let draft = matches!(step, Step::Choose | Step::Again | Step::Question) && d.cover().is_none_or(|x| x.id == d.draft.id || !d.open) && !d.open;
    let b = if draft { Cover { title: st.draft(Field::DiaryTitle).trim().into(), ..d.draft.clone() } } else { d.cover().cloned().unwrap_or_default() };
    ui.text(&b.title, rect(26.0, 14.0, a.w - 100.0, 34.0), 20.0, 600, c.text);
    let foot = rect(at.left.x, a.h - 54.0, at.left.w * 2.0, 38.0);
    if matches!(step, Step::Answer | Step::Question) {
        let r = rect(at.left.x, at.left.cy() - 170.0, at.left.w - 18.0, 340.0);
        ui.p.fill(r, 22.0, c.card);
        let mut q = r.inset(24.0, 22.0);
        ui.p.icon(g::KEY, q.cut_top(30.0).cut_left(26.0), 22.0, c.accent);
        ui.text(if step == Step::Answer { "Şifreni mi unuttun?" } else { "Güvenlik sorusu" }, q.cut_top(32.0), 19.0, 600, c.text);
        let why = if step == Step::Answer {
            "Soruna doğru cevabı ver, yeni bir şifre seçersin. Büyük küçük harf, boşluk ve ş, ç gibi harfler fark etmez."
        } else {
            "Şifreni unutursan bu sorunun cevabıyla açarsın. Yalnız senin bileceğin bir cevap yaz."
        };
        let h = ui.para(why, rect(q.x, q.y, q.w, 60.0), 13.0, c.dim);
        q.cut_top(h + 16.0);
        let mut row = q.cut_top(44.0);
        ui.p.fill(row, 13.0, c.well);
        if step == Step::Question {
            ui.icon_button(row.cut_left(40.0).center(32.0, 32.0), g::LEFT, "Önceki soru", act(Dia::Question(false)));
            ui.icon_button(row.cut_right(40.0).center(32.0, 32.0), g::RIGHT, "Sonraki soru", act(Dia::Question(true)));
            ui.center(QUESTIONS[d.question], row, 13.5, 600, c.text);
        } else {
            ui.center(&d.asked, row.inset(10.0, 0.0), 13.5, 600, c.text);
        }
        q.cut_top(10.0);
        ui.field(q.cut_top(42.0), Field::DiaryAnswer, "Cevabın", None, 14.0);
        q.cut_top(6.0);
        said(ui, q.cut_top(24.0), Align::Left);
        ui.button(rect(r.right() - 24.0 - 130.0, r.bottom() - 60.0, 130.0, 38.0), None, if step == Step::Answer { "Aç" } else { "Tamam" }, Kind::Primary, act(Dia::Save));
        ui.button(rect(r.x + 16.0, r.bottom() - 60.0, 100.0, 38.0), None, "Vazgeç", Kind::Quiet, act(Dia::Cancel));
    } else {
        let swings = d.swing.is_some_and(|s| s.2 == Swing::Door);
        shade(ui.p, at.door, 18.0, 1.6);
        if swings {
            inside(ui.p, at.door, &b);
        } else {
            door(ui.p, at.door, d);
            for (r, ch) in keys(at.door) {
                match ch {
                    '<' => ui.spot(r, "Son rakamı sil", 11.0, act(Dia::Back)).glow = Some(11.0),
                    '?' if step != Step::Enter => {}
                    '?' => ui.spot(r, "Şifremi unuttum", 11.0, act(Dia::Forgot)).tip = Some("Şifremi unuttum".into()),
                    _ => ui.spot(r, &ch.to_string(), 11.0, act(Dia::Digit(ch))).glow = Some(11.0),
                }
            }
        }
        let line = match step {
            Step::Enter => "6 haneli şifreni gir",
            Step::Choose => "6 haneli yeni şifreni seç",
            _ => "Aynı şifreyi bir daha gir",
        };
        if d.said.is_empty() && !d.busy && !swings {
            ui.center(line, rect(at.door.x, at.door.bottom() + 6.0, at.door.w, 26.0), 13.5, 600, c.dim);
        }
        said(ui, rect(at.door.x - 20.0, at.door.bottom() + 6.0, at.door.w + 40.0, 26.0), Align::Center);
        let mut f = foot;
        safe_card(ui, rect(a.w - PANEL - 14.0, HEAD, PANEL, a.h - HEAD - 16.0), &b, step);
        ui.button(f.cut_left(90.0), Some(g::BACK), "Geri", Kind::Quiet, act(Dia::Cancel));
    }
    let r = at.half(false);
    shade(ui.p, r, 12.0, 1.4);
    cover(ui.p, r, &Cover { sealed: true, lock: if b.lock == Lock::None { Lock::Padlock } else { b.lock }, ..b });
}

/// Beside the safe: whose book it is, or what a password means.
fn safe_card(ui: &mut Ui, r: Rect, b: &Cover, step: Step) {
    let c = ui.c;
    ui.p.fill(r, 20.0, c.card);
    let mut q = r.inset(16.0, 16.0);
    ui.p.icon(g::LOCK, q.cut_top(30.0).cut_left(24.0), 20.0, c.accent);
    q.cut_top(4.0);
    let mut lines: Vec<String> = vec![];
    if step == Step::Enter {
        ui.text("Kilitli günlük", q.cut_top(26.0), 15.0, 600, c.text);
        lines.push(if b.memories == 0 { "Henüz anı yok".into() } else { format!("İçinde {} anı var", b.memories) });
        if let Some(d) = Date::parse(&b.last) {
            lines.push(format!("Son yazı: {} {}", d.d, month(d.m)));
        }
        lines.push("Tuşlara tıkla ya da klavyeden yaz.".into());
        ui.button(q.cut_bottom(38.0), None, "Şifremi unuttum", Kind::Normal, act(Dia::Forgot));
    } else {
        ui.text("Şifren", q.cut_top(26.0), 15.0, 600, c.text);
        lines.push("6 rakam seç. Doğum günü gibi kolay bulunan bir sayı olmasın.".into());
        lines.push("Unutursan birazdan seçeceğin güvenlik sorusuyla açarsın.".into());
        lines.push("İkisini de unutursan günlüğü kimse açamaz, Smooth da açamaz.".into());
    }
    for l in lines {
        let h = ui.para(&l, q, 12.5, c.dim);
        q.cut_top(h + 10.0);
    }
}

fn open(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let d = &st.desk;
    let at = Places::new(a.w, a.h);
    let k = at.k;
    let Some(b) = d.cover() else { return };
    let mut head = rect(26.0, 14.0, a.w - 90.0, 34.0);
    ui.icon_button(head.cut_right(36.0).center(32.0, 32.0), g::EDIT, "Kapak ve kilit", act(Dia::Edit(b.id))).tip = Some("Kapak ve kilit".into());
    let w = ui.p.measure(&b.title, 20.0, 600).min(head.w - 120.0) + 6.0;
    ui.text(&b.title, head.cut_left(w), 20.0, 600, c.text);
    head.cut_left(8.0);
    if d.locked() {
        ui.p.icon(g::LOCK, head.cut_left(18.0), 14.0, c.accent);
        ui.text("Kilitli", head, 12.5, 400, c.dim);
    }
    let covers = d.swing.is_some_and(|s| matches!(s.2, Swing::Cover(..)));
    let (left, right) = pages(d.spread);
    let on = |i: usize| st.field == Some(Field::Leaf(i));
    if !covers {
        shade(ui.p, rect(at.half(true).x, at.half(true).y, at.half(true).w * 2.0, at.half(true).h), 8.0, 1.4);
        half(ui.p, st, at.half(true), k, true, d.spread, left.is_none_or(|l| !on(l)));
    }
    half(ui.p, st, at.half(false), k, false, d.spread, !on(right));
    if !covers {
        for (i, r) in [left.map(|l| (l, at.left)), Some((right, at.right))].into_iter().flatten() {
            leaf(ui, i, r, k);
        }
        let side = |r: Rect, right: bool| rect(if right { r.right() + RIM * k + 7.0 } else { r.x - RIM * k - 47.0 }, r.cy() - 20.0, 40.0, 40.0);
        let arrow = |ui: &mut Ui, r: Rect, glyph, name: &str, turn: bool, live: bool| {
            ui.p.fill(r, 20.0, if live { c.track } else { c.well });
            ui.p.icon(glyph, r, 15.0, if live { c.text } else { c.faint });
            if live {
                ui.spot(r, name, 20.0, act(Dia::Turn(turn)));
            }
        };
        if d.spread > 0 {
            arrow(ui, side(at.left, false), g::LEFT, "Önceki sayfa", false, true);
        }
        arrow(ui, side(at.right, true), g::RIGHT, "Sonraki sayfa", true, d.book.goes_on(d.spread));
    }
    let foot = rect(at.left.x, a.h - 52.0, at.left.w * 2.0, 40.0);
    ui.button(foot.center(150.0, 40.0), Some(g::CHECK), "Bitir", Kind::Primary, act(Dia::Finish)).tip = Some("Tarihi ve saatiyle arşivler, günlüğü kapatır".into());
    tools(ui, rect(a.w - PANEL - 14.0, HEAD, PANEL, a.h - HEAD - 16.0));
}
/// What a page is besides its picture: a field, stickers that can be moved, and what can be done with the chosen one.
fn leaf(ui: &mut Ui, i: usize, r: Rect, k: f32) {
    let st = ui.st;
    let d = &st.desk;
    let f = Field::Leaf(i);
    let blank = Leaf::default();
    let l = d.book.leaves.get(i).unwrap_or(&blank);
    let a = rect(r.x + TEXT.0 * k, r.y + TEXT.1 * k, TEXT_W * k, LINES as f32 * LINE * k);
    let s = ui.spot(r, &format!("Sayfa {}", i + 1), 3.0, Act::Field(f));
    (s.role, s.glow) = (Role::Field, None);
    ui.out.edits.push((f, a, k));
    let on = st.field == Some(f);
    if let Some(t) = st.drafts.get(&f).filter(|_| on) {
        let (sh, w, how) = (ui.p.shared(), a.w, script(l, k));
        let text = t.display_text();
        let ink = rgb(INKS[l.ink].0);
        let marks = |a0: usize, b0: usize| sh.script_marks(&text, &how, w, a0, b0);
        let (m, n) = t.selection();
        if t.preedit_range().is_none() && m != n {
            for r in marks(m, n) {
                ui.p.fill(r.offset(a.x, a.y), 2.0, rgb(0x5a8fd8).alpha(0.32));
            }
        }
        ui.p.script(&text, rect(a.x, a.y, w, r.h), &how, ink);
        if let Some((m, n)) = t.preedit_range() {
            for r in marks(m, n) {
                ui.p.fill(rect(a.x + r.x, a.y + r.bottom() - 3.0 * k, r.w, 1.5), 0.5, ink);
            }
        }
        let c = sh.script_caret(&text, &how, w, t.display_caret());
        ui.out.caret = Some(rect(a.x + c.x, a.y + c.y + 4.0 * k, 1.6, c.h - 6.0 * k));
    }
    if l.blank() && !on && i == d.leaf {
        ui.p.text("Yazmaya başla…", rect(a.x, a.y, a.w, LINE * k), Ui::style(14.0 * k, 400, FAINT, Align::Left));
    }
    for (n, s) in l.stickers.iter().enumerate() {
        let q = s.size as f32 * k * 1.35;
        let r = rect(r.x + r.w * s.x as f32 / 1000.0 - q / 2.0, r.y + r.h * s.y as f32 / 1000.0 - q / 2.0, q, q);
        ui.spot(r, "Sticker", 8.0, act(Dia::Sticker(i, n))).glow = None;
        if d.picked == Some((i, n)) {
            ui.p.stroke(r, 8.0, 1.5, rgb(0x3b6cb0));
            let bar = rect((r.cx() - 48.0).clamp(4.0, ui.p.area().w - 100.0), if r.bottom() + 36.0 < ui.p.area().h { r.bottom() + 5.0 } else { r.y - 35.0 }, 96.0, 30.0);
            ui.p.fill(bar, 15.0, rgb(0x2a2d33));
            for ((x, glyph, name), a) in
                bar.columns(3, 0.0).into_iter().zip([("−", "Küçült", Dia::Grow(false)), ("+", "Büyüt", Dia::Grow(true)), ("×", "Kaldır", Dia::Peel)]).map(|(x, (gl, n, a))| ((x, gl, n), a))
            {
                put(ui.p, glyph, x, 17.0, 600, Color::WHITE, Align::Center);
                ui.spot(x, name, 15.0, act(a));
            }
        }
    }
}

fn tools(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let d = &st.desk;
    ui.p.fill(r, 20.0, c.card);
    let mut q = r.inset(11.0, 11.0);
    let items: Vec<_> = [(Tool::Letters, "Yazı"), (Tool::Stickers, "Sticker"), (Tool::Memories, "Anılar")].into_iter().map(|(t, n)| (n.to_string(), d.tool == t, act(Dia::Tool(t)))).collect();
    ui.segments(q.cut_top(36.0), &items);
    q.cut_top(10.0);
    let l = d.book.leaves.get(d.leaf).cloned().unwrap_or_default();
    match d.tool {
        Tool::Letters => {
            let rest = 24.0 + 36.0 + 24.0 + 72.0 + 8.0;
            let h = ((q.h - rest) / FONTS.len() as f32).min(38.0);
            for (i, (family, name, by)) in FONTS.into_iter().enumerate() {
                let r = q.cut_top(h).inset(0.0, 1.5);
                let on = l.font == i;
                if on {
                    ui.p.fill(r, 10.0, c.raised);
                }
                let line = r.h;
                ui.p.script(name, rect(r.x + 12.0, r.y - 2.5, r.w - 16.0, r.h), &Script { family, size: 15.0 * by, line }, if on { c.text } else { c.dim });
                if on {
                    ui.p.icon(g::CHECK, rect(r.right() - 28.0, r.y, 20.0, r.h), 12.0, c.accent);
                }
                ui.spot(r, name, 10.0, act(Dia::Font(i))).role = Role::Radio(on);
            }
            q.cut_top(8.0);
            ui.text("Boy", q.cut_top(22.0), 12.0, 600, c.dim);
            let items: Vec<_> = ["Küçük", "Orta", "Büyük"].iter().enumerate().map(|(i, n)| (n.to_string(), l.size == i, act(Dia::Size(i)))).collect();
            ui.segments(q.cut_top(34.0), &items);
            q.cut_top(6.0);
            ui.text("Yazı rengi", q.cut_top(22.0), 12.0, 600, c.dim);
            for (row, inks) in INKS.chunks(6).enumerate() {
                for (i, r) in q.cut_top(33.0).columns(6, 0.0).into_iter().enumerate() {
                    let n = row * 6 + i;
                    swatch(ui, r, rgb(inks[i].0), inks[i].1, l.ink == n, act(Dia::Ink(n)));
                }
            }
        }
        Tool::Stickers => {
            for (row, all) in STICKERS.chunks(4).enumerate() {
                for (i, r) in q.cut_top(48.0).columns(4, 0.0).into_iter().take(all.len()).enumerate() {
                    emoji(ui.p, all[i], r.cx(), r.cy(), 25.0);
                    ui.spot(r.inset(1.0, 1.0), &format!("Sticker {}", all[i]), 12.0, act(Dia::Stick(row * 4 + i)));
                }
            }
            q.cut_top(8.0);
            ui.para("Tıklayınca sayfaya yapışır. Sürükleyip taşı, seçince büyüt, küçült ya da kaldır.", q, 12.0, c.dim);
        }
        Tool::Memories => {
            let all = d.book.memories();
            if all.is_empty() {
                ui.para("Henüz anı yok. Yazıp Bitir'e basınca yazdıkların tarihi ve saatiyle burada durur.", q.inset(4.0, 6.0), 12.5, c.dim);
                return;
            }
            ui.out.body = Some((rect(q.x - 4.0, q.y, q.w + 8.0, q.h), list(&all).last().map_or(0.0, |x| x.0 + x.1) + 8.0));
        }
    }
}
/// The bubbles with their months: where each is, how high, and which memory it is.
fn list(all: &[Memory]) -> Vec<(f32, f32, Option<usize>)> {
    let (mut y, mut out, mut last) = (0.0, vec![], None);
    for (i, m) in all.iter().enumerate() {
        let d = Date::of(m.at);
        if last.replace((d.y, d.m)) != Some((d.y, d.m)) {
            out.push((y, 28.0, None));
            y += 28.0;
        }
        out.push((y, 46.0, Some(i)));
        y += 46.0;
    }
    out
}
fn memories(ui: &mut Ui) {
    let (st, c, w) = (ui.st, ui.c, ui.p.area().w);
    let all = st.desk.book.memories();
    let (l, r) = pages(st.desk.spread);
    let rows = list(&all);
    for (n, (y, h, i)) in rows.iter().enumerate() {
        let a = rect(4.0, *y, w - 8.0, *h);
        let Some(i) = i else {
            if let Some(m) = rows.get(n + 1).and_then(|x| all.get(x.2?)) {
                let d = Date::of(m.at);
                ui.text(&format!("{} {}", smooth_core::i18n::capital(month(d.m)), d.y), a.inset(8.0, 0.0), 12.0, 600, c.dim);
            }
            continue;
        };
        let m = &all[*i];
        let (d, a) = (Date::of(m.at), a.inset(0.0, 3.0));
        let here = Some(m.leaf) == l || m.leaf == r;
        ui.p.fill(a, a.h / 2.0, if here { c.accent.alpha(0.28) } else { c.track });
        let mut q = a.inset(10.0, 0.0);
        let face = q.cut_left(26.0);
        match m.mood {
            Some(m) => emoji(ui.p, MOODS[m].0, face.cx(), face.cy(), 17.0),
            None => ui.p.circle(face.cx(), face.cy(), 4.0, c.accent),
        }
        q.cut_left(6.0);
        let time = st.clock(smooth_core::date::minutes(m.at));
        ui.right(&time, q.inset(4.0, 0.0), 12.0, 400, c.dim);
        ui.text(&format!("{} {} {}", d.d, month(d.m), weekday_short(d.weekday())), rect(q.x, q.y, q.w - 42.0, q.h), 12.5, 600, c.text);
        ui.spot(a, &st.moment(m.at), a.h / 2.0, act(Dia::Go(m.leaf)));
    }
}
