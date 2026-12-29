//! What a phone at home may ask of us: reading the request, making sure that it comes from who has the key, and what it can mean.
//!
//! Everything that arrives is written by strangers until its signature is right. The key itself never crosses the network:
//! `inner = SHA256(key|time|command|value)` and `sign = SHA256(key|inner)`, both in small hex. Two rounds, as one alone could be made longer
//! by who has seen it.
use crate::date::Date;
use serde::Serialize;
use serde_json::Value;
use std::net::Ipv4Addr;

pub const PORT: u16 = 26550;
pub const PATH: &str = "/v1";
/// A request is no longer than this: what comes before its body, and that.
pub const HEAD: usize = 4 << 10;
pub const BODY: usize = 1 << 10;
/// The clocks of the phone and of this computer may be this far apart, in seconds.
const APART: i64 = 60;
/// So many wrong signatures in a minute, and whoever sent them is not listened to for a while.
const WRONG: usize = 10;
const SILENCE: u64 = 10 * 60_000;
/// So many commands in a second.
const QUICK: usize = 5;
/// No more senders than this are remembered.
const SENDERS: usize = 64;

/// SHA-256, which Windows does.
pub type Hash = fn(&[u8]) -> [u8; 32];

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Toggle,
    Play,
    Pause,
    Next,
    Previous,
    Louder,
    Quieter,
    /// 0–100.
    Volume(u8),
    Mute,
    /// What is playing?
    Status,
    Song(Song),
}
impl Do {
    /// This list is all there is.
    pub fn read(name: &str, value: &str) -> Option<Do> {
        // Keyboards of phones like capitals and a space at the end. `volume 40` may also come in one piece.
        let (name, value) = (name.trim(), value.trim());
        let (name, value) = if value.is_empty() { name.split_once(char::is_whitespace).unwrap_or((name, "")) } else { (name, value) };
        let (name, value) = (name.to_ascii_lowercase(), value.trim());
        let d = match name.as_str() {
            "toggle" => Do::Toggle,
            "play" => Do::Play,
            "pause" => Do::Pause,
            "next" => Do::Next,
            "prev" => Do::Previous,
            "up" => Do::Louder,
            "down" => Do::Quieter,
            // The lines of a list on the phone can be sent as they are read there: `Sustur`, `%25`.
            "mute" | "sustur" => Do::Mute,
            "status" => Do::Status,
            "volume" => return percent(value).map(Do::Volume),
            "song" => return Song::read(value).map(Do::Song),
            n => return percent(n).filter(|_| value.is_empty()).map(Do::Volume),
        };
        value.is_empty().then_some(d)
    }
    /// What the buttons on the phone are called too.
    pub fn name(&self) -> &'static str {
        match self {
            Do::Toggle => "Oynat ya da duraklat",
            Do::Play => "Oynat",
            Do::Pause => "Duraklat",
            Do::Next => "Sonraki",
            Do::Previous => "Önceki",
            Do::Louder => "Sesi artır",
            Do::Quieter => "Sesi azalt",
            Do::Volume(_) => "Ses düzeyi",
            Do::Mute => "Şarkıyı sustur ya da aç",
            Do::Status => "Ne çalıyor",
            Do::Song(_) => "Bunu PC'de çal",
        }
    }
}
fn percent(s: &str) -> Option<u8> {
    let s = s.strip_prefix('%').or(s.strip_suffix('%')).unwrap_or(s);
    s.parse().ok().filter(|v| *v <= 100 && s.bytes().all(|b| b.is_ascii_digit()))
}
/// Whom the phone means: a program for music. A browser, where it could be any video, only if `browsers` says so. The one on show comes
/// first, then one that plays, and music before browsers.
pub fn meant(shown: Option<&str>, all: &[(&str, bool)], browsers: bool) -> Option<usize> {
    let web = |a: &str| crate::song::browser(a);
    let find = |f: &dyn Fn(&(&str, bool)) -> bool| all.iter().position(|p| (browsers || !web(p.0)) && f(p));
    find(&|p| Some(p.0) == shown).or_else(|| find(&|p| p.1 && !web(p.0))).or_else(|| find(&|p| p.1)).or_else(|| find(&|p| !web(p.0))).or_else(|| find(&|_| true))
}
/// How loud the player becomes that is as loud as `now`.
pub fn loudness(now: f32, d: &Do) -> f32 {
    let to = match d {
        Do::Louder => now + 0.05,
        Do::Quieter => now - 0.05,
        Do::Volume(v) => f32::from(*v) / 100.0,
        _ => now,
    };
    to.clamp(0.0, 1.0)
}

/// A song by what its link says. The link itself is never opened, only one made anew from this.
#[derive(Clone, Debug, PartialEq)]
pub enum Song {
    YouTube(String),
    Spotify(String),
    /// The country, and the numbers of the song.
    Apple(String, String),
}
impl Song {
    /// What a phone shares: a link, perhaps with some words around it.
    pub fn read(text: &str) -> Option<Song> {
        let link = &text[text.find("https://")? + 8..];
        let link = link.split(|c: char| c.is_whitespace()).next()?;
        let link = link.split('#').next()?;
        let (path, query) = link.split_once('?').unwrap_or((link, ""));
        let (host, path) = path.split_once('/')?;
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let asked = |k: &str| query.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| p.1);
        let video = |id: &str| (id.len() == 11 && crate::aeri::is_id(id)).then(|| Song::YouTube(id.into()));
        let digits = |s: &str| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit());
        match host.to_ascii_lowercase().as_str() {
            "music.youtube.com" | "www.youtube.com" | "m.youtube.com" | "youtube.com" => match parts[..] {
                ["watch"] => video(asked("v")?),
                ["shorts" | "live", id] => video(id),
                _ => None,
            },
            "youtu.be" => video(parts.first()?),
            "open.spotify.com" => match parts[..] {
                ["track", id] | [_, "track", id] => (id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| Song::Spotify(id.into())),
                _ => None,
            },
            "music.apple.com" => {
                let id = match parts[..] {
                    [_, "album", ..] => asked("i")?,
                    [_, "song", .., id] => id,
                    _ => return None,
                };
                let land = parts[0];
                (digits(id) && land.len() == 2 && land.bytes().all(|b| b.is_ascii_lowercase())).then(|| Song::Apple(land.into(), id.into()))
            }
            _ => None,
        }
    }
    /// What Windows opens for it: the kind of link that only the program itself takes, and the rest. YouTube Music has none.
    pub fn address(&self) -> Option<(&'static str, String)> {
        match self {
            Song::YouTube(_) => None,
            Song::Spotify(id) => Some(("spotify", format!("spotify:track:{id}"))),
            Song::Apple(land, id) => Some(("musics", format!("musics://music.apple.com/{land}/song/{id}"))),
        }
    }
}
/// Where the phone finds what plays here: the very song if its number is known, otherwise a search with that service.
pub fn elsewhere(app: &str, id: Option<&str>, title: &str, artist: &str) -> String {
    if let Some(id) = id.filter(|i| crate::aeri::is_id(i)) {
        return format!("https://music.youtube.com/watch?v={id}");
    }
    let words = [artist.trim(), title.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    if words.is_empty() {
        return String::new();
    }
    let mut q = String::new();
    for b in words.chars().take(150).collect::<String>().bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            q.push(b as char);
        } else {
            q += &format!("%{b:02X}");
        }
    }
    let app = app.to_lowercase();
    if app.contains("spotify") {
        format!("https://open.spotify.com/search/{q}")
    } else if app.contains("applemusic") {
        format!("https://music.apple.com/search?term={q}")
    } else {
        format!("https://music.youtube.com/search?q={q}")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Answer {
    pub ok: bool,
    pub say: String,
    pub title: String,
    pub artist: String,
    pub url: String,
}
impl Answer {
    pub fn said(ok: bool, say: &str) -> Answer {
        Answer { ok, say: say.into(), ..Default::default() }
    }
    pub fn write(&self) -> String {
        let mut body = serde_json::json!(self);
        if !self.ok {
            // Only there when something went wrong: a shortcut can ask whether it has any value.
            body["err"] = self.say.as_str().into();
        }
        let body = body.to_string();
        format!("HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}", body.len())
    }
}

/// A request that has been read, but not yet believed.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    time: String,
    command: String,
    value: String,
    sign: String,
}
/// How long the body is, once everything before it is here. `None`: this is nothing for us.
pub fn head(text: &[u8], host: &str) -> Option<usize> {
    let text = std::str::from_utf8(text).ok()?;
    let mut lines = text.split("\r\n");
    if lines.next()? != format!("POST {PATH} HTTP/1.1") {
        return None;
    }
    let (mut hosts, mut long, mut json) = (0, None, false);
    for l in lines.filter(|l| !l.is_empty()) {
        let (k, v) = l.split_once(':')?;
        let v = v.trim();
        let k = k.to_ascii_lowercase();
        match k.as_str() {
            // Exactly the address we listen at, so that no name on the internet can be made to mean us.
            "host" if v == host => hosts += 1,
            "host" | "origin" | "transfer-encoding" => return None,
            "content-type" => json = v.split(';').next()?.trim().eq_ignore_ascii_case("application/json"),
            "content-length" if long.is_none() && v.bytes().all(|b| b.is_ascii_digit()) => long = Some(v.parse::<usize>().ok()?),
            "content-length" => return None,
            // Only browsers say these.
            _ if k.starts_with("sec-fetch-") => return None,
            _ => {}
        }
    }
    long.filter(|n| hosts == 1 && json && (1..=BODY).contains(n))
}
impl Request {
    /// Why nothing came of it, for who has signed it.
    pub fn why(&self, no: No) -> String {
        match (no, self.command.trim()) {
            (No::Unknown, "") => "Komut boş geldi".into(),
            (No::Unknown, c) if self.value.trim().is_empty() => format!("Böyle bir komut yok: {}", c.escape_debug().take(60).collect::<String>()),
            _ => no.said().into(),
        }
    }
    pub fn read(body: &[u8]) -> Option<Request> {
        let v: Value = serde_json::from_slice(body).ok()?;
        let text = |k: &str, most: usize| match v.get(k) {
            None => Some(String::new()),
            Some(s) => s.as_str().filter(|s| s.len() <= most).map(str::to_string),
        };
        Some(Request { time: text("t", 32)?, command: text("c", 620)?, value: text("v", 600)?, sign: text("s", 64)? })
    }
}
/// `2026-12-29T07:10:00+03:00` in seconds.
pub fn moment(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if !s.is_ascii() || b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r).filter(|t| t.bytes().all(|b| b.is_ascii_digit()))?.parse::<i64>().ok();
    let (y, m, d, h, min, sec) = (n(0..4)?, n(5..7)?, n(8..10)?, n(11..13)?, n(14..16)?, n(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || h > 23 || min > 59 || sec > 60 {
        return None;
    }
    let off = match &s[19..] {
        "Z" => 0,
        o => {
            let sign = match o.as_bytes()[0] {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let (h, m) = match o.len() {
                6 if o.as_bytes()[3] == b':' => (n(20..22)?, n(23..25)?),
                5 => (n(20..22)?, n(22..24)?),
                _ => return None,
            };
            sign * (h * 3600 + m * 60)
        }
    };
    Some(Date::new(y as i32, m as u8, d as u8).days() * 86400 + h * 3600 + min * 60 + sec - off)
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn sign(hash: Hash, key: &str, time: &str, command: &str, value: &str) -> String {
    let inner = hex(&hash(format!("{key}|{time}|{command}|{value}").as_bytes()));
    hex(&hash(format!("{key}|{inner}").as_bytes()))
}
/// Takes as long whether the first letter is wrong or the last.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && std::hint::black_box(a.bytes().zip(b.bytes()).fold(0, |x, (a, b)| x | (a ^ b))) == 0
}

/// Easy to tell apart when read from a screen: no `0`, `1`, `l` or `o`.
const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
/// A key to be typed or photographed, from 120 bits of chance.
pub fn key(chance: &[u8; 24]) -> String {
    let all: Vec<String> = chance.chunks(4).map(|c| c.iter().map(|b| LETTERS[usize::from(b % 32)] as char).collect()).collect();
    all.join("-")
}
pub fn is_key(s: &str) -> bool {
    s.len() == 29 && s.bytes().enumerate().all(|(i, b)| if i % 5 == 4 { b == b'-' } else { LETTERS.contains(&b) })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum No {
    Key,
    Time,
    Again,
    Quick,
    Unknown,
}
impl No {
    pub fn said(self) -> &'static str {
        match self {
            No::Key => "Anahtar yanlış",
            No::Time => "Telefonla bilgisayarın saati uyuşmuyor",
            No::Again => "Bu istek daha önce geldi",
            No::Quick => "Çok hızlı",
            No::Unknown => "Bu komut ya da bağlantı tanınmıyor",
        }
    }
}
/// Who is let in. It remembers what it has seen for as long as that could be tried once more.
pub struct Guard {
    key: String,
    hash: Hash,
    /// What was signed before the door opened may have been used then, and nobody would know.
    since: i64,
    used: Vec<(String, i64)>,
    done: Vec<u64>,
    wrong: Vec<(Ipv4Addr, Vec<u64>, u64)>,
}
impl Guard {
    pub fn new(key: String, hash: Hash, now: i64) -> Guard {
        Guard { key, hash, since: now, used: vec![], done: vec![], wrong: vec![] }
    }
    /// Nothing is read from those who guessed too often. `ms`: a clock that nobody sets.
    pub fn silent(&self, from: Ipv4Addr, ms: u64) -> bool {
        self.wrong.iter().any(|w| w.0 == from && w.2 > ms)
    }
    fn guessed(&mut self, from: Ipv4Addr, ms: u64) {
        let old = |w: &(Ipv4Addr, Vec<u64>, u64)| w.2 <= ms && w.1.iter().all(|t| t + 60_000 <= ms);
        self.wrong.retain(|w| w.0 == from || !old(w));
        if !self.wrong.iter().any(|w| w.0 == from) {
            if self.wrong.len() >= SENDERS {
                self.wrong.remove(0);
            }
            self.wrong.push((from, vec![], 0));
        }
        let Some(w) = self.wrong.iter_mut().find(|w| w.0 == from) else { return };
        w.1.retain(|t| t + 60_000 > ms);
        w.1.push(ms);
        if w.1.len() >= WRONG {
            (w.1, w.2) = (vec![], ms + SILENCE);
        }
    }
    pub fn check(&mut self, r: &Request, from: Ipv4Addr, now: i64, ms: u64) -> Result<Do, No> {
        // The signature first: before that nothing it says counts, and nothing is told about it.
        if !same(&sign(self.hash, &self.key, &r.time, &r.command, &r.value), &r.sign) {
            self.guessed(from, ms);
            return Err(No::Key);
        }
        let at = moment(&r.time).filter(|t| (t - now).abs() <= APART && *t >= self.since).ok_or(No::Time)?;
        self.used.retain(|u| u.1 >= now);
        if self.used.iter().any(|u| u.0 == r.sign) {
            return Err(No::Again);
        }
        self.done.retain(|t| t + 1000 > ms);
        if self.done.len() >= QUICK {
            return Err(No::Quick);
        }
        self.done.push(ms);
        self.used.push((r.sign.clone(), at + APART + 1));
        Do::read(&r.command, &r.value).ok_or(No::Unknown)
    }
}
/// Phone Link brings the notifications of the phone here, also the one in which the Shortcuts app shows our own answer. `since` in seconds.
pub fn echo(sender: &str, since: Option<f32>) -> bool {
    sender.ends_with("_com.apple.shortcuts") && since.is_some_and(|s| s < 20.0)
}
/// One of the network we are in, and not we ourselves.
pub fn near(from: Ipv4Addr, own: Ipv4Addr, mask: Ipv4Addr) -> bool {
    let of = |a: Ipv4Addr| u32::from(a) & u32::from(mask);
    from != own && from.is_private() && u32::from(mask).leading_ones() >= 16 && of(from) == of(own)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_failure_has_an_error() {
        let (good, bad) = (Answer::said(true, "Sonraki").write(), Answer::said(false, "Anahtar yanlış").write());
        assert!(good.contains(r#""say":"Sonraki""#) && !good.contains("err"));
        assert!(bad.contains(r#""err":"Anahtar yanlış""#) && bad.contains(r#""say":"Anahtar yanlış""#));
        for a in [good, bad] {
            let (head, body) = a.split_once("\r\n\r\n").unwrap();
            assert!(head.contains(&format!("Content-Length: {}\r\n", body.len())));
        }
    }
    const PHONE: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 14);
    const OWN: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 12);
    /// Not a good one, but it depends on everything.
    fn toy(b: &[u8]) -> [u8; 32] {
        let mut o = [0u8; 32];
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for (i, to) in o.iter_mut().enumerate() {
            for x in b {
                h = (h ^ u64::from(*x) ^ i as u64).wrapping_mul(0x100_0000_01b3);
            }
            *to = (h >> 32) as u8;
        }
        o
    }
    const NOW: i64 = 1_798_517_400;
    const TIME: &str = "2026-12-29T07:10:00+03:00";
    fn ask(key: &str, t: &str, c: &str, v: &str) -> Request {
        Request { time: t.into(), command: c.into(), value: v.into(), sign: sign(toy, key, t, c, v) }
    }
    fn guard() -> Guard {
        Guard::new("k".into(), toy, NOW - 600)
    }
    #[test]
    fn times() {
        assert_eq!(moment(TIME), Some(NOW));
        assert_eq!((moment("2026-12-29T04:10:00Z"), moment("2026-12-29T07:10:00+0300")), (Some(NOW), Some(NOW)));
        for bad in ["", "2026-12-29", "2026-13-29T04:10:00Z", "2026-12-29T04:10:00", "2026-12-29T04:10:00+3", "2026-12-29T04:10:00é", "2026-12-29T04:10:00+0é:0", "2026-12-29T04:10:00x03:00"] {
            assert_eq!(moment(bad), None, "{bad}");
        }
    }
    #[test]
    fn only_who_has_the_key_and_only_once() {
        let mut g = guard();
        let r = ask("k", TIME, "next", "");
        assert_eq!(g.check(&r, PHONE, NOW, 0), Ok(Do::Next));
        assert_eq!(g.check(&r, PHONE, NOW + 30, 2000), Err(No::Again));
        assert_eq!(g.check(&r, PHONE, NOW + APART, 3000), Err(No::Again));
        assert_eq!(g.check(&r, PHONE, NOW + APART + 1, 4000), Err(No::Time));
        assert_eq!(g.check(&ask("other", TIME, "next", ""), PHONE, NOW, 5000), Err(No::Key));
        for change in [Request { command: "prev".into(), ..r.clone() }, Request { value: "1".into(), ..r.clone() }, Request { sign: String::new(), ..r.clone() }] {
            assert_eq!(g.check(&change, PHONE, NOW, 5000), Err(No::Key));
        }
        // It may have been used before we were started.
        assert_eq!(Guard::new("k".into(), toy, NOW + 1).check(&r, PHONE, NOW + 2, 0), Err(No::Time));
        assert_eq!(guard().check(&ask("k", TIME, "shutdown", ""), PHONE, NOW, 0), Err(No::Unknown));
    }
    #[test]
    fn guessing_ends_soon_and_only_for_the_guesser() {
        let mut g = guard();
        for i in 0..WRONG as u64 {
            assert!(!g.silent(PHONE, i));
            let _ = g.check(&ask("x", TIME, "next", ""), PHONE, NOW, i);
        }
        assert!(g.silent(PHONE, 100) && !g.silent(OWN, 100));
        assert!(!g.silent(PHONE, SILENCE + 100));
        for i in 0..500u32 {
            g.guessed(Ipv4Addr::from(i), 1);
        }
        assert!(g.wrong.len() <= SENDERS);
    }
    #[test]
    fn not_too_quick() {
        let mut g = guard();
        for i in 0..QUICK as i64 {
            assert!(g.check(&ask("k", &format!("2026-12-29T07:10:0{i}+03:00"), "up", ""), PHONE, NOW, 0).is_ok());
        }
        let r = ask("k", "2026-12-29T07:10:09+03:00", "up", "");
        assert_eq!((g.check(&r, PHONE, NOW, 999), g.check(&r, PHONE, NOW, 1000)), (Err(No::Quick), Ok(Do::Louder)));
    }
    #[test]
    fn heads() {
        let h = "192.168.1.12:26550";
        let good = format!("POST /v1 HTTP/1.1\r\nHost: {h}\r\nContent-Type: application/json\r\nContent-Length: 72\r\nAccept: */*");
        assert_eq!(head(good.as_bytes(), h), Some(72));
        for bad in [
            good.replace("POST", "GET"),
            good.replace("/v1", "/v2"),
            good.replace(h, "evil.example:26550"),
            good.replace("72", "1025"),
            good.replace("72", "0"),
            good.replace("72", "+7"),
            good.replace("application/json", "text/plain"),
            format!("{good}\r\nOrigin: https://a.example"),
            format!("{good}\r\nSec-Fetch-Site: cross-site"),
            format!("{good}\r\nHost: {h}"),
            format!("{good}\r\nContent-Length: 5"),
            format!("{good}\r\nTransfer-Encoding: chunked"),
            format!("{good}\r\nnonsense"),
            String::new(),
        ] {
            assert_eq!(head(bad.as_bytes(), h), None, "{bad}");
        }
        assert_eq!(head(&[0xff, 0xfe], h), None);
    }
    #[test]
    fn bodies() {
        let r = Request::read(br#"{"t":"a","c":"next","s":"b"}"#).unwrap();
        assert_eq!((r.command.as_str(), r.value.as_str()), ("next", ""));
        for bad in ["", "{", r#"{"c":5}"#, r#"{"s":"12345678901234567890123456789012345678901234567890123456789012345"}"#] {
            assert_eq!(Request::read(bad.as_bytes()), None, "{bad}");
        }
        assert!(Request::read(b"[]").is_some_and(|r| guard().check(&r, PHONE, NOW, 0) == Err(No::Key)));
    }
    #[test]
    fn commands() {
        assert_eq!((Do::read("volume", "40"), Do::read("volume", "101"), Do::read("volume", "+4"), Do::read("volume", "")), (Some(Do::Volume(40)), None, None, None));
        assert_eq!((Do::read("next", "x"), Do::read("Nex", ""), Do::read("", "")), (None, None, None));
    }
    #[test]
    fn what_a_keyboard_adds_does_not_matter() {
        assert_eq!((Do::read("Toggle ", "\n"), Do::read("volume", " 40 ")), (Some(Do::Toggle), Some(Do::Volume(40))));
        assert_eq!((Do::read("Volume 40 ", ""), Do::read("volume 40", "5"), Do::read("next 5", "")), (Some(Do::Volume(40)), None, None));
        assert_eq!(Do::read("song https://youtu.be/dQw4w9WgXcQ?si=x", ""), Some(Do::Song(Song::YouTube("dQw4w9WgXcQ".into()))));
        let r = |c: &str| ask("k", TIME, c, "").why(No::Unknown);
        assert_eq!((r(" ").as_str(), r("tgl\n").as_str()), ("Komut boş geldi", "Böyle bir komut yok: tgl"));
        assert_eq!(ask("k", TIME, "x", "").why(No::Key), No::Key.said());
    }
    #[test]
    fn browsers_are_left_alone() {
        let all = [("Brave", true), ("Spotify.exe", false), ("ytm-rs.exe", true)];
        assert_eq!((meant(Some("Brave"), &all, false), meant(Some("Spotify.exe"), &all, false), meant(None, &all[..2], false)), (Some(2), Some(1), Some(1)));
        assert_eq!((meant(Some("Brave"), &all[..1], false), meant(None, &[], false)), (None, None));
        // Only the page may, and only if that is wished.
        assert_eq!((meant(Some("Brave"), &all, true), meant(None, &all, true), meant(None, &all[..2], true)), (Some(0), Some(2), Some(0)));
        assert_eq!(meant(None, &[("Brave", false), ("Spotify.exe", false)], true), Some(1));
        for s in [Song::YouTube("a".into()), Song::Spotify("a".into()), Song::Apple("tr".into(), "1".into())] {
            assert!(s.address().is_none_or(|a| a.1.starts_with(&format!("{}:", a.0)) && a.0 != "https"));
        }
    }
    #[test]
    fn our_own_answer_is_not_news() {
        let (own, other) = ("Microsoft.YourPhone_8wekyb3d8bbwe!YourPhoneNotifications_com.apple.shortcuts", "Microsoft.YourPhone_8wekyb3d8bbwe!YourPhoneNotifications_net.whatsapp.WhatsApp");
        assert!(echo(own, Some(2.0)) && !echo(own, Some(60.0)) && !echo(own, None) && !echo(other, Some(2.0)));
    }
    #[test]
    fn as_loud_as_the_phone_says() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.001;
        assert!(near(loudness(0.58, &Do::Louder), 0.63) && near(loudness(0.3, &Do::Volume(100)), 1.0) && near(loudness(0.9, &Do::Quieter), 0.85));
        assert!(near(loudness(0.98, &Do::Louder), 1.0) && near(loudness(0.02, &Do::Quieter), 0.0) && near(loudness(0.5, &Do::Next), 0.5));
    }
    #[test]
    fn lines_of_a_list_are_commands() {
        for (line, d) in [("Sustur", Do::Mute), ("%25", Do::Volume(25)), ("25", Do::Volume(25)), ("100%", Do::Volume(100)), ("volume %0", Do::Volume(0))] {
            assert_eq!(Do::read(line, ""), Some(d), "{line}");
        }
        for line in ["%", "%101", "-5", "2.5", "%%5", "25 30", "%25%"] {
            assert_eq!(Do::read(line, ""), None, "{line}");
        }
    }
    #[test]
    fn songs_from_links() {
        let yt = || Some(Song::YouTube("dQw4w9WgXcQ".into()));
        for s in [
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ&si=abc",
            "https://youtu.be/dQw4w9WgXcQ?si=x",
            "Şarkı: https://www.youtube.com/watch?a=b&v=dQw4w9WgXcQ\nmerhaba",
            "https://m.youtube.com/shorts/dQw4w9WgXcQ",
        ] {
            assert_eq!(Song::read(s), yt(), "{s}");
        }
        let sp = Some(Song::Spotify("4uLU6hMCjMI75M1A2tKUQC".into()));
        assert_eq!((Song::read("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=1"), Song::read("https://open.spotify.com/intl-tr/track/4uLU6hMCjMI75M1A2tKUQC")), (sp.clone(), sp));
        let ap = Some(Song::Apple("tr".into(), "123".into()));
        assert_eq!((Song::read("https://music.apple.com/tr/album/x/9?i=123"), Song::read("https://music.apple.com/tr/song/x/123")), (ap.clone(), ap));
        for bad in [
            "",
            "https://",
            "http://youtu.be/dQw4w9WgXcQ",
            "file:///c:/x.exe",
            "https://evil.example/watch?v=dQw4w9WgXcQ",
            "https://music.youtube.com@evil.example/watch?v=dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXc\"",
            "https://open.spotify.com/track/../../x",
            "https://music.apple.com/tr/album/x/9?i=1&2x=3;calc".trim_end_matches("&2x=3;calc").replace("i=1", "i=1x").as_str(),
            "https://youtu.be/",
        ] {
            assert_eq!(Song::read(bad), None, "{bad}");
        }
    }
    #[test]
    fn where_the_phone_finds_it() {
        assert_eq!(elsewhere("x", Some("dQw4w9WgXcQ"), "a", "b"), "https://music.youtube.com/watch?v=dQw4w9WgXcQ");
        assert_eq!(elsewhere("Spotify.exe", None, "Su & x", "Ö"), "https://open.spotify.com/search/%C3%96%20Su%20%26%20x");
        assert_eq!(elsewhere("x", None, "", ""), "");
    }
    #[test]
    fn keys() {
        let k = key(&std::array::from_fn(|i| i as u8 * 11));
        assert!(is_key(&k), "{k}");
        assert!(!is_key("") && !is_key(&k.to_uppercase()) && !is_key(&k[1..]));
    }
    #[test]
    fn only_neighbours() {
        let m = Ipv4Addr::new(255, 255, 255, 0);
        assert!(near(PHONE, OWN, m));
        assert!(!near(OWN, OWN, m) && !near(Ipv4Addr::new(192, 168, 2, 14), OWN, m) && !near(Ipv4Addr::new(8, 8, 8, 8), OWN, m) && !near(PHONE, OWN, Ipv4Addr::UNSPECIFIED));
    }
}
