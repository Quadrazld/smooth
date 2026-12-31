//! A row of a list that is carried to another place by its handle, while the others make way.

use crate::aeri::Next;

#[derive(Clone, Debug, PartialEq)]
pub struct Lift {
    /// Where it was, counted from the first row.
    pub from: usize,
    /// The upper end of the row that is carried.
    pub at: f32,
    /// How far below that the pointer has it.
    grip: f32,
    row: f32,
    /// How far each of the rows has made way.
    gave: Vec<f32>,
    /// It was let go, and goes to this place.
    lands: Option<usize>,
}
impl Lift {
    /// `y`: the pointer, from the upper end of the first row.
    pub fn new(from: usize, rows: usize, row: f32, y: f32) -> Lift {
        let at = from as f32 * row;
        Lift { from, at, grip: y - at, row, gave: vec![0.0; rows], lands: None }
    }
    pub fn follow(&mut self, y: f32) {
        if self.lands.is_none() {
            self.at = (y - self.grip).clamp(0.0, self.gave.len().saturating_sub(1) as f32 * self.row);
        }
    }
    /// The place it would take now.
    pub fn to(&self) -> usize {
        self.lands.unwrap_or((self.at / self.row).round() as usize).min(self.gave.len().saturating_sub(1))
    }
    /// Let go: it stays there, or goes back if `keep` is not set.
    pub fn land(&mut self, keep: bool) {
        self.lands = Some(if keep { self.to() } else { self.from });
    }
    pub fn landing(&self) -> bool {
        self.lands.is_some()
    }
    /// The upper end of a row.
    pub fn top(&self, i: usize) -> f32 {
        if i == self.from {
            self.at
        } else {
            i as f32 * self.row + self.gave.get(i).copied().unwrap_or(0.0)
        }
    }
    /// Everything goes on towards its place for `dt` seconds; `true` as long as something is not there yet.
    pub fn step(&mut self, dt: f32, at_once: bool) -> bool {
        let part = if at_once { 1.0 } else { 1.0 - (-dt * 20.0).exp() };
        let mut moving = false;
        let mut ease = |v: &mut f32, to: f32| {
            *v += (to - *v) * part;
            if (to - *v).abs() < 0.4 {
                *v = to;
            } else {
                moving = true;
            }
        };
        let (from, to, row) = (self.from, self.to(), self.row);
        for (i, v) in self.gave.iter_mut().enumerate() {
            let way = if from < i && i <= to {
                -row
            } else if to <= i && i < from {
                row
            } else {
                0.0
            };
            ease(v, way);
        }
        if let Some(to) = self.lands {
            ease(&mut self.at, to as f32 * row);
        }
        moving
    }
}
/// How fast a list goes along, in units a second, while something is carried at `y` of its box: faster the nearer to an end.
pub fn drift(y: f32, high: f32) -> f32 {
    const EDGE: f32 = 40.0;
    const FAST: f32 = 700.0;
    let near = |d: f32| ((EDGE - d) / EDGE).clamp(0.0, 1.0);
    (near(high - y) - near(y)) * FAST
}

/// A look at the songs around the one that plays, which goes on: how many further on, or back if it is less than 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Peek {
    pub by: i32,
    /// Where this pull began, and how far it is up from there.
    from: i32,
    up: f32,
    /// So far the hand has to go for all of the next one. 0 while nobody holds it.
    reach: f32,
    /// Nothing moves: the next one is there from half the way on, all of it.
    still: bool,
}
impl Peek {
    /// About as high as an island, so that what is in it stays under the hand.
    pub const END: f32 = 40.0;
    /// The same to the side.
    pub const ASIDE: f32 = 120.0;
    /// Every pull is one song, however long it is: one up and one down lead back to where it was.
    pub fn begin(&mut self, reach: f32, still: bool) {
        (self.from, self.up, self.reach, self.still) = (self.by, 0.0, reach, still);
    }
    /// Turned by that many at once, as with a wheel.
    pub fn turn(&mut self, by: i32) {
        self.by = self.by.wrapping_add(by);
        // Something else may turn it while it is held.
        self.from = self.from.wrapping_add(by);
    }
    /// Pulled up by so much. `by` is the one that comes into sight, and it counts only once it was let go: `end`. `back` and `on` are the
    /// songs known on either side; one step further says that there is none.
    pub fn pull(&mut self, up: f32, back: usize, on: usize) -> bool {
        let was = self.by;
        if self.reach <= 0.0 {
            return false;
        }
        self.up = (self.up + up).clamp(-self.reach, self.reach);
        let step = if self.up == 0.0 || self.still && !self.far() { 0 } else { self.up.signum() as i32 };
        self.by = (self.from + step).clamp(-(back.max(1) as i32), on.max(1) as i32);
        self.by != was
    }
    fn far(&self) -> bool {
        self.up.abs() * 2.0 >= self.reach
    }
    /// How far the hand is from the one at `by`, in parts of the way from one to the next. `None` while nobody holds it.
    pub fn lag(&self) -> Option<f32> {
        (self.reach > 0.0).then(|| if self.by == self.from || self.still { 0.0 } else { self.up / self.reach - (self.by - self.from) as f32 })
    }
    /// Let go: it is the one that is nearer. `true` if that is not the one that came into sight.
    pub fn end(&mut self) -> bool {
        let was = self.by;
        if self.reach > 0.0 && !self.far() {
            self.by = self.from;
        }
        (self.from, self.up, self.reach) = (self.by, 0.0, 0.0);
        self.by != was
    }
}
/// What was played since Smooth began, by each player. It is only kept in memory.
#[derive(Clone, Debug, Default)]
pub struct Heard(Vec<Played>);
#[derive(Clone, Debug, PartialEq)]
pub struct Played {
    app: String,
    pub title: String,
    pub artist: String,
    /// Where it was in the queue of a player that tells, to play it again.
    pub place: Option<Next>,
}
impl Heard {
    const MOST: usize = 40;
    /// So many are shown. The others only move up when somebody turns back.
    const SHOWN: usize = 2;
    /// This is what an app plays now. The name of the artist may come later than the title.
    pub fn hears(&mut self, app: &str, title: &str, artist: &str) {
        if title.trim().is_empty() {
            return;
        }
        let mut own = self.0.iter().enumerate().rev().filter(|x| x.1.app == app).map(|x| (x.0, x.1.title == title));
        match (own.next(), own.next()) {
            (Some((i, true)), _) => self.0[i].artist = artist.into(),
            // Somebody turned back to it.
            (Some((last, _)), Some((_, true))) => _ = self.0.remove(last),
            _ => {
                self.0.push(Played { app: app.into(), title: title.into(), artist: artist.into(), place: None });
                if self.0.len() > Self::MOST {
                    self.0.remove(0);
                }
            }
        }
    }
    /// The song an app plays now is there in its queue.
    pub fn placed(&mut self, app: &str, at: &Next) {
        if let Some(p) = self.0.iter_mut().rev().find(|p| p.app == app).filter(|p| p.title == at.title) {
            p.place = Some(at.clone());
        }
    }
    /// The songs that can be played again by their number, the last one first and each of them once; without the one that plays.
    pub fn again(&self, now: Option<&str>) -> Vec<&Next> {
        let mut all: Vec<&Next> = vec![];
        for n in self.0.iter().rev().filter_map(|p| p.place.as_ref()) {
            if Some(n.id.as_str()) != now && !all.iter().any(|a| a.id == n.id) {
                all.push(n);
            }
        }
        all
    }
    /// What it played before this, the last one first.
    pub fn before<'a>(&'a self, app: &'a str) -> impl Iterator<Item = &'a Played> {
        self.0.iter().rev().filter(move |p| p.app == app).skip(1).take(Self::SHOWN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_pull_looks_one_song_further() {
        let mut p = Peek::default();
        let mut go = |up: &[f32]| {
            p.begin(Peek::END, false);
            up.iter().for_each(|u| _ = p.pull(*u, 2, 3));
            p.end();
            p.by
        };
        // One up and one down is where it was, whatever their length.
        assert_eq!([go(&[20.0]), go(&[-300.0]), go(&[300.0, 200.0]), go(&[-20.0])], [1, 0, 1, 0]);
        assert_eq!([go(&[50.0]), go(&[50.0]), go(&[50.0]), go(&[50.0]), go(&[-50.0])], [1, 2, 3, 3, 2]);
        // Without letting go it can be taken back, and what is nearer counts.
        assert_eq!([go(&[300.0, -35.0]), go(&[4.0, 4.0]), go(&[-20.0]), go(&[-20.0]), go(&[-20.0]), go(&[-20.0]), go(&[-20.0])], [2, 2, 1, 0, -1, -2, -2]);
    }
    #[test]
    fn a_pull_follows_the_hand_and_counts_only_when_it_is_let_go() {
        let mut p = Peek::default();
        assert!(!p.pull(30.0, 9, 9) && p.lag().is_none() && !p.end());
        p.begin(40.0, false);
        // The next one comes into sight at once, a quarter of the way.
        assert!(p.pull(10.0, 9, 9) && !p.pull(5.0, 9, 9) && !p.pull(-5.0, 9, 9));
        assert_eq!((p.by, p.lag()), (1, Some(-0.75)));
        // Down beyond where it began it is the other one.
        assert!(p.pull(-20.0, 9, 9));
        assert_eq!((p.by, p.lag()), (-1, Some(0.75)));
        // Something that turns it meanwhile does not get lost.
        p.turn(5);
        assert_eq!((p.by, p.lag()), (4, Some(0.75)));
        assert!(p.end() && !p.end());
        assert_eq!((p.by, p.lag()), (5, None));
        p.begin(40.0, false);
        assert!(p.pull(21.0, 9, 9) && !p.end());
        assert_eq!(p.by, 6);
        // At the end of the list nothing gives way.
        p.begin(40.0, false);
        assert!(!p.pull(30.0, 9, 6));
        assert_eq!(p.lag(), Some(0.0));
        p.end();
        // With reduced motion there is only one or the other.
        p.begin(40.0, true);
        assert!(!p.pull(-19.0, 9, 9) && p.pull(-1.0, 9, 9));
        assert_eq!((p.by, p.lag()), (5, Some(0.0)));
    }
    #[test]
    fn remembers_what_each_player_played() {
        let mut h = Heard::default();
        for (app, t, a) in [("s", "A", ""), ("s", "A", "x"), ("b", "Video", ""), ("s", "B", "y"), ("s", " ", ""), ("s", "C", "z")] {
            h.hears(app, t, a);
        }
        assert_eq!(h.before("s").map(|p| (p.title.as_str(), p.artist.as_str())).collect::<Vec<_>>(), [("B", "y"), ("A", "x")]);
        assert_eq!((h.before("b").count(), h.before("other").count()), (0, 0));
        // Back to the one before: that is no longer behind it.
        h.hears("s", "B", "y");
        assert_eq!(h.before("s").map(|p| (p.title.as_str(), p.artist.as_str())).collect::<Vec<_>>(), [("A", "x")]);
        // Where a song was goes with it, but only with the one that plays.
        let at = |t: &str| Next { index: 4, id: "x".into(), title: t.into(), artist: String::new(), seconds: 0, cover: String::new() };
        h.placed("s", &at("A"));
        h.placed("s", &at("B"));
        h.hears("s", "D", "");
        assert_eq!(h.before("s").map(|p| p.place.as_ref().map(|n| n.index)).collect::<Vec<_>>(), [Some(4), None]);
        assert_eq!((h.again(None).len(), h.again(Some("x")).len()), (1, 0));
        (0..100).for_each(|i| h.hears("s", &i.to_string(), ""));
        assert_eq!(h.0.len(), Heard::MOST);
        let titles = |h: &Heard| h.before("s").map(|p| p.title.clone()).collect::<Vec<_>>();
        assert_eq!(titles(&h), ["98", "97"]);
        h.hears("s", "98", "");
        assert_eq!(titles(&h), ["97", "96"]);
    }
    fn settle(l: &mut Lift) {
        assert!((0..200).any(|_| !l.step(0.016, false)));
    }
    #[test]
    fn the_others_make_way_for_a_row() {
        let mut l = Lift::new(3, 6, 40.0, 130.0);
        assert_eq!((l.to(), l.top(3)), (3, 120.0));
        l.follow(55.0);
        assert_eq!((l.to(), l.at), (1, 45.0));
        assert!(l.step(0.016, false) && l.top(1) > 40.0 && l.top(1) < 80.0);
        settle(&mut l);
        assert_eq!([0, 1, 2, 4, 5].map(|i| l.top(i)), [0.0, 80.0, 120.0, 160.0, 200.0]);
        l.follow(9999.0);
        assert!(!l.step(0.0, true));
        assert_eq!((l.to(), [0, 1, 2, 4, 5].map(|i| l.top(i))), (5, [0.0, 40.0, 80.0, 120.0, 160.0]));
    }
    #[test]
    fn a_row_lands_or_goes_back() {
        let mut l = Lift::new(0, 4, 40.0, 5.0);
        l.follow(90.0);
        let mut back = l.clone();
        l.land(true);
        l.follow(0.0);
        settle(&mut l);
        assert_eq!((l.to(), l.at), (2, 80.0));
        back.land(false);
        settle(&mut back);
        assert_eq!((back.to(), back.at, back.top(1)), (0, 0.0, 40.0));
    }
    #[test]
    fn a_list_goes_along_near_its_ends() {
        assert_eq!([drift(100.0, 200.0), drift(-5.0, 200.0), drift(200.0, 200.0)], [0.0, -700.0, 700.0]);
        assert!(drift(20.0, 200.0) < 0.0 && drift(190.0, 200.0) > drift(170.0, 200.0));
    }
}
