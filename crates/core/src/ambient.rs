//! Lights that go with what is on a screen: which colour a picture has as a whole, and how it is followed without flicker.

/// A colour as bright as it can be, and beside it how bright the picture is; all from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade {
    pub rgb: [f32; 3],
    pub level: f32,
}
impl Shade {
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
/// bars above and below a film only make it darker. `None` for no picture.
pub fn shade(dots: &[u8]) -> Option<Shade> {
    let (mut sum, mut weight, mut light, mut n) = ([0.0f32; 3], 0.0, 0.0, 0.0);
    for d in dots.as_chunks::<4>().0 {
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
    now: Option<Shade>,
    told: Option<Shade>,
}
impl Follow {
    /// A black picture has no colour, so the last one stays while it gets dark.
    fn aim(&self, goal: Shade) -> Shade {
        match self.now {
            Some(now) if goal.level < 0.03 => Shade { rgb: now.rgb, ..goal },
            _ => goal,
        }
    }
    /// One step towards it; `Some` when the lights should hear of it.
    pub fn step(&mut self, goal: Shade) -> Option<Shade> {
        let goal = self.aim(goal);
        let next = match self.now {
            None => goal,
            Some(now) => {
                let far = now.apart(&goal);
                let k = if far > 0.4 { 0.85 } else { 0.4 };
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

/// How long to wait from one colour to the next: the bridge of Hue takes about ten orders a second, for all lamps together.
pub fn pace(hue: usize) -> std::time::Duration {
    std::time::Duration::from_millis((hue as u64 * 110).clamp(150, 1500))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn picture(parts: &[([u8; 3], usize)]) -> Vec<u8> {
        parts.iter().flat_map(|(c, n)| [c[2], c[1], c[0], 0].repeat(*n)).collect()
    }
    #[test]
    fn what_is_colourful_counts() {
        assert_eq!(shade(&[]), None);
        let of = |p: &[([u8; 3], usize)]| shade(&picture(p)).unwrap();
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
        assert_eq!((f.step(red), f.step(red)), (Some(red), None));
        assert!(f.rests(Some(red)) && !f.rests(Some(dark)));
        let first = f.step(dark).unwrap();
        assert!(first.level > 0.6 && first.level < 0.8, "within a scene it goes slowly");
        let told = (0..30).filter(|_| f.step(dark).is_some()).count();
        assert!(told < 10 && f.rests(Some(dark)));
        assert!(f.step(blue).unwrap().rgb[2] > 0.8, "another scene is there at once");
        (0..30).for_each(|_| _ = f.step(blue));
        let black = Shade { rgb: [1.0; 3], level: 0.0 };
        (0..30).for_each(|_| _ = f.step(black));
        assert!(f.rests(Some(black)) && f.now == Some(Shade { level: 0.0, ..blue }), "it gets dark, not white");
    }
    #[test]
    fn the_bridge_is_not_asked_too_much() {
        assert_eq!([0, 1, 2, 5, 50].map(|n| pace(n).as_millis()), [150, 150, 220, 550, 1500]);
    }
}
