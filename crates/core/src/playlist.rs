//! Playlists of YouTube Music on the phone: how they are called, their picture, and how Aeri is told to play one.
//!
//! Aeri keeps those of its sidebar in its settings, and tells their names itself from 0.5.2 on. A song of each, which it takes to play one,
//! YouTube says to everybody who has the link (oEmbed), without an account; so not of private ones.
use crate::remote::is_list;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// More than these are not kept.
pub const MOST: usize = 100;
/// The songs that were liked. Nobody else can look into them, and Aeri takes no song of theirs from a link.
pub const LIKED: &str = "LM";
/// An answer is less than 1 KB.
pub const LONGEST: usize = 16 << 10;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct List {
    pub id: String,
    pub title: String,
    pub cover: String,
    /// A song of it, for Aeri begins a list at a song. Empty: nobody without the account may look into it.
    pub song: String,
    /// It was added by its link, and Aeri did not tell of it.
    pub own: bool,
}

/// The number of the list in a link. Mixes are made for one person and are not among them.
pub fn linked(text: &str) -> Option<String> {
    let link = text.split_whitespace().find_map(|w| w.strip_prefix("https://"))?;
    let (host, rest) = link.split_once('/')?;
    let host = host.strip_prefix("www.").or(host.strip_prefix("m.")).unwrap_or(host);
    if !matches!(host, "music.youtube.com" | "youtube.com" | "youtu.be") {
        return None;
    }
    let id = rest.split('#').next()?.split_once('?')?.1.split('&').find_map(|p| p.strip_prefix("list="))?;
    plays(id).then(|| id.to_string())
}
/// Those Aeri takes from a link.
fn plays(id: &str) -> bool {
    is_list(id) && ["PL", "OLAK5uy_", "RDCLAK5uy_"].iter().any(|k| id.len() > k.len() + 5 && id.starts_with(k))
}
/// Where to ask about it.
pub fn about(id: &str) -> Option<String> {
    plays(id).then(|| format!("https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fplaylist%3Flist%3D{id}"))
}
/// What is said there. The picture is that of a song in it, and its address names the song.
pub fn read(id: &str, answer: &[u8]) -> Option<List> {
    let v: Value = serde_json::from_slice(answer).ok()?;
    let title: String = v.get("title")?.as_str()?.trim().chars().take(100).collect();
    let cover = v.get("thumbnail_url")?.as_str()?;
    let song = cover.strip_prefix("https://i.ytimg.com/vi/")?.split('/').next().filter(|s| s.len() == 11 && crate::aeri::is_id(s))?;
    (!title.is_empty()).then(|| List { id: id.into(), title, cover: format!("https://i.ytimg.com/vi/{song}/mqdefault.jpg"), song: song.into(), own: false })
}
/// Those the user has made, and before them the songs they like, out of Aeri's settings (`app.ron`). There is more in that file, and
/// what is not one of the lists goes no further than this.
pub fn kept(settings: &str) -> Option<Vec<List>> {
    let v: Value = serde_json::from_str(&entry(settings, "account_cache")?).ok()?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().trim().to_string();
    let me = text(&v, "name").to_lowercase();
    let one = |c: &Value| {
        let id = text(c.get("target")?, "Playlist");
        // Whose it is comes first below its name.
        let mine = me.is_empty() || text(c, "subtitle").to_lowercase().split('•').any(|p| p.trim() == me);
        let title: String = text(c, "title").chars().take(100).collect();
        let cover = c.get("thumbs").and_then(Value::as_array).into_iter().flatten().find_map(|t| picture(t.get("url")?.as_str()?)).unwrap_or_default();
        ((id == LIKED || plays(&id) && mine) && !title.is_empty()).then(|| List { id, title, cover, ..Default::default() })
    };
    let mut all: Vec<List> = v.get("playlists")?.as_array()?.iter().filter_map(one).collect();
    all.sort_by_key(|l| l.id != LIKED);
    Some(all)
}
/// What Aeri's settings, a map of texts, say for `key`.
fn entry(settings: &str, key: &str) -> Option<String> {
    // Within a text its quotes would have a backslash.
    let from = settings.split_once(&format!("\"{key}\""))?.1.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let (mut out, mut c) = (String::new(), from.chars());
    loop {
        match c.next()? {
            '"' => return Some(out),
            '\\' => out.push(match c.next()? {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                '0' => '\0',
                'u' => {
                    let hex: String = c.by_ref().skip_while(|c| *c == '{').take_while(|c| *c != '}').take(8).collect();
                    char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?
                }
                other => other,
            }),
            other => out.push(other),
        }
    }
}
/// One the user has chosen, from the host such pictures come from, which has those of its other name too.
fn picture(url: &str) -> Option<String> {
    let path = ["https://yt3.googleusercontent.com/", "https://yt3.ggpht.com/"].iter().find_map(|h| url.strip_prefix(h))?;
    let base = path.rsplit_once('=')?.0;
    Some(format!("https://yt3.googleusercontent.com/{base}=w544-h544-l90-rj"))
}
/// `new` has been asked about `old`: a picture that was chosen for it stays.
pub fn learnt(old: &List, new: List) -> List {
    let chosen = old.cover.starts_with("https://yt3.");
    List { own: old.own, cover: if chosen { old.cover.clone() } else { new.cover }, ..new }
}
/// The link that has Aeri show it, to begin it there.
pub fn page(id: &str) -> Option<String> {
    (id == LIKED || plays(id)).then(|| format!("https://music.youtube.com/playlist?list={id}"))
}
/// The link that has Aeri play it.
pub fn link(l: &List) -> Option<String> {
    let fine = plays(&l.id) && l.song.len() == 11 && crate::aeri::is_id(&l.song);
    fine.then(|| format!("https://music.youtube.com/watch?v={}&list={}", l.song, l.id))
}
/// Aeri has told of these; what was known of them stays, and so do those that were added here.
pub fn told(known: &[List], all: Vec<List>) -> Vec<List> {
    let mut v: Vec<List> = vec![];
    for new in all {
        if v.iter().all(|l| l.id != new.id) {
            let old = known.iter().find(|l| l.id == new.id).cloned().unwrap_or_default();
            let cover = if new.cover.is_empty() { old.cover } else { new.cover };
            v.push(List { cover, song: old.song, own: false, ..new });
        }
    }
    let ours: Vec<_> = known.iter().filter(|l| l.own && v.iter().all(|x| x.id != l.id)).cloned().collect();
    v.extend(ours);
    v.truncate(MOST);
    v
}
/// For the page, with the names of their small pictures.
pub fn rows(all: &[List], small: Vec<String>) -> String {
    json!(all.iter().zip(small).map(|(l, c)| json!({ "id": l.id, "t": l.title, "c": c, "ok": !l.song.is_empty(), "own": l.own })).collect::<Vec<_>>()).to_string()
}
/// The program in what Windows runs for a link of its kind: `"C:\…\ytm-rs.exe" "%1"`.
pub fn program(command: &str) -> Option<&str> {
    let p = command.strip_prefix('"')?.split('"').next()?;
    let name = p.rsplit('\\').next()?.to_ascii_lowercase();
    (matches!(name.as_str(), "ytm-rs.exe" | "aeri.exe") && p.get(1..3) == Some(":\\")).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "PLabcdefgh-_1";
    #[test]
    fn links() {
        for s in ["https://music.youtube.com/playlist?list=PLabcdefgh-_1&si=x", "bak: https://www.youtube.com/watch?v=a&list=PLabcdefgh-_1#t", "https://youtu.be/abc?list=PLabcdefgh-_1"] {
            assert_eq!(linked(s).as_deref(), Some(ID), "{s}");
        }
        for s in [
            "",
            ID,
            "http://music.youtube.com/playlist?list=PLabcdefgh",
            "https://evil.example/playlist?list=PLabcdefgh",
            "https://music.youtube.com/playlist?list=LM",
            "https://music.youtube.com/playlist?list=PLabc%22defgh",
            "https://music.youtube.com/watch?v=a&list=RDMMabcdefgh",
        ] {
            assert_eq!(linked(s), None, "{s}");
        }
    }
    #[test]
    fn what_youtube_says() {
        let l = read(ID, br#"{"title":" Yol ","thumbnail_url":"https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg"}"#).unwrap();
        assert_eq!((l.title.as_str(), l.song.as_str(), l.cover.as_str()), ("Yol", "dQw4w9WgXcQ", "https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg"));
        assert_eq!(link(&l).as_deref(), Some("https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=PLabcdefgh-_1"));
        for bad in
            ["", "[]", r#"{"title":"a"}"#, r#"{"title":"a","thumbnail_url":"https://i.ytimg.com/vi/a\" --x/h.jpg"}"#, r#"{"title":"a","thumbnail_url":"https://evil.example/vi/dQw4w9WgXcQ/h.jpg"}"#]
        {
            assert_eq!(read(ID, bad.as_bytes()), None, "{bad}");
        }
        assert_eq!((link(&List { id: ID.into(), ..Default::default() }), about("x&y"), about(ID).is_some()), (None, None, true));
    }
    #[test]
    fn those_of_aeri_come_first_and_ours_stay() {
        let l = |id: &str, own| List { id: id.into(), title: "eski".into(), song: "s".into(), own, ..Default::default() };
        let n = |id: &str, title: &str| List { id: id.into(), title: title.into(), ..Default::default() };
        let v = told(&[l("a", false), l("b", true), l("c", false), l("d", true)], vec![n("d", "yeni"), n("a", "A"), n("a", "A")]);
        assert_eq!(v.iter().map(|l| (l.id.as_str(), l.title.as_str(), l.song.as_str(), l.own)).collect::<Vec<_>>(), [("d", "yeni", "s", false), ("a", "A", "s", false), ("b", "eski", "s", true)]);
    }
    #[test]
    fn those_in_the_settings_of_aeri() {
        let card = |id: &str, title: &str, by: &str, url: &str| json!({ "title": title, "subtitle": by, "thumbs": [{ "url": url, "width": 1, "height": 1 }], "target": { "Playlist": id } });
        let all = json!({ "name": "Ayşe \"A\"", "avatar": null, "playlists": [
            card("PLabcdefgh-_1", "Yol\\1", "Ayşe \"A\" • 5 songs", "https://yt3.ggpht.com/a-b/c=s192"), card("PLabcdefgh-_2", "Baskası", "Biri • 5 songs", ""),
            card("LM", "Liked Music", "Auto playlist", "https://www.gstatic.com/x.png"), card("RDCLAK5uy_abcdefgh", "Karışık", "YouTube Music", ""), { "title": "x", "target": { "Album": "a" } } ] });
        let quoted = all.to_string().replace('\\', "\\\\").replace('"', "\\\"").replace('ş', "\\u{15f}");
        let file = format!("{{\n    \"searches\": \"[\\\"account_cache\\\"]\",\n    \"account_cache\": \"{quoted}\",\n    \"token\": \"gizli\",\n}}");
        let v = kept(&file).unwrap();
        assert_eq!(
            v.iter().map(|l| (l.id.as_str(), l.title.as_str(), l.cover.as_str())).collect::<Vec<_>>(),
            [("LM", "Liked Music", ""), (ID, "Yol\\1", "https://yt3.googleusercontent.com/a-b/c=w544-h544-l90-rj")]
        );
        for bad in ["", "{}", r#"{"account_cache": ""#, r#"{"account_cache": "x"}"#, r#"{"account_cache": "\u{zz}"}"#] {
            assert_eq!(kept(bad), None, "{bad}");
        }
        assert_eq!((page("LM").as_deref(), page("a b")), (Some("https://music.youtube.com/playlist?list=LM"), None));
        let new = List { cover: "https://i.ytimg.com/vi/a/b.jpg".into(), song: "s".into(), ..Default::default() };
        assert_eq!((learnt(&v[1], new.clone()).cover, learnt(&v[0], new).song), (v[1].cover.clone(), "s".into()));
    }
    #[test]
    fn only_aeri_is_started() {
        assert_eq!(program(r#""C:\Users\a b\ytm-rs\ytm-rs.exe" "%1""#), Some(r"C:\Users\a b\ytm-rs\ytm-rs.exe"));
        for bad in ["", r"C:\ytm-rs.exe %1", r#""C:\Windows\cmd.exe" /c"#, r#""\\pc\x\aeri.exe" "%1""#, r#""aeri.exe""#] {
            assert_eq!(program(bad), None, "{bad}");
        }
    }
}
