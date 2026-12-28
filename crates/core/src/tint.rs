//! What colour a lamp shines in: a white by its warmth, or a colour, and how the makers write either.
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tint {
    /// In kelvin; less is warmer.
    White(u16),
    Color([u8; 3]),
}
/// What a lamp is able to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Can {
    pub white: bool,
    pub color: bool,
}
impl Can {
    pub fn show(self, t: Tint) -> bool {
        match t {
            Tint::White(_) => self.white,
            Tint::Color(_) => self.color,
        }
    }
    pub fn any(self) -> bool {
        self.white || self.color
    }
    pub fn or(self, o: Can) -> Can {
        Can { white: self.white || o.white, color: self.color || o.color }
    }
}

/// Those one can choose from: first the whites of a home, from the evening to work, then colours.
pub const CHOICE: [(&str, Tint); 8] = [
    ("Gece ışığı", Tint::White(2200)),
    ("Sıcak beyaz", Tint::White(2700)),
    ("Doğal beyaz", Tint::White(4000)),
    ("Soğuk beyaz", Tint::White(6000)),
    ("Kırmızı", Tint::Color([255, 0, 0])),
    ("Yeşil", Tint::Color([0, 255, 0])),
    ("Mavi", Tint::Color([0, 0, 255])),
    ("Mor", Tint::Color([170, 0, 255])),
];

impl Tint {
    /// Roughly, for the screen and for lamps that want it so. After the well-known fit by Tanner Helland.
    pub fn rgb(self) -> [u8; 3] {
        let k = match self {
            Tint::Color(c) => return c,
            Tint::White(k) => k.clamp(1500, 10_000) as f64 / 100.0,
        };
        let byte = |v: f64| v.clamp(0.0, 255.0).round() as u8;
        let r = if k <= 66.0 { 255.0 } else { 329.7 * (k - 60.0).powf(-0.1332) };
        let g = if k <= 66.0 { 99.47 * k.ln() - 161.12 } else { 288.12 * (k - 60.0).powf(-0.0755) };
        let b = if k >= 66.0 { 255.0 } else { 138.52 * (k - 10.0).ln() - 305.04 };
        [byte(r), byte(g), byte(b)]
    }
    /// The same to the eye. Lamps cannot show every colour and say what they made of it.
    pub fn like(self, o: Tint) -> bool {
        match (self, o) {
            (Tint::White(a), Tint::White(b)) => a.abs_diff(b) as f32 <= 0.08 * a.max(b) as f32,
            (Tint::Color(a), Tint::Color(b)) => match (angle(a), angle(b)) {
                (Some(a), Some(b)) => (a - b).abs().min(360.0 - (a - b).abs()) < 25.0,
                (None, None) => true,
                _ => false,
            },
            _ => false,
        }
    }

    /// For the bridge of Hue, which counts whites from 153 to 500, and colours by their place in the CIE diagram.
    pub fn hue(self) -> Value {
        match self {
            Tint::White(k) => json!({ "color_temperature": { "mirek": (1_000_000 / (k.max(1) as u32)).clamp(153, 500) } }),
            Tint::Color(c) => {
                let (x, y) = xy(c);
                json!({ "color": { "xy": { "x": x, "y": y } } })
            }
        }
    }
    pub fn of_hue(light: &Value) -> (Can, Option<Tint>) {
        let part = |k: &str| light.get(k).filter(|v| v.is_object());
        let (white, color) = (part("color_temperature"), part("color"));
        // Without a number the lamp shows a colour.
        let mirek = white.and_then(|w| w.get("mirek")?.as_u64()).filter(|m| (100..=1000).contains(m));
        let place = color.and_then(|c| Some((c.pointer("/xy/x")?.as_f64()?, c.pointer("/xy/y")?.as_f64()?)));
        let place = place.filter(|(x, y)| (0.0..=1.0).contains(x) && (0.01..=1.0).contains(y));
        let tint = mirek.map(|m| Tint::White((1_000_000 / m) as u16)).or(place.map(|(x, y)| Tint::Color(of_xy(x, y))));
        (Can { white: white.is_some(), color: color.is_some() }, tint)
    }
    /// For a lamp of Govee: with a warmth it leaves the colour alone.
    pub fn govee(self) -> Value {
        let [r, g, b] = self.rgb();
        let k = if let Tint::White(k) = self { k.clamp(2000, 9000) } else { 0 };
        json!({ "color": { "r": r, "g": g, "b": b }, "colorTemInKelvin": k })
    }
    pub fn of_govee(state: &Value) -> (Can, Option<Tint>) {
        let part = |k: &str| state.pointer(k).and_then(Value::as_u64);
        let byte = |k: &str| part(k).and_then(|v| u8::try_from(v).ok());
        let color = (|| Some([byte("/color/r")?, byte("/color/g")?, byte("/color/b")?]))();
        let kelvin = part("/colorTemInKelvin");
        let white = kelvin.filter(|k| (1500..=10_000).contains(k)).map(|k| Tint::White(k as u16));
        let tint = white.or(color.filter(|c| *c != [0; 3]).map(Tint::Color));
        (Can { white: kelvin.is_some(), color: color.is_some() }, tint)
    }
}

/// On the wheel of colours, in degrees; `None` for greys.
fn angle([r, g, b]: [u8; 3]) -> Option<f32> {
    let [r, g, b] = [r, g, b].map(|v| v as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    if max <= 0.0 || d / max < 0.15 {
        return None;
    }
    let part = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    Some(part * 60.0)
}
fn xy(c: [u8; 3]) -> (f64, f64) {
    let [r, g, b] = c.map(|v| {
        let v = v as f64 / 255.0;
        if v > 0.04045 {
            ((v + 0.055) / 1.055).powf(2.4)
        } else {
            v / 12.92
        }
    });
    let (x, y, z) = (0.4124 * r + 0.3576 * g + 0.1805 * b, 0.2126 * r + 0.7152 * g + 0.0722 * b, 0.0193 * r + 0.1192 * g + 0.9505 * b);
    let all = x + y + z;
    let four = |v: f64| (v * 10_000.0).round() / 10_000.0;
    if all <= 0.0 {
        (0.3127, 0.329)
    } else {
        (four(x / all), four(y / all))
    }
}
/// As bright as the screen can show it.
fn of_xy(x: f64, y: f64) -> [u8; 3] {
    let (big_x, z) = (x / y, (1.0 - x - y) / y);
    let all = [3.2406 * big_x - 1.5372 - 0.4986 * z, -0.9689 * big_x + 1.8758 + 0.0415 * z, 0.0557 * big_x - 0.204 + 1.057 * z].map(|v| v.max(0.0));
    let most = all.iter().fold(1e-6, |a: f64, b| a.max(*b));
    all.map(|v| {
        let v = v / most;
        let v = if v > 0.0031308 { 1.055 * v.powf(1.0 / 2.4) - 0.055 } else { 12.92 * v };
        (v * 255.0).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_comes_back_from_either_maker() {
        for (name, t) in CHOICE {
            let mut hue = json!({ "color": { "xy": { "x": 0.3, "y": 0.3 } }, "color_temperature": { "mirek": null, "mirek_valid": false } });
            for (k, v) in t.hue().as_object().unwrap() {
                hue[k] = v.clone();
            }
            let (can, back) = Tint::of_hue(&hue);
            assert!(can.white && can.color && back.unwrap().like(t), "{name}: {back:?}");
            let (can, back) = Tint::of_govee(&t.govee());
            assert!(can.white && can.color && back.unwrap().like(t), "{name}: {back:?}");
            let same: Vec<_> = CHOICE.iter().filter(|c| c.1.like(back.unwrap())).map(|c| c.0).collect();
            assert_eq!(same, [name]);
        }
    }
    #[test]
    fn writes_as_the_makers_want_it() {
        assert_eq!(Tint::White(2700).hue(), json!({ "color_temperature": { "mirek": 370 } }));
        assert_eq!(Tint::White(9000).hue(), json!({ "color_temperature": { "mirek": 153 } }));
        assert_eq!(Tint::Color([255, 0, 0]).hue(), json!({ "color": { "xy": { "x": 0.6401, "y": 0.33 } } }));
        assert_eq!(Tint::Color([1, 2, 3]).govee(), json!({ "color": { "r": 1, "g": 2, "b": 3 }, "colorTemInKelvin": 0 }));
        assert_eq!(Tint::White(2200).govee()["colorTemInKelvin"], 2200);
    }
    #[test]
    fn a_lamp_says_what_it_can() {
        assert_eq!(Tint::of_hue(&json!({ "on": {} })), (Can::default(), None));
        let white = json!({ "color_temperature": { "mirek": 250 } });
        assert_eq!(Tint::of_hue(&white), (Can { white: true, color: false }, Some(Tint::White(4000))));
        assert!(!Tint::of_hue(&white).0.show(Tint::Color([1, 1, 1])));
        for odd in [json!({ "color": { "xy": { "x": 9, "y": 0 } } }), json!({ "color": { "xy": "a" }, "color_temperature": 7 }), json!({ "color": {} })] {
            assert_eq!(Tint::of_hue(&odd).1, None);
        }
        assert_eq!(Tint::of_govee(&json!({ "onOff": 1 })), (Can::default(), None));
        assert_eq!(Tint::of_govee(&json!({ "color": { "r": 999, "g": 0, "b": 0 }, "colorTemInKelvin": 60_000 })).1, None);
    }
}
