//! A row of a list that is carried to another place by its handle, while the others make way.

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

#[cfg(test)]
mod tests {
    use super::*;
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
