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
    /// Round and soft: light around the sun or the moon.
    Sun,
    Moon,
    /// A part of a cloud, or of the fog.
    Cloud,
    Star,
    Drop,
    Flake,
    /// Lightning: everything is bright for a moment.
    Flash,
}
/// One thing in the air. `x` and `y` are its middle.
#[derive(Clone, Debug, PartialEq)]
pub struct Mote {
    pub look: Look,
    pub size: (f32, f32),
    /// Leans by so many degrees.
    pub lean: f32,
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
pub const MOST: usize = 120;

fn stars(v: &mut Vec<Mote>, d: &mut Dice, (w, h): (f32, f32), n: usize) {
    for _ in 0..n {
        // They are soft, so much less of them is seen.
        let s = d.between(2.4, 5.0);
        let bright = d.between(0.35, 0.9);
        v.push(Mote {
            look: Look::Star,
            size: (s, s),
            lean: 0.0,
            x: Track::still(d.between(0.0, w)),
            y: Track::still(h * d.roll().powf(1.5)),
            light: Track::wave(bright * 0.6, bright * 0.4, d.between(2.5, 6.0), d.roll()),
        });
    }
}
fn shine(v: &mut Vec<Mote>, day: bool, (w, _): (f32, f32), strong: f32) {
    let look = if day { Look::Sun } else { Look::Moon };
    // A wide light that breathes, and a small one in it.
    for (size, light, secs) in [(360.0, 0.42, 9.0), (170.0, 0.5, 6.0)] {
        let light = light * strong * if day { 1.0 } else { 0.55 };
        let (x, y) = (Track::wave(w * 0.16, 5.0, 23.0, 0.0), Track::still(34.0));
        v.push(Mote { look, size: (size, size), lean: 0.0, x, y, light: Track::wave(light, light * 0.16, secs, 0.0) });
    }
}
/// Each cloud is some soft spots that go the same way.
fn clouds(v: &mut Vec<Mote>, d: &mut Dice, (w, h): (f32, f32), n: usize, low: f32, light: f32) {
    for i in 0..n {
        let big = d.between(0.8, 1.3);
        let (y, secs) = (d.between(0.04, low) * h, d.between(46.0, 80.0));
        let phase = (i as f32 + d.between(0.1, 0.7)) / n as f32;
        let reach = 150.0 * big;
        for (dx, dy, pw, ph) in [(-58.0, 8.0, 120.0, 56.0), (-16.0, -8.0, 130.0, 84.0), (34.0, -2.0, 120.0, 70.0), (70.0, 10.0, 100.0, 46.0)] {
            let dx = dx * big;
            v.push(Mote {
                look: Look::Cloud,
                size: (pw * big, ph * big),
                lean: 0.0,
                x: Track::run(-reach + dx, w + reach + dx, secs, phase),
                y: Track::still(y + dy * big),
                light: Track::still(light),
            });
        }
    }
}
fn rain(v: &mut Vec<Mote>, d: &mut Dice, (w, h): (f32, f32), n: usize) {
    // All lean the way they fall.
    const ASIDE: f32 = 0.16;
    for i in 0..n {
        let near = d.roll();
        let long = 9.0 + 11.0 * near;
        let (from, to, phase) = (-long, h + long, d.roll());
        let secs = 1.25 - 0.55 * near;
        let x = (i as f32 + d.roll()) / n as f32 * (w + h * ASIDE);
        v.push(Mote {
            look: Look::Drop,
            size: (1.0 + 0.6 * near, long),
            lean: ASIDE.atan().to_degrees(),
            x: Track::run(x, x - (to - from) * ASIDE, secs, phase),
            y: Track::run(from, to, secs, phase),
            light: Track::still(0.2 + 0.32 * near),
        });
    }
}
fn snow(v: &mut Vec<Mote>, d: &mut Dice, (w, h): (f32, f32), n: usize) {
    for i in 0..n {
        let near = d.roll();
        let s = 4.0 + 6.0 * near;
        v.push(Mote {
            look: Look::Flake,
            size: (s, s),
            lean: 0.0,
            x: Track::wave((i as f32 + d.roll()) / n as f32 * w, d.between(6.0, 18.0), d.between(4.0, 7.0), d.roll()),
            y: Track::run(-s, h + s, 12.0 - 5.5 * near, d.roll()),
            light: Track::still(0.5 + 0.45 * near),
        });
    }
}
fn fog(v: &mut Vec<Mote>, d: &mut Dice, (w, h): (f32, f32)) {
    for i in 0..9 {
        let y = h * (i as f32 + 0.3) / 9.0;
        v.push(Mote {
            look: Look::Cloud,
            size: (w * d.between(1.1, 1.5), h * 0.2),
            lean: 0.0,
            x: Track::wave(w * d.between(0.3, 0.7), w * 0.24, d.between(18.0, 30.0), d.roll()),
            y: Track::still(y),
            light: Track::wave(0.3, 0.1, d.between(9.0, 15.0), d.roll()),
        });
    }
}

/// Everything in the air over a panel of that size, what is furthest away first.
pub fn air(sky: Sky, day: bool, size: (f32, f32)) -> Vec<Mote> {
    let (mut v, mut d) = (vec![], Dice(7));
    if !day && matches!(sky, Sky::Clear | Sky::Partly) {
        stars(&mut v, &mut d, size, if sky == Sky::Clear { 46 } else { 22 });
    }
    match sky {
        Sky::Clear => shine(&mut v, day, size, 1.0),
        Sky::Partly => {
            shine(&mut v, day, size, 0.85);
            clouds(&mut v, &mut d, size, 3, 0.45, 0.3);
        }
        Sky::Cloudy => clouds(&mut v, &mut d, size, 7, 0.8, 0.3),
        Sky::Fog => fog(&mut v, &mut d, size),
        Sky::Rain => {
            clouds(&mut v, &mut d, size, 4, 0.1, 0.24);
            rain(&mut v, &mut d, size, 64);
        }
        Sky::Snow => {
            clouds(&mut v, &mut d, size, 3, 0.1, 0.22);
            snow(&mut v, &mut d, size, 52);
        }
        Sky::Storm => {
            clouds(&mut v, &mut d, size, 5, 0.14, 0.22);
            // Twice shortly after each other, and then not for a while.
            let keys = vec![(0.0, 0.0), (0.62, 0.0), (0.626, 0.3), (0.645, 0.05), (0.655, 0.2), (0.72, 0.0), (1.0, 0.0)];
            let (x, y) = (Track::still(size.0 / 2.0), Track::still(size.1 / 2.0));
            v.push(Mote { look: Look::Flash, size, lean: 0.0, x, y, light: Track { secs: 8.5, keys } });
            rain(&mut v, &mut d, size, 78);
        }
    }
    v.truncate(MOST);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Sky; 7] = [Sky::Clear, Sky::Partly, Sky::Cloudy, Sky::Fog, Sky::Rain, Sky::Snow, Sky::Storm];
    #[test]
    fn every_sky_has_something_that_moves() {
        for sky in ALL {
            for day in [true, false] {
                let v = air(sky, day, (364.0, 390.0));
                assert!(!v.is_empty() && v.len() < MOST, "{sky:?} {}", v.len());
                assert!(v.iter().any(|m| [&m.x, &m.y, &m.light].iter().any(|t| t.moves())), "{sky:?}");
                assert_eq!(v, air(sky, day, (364.0, 390.0)), "the same every time");
                for m in &v {
                    for t in [&m.x, &m.y, &m.light] {
                        assert!(t.secs > 0.5 && t.keys[0].0 == 0.0 && t.keys.windows(2).all(|k| k[0].0 < k[1].0), "{sky:?} {t:?}");
                        assert!(!t.moves() || t.keys.last().unwrap().0 == 1.0);
                    }
                    assert!((0..50).all(|i| (0.0..=1.0).contains(&m.light.at(i as f32 * 0.37))), "{sky:?}");
                }
            }
        }
        let has = |sky, day, look| air(sky, day, (364.0, 390.0)).iter().any(|m| m.look == look);
        assert!(has(Sky::Clear, true, Look::Sun) && !has(Sky::Clear, true, Look::Star) && has(Sky::Clear, false, Look::Star));
        assert!(has(Sky::Rain, true, Look::Drop) && !has(Sky::Rain, true, Look::Flash) && has(Sky::Storm, true, Look::Flash) && has(Sky::Snow, true, Look::Flake));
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
