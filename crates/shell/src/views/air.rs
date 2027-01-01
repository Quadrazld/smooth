//! What moves behind the weather. `smooth_core::air` says what there is; here it gets its colours, and becomes a still picture where nothing may move.
use smooth_compose::air::Grain;
use smooth_compose::Painter;
use smooth_core::air::{air, Look, Mote, Track};
use smooth_core::color::{rgb, Color};
use smooth_core::feeds::Sky;
use std::time::Duration;

/// A moment at which nothing is at the edge of its loop.
const STILL: f32 = 3.1;

/// Dark glass is lit, and light glass is shaded: white clouds could not be seen on it.
fn color(look: Look, dark: bool) -> Color {
    match (look, dark) {
        (Look::Sun, true) => rgb(0xffc35c),
        (Look::Sun, false) => rgb(0xffb02e),
        (Look::Moon, true) => rgb(0xb9cdf5),
        (Look::Moon, false) => rgb(0x6f8fd0),
        (Look::Cloud, true) => rgb(0xc8d4e6),
        (Look::Cloud, false) => rgb(0x7d91ad),
        (Look::Star | Look::Flake | Look::Flash, true) => Color::WHITE,
        (Look::Star | Look::Flake, false) => rgb(0x6c86b4),
        (Look::Flash, false) => rgb(0xffe08a),
        (Look::Drop, true) => rgb(0xa9cdf7),
        (Look::Drop, false) => rgb(0x3f7cc4),
    }
}
fn soft(look: Look) -> bool {
    !matches!(look, Look::Drop | Look::Flash)
}

/// On its way over a panel. `still`: as it is at one moment.
pub fn moving(cx: &smooth_compose::Gfx, k: f32, (sky, day): (Sky, bool), size: (f32, f32), dark: bool, still: bool) -> windows::core::Result<windows::UI::Composition::ContainerVisual> {
    let mut motes = air(sky, day, size);
    if still {
        for m in &mut motes {
            for t in [&mut m.x, &mut m.y, &mut m.light] {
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
            color: color(m.look, dark),
            size: m.size,
            lean: m.lean,
            x: (run(&m.x), &m.x.keys),
            y: (run(&m.y), &m.y.keys),
            light: (run(&m.light), &m.light.keys),
        }),
    )
}

/// The same, painted: about as the compositor shows it.
pub fn picture(p: &mut Painter, sky: (Sky, bool), dark: bool) {
    let a = p.area();
    p.clip(a);
    for m in air(sky.0, sky.1, (a.w, a.h)) {
        let (x, y, light) = (m.x.at(STILL), m.y.at(STILL), m.light.at(STILL));
        one(p, &m, x, y, color(m.look, dark), light);
    }
    p.unclip();
}
fn one(p: &mut Painter, m: &Mote, x: f32, y: f32, c: Color, light: f32) {
    let (w, h) = m.size;
    if !soft(m.look) {
        let (s, k) = m.lean.to_radians().sin_cos();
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
        let r = smooth_core::Rect { x: x - w * q / 2.0, y: y - h * q / 2.0, w: w * q, h: h * q };
        p.fill(r, r.w.min(r.h) / 2.0, c.alpha(a));
        there = to;
    }
}
