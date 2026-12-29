//! Songs by what one types. Aeri itself finds nothing for others, so YouTube Music is asked as anybody who is not signed in, and
//! says it the way it tells its own page. That is not meant for others and may change; then nothing is found.
use crate::aeri::{is_id, Next};
use serde_json::{json, Value};

/// Where that goes.
pub const HOST: &str = "music.youtube.com";
pub const PATH: &str = "/youtubei/v1/search?prettyPrint=false";
/// Twenty songs are about 200 KB.
pub const LONGEST: usize = 2 << 20;
const MOST: usize = 30;

/// What is sent for these words: they alone, nothing of who asks. `None` if there is nothing to look for.
pub fn words(s: &str) -> Option<String> {
    let s: String = s.trim().chars().filter(|c| !c.is_control()).take(100).collect();
    (!s.is_empty()).then_some(s)
}
pub fn body(words: &str) -> String {
    // The last one asks for songs only: no videos, albums or people.
    json!({
        "context": { "client": { "clientName": "WEB_REMIX", "clientVersion": "1.20250101.01.00", "hl": "tr", "gl": "TR" } },
        "query": words,
        "params": "EgWKAQIIAWoKEAkQBRAKEAMQBA==",
    })
    .to_string()
}
/// The songs in the answer, the best first. `None` if it is none.
pub fn read(b: &[u8]) -> Option<Vec<Next>> {
    let v: Value = serde_json::from_slice(b).ok()?;
    v.get("contents")?;
    let mut out = vec![];
    walk(&v, &mut out);
    out.iter_mut().enumerate().for_each(|(i, n)| n.index = i);
    Some(out)
}
fn walk(v: &Value, out: &mut Vec<Next>) {
    if out.len() >= MOST {
        return;
    }
    match v {
        Value::Object(o) => match o.get("musicResponsiveListItemRenderer") {
            Some(r) => out.extend(song(r).filter(|n| out.iter().all(|o| o.id != n.id))),
            None => o.values().for_each(|v| walk(v, out)),
        },
        Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
        _ => {}
    }
}
fn song(r: &Value) -> Option<Next> {
    let id = r.pointer("/playlistItemData/videoId")?.as_str().filter(|i| is_id(i))?;
    let column = |n: usize| -> Vec<&str> {
        let runs = r.pointer(&format!("/flexColumns/{n}/musicResponsiveListItemFlexColumnRenderer/text/runs")).and_then(Value::as_array);
        runs.into_iter().flatten().filter_map(|r| r.get("text")?.as_str()).collect()
    };
    let short = |s: String| s.chars().filter(|c| !c.is_control()).take(200).collect::<String>();
    let title = short(column(0).concat());
    // "Somebody & Somebody • Album • 3:59"
    let about = column(1);
    let artist = short(about.iter().take_while(|s| s.trim() != "•").copied().collect());
    let seconds = about.last().and_then(|s| s.split(':').try_fold(0u32, |all, p| all.checked_mul(60)?.checked_add(p.parse().ok()?))).unwrap_or(0);
    let pictures = r.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails").and_then(Value::as_array);
    let cover = pictures.and_then(|p| p.last()?.get("url")?.as_str()).filter(|u| crate::aeri::small_cover(u).is_some()).unwrap_or_default().to_string();
    (!title.is_empty()).then(|| Next { index: 0, id: id.into(), title, artist, seconds, cover })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: &str, title: &str, about: &[&str], cover: &str) -> Value {
        let runs = |t: &[&str]| json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": t.iter().map(|t| json!({ "text": t })).collect::<Vec<_>>() } } });
        json!({ "musicResponsiveListItemRenderer": {
            "playlistItemData": { "videoId": id },
            "flexColumns": [runs(&[title]), runs(about)],
            "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [{ "url": cover }] } } },
        } })
    }
    #[test]
    fn songs_are_found_in_the_answer() {
        let pic = "https://yt3.googleusercontent.com/a-b=w120-h120-l90-rj";
        let rows = [
            row("dQw4w9WgXcQ", "Creep", &["Radiohead", " & ", "Biri", " • ", "Pablo Honey", " • ", "3:59"], pic),
            row("dQw4w9WgXcQ", "Creep", &["Radiohead"], pic),
            row("../../x", "Kötü", &["a"], pic),
            row("abcdefghijk", "Uzun", &["Biri", " • ", "1:00:01"], "https://evil.example/a=w1"),
            row("abcdefghijl", "", &["Biri"], pic),
        ];
        let all = read(json!({ "contents": { "a": [{ "b": rows }] } }).to_string().as_bytes()).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].title.as_str(), all[0].artist.as_str(), all[0].seconds, all[0].cover.as_str()), ("Creep", "Radiohead & Biri", 239, pic));
        assert_eq!((all[1].index, all[1].seconds, all[1].cover.as_str()), (1, 3601, ""));
        assert_eq!((read(b"{"), read(b"{}"), read(br#"{"contents":{}}"#)), (None, None, Some(vec![])));
    }
    #[test]
    fn only_the_words_are_sent() {
        assert_eq!((words("  a\nb "), words(" \t"), words(&"x".repeat(500)).map(|s| s.len())), (Some("ab".into()), None, Some(100)));
        let v: Value = serde_json::from_str(&body(r#"a"b"#)).unwrap();
        assert_eq!((v["query"].as_str(), v.as_object().map(|o| o.len())), (Some(r#"a"b"#), Some(3)));
    }
}
