//! What is in the air behind the weather: sun, stars, clouds, fog, rain and snow. Here it is only said what there is and how it moves, in
//! loops; the compositor carries it out, and a picture can be made of any moment.

use crate::feeds::Sky;

/// A number that runs in a loop: the part of the time, and what it is then. In between it goes straight.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub secs: f32,
    pub keys: Vec<(f32, f32)>,
}
impl Track {
    pub fn still(v: f32) -> Track {
        Track { secs: 1.0, keys: vec![(0.0, v)] }
    }
    /// From one to the other and again from the beginning. `phase`: how far it has come already.
    fn run(a: f32, b: f32, secs: f32, phase: f32) -> Track {
        let (p, now) = (phase.clamp(0.0, 0.99), a + (b - a) * phase.clamp(0.0, 0.99));
        let keys = if p < 0.01 { vec![(0.0, a), (1.0, b)] } else { vec![(0.0, now), (1.0 - p, b), (1.0 - p + 0.0005, a), (1.0, now)] };
        Track { secs, keys }
    }
    /// To and fro.
    fn wave(mid: f32, by: f32, secs: f32, phase: f32) -> Track {
        const PARTS: usize = 16;
        let at = |i: usize| (phase + i as f32 / PARTS as f32) * std::f32::consts::TAU;
        Track { secs, keys: (0..=PARTS).map(|i| (i as f32 / PARTS as f32, mid + by * at(i).sin())).collect() }
    }
    pub fn moves(&self) -> bool {
        self.keys.len() > 1
    }
    /// What it is after so many seconds.
    pub fn at(&self, t: f32) -> f32 {
        let part = (t / self.secs.max(0.01)).rem_euclid(1.0);
        let next = self.keys.iter().position(|k| k.0 >= part).unwrap_or(self.keys.len() - 1);
        let (a, b) = (self.keys[next.saturating_sub(1)], self.keys[next]);
        if b.0 <= a.0 {
            return b.1;
        }
        a.1 + (b.1 - a.1) * (part - a.0) / (b.0 - a.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The colour of the whole sky, from above.
    Dome,
    /// Round and soft: light around the sun or the moon.
    Sun,
    Moon,
    /// Light that reaches out of the sun, to both sides of it.
    Ray,
    /// A part of a cloud, or of the fog.
    Cloud,
    Star,
    /// A star that falls.
    Trail,
    Drop,
    /// Where a drop has come down.
    Splash,
    Flake,
    /// A piece of lightning.
    Bolt,
    /// Lightning: everything is bright for a moment.
    Flash,
}
/// The weather as it is seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    pub sky: Sky,
    pub day: bool,
    /// 0 a little, 1 as usual, 2 a lot.
    pub force: u8,
    /// In steps of 10 km/h.
    pub wind: u8,
}
/// One thing in the air. `x` and `y` are its middle.
#[derive(Clone, Debug, PartialEq)]
pub struct Mote {
    pub look: Look,
    pub size: (f32, f32),
    /// Leans by so many degrees.
    pub lean: Track,
    pub x: Track,
    pub y: Track,
    pub light: Track,
}

/// The same every time, so that nothing jumps when it is painted again.
struct Dice(u32);
impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }
}

/// There is never more than this.
pub const MOST: usize = 230;

/// A piece that stays where it is.
fn spot(look: Look, size: (f32, f32), (x, y): (f32, f32), light: Track) -> Mote {
    Mote { look, size, lean: Track::still(0.0), x: Track::still(x), y: Track::still(y), light }
}
fn dome(v: &mut Vec<Mote>, (w, h): (f32, f32), light: f32) {
    v.push(spot(Look::Dome, (w * 2.2, h * 1.9), (w / 2.0, 0.0), Track::wave(light, light * 0.08, 14.0, 0.0)));
}
fn stars(v: &mut Vec<Mote>, d: &mut Dice, (w, h): (f32, f32), n: usize) {
    for i in 0..n {
        // They are soft, so much less of them is seen. A few are near.
        let near = i % 9 == 0;
        let s = if near { d.between(8.0, 11.0) } else { d.between(3.0, 6.0) };
        let bright = if near { 0.95 } else { d.between(0.45, 0.95) };
        v.push(spot(Look::Star, (s, s), (d.between(0.0, w), h * d.roll().powf(1.5)), Track::wave(bright * 0.55, bright * 0.45, d.between(2.0, 5.0), d.roll())));
    }
}
/// Now and then, along the upper part.
fn falling(v: &mut Vec<Mote>, (w, _): (f32, f32)) {
    for (x, y, secs, at) in [(w * 0.92, 14.0, 13.0, 0.18), (w * 0.62, 6.0, 21.0, 0.66)] {
        const AWAY: (f32, f32) = (-150.0, 62.0);
        let end = at + 0.9 / secs;
        let go = |from: f32, by: f32| Track { secs, keys: vec![(0.0, from), (at, from), (end, from + by), (1.0, from + by)] };
        let light = Track { secs, keys: vec![(0.0, 0.0), (at, 0.0), (at + 0.2 / secs, 0.9), (end, 0.0), (1.0, 0.0)] };
        v.push(Mote { look: Look::Trail, size: (54.0, 2.6), lean: Track::still((AWAY.1 / AWAY.0).atan().to_degrees()), x: go(x, AWAY.0), y: go(y, AWAY.1), light });
    }
}
fn shine(v: &mut Vec<Mote>, day: bool, (w, _): (f32, f32), strong: f32) {
    let look = if day { Look::Sun } else { Look::Moon };
    let (x, y) = (w * 0.13, 42.0);
    // A wide light that breathes, and smaller ones in it.
    for (size, light, secs) in [(430.0, 0.5, 9.0), (210.0, 0.55, 6.0), (104.0, 0.8, 4.5)] {
        let light = light * strong * if day { 1.0 } else { 0.62 };
        v.push(spot(look, (size, size), (x, y), Track::wave(light, light * 0.18, secs, 0.0)));
    }
    if day {
        // Each goes through the middle of the sun, so that half a turn is a whole loop.
        const RAYS: usize = 7;
        for i in 0..RAYS {
            let lean = i as f32 * 180.0 / RAYS as f32;
            let (long, thick) = if i % 2 == 0 { (330.0, 15.0) } else { (236.0, 10.0) };
            let light = Track::wave(0.5 * strong, 0.22 * strong, 5.0 + i as f32 * 0.7, i as f32 / RAYS as f32);
            v.push(Mote { lean: Track::run(lean, lean + 180.0, 75.0, 0.0), ..spot(Look::Ray, (long, thick), (x, y), light) });
        }
    }
}
/// Each cloud is some soft spots that go the same way. `quick`: how much the wind drives them.
fn clouds(v: &mut Vec<Mote>, d: &mut Dice, (w, h): (f32, f32), n: usize, low: f32, light: f32, quick: f32) {
    for i in 0..n {
        let big = d.between(0.85, 1.4);
        let (y, secs) = (d.between(0.04, low) * h, d.between(40.0, 70.0) / quick);
        let phase = (i as f32 + d.between(0.1, 0.7)) / n as f32;
        let reach = 150.0 * big;
        for (dx, dy, pw, ph) in [(-58.0, 8.0, 120.0, 56.0), (-16.0, -8.0, 130.0, 84.0), (34.0, -2.0, 120.0, 70.0), (70.0, 10.0, 100.0, 46.0)] {
            let dx = dx * big;
            v.push(Mote { x: Track::run(-reach + dx, w + reach + dx, secs, phase), ..spot(Look::Cloud, (pw * big, ph * big), (0.0, y + dy * big), Track::still(light)) });
        }
    }
}
/// Those far away are thin and slow. `aside`: how far the wind takes them on their way down.
fn rain(v: &mut Vec<Mote>, d: &mut Dice, (w, h): (f32, f32), n: usize, force: u8, aside: f32) {
    let heavy = [0.75, 1.0, 1.25][force.min(2) as usize];
    for i in 0..n {
        let near = d.roll().powf(1.4);
        let long = (11.0 + 19.0 * near) * heavy;
        let (from, to, phase) = (-long, h + long, d.roll());
        let secs = (1.15 - 0.55 * near) / heavy.sqrt();
        let x = (i as f32 + d.roll()) / n as f32 * (w + h * aside);
        v.push(Mote {
            lean: Track::still(aside.atan().to_degrees()),
            x: Track::run(x, x - (to - from) * aside, secs, phase),
            y: Track::run(from, to, secs, phase),
            ..spot(Look::Drop, (1.1 + 1.1 * near, long), (0.0, 0.0), Track::still(0.28 + 0.45 * near))
        });
    }
    // On the lower rim.
    for i in 0..n / 7 {
        let at = d.between(0.1, 0.8);
        let keys = vec![(0.0, 0.0), (at, 0.0), (at + 0.04, 0.75), (at + 0.18, 0.0), (1.0, 0.0)];
        let x = (i as f32 + d.roll()) / (n / 7) as f32 * w;
        v.push(spot(Look::Splash, (d.between(16.0, 30.0), 6.0), (x, h - d.between(3.0, 9.0)), Track { secs: d.between(0.9, 1.7), keys }));
    }
}
fn snow(v: &mut Vec<Mote>, d: &mut Dice, (w, h): (f32, f32), n: usize, aside: f32) {
    for i in 0..n {
        let near = d.roll();
        let s = 5.0 + 9.0 * near;
        let (x, secs, phase) = ((i as f32 + d.roll()) / n as f32 * (w + h * aside), 12.0 - 6.0 * near, d.roll());
        // It sways, or the wind takes it along.
        let x = if aside > 0.3 { Track::run(x, x - (h + 2.0 * s) * aside, secs, phase) } else { Track::wave(x, d.between(8.0, 22.0), d.between(4.0, 7.0), d.roll()) };
        v.push(Mote { x, y: Track::run(-s, h + s, secs, phase), ..spot(Look::Flake, (s, s), (0.0, 0.0), Track::still(0.6 + 0.4 * near)) });
    }
}
fn fog(v: &mut Vec<Mote>, d: &mut Dice, (w, h): (f32, f32)) {
    for i in 0..11 {
        let y = h * (i as f32 + 0.3) / 11.0;
        let light = Track::wave(0.36, 0.13, d.between(8.0, 14.0), d.roll());
        v.push(Mote { x: Track::wave(w * d.between(0.25, 0.75), w * 0.3, d.between(15.0, 26.0), d.roll()), ..spot(Look::Cloud, (w * d.between(1.0, 1.5), h * 0.2), (0.0, y), light) });
    }
}
/// Twice shortly after each other, and then not for a while. `at`: when in the loop.
fn strike(at: f32, secs: f32, most: f32) -> Track {
    let keys = [(0.0, 0.0), (0.05, 1.0), (0.2, 0.15), (0.28, 0.7), (0.8, 0.0)].map(|(s, v)| (at + s / secs, v * most));
    Track { secs, keys: std::iter::once((0.0, 0.0)).chain(keys).chain([(1.0, 0.0)]).collect() }
}
fn lightning(v: &mut Vec<Mote>, d: &mut Dice, size: (f32, f32), force: u8) {
    let secs = [11.0, 8.5, 6.0][force.min(2) as usize];
    for (at, x) in [(0.22, 0.56), (0.7, 0.84)] {
        v.push(spot(Look::Flash, size, (size.0 / 2.0, size.1 / 2.0), strike(at, secs, 0.26)));
        // Down from the clouds in a few steps, each to the other side, with a small one that leaves it.
        let (mut from, mut side) = ((size.0 * x, 0.0), -1.0);
        for i in 0..6 {
            let to = (from.0 + side * d.between(6.0, 20.0), from.1 + d.between(20.0, 32.0));
            piece(v, from, to, 3.4 - i as f32 * 0.4, strike(at, secs, 0.95));
            if i == 2 {
                piece(v, to, (to.0 - side * 24.0, to.1 + 30.0), 1.4, strike(at, secs, 0.6));
            }
            (from, side) = (to, -side);
        }
    }
}
fn piece(v: &mut Vec<Mote>, a: (f32, f32), b: (f32, f32), thick: f32, light: Track) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let lean = (-dx).atan2(dy).to_degrees();
    v.push(Mote { lean: Track::still(lean), ..spot(Look::Bolt, (thick, dx.hypot(dy) + thick * 0.6), ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), light) });
}

/// Everything in the air over a panel of that size, what is furthest away first.
pub fn air(s: Scene, size: (f32, f32)) -> Vec<Mote> {
    let (mut v, mut d) = (vec![], Dice(7));
    let (v, d) = (&mut v, &mut d);
    let (force, wind) = (s.force.min(2), s.wind.min(6) as f32);
    let (aside, quick, n) = (0.08 + 0.07 * wind, 1.0 + 0.22 * wind, |all: [usize; 3]| all[force as usize]);
    dome(v, size, if s.day { 0.42 } else { 0.5 });
    if !s.day {
        // Between the clouds a few are still there.
        stars(
            v,
            d,
            size,
            match s.sky {
                Sky::Clear => 62,
                Sky::Partly => 36,
                Sky::Cloudy => 10,
                _ => 0,
            },
        );
    }
    match s.sky {
        Sky::Clear => {
            shine(v, s.day, size, 1.0);
            if !s.day {
                falling(v, size);
            }
        }
        Sky::Partly => {
            shine(v, s.day, size, 0.85);
            clouds(v, d, size, 4, 0.5, 0.4, quick);
        }
        Sky::Cloudy => clouds(v, d, size, 8, 0.8, 0.42, quick),
        Sky::Fog => fog(v, d, size),
        Sky::Rain => {
            clouds(v, d, size, 5, 0.12, 0.38, quick);
            rain(v, d, size, n([60, 105, 150]), force, aside);
        }
        Sky::Snow => {
            clouds(v, d, size, 4, 0.1, 0.32, quick);
            snow(v, d, size, n([45, 80, 130]), aside);
        }
        Sky::Storm => {
            clouds(v, d, size, 6, 0.16, 0.38, quick);
            lightning(v, d, size, force);
            rain(v, d, size, n([90, 120, 145]), force, aside + 0.06);
        }
    }
    debug_assert!(v.len() <= MOST);
    v.truncate(MOST);
    std::mem::take(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Sky; 7] = [Sky::Clear, Sky::Partly, Sky::Cloudy, Sky::Fog, Sky::Rain, Sky::Snow, Sky::Storm];
    fn scene(sky: Sky, day: bool, force: u8, wind: u8) -> Scene {
        Scene { sky, day, force, wind }
    }
    const SIZE: (f32, f32) = (364.0, 390.0);
    #[test]
    fn every_sky_has_something_that_moves() {
        for (sky, n) in ALL.into_iter().flat_map(|s| (0..42).map(move |n| (s, n))) {
            let s = scene(sky, n % 2 == 0, (n / 2 % 3) as u8, (n / 6) as u8);
            let v = air(s, SIZE);
            assert!(!v.is_empty() && v.len() < MOST, "{s:?} {}", v.len());
            assert!(v.iter().filter(|m| m.look != Look::Dome).any(|m| [&m.x, &m.y, &m.light].iter().any(|t| t.moves())), "{s:?}");
            assert_eq!(v, air(s, SIZE), "the same every time");
            for m in &v {
                for t in [&m.x, &m.y, &m.light, &m.lean] {
                    assert!(t.secs > 0.3 && t.keys[0].0 == 0.0 && t.keys.windows(2).all(|k| k[0].0 < k[1].0), "{s:?} {t:?}");
                    assert!(!t.moves() || t.keys.last().unwrap().0 == 1.0);
                }
                assert!((0..50).all(|i| (0.0..=1.0).contains(&m.light.at(i as f32 * 0.37))), "{s:?}");
            }
        }
        let has = |sky, day, look| air(scene(sky, day, 1, 1), SIZE).iter().any(|m| m.look == look);
        assert!(has(Sky::Clear, true, Look::Sun) && !has(Sky::Clear, true, Look::Star) && has(Sky::Clear, false, Look::Star));
        assert!(has(Sky::Rain, true, Look::Drop) && !has(Sky::Rain, true, Look::Bolt) && has(Sky::Storm, true, Look::Bolt) && has(Sky::Snow, true, Look::Flake));
        assert!(has(Sky::Clear, true, Look::Ray) && !has(Sky::Clear, false, Look::Ray) && has(Sky::Clear, false, Look::Trail));
    }
    #[test]
    fn a_lot_of_rain_is_more_than_a_little_and_the_wind_takes_it_along() {
        let drops = |force, wind| air(scene(Sky::Rain, false, force, wind), SIZE).into_iter().filter(|m| m.look == Look::Drop).collect::<Vec<_>>();
        assert!(drops(0, 1).len() < drops(1, 1).len() && drops(1, 1).len() < drops(2, 1).len());
        assert!(drops(1, 0)[0].lean.at(0.0) + 10.0 < drops(1, 5)[0].lean.at(0.0));
    }
    #[test]
    fn a_loop_begins_again_without_a_jump_in_time() {
        let t = Track::run(0.0, 100.0, 10.0, 0.25);
        assert!((t.at(0.0) - 25.0).abs() < 0.01 && (t.at(5.0) - 75.0).abs() < 0.01 && (t.at(10.0) - 25.0).abs() < 0.01);
        assert!(t.at(7.4) > 98.0 && t.at(7.6) < 2.0);
        let t = Track::wave(10.0, 2.0, 4.0, 0.0);
        assert!((t.at(1.0) - 12.0).abs() < 0.01 && (t.at(3.0) - 8.0).abs() < 0.01 && (t.at(4.0) - 10.0).abs() < 0.01);
        assert_eq!(Track::still(3.0).at(99.0), 3.0);
    }
}
