//! Notifications that come one after another: each is shown long enough to be read, a flood is cut short, and all of it is heard once.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// So many wait behind the one that is shown. Of the rest only the number is told: they are in the home panel.
pub const WAITING: usize = 5;
/// What comes this soon after another belongs to it.
const SOON: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq)]
pub enum Due<T> {
    One(T),
    /// So many were too many.
    More(usize),
}
pub struct Line<T> {
    wait: VecDeque<T>,
    more: usize,
    last: Option<Instant>,
}
impl<T> Default for Line<T> {
    fn default() -> Self {
        Self { wait: VecDeque::new(), more: 0, last: None }
    }
}
impl<T> Line<T> {
    pub fn add(&mut self, t: T) {
        // What comes after some that were left out would seem to follow the others.
        if self.more > 0 || self.wait.len() >= WAITING {
            self.more += 1;
        } else {
            self.wait.push_back(t);
        }
    }
    /// Something else had to be said first.
    pub fn back(&mut self, t: T) {
        self.wait.push_front(t);
        if self.wait.len() > WAITING {
            self.wait.pop_back();
            self.more += 1;
        }
    }
    pub fn turn(&mut self) -> Option<Due<T>> {
        let one = self.wait.pop_front().map(Due::One);
        one.or_else(|| Some(std::mem::take(&mut self.more)).filter(|n| *n > 0).map(Due::More))
    }
    /// How many there are still to come.
    pub fn left(&self) -> usize {
        self.wait.len() + self.more
    }
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.wait.iter()
    }
    pub fn drop_if(&mut self, gone: impl Fn(&T) -> bool) {
        self.wait.retain(|t| !gone(t));
    }
    pub fn clear(&mut self) {
        self.wait.clear();
        self.more = 0;
    }
    /// Whether this one is heard: not while others are shown or wait, and not right after another.
    pub fn rings(&mut self, now: Instant, shown: bool) -> bool {
        let soon = self.last.replace(now).is_some_and(|t| now.saturating_duration_since(t) < SOON);
        !soon && !shown && self.left() == 0
    }
}
/// How long one is shown, as long as was wished, or shorter while others wait, but never too short for its letters.
pub fn stay(letters: usize, wished: Duration, others: bool) -> Duration {
    let reads = Duration::from_millis(2500 + 35 * letters.min(130) as u64);
    if others {
        reads.min(wished.max(Duration::from_secs(4)))
    } else {
        reads.max(wished)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_flood_is_cut_short() {
        let mut l = Line::default();
        // The first of a hundred is shown at once.
        (1..100).for_each(|n| l.add(n));
        assert_eq!(l.left(), 99);
        let all: Vec<_> = std::iter::from_fn(|| l.turn()).collect();
        assert_eq!(all, [Due::One(1), Due::One(2), Due::One(3), Due::One(4), Due::One(5), Due::More(94)]);
        assert_eq!((l.left(), l.turn()), (0, None));
        l.add(7);
        assert_eq!(l.turn(), Some(Due::One(7)), "afterwards it goes on as ever");
    }
    #[test]
    fn who_was_interrupted_comes_next() {
        let mut l = Line::default();
        (1..=5).for_each(|n| l.add(n));
        l.back(0);
        assert_eq!((l.left(), l.turn()), (6, Some(Due::One(0))));
        l.drop_if(|n| *n == 1);
        assert_eq!(l.turn(), Some(Due::One(2)));
        l.clear();
        assert_eq!(l.turn(), None);
    }
    #[test]
    fn what_comes_together_is_heard_once() {
        let (mut l, t) = (Line::<u8>::default(), Instant::now());
        let at = |s| t + Duration::from_secs(s);
        assert!(l.rings(at(0), false));
        assert!(!l.rings(at(3), false) && !l.rings(at(7), false), "a stream of them is one");
        assert!(!l.rings(at(20), true), "another one is still there");
        assert!(l.rings(at(40), false));
        l.add(1);
        assert!(!l.rings(at(60), false));
    }
    #[test]
    fn each_can_be_read() {
        let s = Duration::from_secs;
        assert_eq!(stay(20, s(6), false), s(6));
        assert!(stay(130, s(4), false) > s(6) && stay(100_000, s(4), false) < s(8));
        assert!(stay(10, s(20), true) < s(3) && stay(130, s(6), true) == s(6) && stay(130, s(4), true) == s(4));
    }
}
