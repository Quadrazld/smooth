//! What YouTube Music thinks one would like to hear again, as Aeri keeps it from its first page (`home.json`).
//!
//! Only the songs of two of its shelves are taken. Whose account it is stands in that file too, and goes no further than this.
use crate::aeri::{is_id, small_cover, Next};
use serde_json::Value;

/// The file is about 40 KB.
pub const LONGEST: u64 = 2 << 20;
/// More of a shelf than that is not shown.
const MOST: usize = 30;

#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    /// These were heard often once, but not lately.
    pub forgotten: bool,
    pub songs: Vec<Next>,
}
impl Shelf {
    pub fn title(&self) -> &'static str {
        if self.forgotten {
            "Unutulan favoriler"
        } else {
            "Tekrar dinle"
        }
    }
}
/// The shelves that have songs, and only those: playlists, albums and artists are left out.
pub fn read(kept: &[u8]) -> Vec<Shelf> {
    let v: Value = serde_json::from_slice(kept).unwrap_or_default();
    let mut all: Vec<Shelf> = v.get("shelves").and_then(Value::as_array).into_iter().flatten().filter_map(shelf).collect();
    all.sort_by_key(|s| s.forgotten);
    all.dedup_by_key(|s| s.forgotten);
    all
}
fn shelf(v: &Value) -> Option<Shelf> {
    // The first one is marked, whatever it is called. The other can only be told by its name.
    let again = v.get("speed_dial").and_then(Value::as_bool) == Some(true);
    let title = v.get("title").and_then(Value::as_str).unwrap_or_default().trim().to_lowercase();
    let forgotten = !again && matches!(title.as_str(), "forgotten favorites" | "forgotten favourites" | "unutulan favoriler");
    if !again && !forgotten {
        return None;
    }
    let kind = v.get("kind")?;
    let cards = kind.get("Cards").and_then(Value::as_array).into_iter().flatten().filter_map(|c| c.get("target")?.get("Song"));
    let rows = kind.get("Songs").and_then(|s| s.get("tracks")).and_then(Value::as_array).into_iter().flatten();
    let mut songs: Vec<Next> = vec![];
    for n in cards.chain(rows).filter_map(song) {
        if songs.len() < MOST && songs.iter().all(|s| s.id != n.id) {
            songs.push(n);
        }
    }
    (!songs.is_empty()).then_some(Shelf { forgotten, songs })
}
fn song(v: &Value) -> Option<Next> {
    let short = |s: &str| s.trim().chars().take(200).collect::<String>();
    let id = v.get("id")?.as_str().filter(|i| i.len() == 11 && is_id(i))?;
    let title = short(v.get("title")?.as_str()?);
    let names: Vec<_> = v.get("artists").and_then(Value::as_array).into_iter().flatten().filter_map(|a| a.get("name")?.as_str()).collect();
    let covers = v.get("thumbs").and_then(Value::as_array).into_iter().flatten().filter_map(|t| t.get("url")?.as_str());
    let cover = covers.rev().find(|u| small_cover(u).is_some()).unwrap_or_default().to_string();
    let seconds = v.get("duration").and_then(Value::as_u64).and_then(|s| s.try_into().ok()).unwrap_or(0);
    (!title.is_empty()).then(|| Next { index: 0, id: id.into(), title, artist: short(&names.join(", ")), seconds, cover })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn card(id: &str, title: &str) -> Value {
        let pic = |n: u32| json!({ "url": format!("https://yt3.googleusercontent.com/abc=w{n}-h{n}-l90-rj"), "width": n, "height": n });
        json!({ "title": title, "target": { "Song": { "id": id, "title": title, "artists": [{ "name": "Biri" }, { "name": "Öbürü" }], "duration": null, "thumbs": [pic(226), pic(544)] } } })
    }
    #[test]
    fn songs_only() {
        let list = json!({ "title": "Liked", "target": { "Playlist": "LM" } });
        let album = json!({ "title": "Albüm", "target": { "Album": "MPREb" } });
        let file = json!({ "logged_in": true, "shelves": [
            { "title": "Forgotten favorites", "speed_dial": false, "kind": { "Cards": [album, card("abcdefghijk", "Eski")] } },
            { "title": "Yeniden", "strapline": "HESABIN ADI", "speed_dial": true, "kind": { "Cards": [list, card("bbbbbbbbbbb", "Bir"), card("bbbbbbbbbbb", "Bir"), card("kötü", "Yok")] } },
            { "title": "Your daily discover", "kind": { "Cards": [card("ccccccccccc", "Başka")] } },
        ] });
        let all = read(file.to_string().as_bytes());
        assert_eq!(all.iter().map(|s| (s.title(), s.songs.len())).collect::<Vec<_>>(), [("Tekrar dinle", 1), ("Unutulan favoriler", 1)]);
        let n = &all[0].songs[0];
        assert_eq!((n.title.as_str(), n.artist.as_str(), n.seconds), ("Bir", "Biri, Öbürü", 0));
        assert_eq!(n.cover, "https://yt3.googleusercontent.com/abc=w544-h544-l90-rj");
        assert!(!format!("{all:?}").contains("HESABIN"));
    }
    #[test]
    fn anything_else_is_nothing() {
        for s in ["", "[]", "{}", r#"{"shelves":3}"#, r#"{"shelves":[{"speed_dial":true}]}"#, r#"{"shelves":[{"speed_dial":true,"kind":{"Cards":[{"target":"x"}]}}]}"#] {
            assert!(read(s.as_bytes()).is_empty(), "{s}");
        }
    }
}
