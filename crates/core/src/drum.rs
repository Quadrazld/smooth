//! A drum of numbers that is turned with a finger, as the phone has them to choose a time: it follows the hand, runs on when it is let go,
//! and always comes to rest on a number. It goes round, or it is a list with two ends.

/// How fast it comes to rest, and how far it runs on: so many seconds at the speed it was let go with.
const PULLS: f32 = 13.0;
const RUNS: f32 = 0.22;
/// Nobody can read more at once.
const FASTEST: f32 = 90.0;
/// A hand that has rested for so long does not throw any more.
const RESTED: f32 = 0.08;
/// So far a list can be pulled beyond its ends.
const GIVES: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drum {
    /// What is in the middle; between two numbers while it turns.
    pub at: f32,
    to: f32,
    speed: f32,
    count: u32,
    held: bool,
    /// The first and the last of a list, which does not go round.
    ends: Option<(i32, i32)>,
}
impl Drum {
    pub fn new(count: u32, value: u32) -> Drum {
        let at = (value % count.max(1)) as f32;
        Drum { at, to: at, speed: 0.0, count: count.max(1), held: false, ends: None }
    }
    /// A list from `first` to `last`, with `place` in the middle.
    pub fn line(first: i32, last: i32, place: i32) -> Drum {
        let last = last.max(first);
        let at = place.clamp(first, last) as f32;
        Drum { at, to: at, speed: 0.0, count: 1, held: false, ends: Some((first, last)) }
    }
    fn within(&self, at: f32, gives: f32) -> f32 {
        self.ends.map_or(at, |(a, z)| at.clamp(a as f32 - gives, z as f32 + gives))
    }
    /// The place of a list it is on, or will be as soon as it rests.
    pub fn place(&self) -> i32 {
        self.within(if self.held { self.at } else { self.to }.round(), 0.0) as i32
    }
    pub fn held(&self) -> bool {
        self.held
    }
    /// It is on its way, or in a hand.
    pub fn turns(&self) -> bool {
        self.held || self.at != self.to || self.speed != 0.0
    }
    /// The number it is on, or will be as soon as it rests.
    pub fn value(&self) -> u32 {
        self.number(if self.held { self.at } else { self.to }.round() as i64)
    }
    /// What is written on that place of it.
    pub fn number(&self, place: i64) -> u32 {
        place.rem_euclid(self.count as i64) as u32
    }
    pub fn grab(&mut self) {
        (self.held, self.speed, self.to) = (true, 0.0, self.at);
    }
    /// Pulled on by that many numbers, `dt` seconds after the last time.
    pub fn pull(&mut self, by: f32, dt: f32) {
        if self.held && by.is_finite() {
            self.at = self.within(self.at + by, GIVES);
            self.speed += ((by / dt.max(0.004)).clamp(-FASTEST, FASTEST) - self.speed) * 0.5;
        }
    }
    /// Let go, `idle` seconds after the hand last moved.
    pub fn end(&mut self, idle: f32) {
        if std::mem::take(&mut self.held) {
            if idle > RESTED {
                self.speed = 0.0;
            }
            self.to = self.within((self.at + self.speed * RUNS).round(), 0.0);
        }
    }
    /// So many numbers on, as with a wheel or a key.
    pub fn turn(&mut self, by: i32) {
        self.held = false;
        let most = self.ends.map_or(self.count as i32, |(a, z)| z - a);
        self.to = self.within(self.to.round() + by.clamp(-most, most) as f32, 0.0);
    }
    /// It goes on for `dt` seconds; `true` as long as it has not come to rest. `at_once`: nothing moves.
    pub fn step(&mut self, dt: f32, at_once: bool) -> bool {
        if self.held {
            return false;
        }
        let d = self.at - self.to;
        let c = self.speed + PULLS * d;
        let e = (-PULLS * dt.max(0.0)).exp();
        (self.at, self.speed) = (self.to + (d + c * dt) * e, (c - PULLS * (d + c * dt)) * e);
        if at_once || (self.at - self.to).abs() < 0.004 && self.speed.abs() < 0.05 {
            // Back to the first round, so that the figures never grow.
            *self = self.ends.map_or_else(|| Drum::new(self.count, self.value()), |(a, z)| Drum::line(a, z, self.place()));
            return false;
        }
        true
    }
}

/// Hours and minutes, each on a drum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Length {
    pub hours: Drum,
    pub minutes: Drum,
}
impl Length {
    pub fn new(minutes: i64) -> Length {
        let m = minutes.clamp(0, 24 * 60 - 1) as u32;
        Length { hours: Drum::new(24, m / 60), minutes: Drum::new(60, m % 60) }
    }
    pub fn secs(&self) -> i64 {
        (self.hours.value() * 3600 + self.minutes.value() * 60) as i64
    }
    pub fn turns(&self) -> bool {
        self.hours.turns() || self.minutes.turns()
    }
    /// Both go on.
    pub fn step(&mut self, dt: f32, at_once: bool) -> bool {
        self.hours.step(dt, at_once) | self.minutes.step(dt, at_once)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rest(d: &mut Drum) {
        assert!((0..400).any(|_| !d.step(0.016, false)), "it comes to rest");
    }
    #[test]
    fn it_follows_the_hand_and_rests_on_a_number() {
        let mut d = Drum::new(60, 25);
        d.grab();
        d.pull(0.3, 0.016);
        d.pull(0.4, 0.016);
        assert!((d.at - 25.7).abs() < 1e-4 && d.value() == 26 && !d.step(0.016, false));
        // Held still before it is let go: the nearest one.
        d.end(0.5);
        rest(&mut d);
        assert_eq!((d.at, d.value()), (26.0, 26));
    }
    #[test]
    fn it_runs_on_when_it_is_thrown() {
        let mut d = Drum::new(60, 10);
        d.grab();
        (0..6).for_each(|_| d.pull(0.5, 0.016));
        d.end(0.01);
        let to = d.value();
        assert!(to > 15 && to < 30, "{to}");
        rest(&mut d);
        assert_eq!(d.value(), to);
    }
    #[test]
    fn it_goes_round_in_both_ways() {
        let mut d = Drum::new(60, 0);
        d.turn(-1);
        assert_eq!(d.value(), 59);
        rest(&mut d);
        assert_eq!(d.at, 59.0);
        d.turn(2);
        d.turn(1);
        assert!(!d.step(0.0, true));
        assert_eq!((d.at, d.value(), d.number(-1), d.number(61)), (2.0, 2, 59, 1));
        // Nonsense does no harm.
        d.grab();
        d.pull(f32::NAN, 0.0);
        d.end(0.0);
        assert_eq!(d.value(), 2);
    }
    #[test]
    fn a_list_has_two_ends() {
        let mut d = Drum::line(-2, 10, 0);
        d.grab();
        // A hand that is half a row off still gets the one it means.
        d.pull(3.4, 0.016);
        d.end(0.5);
        assert!(d.place() == 3 && d.turns());
        rest(&mut d);
        assert_eq!((d.at, d.place(), d.turns()), (3.0, 3, false));
        // Thrown or pulled beyond an end it comes back to that.
        for (by, end) in [(4.0, 10), (-9.0, -2)] {
            d.grab();
            (0..9).for_each(|_| d.pull(by, 0.016));
            assert!((d.at - end as f32).abs() < 0.36 && d.place() == end);
            d.end(0.01);
            assert_eq!(d.place(), end);
            rest(&mut d);
            assert_eq!(d.at, end as f32);
        }
        d.turn(1);
        assert_eq!((d.place(), Drum::line(0, -1, 5).place()), (-1, 0));
    }
    #[test]
    fn a_length_is_made_of_both() {
        let mut l = Length::new(85);
        assert_eq!((l.hours.value(), l.minutes.value(), l.secs()), (1, 25, 5100));
        l.minutes.turn(-25);
        l.hours.turn(-1);
        assert_eq!(l.secs(), 0);
        assert_eq!((Length::new(-5).secs(), Length::new(99_999).secs()), (0, (24 * 60 - 1) * 60));
    }
}
