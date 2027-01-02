//! What moves behind the weather. `smooth_core::air` says what there is; here it gets its colours, and becomes a still picture where nothing may move.
use smooth_compose::air::Grain;
use smooth_compose::Painter;
use smooth_core::air::{air, Look, Mote, Scene, Track};
use smooth_core::color::{rgb, Color};
use smooth_core::feeds::Sky;
use std::time::Duration;

/// A moment at which nothing is at the edge of its loop.
const STILL: f32 = 3.1;

/// Dark glass is lit, and light glass is shaded: white clouds could not be seen on it. By night everything is colder and darker.
fn color(look: Look, s: Scene, dark: bool) -> Color {
    let clear = matches!(s.sky, Sky::Clear | Sky::Partly);
    match (look, dark) {
        (Look::Dome, true) => match (s.day, clear) {
            (true, true) => rgb(0x2f7fd6),
            (true, false) => rgb(0x5f7590),
            (false, true) => rgb(0x1b2a6e),
            (false, false) => rgb(0x131c38),
        },
        (Look::Dome, false) => match (s.day, clear) {
            (true, true) => rgb(0x7cc0ff),
            (true, false) => rgb(0xa9b9cc),
            (false, true) => rgb(0x8a97dc),
            (false, false) => rgb(0x8c96b8),
        },
        (Look::Sun, true) => rgb(0xffc04a),
        (Look::Sun, false) => rgb(0xffae1f),
        (Look::Ray, true) => rgb(0xffdc8c),
        (Look::Ray, false) => rgb(0xffa51a),
        (Look::Moon, true) => rgb(0xc4d4ff),
        (Look::Moon, false) => rgb(0x6f8fd0),
        (Look::Cloud, true) => rgb(if s.day { 0xd6e0ee } else { 0x8292bd }),
        (Look::Cloud, false) => rgb(if s.day { 0x7d91ad } else { 0x56628c }),
        (Look::Star | Look::Trail | Look::Flake | Look::Flash, true) => Color::WHITE,
        (Look::Star | Look::Trail | Look::Flake, false) => rgb(0x5874ac),
        (Look::Flash, false) => rgb(0xffe08a),
        (Look::Bolt, true) => rgb(0xfff3c4),
        (Look::Bolt, false) => rgb(0xe08a00),
        (Look::Drop | Look::Splash, true) => rgb(if s.day { 0xb4d8ff } else { 0x8fb6f2 }),
        (Look::Drop | Look::Splash, false) => rgb(0x2f6fbd),
    }
}
fn soft(look: Look) -> bool {
    !matches!(look, Look::Drop | Look::Flash | Look::Bolt)
}

/// On its way over a panel. `still`: as it is at one moment.
pub fn moving(cx: &smooth_compose::Gfx, k: f32, s: Scene, size: (f32, f32), dark: bool, still: bool) -> windows::core::Result<windows::UI::Composition::ContainerVisual> {
    let mut motes = air(s, size);
    if still {
        for m in &mut motes {
            for t in [&mut m.x, &mut m.y, &mut m.light, &mut m.lean] {
                *t = Track::still(t.at(STILL));
            }
        }
    }
    let run = |t: &Track| Duration::from_secs_f32(t.secs);
    smooth_compose::air::air(
        cx,
        k,
        motes.iter().map(|m| Grain {
            soft: soft(m.look),
            color: color(m.look, s, dark),
            size: m.size,
            lean: (run(&m.lean), &m.lean.keys),
            x: (run(&m.x), &m.x.keys),
            y: (run(&m.y), &m.y.keys),
            light: (run(&m.light), &m.light.keys),
        }),
    )
}

/// The same, painted: about as the compositor shows it.
pub fn picture(p: &mut Painter, s: Scene, dark: bool) {
    let a = p.area();
    p.clip(a);
    for m in air(s, (a.w, a.h)) {
        let (x, y, light) = (m.x.at(STILL), m.y.at(STILL), m.light.at(STILL));
        one(p, &m, x, y, color(m.look, s, dark), light);
    }
    p.unclip();
}
fn one(p: &mut Painter, m: &Mote, x: f32, y: f32, c: Color, light: f32) {
    let (w, h) = m.size;
    if light <= 0.0 {
        return;
    }
    let lean = m.lean.at(STILL);
    if !soft(m.look) {
        if m.look == Look::Flash {
            return p.fill(smooth_core::Rect { x: x - w / 2.0, y: y - h / 2.0, w, h }, 0.0, c.alpha(light));
        }
        let (s, k) = lean.to_radians().sin_cos();
        let (dx, dy) = (s * h / 2.0, k * h / 2.0);
        return p.line((x + dx, y - dy), (x - dx, y + dy), w, c.alpha(light));
    }
    // Many thin ones on top of each other, which get smaller, come to the brightness that the light has there.
    let rings = if w.max(h) < 10.0 { 4 } else { 24 };
    let bright = |t: f32| {
        let at = [(0.0, 1.0), (0.35, 0.62), (0.7, 0.18), (1.0, 0.0)];
        let i = at.iter().rposition(|s| s.0 <= t).unwrap_or(0).min(2);
        light * (at[i].1 + (at[i + 1].1 - at[i].1) * (t - at[i].0) / (at[i + 1].0 - at[i].0))
    };
    let mut there = 0.0;
    for i in (0..rings).rev() {
        let t = (i as f32 + 0.5) / rings as f32;
        let (to, q) = (bright(t), (i + 1) as f32 / rings as f32);
        let a = ((to - there) / (1.0 - there)).clamp(0.0, 1.0);
        if lean != 0.0 {
            // Long and thin, so a line is near enough.
            let (s, k) = lean.to_radians().sin_cos();
            let half = (w - h).max(0.0) * q / 2.0;
            p.line((x - k * half, y - s * half), (x + k * half, y + s * half), h * q, c.alpha(a));
            there = to;
            continue;
        }
        let r = smooth_core::Rect { x: x - w * q / 2.0, y: y - h * q / 2.0, w: w * q, h: h * q };
        p.fill(r, r.w.min(r.h) / 2.0, c.alpha(a));
        there = to;
    }
}
