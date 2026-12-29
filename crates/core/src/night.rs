//! The night light of Windows. There is no door for it that Microsoft describes, only the two values its own switch writes, so whatever does
//! not look exactly as known is left alone.

const HEAD: [u8; 10] = [0x43, 0x42, 1, 0, 0x0a, 2, 1, 0, 0x2a, 6];
const BODY: [u8; 3] = [0x2a, 0x2b, 0x0e];
const START: [u8; 4] = [0x43, 0x42, 1, 0];
const ON: [u8; 2] = [0x10, 0];
/// It was somebody, not the time.
const BY_HAND: [u8; 3] = [0xd0, 0x0a, 2];
const WHEN: [u8; 2] = [0xc6, 0x14];
/// Seconds from the beginning of 1601 to that of 1970.
const EPOCH: u64 = 11_644_473_600;

fn number(b: &mut &[u8]) -> Option<u64> {
    let n = b.iter().take(9).position(|x| x & 0x80 == 0)?;
    let v = b[..=n].iter().rev().fold(0, |v, x| v << 7 | (x & 0x7f) as u64);
    *b = &b[n + 1..];
    Some(v)
}
fn put(out: &mut Vec<u8>, mut v: u64) {
    while v > 0x7f {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}
/// When it was written, and what is in it.
fn open(b: &[u8]) -> Option<(u64, &[u8])> {
    let mut b = b.strip_prefix(&HEAD)?;
    let at = number(&mut b)?;
    let b = b.strip_prefix(&BODY)?;
    let (n, b) = b.split_first()?;
    // What is behind the end is three times nothing.
    let (body, rest) = b.split_at_checked(*n as usize)?;
    (rest.iter().all(|x| *x == 0) && rest.len() == 3).then_some(())?;
    Some((at, body.strip_prefix(&START)?))
}
/// Whether it is on.
pub fn on(state: &[u8]) -> Option<bool> {
    let (_, b) = open(state)?;
    let (on, b) = b.strip_prefix(&ON).map_or((false, b), |b| (true, b));
    let mut b = b.strip_prefix(&BY_HAND).unwrap_or(b).strip_prefix(&WHEN)?;
    number(&mut b)?;
    (b == [0]).then_some(on)
}
/// What to write to have it on or off; `now` in seconds since 1970. `None` if what is there is not understood.
pub fn turned(state: &[u8], to: bool, now: u64) -> Option<Vec<u8>> {
    on(state)?;
    let mut body = START.to_vec();
    if to {
        body.extend(ON);
    }
    body.extend(BY_HAND);
    body.extend(WHEN);
    put(&mut body, (now + EPOCH) * 10_000_000);
    body.push(0);
    let mut out = HEAD.to_vec();
    // Windows only looks at what is newer.
    put(&mut out, now.max(open(state)?.0 + 1));
    out.extend(BODY);
    out.push(body.len() as u8);
    out.extend(body);
    out.extend([0; 3]);
    Some(out)
}
/// When it goes off by itself, in minutes after midnight. `None` without a plan.
pub fn ends(settings: &[u8]) -> Option<i64> {
    let (_, b) = open(settings)?;
    let b = b.strip_prefix(&[2, 1])?;
    let (typed, mut b) = b.strip_prefix(&[0xc2, 0x0a, 0]).map_or((false, b), |b| (true, b));
    let time = |b: &mut &[u8], mark: u8| -> Option<i64> {
        *b = b.strip_prefix(&[0xca, mark])?;
        let mut part = |kind: u8, most: u8| match b.strip_prefix(&[kind]) {
            Some(r) => {
                let (v, r) = r.split_first().filter(|x| *x.0 < most)?;
                *b = r;
                Some(*v as i64)
            }
            None => Some(0),
        };
        let t = part(0x0e, 24)? * 60 + part(0x2e, 60)?;
        *b = b.strip_prefix(&[0])?;
        Some(t)
    };
    time(&mut b, 0x14)?;
    let end = time(&mut b, 0x1e)?;
    if typed {
        return Some(end);
    }
    if let Some(r) = b.strip_prefix(&[0xcf, 0x28]) {
        b = r;
        number(&mut b)?;
    }
    let (set, rise) = (time(&mut b, 0x32)?, time(&mut b, 0x3c)?);
    // Nobody knows where the sun is, so the hours count that were typed.
    Some(if (set, rise) == (0, 0) { end } else { rise })
}

/// The sky behind a button that is pulled, up or down, to change between day and night. It takes its time, however fast it is pulled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// What is seen: 0 is day, 1 is night.
    pub up: f32,
    speed: f32,
    /// Where the hand is, on the same scale.
    hand: f32,
    /// Which way leads on to the other: 1 is up.
    way: f32,
    was: bool,
    pub on: bool,
    /// When it ends by itself.
    pub until: Option<i64>,
    /// Whether that is to be said, and how much of it is seen.
    pub tell: bool,
    pub told: f32,
}
impl Sky {
    /// How far the hand goes from day to night, in units of the interface.
    pub const LONG: f32 = 50.0;
    /// No faster than that, in skies a second.
    const FAST: f32 = 0.55;
    pub fn new(on: bool, until: Option<i64>) -> Sky {
        let up = on as u8 as f32;
        Sky { up, speed: 0.0, hand: up, way: 1.0, was: on, on, until, tell: false, told: 0.0 }
    }
    /// Taken hold of again while `old` was still to be seen.
    pub fn after(self, old: Option<Sky>) -> Sky {
        old.map_or(self, |o| Sky { up: o.up, speed: o.speed, tell: o.tell, told: o.told, ..self })
    }
    /// Pulled by `dy`, up or down: whichever way it goes from where it rests leads to the other one, and back leads back.
    pub fn pull_either(&mut self, dy: f32) -> bool {
        if dy != 0.0 && self.on == self.was && self.hand == self.on as u8 as f32 {
            self.way = if (dy > 0.0) != self.on { 1.0 } else { -1.0 };
        }
        self.pull(dy)
    }
    /// Pulled up by `dy`: whether it was switched by that. Around the middle nothing changes, or the whole screen would flicker.
    pub fn pull(&mut self, dy: f32) -> bool {
        self.hand = (self.hand + dy * self.way / Self::LONG).clamp(0.0, 1.0);
        let on = if self.on { self.hand > 0.3 } else { self.hand >= 0.7 };
        std::mem::replace(&mut self.on, on) != on
    }
    /// Let go: it goes where it is nearer to what is so.
    pub fn rest(&mut self) {
        self.hand = self.on as u8 as f32;
        self.was = self.on;
    }
    /// Once it is switched it goes all the way.
    fn goal(&self) -> f32 {
        if self.on == self.was {
            self.hand
        } else {
            self.on as u8 as f32
        }
    }
    /// Only below a moon that is nearly up is there room for it.
    fn words(&self) -> f32 {
        (self.tell && self.until.is_some() && self.goal() == 1.0 && self.up > 0.7) as u8 as f32
    }
    pub fn there(&self) -> bool {
        self.up == self.goal() && self.told == self.words()
    }
    pub fn jump(&mut self) {
        (self.up, self.speed) = (self.goal(), 0.0);
        self.told = self.words();
    }
    /// `dt` seconds later.
    pub fn step(&mut self, dt: f32) {
        let mut left = dt.clamp(0.0, 0.1);
        while left > 0.0 {
            let t = left.min(0.01);
            let want = ((self.goal() - self.up) * 4.0).clamp(-Self::FAST, Self::FAST);
            self.speed += (want - self.speed) * 16.0 * t;
            self.up = (self.up + self.speed * t).clamp(0.0, 1.0);
            left -= t;
        }
        if (self.goal() - self.up).abs() < 0.004 {
            (self.up, self.speed) = (self.goal(), 0.0);
        }
        let by = dt.clamp(0.0, 0.1) / 0.5;
        self.told += (self.words() - self.told).clamp(-by, by);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split(' ').map(|x| u8::from_str_radix(x, 16).unwrap()).collect()
    }
    const OFF: &str = "43 42 01 00 0a 02 01 00 2a 06 dc ab cb d9 06 2a 2b 0e 13 43 42 01 00 d0 0a 02 c6 14 88 ff c2 92 b3 e2 e5 ee 01 00 00 00 00";
    const BY_TIME: &str = "43 42 01 00 0a 02 01 00 2a 06 ae 81 d2 a9 06 2a 2b 0e 10 43 42 01 00 c6 14 e6 fd 92 d6 a9 91 81 ed 01 00 00 00 00";
    const LIT: &str = "43 42 01 00 0a 02 01 00 2a 06 ae 81 d2 a9 06 2a 2b 0e 15 43 42 01 00 10 00 d0 0a 02 c6 14 e6 fd 92 d6 a9 91 81 ed 01 00 00 00 00";

    #[test]
    fn reads_and_turns_the_night_light() {
        assert_eq!([OFF, BY_TIME, LIT].map(|s| on(&hex(s))), [Some(false), Some(false), Some(true)]);
        let now = 1_798_500_000;
        let lit = turned(&hex(OFF), true, now).unwrap();
        assert_eq!((lit.len(), on(&lit), open(&lit).unwrap().0), (43, Some(true), now));
        let off = turned(&lit, false, now).unwrap();
        assert_eq!((off.len(), on(&off), open(&off).unwrap().0), (41, Some(false), now + 1), "always newer than what is there");
        let (_, mut b) = open(&hex(OFF)).map(|(t, b)| (t, b[5..].to_vec())).unwrap();
        b.pop();
        let mut again = vec![];
        put(&mut again, number(&mut b.as_slice()).unwrap());
        assert_eq!(again, b);
    }
    #[test]
    fn what_looks_different_is_left_alone() {
        let whole = hex(LIT);
        for n in 0..whole.len() {
            assert_eq!(turned(&whole[..n], true, 9), None);
            let mut odd = whole.clone();
            odd.insert(n, 0x55);
            // Within a number nobody can tell.
            assert!(turned(&odd, false, 9).is_none() || (10..16).contains(&n) || (30..40).contains(&n), "{n}");
        }
        assert_eq!((on(&[0xff; 90]), ends(&[0xff; 90]), ends(&whole)), (None, None, None));
    }
    #[test]
    fn knows_when_the_night_ends() {
        let typed =
            "43 42 01 00 0a 02 01 00 2a 06 97 e8 de d7 06 2a 2b 0e 26 43 42 01 00 02 01 c2 0a 00 ca 14 0e 01 00 ca 1e 0e 08 00 cf 28 90 41 ca 32 0e 12 2e 05 00 ca 3c 0e 07 2e 03 00 00 00 00 00";
        assert_eq!(ends(&hex(typed)), Some(8 * 60));
        let sun = typed.replace("0e 26", "0e 23").replace(" c2 0a 00", "");
        assert_eq!(ends(&hex(&sun)), Some(7 * 60 + 3));
        let none = typed.replace("0e 26", "0e 24").replace(" 02 01 c2", " c2");
        assert_eq!(ends(&hex(&none)), None);
    }
    #[test]
    fn a_pull_switches_once() {
        let mut s = Sky::new(false, None);
        assert!(!s.pull(30.0) && s.pull(10.0) && !s.pull(-20.0) && !s.pull(500.0) && s.on);
        s.rest();
        assert!(s.pull(-40.0) && !s.on);
    }
    #[test]
    fn either_way_leads_to_the_other() {
        for on in [false, true] {
            for dy in [10.0, -10.0] {
                let mut s = Sky::new(on, None);
                let turns: Vec<_> = (0..12).filter(|_| s.pull_either(dy)).collect();
                assert!(turns.len() == 1 && s.on != on, "{on} {dy}");
                assert!((0..12).filter(|_| s.pull_either(-dy)).count() >= 1, "back again without letting go");
                let mut s = Sky::new(on, None);
                assert!(!s.pull_either(dy) && !s.pull_either(-dy) && s.on == on, "hardly moved");
            }
        }
    }
    #[test]
    fn the_sky_takes_its_time() {
        let time = |frame: f32| {
            let mut s = Sky::new(false, None);
            s.pull(500.0);
            let (mut n, mut last) = (0.0, 0.0);
            while !s.there() {
                s.step(frame);
                assert!(s.up >= last && s.up - last <= Sky::FAST * frame + 0.005, "neither back nor in leaps");
                (n, last) = (n + frame, s.up);
            }
            assert_eq!(s.up, 1.0);
            n
        };
        assert!((1.9..3.0).contains(&time(0.016)) && (time(0.016) - time(0.032)).abs() < 0.1, "{} {}", time(0.016), time(0.032));
        let mut s = Sky::new(false, None);
        s.pull(20.0);
        (0..200).for_each(|_| s.step(0.016));
        assert!(s.there() && s.up == 0.4, "not switched yet, it waits where the hand is");
        s.rest();
        (0..200).for_each(|_| s.step(0.016));
        assert_eq!(s.up, 0.0);
        let mut moon = Sky::new(true, Some(480));
        assert!(moon.there());
        for (tell, told) in [(true, 1.0), (false, 0.0)] {
            moon.tell = tell;
            assert!(!moon.there());
            (0..100).for_each(|_| moon.step(0.016));
            assert!(moon.there() && moon.told == told && moon.up == 1.0);
        }
        let again = Sky::new(true, None).after(Some(s));
        assert!(again.up == 0.0 && !again.there());
    }
}
