//! Lights that go with what is on a screen: which colour a picture has as a whole, and how it is followed without flicker.

use crate::config::Pace;

/// A colour as bright as it can be, and beside it how bright the picture is; all from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade {
    pub rgb: [f32; 3],
    pub level: f32,
}
impl Shade {
    /// As one colour, no brighter than `top`.
    pub fn dimmed(&self, top: f32) -> [f32; 3] {
        self.rgb.map(|v| v * self.level * top)
    }
    pub fn bytes(&self) -> [u8; 3] {
        self.rgb.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
    fn all(&self) -> [f32; 4] {
        [self.rgb[0], self.rgb[1], self.rgb[2], self.level]
    }
    fn apart(&self, o: &Shade) -> f32 {
        self.all().iter().zip(o.all()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    }
}

/// Out of a small picture, four bytes a dot: blue, green, red and one that means nothing. What is colourful counts most, and black
/// bars above and below a film only make it darker. `None` for no picture. `at`: only the part around there, from -1 at the left to 1, of a
/// picture so many dots `wide`; `rows`: only from there to there, 0 is the top and 1 the bottom.
pub fn shade(dots: &[u8], wide: usize, at: Option<f32>, rows: Option<(f32, f32)>) -> Option<Shade> {
    let part = at.map(|x| {
        let (middle, half) = ((x.clamp(-1.0, 1.0) + 1.0) / 2.0 * wide as f32, wide as f32 * 0.2);
        // At the edge as much as in the middle.
        let from = (middle - half).clamp(0.0, wide as f32 - 2.0 * half);
        (from as usize, (from + 2.0 * half).ceil() as usize)
    });
    let tall = (dots.len() / 4 / wide.max(1)) as f32;
    // One row at least.
    let rows = rows.map(|(a, b)| (a * tall) as usize..((b * tall) as usize).max((a * tall) as usize + 1));
    let (mut sum, mut weight, mut light, mut n) = ([0.0f32; 3], 0.0, 0.0, 0.0);
    for (i, d) in dots.as_chunks::<4>().0.iter().enumerate() {
        if part.is_some_and(|(from, to)| !(from..to).contains(&(i % wide.max(1)))) {
            continue;
        }
        if rows.as_ref().is_some_and(|r| !r.contains(&(i / wide.max(1)))) {
            continue;
        }
        // Light adds up, and the numbers of a screen are roughly its root.
        let c = [d[2], d[1], d[0]].map(|v| (v as f32 / 255.0).powi(2));
        let (max, min) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let w = max - min + 0.05 * max;
        (0..3).for_each(|i| sum[i] += c[i] * w);
        (weight, light, n) = (weight + w, light + max, n + 1.0);
    }
    if n == 0.0 {
        return None;
    }
    let max = sum.iter().copied().fold(0.0, f32::max);
    // All black has no colour of its own.
    let rgb = if weight / n < 1e-4 || max <= 0.0 { [1.0; 3] } else { sum.map(|v| (v / max).sqrt()) };
    Some(Shade { rgb, level: (light / n).sqrt() })
}

/// Goes after what is seen: slowly through a scene, at once where another begins.
#[derive(Default)]
pub struct Follow {
    pace: Pace,
    now: Option<Shade>,
    told: Option<Shade>,
}
impl Follow {
    pub fn new(pace: Pace) -> Follow {
        Follow { pace, ..Default::default() }
    }
    /// A black picture has no colour, so the last one stays while it gets dark.
    fn aim(&self, goal: Shade) -> Shade {
        match self.now {
            Some(now) if goal.level < 0.03 => Shade { rgb: now.rgb, ..goal },
            _ => goal,
        }
    }
    pub fn now(&self) -> Option<Shade> {
        self.now
    }
    /// One step towards it after so much time; `Some` when the lights should hear of it.
    pub fn step(&mut self, goal: Shade, after: std::time::Duration) -> Option<Shade> {
        let goal = self.aim(goal);
        let next = match self.now {
            None => goal,
            Some(now) => {
                let far = now.apart(&goal);
                let (scene, cut) = match self.pace {
                    Pace::Soft => (0.35, 0.12),
                    Pace::Even => (0.14, 0.03),
                    Pace::Quick => (0.05, 0.012),
                };
                let k = 1.0 - (-after.as_secs_f32() / if far > 0.4 { cut } else { scene }).exp();
                let mix = |a: f32, b: f32| if far < 0.02 { b } else { a + (b - a) * k };
                Shade { rgb: [0, 1, 2].map(|i| mix(now.rgb[i], goal.rgb[i])), level: mix(now.level, goal.level) }
            }
        };
        self.now = Some(next);
        if self.told.is_some_and(|t| t.apart(&next) < 0.025) {
            return None;
        }
        self.told = Some(next);
        Some(next)
    }
    /// It has arrived, and nothing has to happen until the picture changes.
    pub fn rests(&self, goal: Option<Shade>) -> bool {
        self.now == goal.map(|g| self.aim(g))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const STEP: std::time::Duration = std::time::Duration::from_millis(70);
    fn picture(parts: &[([u8; 3], usize)]) -> Vec<u8> {
        parts.iter().flat_map(|(c, n)| [c[2], c[1], c[0], 0].repeat(*n)).collect()
    }
    #[test]
    fn what_is_colourful_counts() {
        assert_eq!(shade(&[], 0, None, None), None);
        let of = |p: &[([u8; 3], usize)]| shade(&picture(p), 1, None, None).unwrap();
        assert_eq!(of(&[([255, 0, 0], 10)]), Shade { rgb: [1.0, 0.0, 0.0], level: 1.0 });
        // A blue thing on a grey page, and the same with the bars of a film.
        let (page, film) = (of(&[([90, 90, 90], 60), ([20, 40, 230], 40)]), of(&[([0, 0, 0], 100), ([90, 90, 90], 60), ([20, 40, 230], 40)]));
        assert!(page.rgb[2] == 1.0 && page.rgb[0] < 0.4, "{page:?}");
        assert_eq!(page.bytes(), film.bytes());
        assert!(film.level < page.level);
        let (black, white) = (of(&[([0, 0, 0], 9)]), of(&[([255, 255, 255], 9)]));
        assert_eq!((black, white), (Shade { rgb: [1.0; 3], level: 0.0 }, Shade { rgb: [1.0; 3], level: 1.0 }));
    }
    #[test]
    fn it_follows_and_comes_to_rest() {
        let (red, dark) = (Shade { rgb: [1.0, 0.0, 0.0], level: 0.8 }, Shade { rgb: [1.0, 0.0, 0.0], level: 0.5 });
        let blue = Shade { rgb: [0.0, 0.0, 1.0], level: 0.8 };
        let mut f = Follow::default();
        assert_eq!((f.step(red, STEP), f.step(red, STEP)), (Some(red), None));
        assert!(f.rests(Some(red)) && !f.rests(Some(dark)));
        let first = f.step(dark, STEP).unwrap();
        assert!(first.level > 0.6 && first.level < 0.8, "within a scene it goes slowly");
        let told = (0..30).filter(|_| f.step(dark, STEP).is_some()).count();
        assert!(told < 10 && f.rests(Some(dark)));
        assert!(f.step(blue, STEP).unwrap().rgb[2] > 0.8, "another scene is there at once");
        (0..30).for_each(|_| _ = f.step(blue, STEP));
        let black = Shade { rgb: [1.0; 3], level: 0.0 };
        (0..30).for_each(|_| _ = f.step(black, STEP));
        assert!(f.rests(Some(black)) && f.now == Some(Shade { level: 0.0, ..blue }), "it gets dark, not white");
    }
    #[test]
    fn one_can_choose_how_closely() {
        let (a, b) = (Shade { rgb: [1.0; 3], level: 0.5 }, Shade { rgb: [1.0; 3], level: 0.8 });
        let after = |p| {
            let mut f = Follow::new(p);
            f.step(a, STEP);
            f.step(b, STEP).unwrap().level
        };
        assert!(after(Pace::Soft) < after(Pace::Even) && after(Pace::Even) < after(Pace::Quick));
    }
    #[test]
    fn each_light_has_its_part_of_the_picture() {
        // Ten dots wide: red at the left, blue at the right.
        let row = picture(&[([255, 0, 0], 5), ([0, 0, 255], 5)]).repeat(3);
        let at = |x| shade(&row, 10, Some(x), None).unwrap().bytes();
        assert_eq!([at(-1.0), at(1.0), at(0.0)], [[255, 0, 0], [0, 0, 255], [255, 0, 255]]);
        assert_eq!(shade(&row, 10, None, None).unwrap().bytes(), [255, 0, 255]);
        // Green above, red below.
        let tall = [picture(&[([0, 255, 0], 10)]).repeat(4), picture(&[([255, 0, 0], 10)]).repeat(4)].concat();
        let rows = |a, b| shade(&tall, 10, Some(1.0), Some((a, b))).unwrap().bytes();
        assert_eq!([rows(0.0, 0.5), rows(0.5, 1.0), rows(0.95, 0.96)], [[0, 255, 0], [255, 0, 0], [255, 0, 0]]);
        assert_eq!(Shade { rgb: [1.0, 0.5, 0.0], level: 0.5 }.dimmed(0.5), [0.25, 0.125, 0.0]);
    }
}
