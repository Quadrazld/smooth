//! Aeri, a player for YouTube Music, as it speaks to a Stream Deck: what it says of itself, and the few things it is asked to do.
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
    pub shuffle: Option<bool>,
    pub repeat: Option<Repeat>,
    /// The songs to come.
    pub next: Vec<Next>,
    /// The song that plays as one of the queue.
    pub own: Option<Next>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Off,
    All,
    One,
}
impl Repeat {
    fn name(self) -> &'static str {
        match self {
            Repeat::Off => "off",
            Repeat::All => "all",
            Repeat::One => "one",
        }
    }
    /// The order in which its own button goes.
    pub fn turned(self) -> Repeat {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }
}
/// A song that waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Next {
    /// Its place in the queue, which moves when the queue changes.
    pub index: usize,
    pub id: String,
    pub title: String,
    pub artist: String,
    /// 0 if it is not known.
    pub seconds: u32,
    /// Where its picture is on the internet, which also tells how the file is called in which Aeri keeps it.
    pub cover: String,
}
/// How the files may be called in which Aeri keeps small pictures of that address, the best first. It takes the number Rust's own
/// hasher makes of the address with the size in it. Should either change, they are simply not found.
pub fn kept_covers(url: &str) -> Vec<String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let Some((base, _)) = url.rsplit_once("=w") else { return vec![] };
    let name = |n: u32| {
        let mut h = DefaultHasher::new();
        format!("{base}=w{n}-h{n}-l90-rj").hash(&mut h);
        format!("{:016x}", h.finish())
    };
    [120, 60, 180, 226].map(name).to_vec()
}
/// Where to get a small picture of a song that Aeri has not shown yet, and what to call the file. Only from the two hosts such
/// pictures come from, whatever Aeri says.
pub fn small_cover(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("https://")?;
    let plain = |s: &str| !s.is_empty() && s.len() <= 400 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_/.".contains(&b));
    let small = if let Some(video) = rest.strip_prefix("i.ytimg.com/vi/") {
        let id = video.split('/').next().filter(|i| plain(i) && !i.contains('.') && i.len() <= 20)?;
        format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")
    } else {
        let (base, _) = rest.rsplit_once("=w")?;
        let host = ["yt3.googleusercontent.com/", "lh3.googleusercontent.com/"].into_iter().find(|h| base.starts_with(h))?;
        plain(&base[host.len()..]).then(|| format!("https://{base}=w120-h120-l90-rj"))?
    };
    let sum = small.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    Some((small, format!("{sum:016x}.jpg")))
}
/// No picture is larger than this.
pub const COVER: usize = 100 << 10;
/// So many of the pictures we got stay on the disk, and so many bytes of them.
pub const COVERS: usize = 40_000;
pub const COVER_BYTES: u64 = 200 << 20;
/// Which of the files have to go, by name, size and when they were last looked at: those nobody has looked at for the longest time.
pub fn covers_to_drop<T: Ord>(mut files: Vec<(String, u64, T)>) -> Vec<String> {
    files.sort_by(|a, b| b.2.cmp(&a.2));
    let (mut n, mut bytes) = (0, 0);
    let stays = |f: &(String, u64, T)| {
        (n, bytes) = (n + 1, bytes + f.1);
        n <= COVERS && bytes <= COVER_BYTES
    };
    let kept = files.iter().map(stays).take_while(|s| *s).count();
    files.split_off(kept).into_iter().map(|f| f.0).collect()
}
/// It sends no more than this, and no more is kept.
const MOST: usize = 50;
fn next(v: &Value) -> Option<Next> {
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().chars().take(200).collect::<String>();
    let index = usize::try_from(v.get("index")?.as_u64()?).ok()?;
    let id = v.get("id")?.as_str().filter(|i| is_id(i))?.to_string();
    let seconds = v.get("duration").and_then(Value::as_u64).and_then(|d| u32::try_from(d).ok()).unwrap_or(0);
    let cover = v.get("cover_url").and_then(Value::as_str).filter(|u| u.starts_with("https://") && u.len() <= 500).unwrap_or_default().into();
    Some(Next { index, id, title: text("title"), artist: text("artist"), seconds, cover }).filter(|n| !n.title.trim().is_empty())
}
impl Snapshot {
    pub fn read(text: &str) -> Option<Snapshot> {
        let v: Value = serde_json::from_str(text).ok().filter(Value::is_object)?;
        let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let volume = v.get("volume").and_then(Value::as_f64).filter(|v| (0.0..=1.0).contains(v)).map(|v| v as f32);
        let id = Some(text("id")).filter(|i| is_id(i));
        let on = |k: &str| v.get(k).and_then(Value::as_bool);
        let repeat = [Repeat::Off, Repeat::All, Repeat::One].into_iter().find(|r| r.name() == text("repeat"));
        let own = next(&v);
        let next = v.get("up_next").and_then(Value::as_array).map(|a| a.iter().take(MOST).filter_map(next).collect()).unwrap_or_default();
        Some(Snapshot { id, title: text("title"), artist: text("artist"), liked: on("liked"), volume, shuffle: on("shuffle"), repeat, next, own })
    }
    /// Is this the song somebody else knows by that title and artist? Without both names there is no telling.
    pub fn is(&self, title: &str, artist: &str) -> bool {
        let same = |a: &str, b: &str| !a.trim().is_empty() && a.trim() == b.trim();
        same(&self.title, title) && same(&self.artist, artist)
    }
    /// Have the song that is `from` rows down the list come `to` rows down. Aeri looks once more whether it is still where it was.
    pub fn moved(&self, from: usize, to: usize) -> Option<String> {
        let (song, place) = (self.next.get(from)?, self.next.get(to)?.index);
        (from != to).then(|| json!({ "cmd": "move", "value": song.index, "to": place, "id": song.id }).to_string())
    }
    /// The same for the list that is on show, until Aeri says it itself.
    pub fn reorder(&mut self, from: usize, to: usize) {
        if from.max(to) >= self.next.len() {
            return;
        }
        let places: Vec<usize> = self.next.iter().map(|n| n.index).collect();
        let song = self.next.remove(from);
        self.next.insert(to, song);
        self.next.iter_mut().zip(places).for_each(|(n, p)| n.index = p);
    }
    /// How far down the list a song is, if it is still in that place.
    pub fn row(&self, index: usize, id: &str) -> Option<usize> {
        self.next.iter().position(|n| n.index == index && n.id == id)
    }
}
/// Put a song into the queue: right after the one that plays, or at the end.
pub fn enqueue(id: &str, next: bool) -> String {
    json!({ "cmd": "enqueue", "value": id, "next": next }).to_string()
}

/// Letters, digits, `-` and `_`.
pub fn is_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Like what is playing, or take it back. The state is said outright: “the other one” could cross with a click in Aeri.
pub fn like(on: bool) -> String {
    json!({ "cmd": "like", "value": on }).to_string()
}
/// Play a song of the queue. It does so only if that song is still in that place.
pub fn jump(index: usize, id: &str) -> String {
    json!({ "cmd": "jump", "value": index, "id": id }).to_string()
}
/// Take a song out of the queue, if it is still in that place.
pub fn remove(index: usize, id: &str) -> String {
    json!({ "cmd": "remove", "value": index, "id": id }).to_string()
}
pub fn dislike() -> String {
    json!({ "cmd": "dislike", "value": true }).to_string()
}
/// It answers with the playlists that songs can go into.
pub fn lists() -> String {
    json!({ "cmd": "get_playlists" }).to_string()
}
/// It answers whether that was done.
pub fn add_to(list: &str, id: &str) -> String {
    json!({ "cmd": "add_to_playlist", "playlist_id": list, "video_id": id }).to_string()
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Added {
    Yes,
    Already,
    No,
}
/// What it says only to who has asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// Numbers and names; `None` if it could not get them.
    Lists(Option<Vec<(String, String)>>),
    Added(Added),
    /// Something newer than we are.
    Other,
}
impl Reply {
    /// `None`: this is no answer, but what it says of itself.
    pub fn read(text: &str) -> Option<Reply> {
        let v: Value = serde_json::from_str(text).ok()?;
        let one = |p: &Value| {
            let id = p.get("id")?.as_str().filter(|i| crate::remote::is_list(i))?;
            let title: String = p.get("title")?.as_str()?.chars().take(100).collect();
            Some((id.to_string(), title)).filter(|p| !p.1.trim().is_empty())
        };
        Some(match v.get("event")?.as_str().unwrap_or_default() {
            "playlists" if v.get("error").is_some_and(|e| !e.is_null()) => Reply::Lists(None),
            "playlists" => Reply::Lists(v.get("playlists").and_then(Value::as_array).map(|a| a.iter().filter_map(one).take(200).collect())),
            "playlist_result" => Reply::Added(match v.get("status").and_then(Value::as_str) {
                Some("success") => Added::Yes,
                Some("already_exists") => Added::Already,
                _ => Added::No,
            }),
            _ => Reply::Other,
        })
    }
}
/// The other one: it cannot be told which.
pub fn shuffle() -> String {
    json!({ "cmd": "shuffle" }).to_string()
}
pub fn repeat(r: Repeat) -> String {
    json!({ "cmd": "repeat", "value": r.name() }).to_string()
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
    #[test]
    fn finds_the_pictures_it_keeps() {
        let names = kept_covers("https://yt3.googleusercontent.com/abc=w544-h544-l90-rj");
        assert_eq!((names.len(), names[1].as_str()), (4, "d32f39ff5b5db9b8"));
        assert!(kept_covers("").is_empty() && kept_covers("https://i.ytimg.com/vi/abc/default.jpg").is_empty());
    }

    #[test]
    fn pictures_come_from_nowhere_else() {
        let (url, name) = small_cover("https://yt3.googleusercontent.com/a-b_C/d=w544-h544-l90-rj").unwrap();
        assert_eq!(url, "https://yt3.googleusercontent.com/a-b_C/d=w120-h120-l90-rj");
        assert!(name.len() == 20 && name.ends_with(".jpg"));
        assert_eq!(small_cover("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg?sqp=x&rs=y").unwrap().0, "https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg");
        for bad in [
            "",
            "http://yt3.googleusercontent.com/a=w1",
            "https://yt3.googleusercontent.com.evil.example/a=w1",
            "https://evil.example/yt3.googleusercontent.com/a=w1",
            "https://yt3.googleusercontent.com@evil.example/a=w1",
            "https://yt3.googleusercontent.com/a?to=b=w1",
            "https://yt3.googleusercontent.com/=w1",
            "https://i.ytimg.com/vi/../x.jpg",
            "https://i.ytimg.com/vi/",
            "https://127.0.0.1/a=w1",
        ] {
            assert_eq!(small_cover(bad), None, "{bad}");
        }
    }
    #[test]
    fn the_pictures_we_got_never_take_much_room() {
        let some = |n: usize, size: u64| (0..n).map(|i| (i.to_string(), size, i)).collect::<Vec<_>>();
        assert!(covers_to_drop(some(COVERS, 5000)).is_empty());
        assert_eq!(covers_to_drop(some(COVERS + 2, 5000)), ["1", "0"], "the oldest go");
        let most = COVER_BYTES as usize / COVER;
        assert_eq!(covers_to_drop(some(most + 9, COVER as u64)).len(), 9);
    }

    // The names and the shape are those of its own tests; made up otherwise.
    const SONG: &str = r#"{"id":"dQw4w9WgXcQ","index":2,"title":"Song","artist":"Artist","album":null,"cover_url":null,"playing":true,"liked":true,"disliked":false,"repeat":"off","shuffle":false,"volume":0.97,"position":226,"duration":301,"up_next":[{"index":3,"id":"abc","title":"Next","artist":"B","cover_url":null,"duration":null}]}"#;

    #[test]
    fn reads_what_plays() {
        let s = Snapshot::read(SONG).unwrap();
        assert_eq!(
            s,
            Snapshot {
                own: Some(Next { index: 2, id: "dQw4w9WgXcQ".into(), title: "Song".into(), artist: "Artist".into(), seconds: 301, cover: String::new() }),
                id: Some("dQw4w9WgXcQ".into()),
                title: "Song".into(),
                artist: "Artist".into(),
                liked: Some(true),
                volume: Some(0.97),
                shuffle: Some(false),
                repeat: Some(Repeat::Off),
                next: vec![Next { index: 3, id: "abc".into(), title: "Next".into(), artist: "B".into(), seconds: 0, cover: String::new() }]
            }
        );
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
    fn songs_to_come_are_kept_only_if_they_can_be_played() {
        let read = |s: &str| Snapshot::read(&format!(r#"{{"up_next":{s}}}"#)).unwrap().next;
        for bad in [
            "null",
            "7",
            "{}",
            "[]",
            "[7,null]",
            r#"[{"index":-1,"id":"a","title":"x"}]"#,
            r#"[{"index":1,"id":"../a","title":"x"}]"#,
            r#"[{"index":1,"id":"a","title":" "}]"#,
            r#"[{"id":"a","title":"x"}]"#,
        ] {
            assert_eq!(read(bad), [], "{bad}");
        }
        let one = format!(r#"{{"index":4,"id":"a-b_1","title":"{}","artist":null,"duration":61}}"#, "ş".repeat(900));
        let all = read(&format!("[{}]", vec![one; 70].join(",")));
        assert_eq!((all.len(), all[0].title.chars().count(), all[0].seconds, all[0].artist.as_str()), (50, 200, 61, ""));
        assert_eq!(Snapshot::read(r#"{"repeat":"twice","shuffle":1}"#), Some(Snapshot::default()));
    }
    #[test]
    fn songs_change_places() {
        let mut s = Snapshot::read(r#"{"up_next":[{"index":3,"id":"a","title":"A"},{"index":4,"id":"b","title":"B"},{"index":5,"id":"c","title":"C"}]}"#).unwrap();
        assert_eq!((s.row(5, "c"), s.row(5, "b"), s.row(9, "c")), (Some(2), None, None));
        assert_eq!(s.moved(2, 0).as_deref(), Some(r#"{"cmd":"move","value":5,"to":3,"id":"c"}"#));
        assert_eq!([s.moved(1, 1), s.moved(3, 0), s.moved(0, 3), Snapshot::default().moved(1, 0)], [None, None, None, None]);
        s.reorder(2, 0);
        s.reorder(0, 7);
        assert_eq!(s.next.iter().map(|n| (n.index, n.id.as_str())).collect::<Vec<_>>(), [(3, "c"), (4, "a"), (5, "b")]);
    }
    #[test]
    fn answers_are_not_songs() {
        let read = |s: &str| Reply::read(s);
        assert_eq!(
            read(r#"{"event":"playlists","playlists":[{"id":"PL-a_1","title":"Yol"},{"id":"../x","title":"y"},{"id":"b","title":" "}]}"#),
            Some(Reply::Lists(Some(vec![("PL-a_1".into(), "Yol".into())])))
        );
        assert_eq!(read(r#"{"event":"playlists","playlists":[],"error":"x"}"#), Some(Reply::Lists(None)));
        assert_eq!(read(r#"{"event":"playlist_result","status":"already_exists","playlist_id":"a","video_id":"b"}"#), Some(Reply::Added(Added::Already)));
        assert_eq!((read(r#"{"event":"playlist_result"}"#), read(r#"{"event":"news"}"#)), (Some(Reply::Added(Added::No)), Some(Reply::Other)));
        assert_eq!([read(SONG), read(""), read("{}")], [None, None, None]);
    }
    #[test]
    fn asks_in_its_words() {
        assert_eq!(remove(7, "abc"), r#"{"cmd":"remove","value":7,"id":"abc"}"#);
        assert_eq!(add_to("PL", "abc"), r#"{"cmd":"add_to_playlist","playlist_id":"PL","video_id":"abc"}"#);
        assert_eq!(jump(7, "abc"), r#"{"cmd":"jump","value":7,"id":"abc"}"#);
        assert_eq!(enqueue("abc", true), r#"{"cmd":"enqueue","value":"abc","next":true}"#);
        assert_eq!(shuffle(), r#"{"cmd":"shuffle"}"#);
        assert_eq!(repeat(Repeat::Off.turned()), r#"{"cmd":"repeat","value":"all"}"#);
        assert_eq!(Repeat::Off.turned().turned().turned(), Repeat::Off);
        assert_eq!([like(true), like(false)], [r#"{"cmd":"like","value":true}"#, r#"{"cmd":"like","value":false}"#]);
        assert_eq!(set_volume(0.5), r#"{"cmd":"set_volume","value":0.5}"#);
        assert_eq!([set_volume(0.351), set_volume(7.0), set_volume(-1.0), set_volume(f32::NAN)].map(|s| s[28..].to_string()), ["0.35}", "1.0}", "0.0}", "0.0}"]);
    }
}
