//! Aeri, a player for YouTube Music, as it speaks to a Stream Deck: what it says of itself, and the two things it is asked to do.
//! After `src/remote.rs` of github.com/grapedjuice/ytm-rs.
use serde_json::{json, Value};

/// Where it listens, on this computer only.
pub const PORT: u16 = 26540;
/// With fifty songs to come it says about 13 KB. Nothing longer than this is read.
pub const LONGEST: usize = 256 * 1024;

/// What is known of the song that plays. What it did not say, or said wrongly, is `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// The video. Only what is safe as the name of a file.
    pub id: Option<String>,
    pub title: String,
    pub artist: String,
    pub liked: Option<bool>,
    /// 0–1.
    pub volume: Option<f32>,
}
impl Snapshot {
    pub fn read(text: &str) -> Option<Snapshot> {
        let v: Value = serde_json::from_str(text).ok().filter(Value::is_object)?;
        let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let volume = v.get("volume").and_then(Value::as_f64).filter(|v| (0.0..=1.0).contains(v)).map(|v| v as f32);
        let id = Some(text("id")).filter(|i| is_id(i));
        Some(Snapshot { id, title: text("title"), artist: text("artist"), liked: v.get("liked").and_then(Value::as_bool), volume })
    }
    /// Is this the song somebody else knows by that title and artist? Without both names there is no telling.
    pub fn is(&self, title: &str, artist: &str) -> bool {
        let same = |a: &str, b: &str| !a.trim().is_empty() && a.trim() == b.trim();
        same(&self.title, title) && same(&self.artist, artist)
    }
}

/// Letters, digits, `-` and `_`.
pub fn is_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Like what is playing, or take it back. The state is said outright: “the other one” could cross with a click in Aeri.
pub fn like(on: bool) -> String {
    json!({ "cmd": "like", "value": on }).to_string()
}
/// Volumes go in steps of a hundredth.
pub fn step(v: f32) -> f32 {
    if v.is_finite() {
        (v.clamp(0.0, 1.0) * 100.0).round() / 100.0
    } else {
        0.0
    }
}
/// Its volume and the one Windows keeps for it in the mixer go on top of each other: with the latter low, even all of its own is quiet.
/// What its own has to be to sound the same alone, with the mixer at its full; `None` if that is there already.
/// Its slider goes by the cube, as ears do.
pub fn alone(own: f32, mixer: f32) -> Option<f32> {
    if !(own.is_finite() && (0.0..0.97).contains(&mixer)) {
        return None;
    }
    let v = step(own * mixer.cbrt());
    // Quiet is not silent.
    Some(if own > 0.0 && mixer > 0.0 { v.max(0.01) } else { v })
}
pub fn set_volume(v: f32) -> String {
    // As `f32` it would be written as 0.3499999940395355.
    json!({ "cmd": "set_volume", "value": (step(v) as f64 * 100.0).round() / 100.0 }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    // The names and the shape are those of its own tests; made up otherwise.
    const SONG: &str = r#"{"id":"dQw4w9WgXcQ","index":2,"title":"Song","artist":"Artist","album":null,"cover_url":null,"playing":true,"liked":true,"disliked":false,"repeat":"off","shuffle":false,"volume":0.97,"position":226,"duration":301,"up_next":[{"index":3,"id":"abc","title":"Next","artist":"B","cover_url":null,"duration":null}]}"#;

    #[test]
    fn reads_what_plays() {
        let s = Snapshot::read(SONG).unwrap();
        assert_eq!(s, Snapshot { id: Some("dQw4w9WgXcQ".into()), title: "Song".into(), artist: "Artist".into(), liked: Some(true), volume: Some(0.97) });
        assert!(s.is("Song", "Artist") && s.is(" Song ", "Artist"));
        assert!(!s.is("Song", "") && !s.is("Next", "B") && !s.is("song", "Artist") && !s.is("Song", "Artist & B"));
        for bad in ["../../x", "a.b", "", "C:x", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"] {
            assert_eq!(Snapshot::read(&SONG.replace("dQw4w9WgXcQ", bad)).unwrap().id, None);
        }
        // Before anything plays.
        let none = Snapshot::read(r#"{"id":null,"title":"","artist":"","liked":false,"volume":1.0}"#).unwrap();
        assert!(!none.is("", "") && none.volume == Some(1.0));
    }
    #[test]
    fn two_volumes_become_one_as_loud_as_both() {
        assert_eq!([alone(0.4, 0.09), alone(1.0, 0.05), alone(0.02, 0.01)], [Some(0.18), Some(0.37), Some(0.01)]);
        assert_eq!([alone(0.0, 0.5), alone(0.6, 0.0)], [Some(0.0), Some(0.0)]);
        assert_eq!([alone(0.4, 1.0), alone(0.4, 0.98), alone(f32::NAN, 0.5), alone(0.4, f32::NAN), alone(0.4, -1.0)], [None; 5]);
        for (own, mixer) in [(0.4f32, 0.09f32), (1.0, 0.05), (0.8, 0.5)] {
            let (both, one) = (own.powi(3) * mixer, alone(own, mixer).unwrap().powi(3));
            assert!((one / both - 1.0).abs() < 0.1, "{own} {mixer}");
        }
    }
    #[test]
    fn what_is_missing_or_odd_is_unknown() {
        for bad in ["", "nope", "[]", "7", "null", &SONG[..100]] {
            assert_eq!(Snapshot::read(bad), None, "{bad}");
        }
        assert_eq!(Snapshot::read("{}"), Some(Snapshot::default()));
        let odd = Snapshot::read(r#"{"title":7,"artist":null,"liked":"yes","volume":"loud"}"#);
        assert_eq!(odd, Some(Snapshot::default()));
        for v in ["-0.1", "1.5", "1e300", "null"] {
            assert_eq!(Snapshot::read(&SONG.replace("0.97", v)).unwrap().volume, None, "{v}");
        }
    }
    #[test]
    fn asks_in_its_words() {
        assert_eq!([like(true), like(false)], [r#"{"cmd":"like","value":true}"#, r#"{"cmd":"like","value":false}"#]);
        assert_eq!(set_volume(0.5), r#"{"cmd":"set_volume","value":0.5}"#);
        assert_eq!([set_volume(0.351), set_volume(7.0), set_volume(-1.0), set_volume(f32::NAN)].map(|s| s[28..].to_string()), ["0.35}", "1.0}", "0.0}", "0.0}"]);
    }
}
