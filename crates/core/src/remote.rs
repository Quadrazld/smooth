//! The remote on the phone: a page that this computer serves at home, encrypted, and what that page may ask for.
//!
//! Everything that arrives is written by strangers until its cookie is right. `Ask` is all there is: the music,
//! and, each only if the settings say so, the lights, sending the computer to sleep and switching it off. There is no way from here to files,
//! programs or Discord.
use crate::aeri::{is_id, Next};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Encrypted, and the page that only says how to trust this computer, which is there only while a phone is being let in.
pub const PORT: u16 = 26560;
pub const SETUP: u16 = 26561;
/// A request is no longer than this: what comes before its body, and that.
pub const HEAD: usize = 8 << 10;
pub const BODY: usize = 1 << 10;
/// So long a phone can be let in after somebody asked for it here, in milliseconds, and with so many wrong codes at most.
pub const OPEN: u64 = 10 * 60_000;
const WRONG: u8 = 5;
/// So many commands in a second. A finger on the slider makes about forty.
pub const QUICK: u32 = 120;
const COOKIE: &str = "__Host-kumanda";

/// What the page can ask for.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Toggle,
    /// It plays, or it does not, whatever it did before.
    Play(bool),
    Next,
    Previous,
    /// Seconds of the song.
    Seek(f64),
    /// 0–100.
    Volume(u8),
    Mute(bool),
    Like(bool),
    Dislike,
    Shuffle,
    Repeat,
    /// A song of the queue, by its place and its number.
    Jump(usize, String),
    Remove(usize, String),
    /// The same, and how many rows down it goes to.
    Move(usize, String, usize),
    /// Songs that were played before: now, or after the others.
    Again(String),
    Enqueue(String, bool),
    /// Another program for music, as the page was told of it.
    Player(u64),
    Lists,
    AddTo(String),
    /// The playlists are looked at.
    Mine,
    /// One more by its link, one less, and one to play.
    Keep(String),
    Drop(String),
    Start(String),
    /// Songs by these words.
    Find(String),
    /// The page shows the bars that dance, or does not any more.
    Wave(bool),
    /// Browsers belong to it too, or do not.
    Browsers(bool),
    /// The music stops after so many minutes; 0: it does not.
    Sleep(u16),
    /// The page shows what it may do with the computer itself, or does not any more.
    Pc(bool),
    /// A card of the panel of lights goes on or off.
    Light(String, bool),
    /// The computer goes to sleep after so many minutes, or switches itself off. Never at once, so that it can be called off.
    Doze(u16),
    Off(u16),
    /// It does neither of what it was to do.
    Stay,
    /// The sound of the computer comes out of another thing, by its place among those that the page was told of and its name.
    Output(usize, String),
}
impl Ask {
    /// This list is all there is.
    pub fn read(body: &[u8]) -> Option<Ask> {
        let v: Value = serde_json::from_slice(body).ok().filter(Value::is_object)?;
        let number = |k: &str| v.get(k)?.as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| *n < 100_000);
        let on = || v.get("v")?.as_bool();
        let id = || v.get("id")?.as_str().filter(|i| is_id(i)).map(str::to_string);
        Some(match v.get("c")?.as_str()? {
            "toggle" => Ask::Toggle,
            "play" => Ask::Play(on()?),
            "next" => Ask::Next,
            "prev" => Ask::Previous,
            "seek" => Ask::Seek(v.get("v")?.as_f64().filter(|s| (0.0..=86400.0).contains(s))?),
            "volume" => Ask::Volume(number("v")?.try_into().ok().filter(|n| *n <= 100)?),
            "mute" => Ask::Mute(on()?),
            "like" => Ask::Like(on()?),
            "dislike" => Ask::Dislike,
            "wave" => Ask::Wave(on()?),
            "browsers" => Ask::Browsers(on()?),
            "sleep" => Ask::Sleep(number("v")?.try_into().ok().filter(|n| *n <= 600)?),
            "output" => Ask::Output(number("v")?, v.get("name")?.as_str().filter(|n| n.len() <= 400)?.to_string()),
            "pc" => Ask::Pc(on()?),
            // It is only compared with those on show.
            "light" => Ask::Light(v.get("id")?.as_str().filter(|i| !i.is_empty() && i.len() <= 100)?.to_string(), on()?),
            "doze" => Ask::Doze(number("v")?.try_into().ok().filter(|n| (1..=600).contains(n))?),
            "off" => Ask::Off(number("v")?.try_into().ok().filter(|n| (1..=600).contains(n))?),
            "stay" => Ask::Stay,
            "shuffle" => Ask::Shuffle,
            "repeat" => Ask::Repeat,
            "jump" => Ask::Jump(number("v")?, id()?),
            "remove" => Ask::Remove(number("v")?, id()?),
            "move" => Ask::Move(number("v")?, id()?, number("to")?),
            "again" => Ask::Again(id()?),
            "enqueue" => Ask::Enqueue(id()?, v.get("v").and_then(Value::as_bool).unwrap_or(false)),
            // As text: numbers of that size do not survive in a page.
            "player" => Ask::Player(v.get("v")?.as_str()?.parse().ok()?),
            "lists" => Ask::Lists,
            "mine" => Ask::Mine,
            "keep" => Ask::Keep(crate::playlist::linked(v.get("url")?.as_str().filter(|u| u.len() <= 500)?).unwrap_or_default()),
            "drop" => Ask::Drop(v.get("id")?.as_str().filter(|i| is_list(i))?.to_string()),
            "find" => Ask::Find(crate::find::words(v.get("v")?.as_str().filter(|s| s.len() <= 400)?)?),
            "start" => Ask::Start(v.get("id")?.as_str().filter(|i| is_list(i))?.to_string()),
            "addto" => Ask::AddTo(v.get("id")?.as_str().filter(|i| is_list(i))?.to_string()),
            _ => return None,
        })
    }
}
/// The number of a playlist, which is longer than that of a song.
pub fn is_list(s: &str) -> bool {
    !s.is_empty() && s.len() <= 80 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
/// What comes back. `lists`: names and numbers of playlists.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Said {
    pub ok: bool,
    pub say: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lists: Vec<(String, String)>,
    /// Songs that were found.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub songs: Value,
}
impl Said {
    pub fn new(ok: bool, say: &str) -> Said {
        Said { ok, say: say.into(), ..Said::default() }
    }
    pub fn write(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// A part of the page itself, which holds nothing of anybody.
    Page(&'static str),
    /// Is this phone known here?
    Me,
    /// Everything that is on show, and what changes about it, as long as it listens.
    Watch,
    Cover,
    /// The small picture of a song.
    Small(String),
    Pair,
    Do,
}
impl Want {
    /// Everything but the page itself and the code is only for the phone that was let in.
    pub fn private(&self) -> bool {
        !matches!(self, Want::Page(_) | Want::Pair)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub want: Want,
    pub token: Option<String>,
    /// The length of the body.
    pub long: usize,
}
/// `hosts`: how we are called, with the port. Nothing else may be meant by a request, so that no name on the internet can be made to
/// mean us; and whatever changes something has to come from our own page.
pub fn head(text: &[u8], hosts: &[String]) -> Option<Head> {
    let text = std::str::from_utf8(text).ok()?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, path, "HTTP/1.1", None) = (first.next()?, first.next()?, first.next()?, first.next()) else { return None };
    let post = match method {
        "GET" => false,
        "POST" => true,
        _ => return None,
    };
    let (mut host, mut origin, mut long, mut json, mut token, mut site) = (None, None, None, false, None, None);
    for l in lines.filter(|l| !l.is_empty()) {
        let (k, v) = l.split_once(':')?;
        let v = v.trim();
        match k.to_ascii_lowercase().as_str() {
            "host" if host.is_none() && hosts.iter().any(|h| h == v) => host = Some(v),
            "origin" if origin.is_none() => origin = Some(v),
            "host" | "origin" | "transfer-encoding" | "expect" | "upgrade" => return None,
            "content-type" => json = v.split(';').next()?.trim().eq_ignore_ascii_case("application/json"),
            "content-length" if long.is_none() && !v.is_empty() && v.len() < 8 && v.bytes().all(|b| b.is_ascii_digit()) => long = v.parse::<usize>().ok(),
            "content-length" => return None,
            "sec-fetch-site" => site = Some(v),
            "cookie" => {
                for (k, v) in v.split(';').filter_map(|c| c.trim().split_once('=')) {
                    if k == COOKIE && token.replace(v).is_some() {
                        return None;
                    }
                }
            }
            _ => {}
        }
    }
    let host = host?;
    if origin.is_some_and(|o| o.strip_prefix("https://") != Some(host)) {
        return None;
    }
    let path = path.split('?').next()?;
    let want = match (post, path) {
        (false, "/") => Want::Page("/"),
        (false, "/kumanda.js") => Want::Page("/kumanda.js"),
        (false, "/kumanda.css") => Want::Page("/kumanda.css"),
        (false, "/sw.js") => Want::Page("/sw.js"),
        (false, "/app.webmanifest") => Want::Page("/app.webmanifest"),
        (false, "/icon.png" | "/apple-touch-icon.png" | "/apple-touch-icon-precomposed.png" | "/favicon.ico") => Want::Page("/icon.png"),
        (false, "/me") => Want::Me,
        (false, "/watch") => Want::Watch,
        (false, "/cover") => Want::Cover,
        (false, p) => Want::Small(p.strip_prefix("/small/").filter(|n| n.len() == 16 && n.bytes().all(|b| b.is_ascii_hexdigit()))?.into()),
        (true, "/pair") => Want::Pair,
        (true, "/do") => Want::Do,
        _ => return None,
    };
    if want.private() && site.is_some_and(|s| s != "same-origin") {
        return None;
    }
    let long = long.unwrap_or(0);
    let fine = if post { origin.is_some() && json && (1..=BODY).contains(&long) } else { long == 0 };
    fine.then(|| Head { want, token: token.map(str::to_string), long })
}
/// The page that says how to trust this computer comes over a line that is not encrypted, and knows two addresses.
pub fn setup(text: &[u8], hosts: &[String]) -> Option<&'static str> {
    let text = std::str::from_utf8(text).ok()?;
    let mut lines = text.split("\r\n");
    let want = match lines.next()? {
        "GET / HTTP/1.1" => "/",
        "GET /smooth.crt HTTP/1.1" => "/smooth.crt",
        _ => return None,
    };
    let mut host = lines.filter_map(|l| l.split_once(':')).filter(|l| l.0.eq_ignore_ascii_case("host")).map(|l| l.1.trim());
    let (Some(h), None) = (host.next(), host.next()) else { return None };
    hosts.iter().any(|x| x == h).then_some(want)
}
/// The page may run what it brought itself, and nothing else; pictures that move come from Apple.
const RULES: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; media-src https://*.apple.com blob:; manifest-src 'self'; worker-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
/// The first lines of an answer. Without a length it goes on until somebody hangs up.
pub fn begins(status: &str, kind: &str, long: Option<usize>, more: &str) -> String {
    let long = long.map_or("Connection: close\r\n".into(), |n| format!("Content-Length: {n}\r\n"));
    format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\n{long}Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: {RULES}\r\n{more}\r\n")
}
/// Scripts of the page cannot read it, other sites cannot send it, and it never goes over an open line. Phones keep one for 400 days at most.
pub fn cookie(token: &str) -> String {
    format!("Set-Cookie: {COOKIE}={token}; Max-Age=34560000; Path=/; Secure; HttpOnly; SameSite=Strict\r\n")
}

/// Who may come in: the one phone that was let in, and for a short while whoever has the code that is shown here.
pub struct Gate {
    hash: crate::door::Hash,
    /// Only what its cookie hashes to is known here.
    phone: Option<[u8; 32]>,
    code: Option<(String, u64, u8)>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tried {
    Right,
    Wrong,
    /// That was one too many, or nobody asked for a code here.
    Shut,
}
/// Six digits.
pub fn code(chance: u64) -> String {
    format!("{:06}", chance % 1_000_000)
}
/// Takes as long whether the first byte is wrong or the last.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && std::hint::black_box(a.iter().zip(b).fold(0, |x, (a, b)| x | (a ^ b))) == 0
}
impl Gate {
    pub fn new(hash: crate::door::Hash, phone: Option<[u8; 32]>) -> Gate {
        Gate { hash, phone, code: None }
    }
    pub fn open(&mut self, code: String, now: u64) {
        self.code = Some((code, now + OPEN, WRONG));
    }
    pub fn shut(&mut self) {
        self.code = None;
    }
    pub fn is_open(&self, now: u64) -> bool {
        self.code.as_ref().is_some_and(|c| now < c.1)
    }
    /// A code is good for one phone.
    pub fn knock(&mut self, body: &[u8], now: u64) -> Tried {
        let Some((code, until, left)) = &mut self.code else { return Tried::Shut };
        if now >= *until {
            self.code = None;
            return Tried::Shut;
        }
        let said: Option<Value> = serde_json::from_slice(body).ok();
        let right = said.as_ref().and_then(|v| v.get("code")?.as_str()).is_some_and(|s| same(s.as_bytes(), code.as_bytes()));
        *left -= 1;
        if right || *left == 0 {
            self.code = None;
        }
        match (right, self.code.is_some()) {
            (true, _) => Tried::Right,
            (_, true) => Tried::Wrong,
            _ => Tried::Shut,
        }
    }
    /// From now on this one is the phone, and the one before is not any more. What to keep of it.
    pub fn admit(&mut self, token: &str) -> [u8; 32] {
        let h = (self.hash)(token.as_bytes());
        self.phone = Some(h);
        h
    }
    pub fn knows(&self, token: Option<&str>) -> bool {
        let Some((t, p)) = token.filter(|t| t.len() == 64).zip(self.phone) else { return false };
        same(&(self.hash)(t.as_bytes()), &p)
    }
}

/// What is kept, encrypted for this user. The key of the first certificate is kept nowhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub signer: Vec<u8>,
    pub own: Vec<u8>,
    pub name: Option<String>,
    pub ip: Ipv4Addr,
    pub until: i64,
    pub phone: Option<[u8; 32]>,
}
impl Kept {
    pub fn read(b: &[u8]) -> Option<Kept> {
        serde_json::from_slice(b).ok()
    }
    pub fn write(&self) -> Option<Vec<u8>> {
        serde_json::to_vec(self).ok()
    }
    /// Whether a phone that trusts this still finds us by it.
    pub fn fits(&self, name: Option<&str>, ip: Ipv4Addr, now: i64) -> bool {
        now < self.until && self.name.as_deref() == name && (name.is_some() || self.ip == ip)
    }
}
/// How somebody compares it with what the phone shows.
pub fn fingerprint(hash: &[u8; 32]) -> String {
    hash.chunks(2).map(|b| format!("{:02X}{:02X}", b[0], b[1])).collect::<Vec<_>>().join(" ")
}

/// The things a page watches. Each is told anew only when it is another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Now,
    Queue,
    Words,
    Recent,
    /// How loud each of the bars is, in hundredths.
    Wave,
    Lists,
    /// What one might like to hear again.
    Again,
    /// The computer itself.
    Pc,
}
impl Part {
    pub const ALL: [Part; 8] = [Part::Now, Part::Queue, Part::Words, Part::Recent, Part::Wave, Part::Lists, Part::Again, Part::Pc];
    pub fn name(self) -> &'static str {
        ["now", "queue", "words", "recent", "wave", "lists", "again", "pc"][self as usize]
    }
}
#[derive(Default)]
struct Shelf {
    parts: [(u64, String); 8],
    cover: (u64, Arc<Vec<u8>>),
    /// The small pictures by the names the page has for them. It cannot ask for any other.
    small: HashMap<String, String>,
    /// Goes on with whatever changes, or when everybody is to look up.
    round: u64,
    watched: u64,
    over: bool,
}
/// What the program puts up and the pages look at, each at its own pace.
#[derive(Default)]
pub struct Board(Mutex<Shelf>, Condvar);
/// More pages than this do not look at a time: the oldest one leaves.
const PAGES: u64 = 3;
/// What somebody has seen of it.
#[derive(Default)]
pub struct Seen {
    parts: [u64; 8],
    round: u64,
    number: u64,
}
impl Seen {
    /// Everything is news again.
    pub fn forget(&mut self) {
        self.parts = [0; 8];
    }
}
impl Board {
    fn with<T>(&self, f: impl FnOnce(&mut Shelf) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
    pub fn put(&self, part: Part, text: String) {
        self.with(|s| {
            let p = &mut s.parts[part as usize];
            if p.1 != text {
                (p.0, p.1) = (p.0 + 1, text);
                s.round += 1;
                self.1.notify_all();
            }
        });
    }
    /// The large picture, and by which number it is asked for.
    pub fn picture(&self, bytes: Vec<u8>) -> u64 {
        self.with(|s| {
            s.cover = (s.cover.0 + 1, Arc::new(bytes));
            s.cover.0
        })
    }
    pub fn cover(&self) -> Arc<Vec<u8>> {
        self.with(|s| s.cover.1.clone())
    }
    /// How the page asks for the small picture at this address.
    pub fn small(&self, urls: impl Iterator<Item = String>) -> Vec<String> {
        let all: Vec<_> = urls.map(|u| (crate::aeri::small_cover(&u).map(|c| c.1[..16].to_string()).unwrap_or_default(), u)).collect();
        self.with(|s| {
            // They may still be on their way to a page that has just heard of others.
            if s.small.len() > 500 {
                s.small.clear();
            }
            s.small.extend(all.iter().filter(|a| !a.0.is_empty()).cloned());
        });
        all.into_iter().map(|a| a.0).collect()
    }
    pub fn address(&self, name: &str) -> Option<String> {
        self.with(|s| s.small.get(name).cloned())
    }
    /// Everybody looks up: the computer was locked, or a phone has to go.
    pub fn ring(&self) {
        self.with(|s| s.round += 1);
        self.1.notify_all();
    }
    pub fn close(&self) {
        self.with(|s| s.over = true);
        self.1.notify_all();
    }
    pub fn join(&self) -> Seen {
        self.with(|s| {
            s.watched += 1;
            Seen { number: s.watched, ..Default::default() }
        })
    }
    /// Sleeps until something is new, or for so long. `None`: leave.
    pub fn look(&self, seen: &mut Seen, most: Duration) -> Option<Vec<(Part, String)>> {
        let s = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let idle = |s: &mut Shelf| !s.over && s.round == seen.round && s.watched < seen.number + PAGES;
        let (s, _) = self.1.wait_timeout_while(s, most, idle).unwrap_or_else(|e| e.into_inner());
        if s.over || s.watched >= seen.number + PAGES {
            return None;
        }
        seen.round = s.round;
        let news = Part::ALL.into_iter().filter(|p| s.parts[*p as usize].0 != seen.parts[*p as usize]).map(|p| (p, s.parts[p as usize].1.clone())).collect();
        seen.parts = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| s.parts[i].0);
        Some(news)
    }
}

/// What plays, for the page.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Now {
    /// The programs for music: number, name, and whether it is this one.
    pub players: Vec<(String, String, bool)>,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Seconds, at that moment in milliseconds since 1970.
    pub position: f64,
    pub at: i64,
    pub duration: f64,
    pub seek: bool,
    pub volume: Option<u8>,
    pub muted: bool,
    pub liked: Option<bool>,
    pub shuffle: Option<bool>,
    pub repeat: Option<u8>,
    /// 0: there is none.
    pub cover: u64,
    pub clip: Option<String>,
    /// The two colours of the cover.
    pub colours: Vec<String>,
    /// It takes songs into its queue and into playlists.
    pub aeri: bool,
    pub url: String,
    /// Whether the songs played before may be seen.
    pub recent: bool,
    pub browsers: bool,
    /// This is a browser: it has no queue, and what it plays is no song to open elsewhere.
    pub web: bool,
    /// When the music stops by itself, in milliseconds since 1970. 0: it does not.
    pub until: i64,
    /// After how many minutes that was to be.
    pub minutes: u16,
    /// What the sound of the computer can come out of, if that may be seen: the name, "h" for headphones or "s" for a monitor, and whether it is this one.
    pub outputs: Vec<(String, &'static str, bool)>,
}
/// What the page may do with the computer itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Pc {
    /// The cards of the panel of lights, as they are there. `None`: that is not allowed.
    pub lights: Option<Vec<Lamp>>,
    /// Why there are none.
    pub why: &'static str,
    pub sleep: bool,
    pub off: bool,
    /// When it is to sleep or to go off by itself, in milliseconds since 1970, if the page may call that off. 0: it is not.
    pub at: i64,
    pub sleeps: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Lamp {
    pub id: String,
    pub name: String,
    pub on: bool,
    /// In hundredths.
    pub level: Option<u8>,
    /// It goes with the screen.
    pub sync: bool,
}
impl Pc {
    /// Something that was planned here is shown, and can be called off, only by who may do the same.
    pub fn plans(self, p: Option<&crate::shutdown::Plan>) -> Pc {
        match p.filter(|p| if p.sleep { self.sleep } else { self.off }) {
            Some(p) => Pc { at: p.at * 1000, sleeps: p.sleep, ..self },
            None => self,
        }
    }
}
/// The bars as they go to the page.
pub fn bars(v: &[f32]) -> String {
    json!(v.iter().map(|x| (x.clamp(0.0, 1.0) * 100.0).round() as u8).collect::<Vec<_>>()).to_string()
}
/// Songs, with their small pictures.
pub fn songs<'a>(board: &Board, all: impl Iterator<Item = &'a Next> + Clone) -> Value {
    let small = board.small(all.clone().map(|n| n.cover.clone()));
    let rows: Vec<_> = all.zip(small).map(|(n, c)| json!({ "i": n.index, "id": n.id, "t": n.title, "a": n.artist, "c": c })).collect();
    json!(rows)
}
/// The shelves of songs to hear again.
pub fn again(board: &Board, all: &[crate::again::Shelf]) -> String {
    json!(all.iter().map(|s| json!({ "t": s.title(), "s": songs(board, s.songs.iter()) })).collect::<Vec<_>>()).to_string()
}
/// The words, each line with the second it begins at, if that is known, and when its words are sung.
pub fn words(l: &crate::lyrics::Lyrics, late: i32) -> String {
    let lines: Vec<_> = l.lines.iter().enumerate().map(|(i, x)| json!({ "at": if l.timed { l.begins(i, late) } else { None }, "t": x.text, "s": x.said.as_ref().map(|s| &s.text), "b": l.beats(i, false), "sb": if x.said.is_some() { l.beats(i, true) } else { vec![] } })).collect();
    json!({ "timed": l.timed, "by": l.source, "lines": lines }).to_string()
}
/// The picture that moves for a song, as Aeri has found it with Apple; from what it keeps. Nobody else may be asked by the phone.
pub fn clip(kept: &[u8], id: &str) -> Option<String> {
    let v: Value = serde_json::from_slice(kept).ok()?;
    let url = v.get(id)?.get("clip")?.as_str()?;
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    let plain = |s: &str, more: &[u8]| s.bytes().all(|b| b.is_ascii_alphanumeric() || more.contains(&b));
    let path = path.split('?').next()?;
    (host.ends_with(".apple.com") && plain(host, b"-.") && plain(path, b"-._/") && path.ends_with(".m3u8") && url.len() < 500).then(|| format!("https://{host}/{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ask(s: &str) -> Option<Ask> {
        Ask::read(s.as_bytes())
    }
    #[test]
    fn a_plan_is_for_who_may_make_one() {
        let p = crate::shutdown::Plan::new(1000, 60, false);
        let may = |sleep, off| Pc { sleep, off, ..Default::default() }.plans(Some(&p));
        assert_eq!((may(true, false).at, may(false, true).at, may(false, true).sleeps), (0, 1_060_000, false));
        assert_eq!(Pc { off: true, ..Default::default() }.plans(None).at, 0);
    }
    #[test]
    fn the_computer_itself() {
        assert_eq!(ask(r#"{"c":"light","id":"merged-1","v":false}"#), Some(Ask::Light("merged-1".into(), false)));
        assert_eq!((ask(r#"{"c":"light","id":"","v":true}"#), ask(r#"{"c":"light","id":"a"}"#), ask(r#"{"c":"light","v":true}"#)), (None, None, None));
        assert_eq!(ask(&format!(r#"{{"c":"light","id":"{}","v":true}}"#, "a".repeat(101))), None);
        assert_eq!((ask(r#"{"c":"pc","v":true}"#), ask(r#"{"c":"pc"}"#)), (Some(Ask::Pc(true)), None));
        assert_eq!((ask(r#"{"c":"doze","v":1}"#), ask(r#"{"c":"off","v":599}"#), ask(r#"{"c":"stay"}"#)), (Some(Ask::Doze(1)), Some(Ask::Off(599)), Some(Ask::Stay)));
        assert_eq!((ask(r#"{"c":"off"}"#), ask(r#"{"c":"off","v":0}"#), ask(r#"{"c":"doze","v":601}"#)), (None, None, None));
    }
    #[test]
    fn asks_for_what_is_listed_and_nothing_else() {
        assert_eq!(ask(r#"{"c":"volume","v":35}"#), Some(Ask::Volume(35)));
        assert_eq!(ask(r#"{"c":"move","v":7,"id":"a-b","to":0}"#), Some(Ask::Move(7, "a-b".into(), 0)));
        assert_eq!(ask(r#"{"c":"player","v":"18446744073709551615"}"#), Some(Ask::Player(u64::MAX)));
        assert_eq!(ask(r#"{"c":"seek","v":12.5}"#), Some(Ask::Seek(12.5)));
        assert_eq!(ask(r#"{"c":"keep","url":"https://music.youtube.com/playlist?list=PLabcdefgh"}"#), Some(Ask::Keep("PLabcdefgh".into())));
        assert_eq!((ask(r#"{"c":"keep","url":"file:///c:/x"}"#), ask(r#"{"c":"start","id":"a b"}"#)), (Some(Ask::Keep(String::new())), None));
        assert_eq!(ask(r#"{"c":"output","v":1,"name":"G27Q2"}"#), Some(Ask::Output(1, "G27Q2".into())));
        assert_eq!((ask(r#"{"c":"output","name":"G27Q2"}"#), ask(r#"{"c":"output","v":1}"#), ask(r#"{"c":"output","v":-1,"name":""}"#)), (None, None, None));
        assert_eq!((ask(r#"{"c":"browsers","v":true}"#), ask(r#"{"c":"browsers"}"#), ask(r#"{"c":"wave","v":1}"#)), (Some(Ask::Browsers(true)), None, None));
        assert_eq!((ask(r#"{"c":"find","v":" a b "}"#), ask(r#"{"c":"find","v":" "}"#), ask(r#"{"c":"find"}"#)), (Some(Ask::Find("a b".into())), None, None));
        assert_eq!((ask(r#"{"c":"enqueue","id":"a"}"#), ask(r#"{"c":"enqueue","id":"a","v":true}"#)), (Some(Ask::Enqueue("a".into(), false)), Some(Ask::Enqueue("a".into(), true))));
        assert_eq!((ask(r#"{"c":"play","v":false}"#), ask(r#"{"c":"play"}"#)), (Some(Ask::Play(false)), None));
        assert_eq!((ask(r#"{"c":"sleep","v":30}"#), ask(r#"{"c":"sleep","v":601}"#)), (Some(Ask::Sleep(30)), None));
        assert_eq!(bars(&[0.0, 0.256, 7.0, f32::NAN]), "[0,26,100,0]");
        for bad in [
            "",
            "[]",
            "{}",
            r#"{"c":"shutdown"}"#,
            r#"{"c":"open","v":"C:/x"}"#,
            r#"{"c":"volume","v":101}"#,
            r#"{"c":"volume","v":-1}"#,
            r#"{"c":"volume","v":356}"#,
            r#"{"c":"volume","v":"9"}"#,
            r#"{"c":"seek","v":-1}"#,
            r#"{"c":"seek","v":1e300}"#,
            r#"{"c":"jump","v":1,"id":"../x"}"#,
            r#"{"c":"jump","id":"a"}"#,
            r#"{"c":"like","v":1}"#,
            r#"{"c":"addto","id":"a b"}"#,
        ] {
            assert_eq!(ask(bad), None, "{bad}");
        }
    }
    const H: &str = "pc.local:26560";
    fn req(first: &str, more: &str) -> Option<Head> {
        head(format!("{first}\r\nHost: {H}\r\n{more}").as_bytes(), &[H.into(), "10.0.0.2:26560".into()])
    }
    #[test]
    fn only_our_own_page_may_ask() {
        let post = "Content-Type: application/json\r\nContent-Length: 9\r\n";
        let own = format!("Origin: https://{H}\r\n{post}");
        assert_eq!(req("POST /do HTTP/1.1", &own), Some(Head { want: Want::Do, token: None, long: 9 }));
        assert_eq!(req("GET /watch HTTP/1.1", "Cookie: a=b; __Host-kumanda=xy\r\nSec-Fetch-Site: same-origin\r\n").unwrap().token.as_deref(), Some("xy"));
        assert_eq!(req("GET /cover?7 HTTP/1.1", "").unwrap().want, Want::Cover);
        for (first, more) in [
            ("POST /do HTTP/1.1", post.to_string()),
            ("POST /do HTTP/1.1", format!("Origin: https://evil.example\r\n{post}")),
            ("POST /do HTTP/1.1", format!("Origin: http://{H}\r\n{post}")),
            ("POST /do HTTP/1.1", format!("Origin: https://10.0.0.2:26560\r\n{post}")),
            ("POST /do HTTP/1.1", own.replace("application/json", "text/plain")),
            ("POST /do HTTP/1.1", own.replace(": 9", ": 9999")),
            ("POST /do HTTP/1.1", format!("{own}Transfer-Encoding: chunked\r\n")),
            ("POST /do HTTP/1.1", format!("{own}Content-Length: 9\r\n")),
            ("GET /do HTTP/1.1", String::new()),
            ("GET /watch HTTP/1.1", "Sec-Fetch-Site: cross-site\r\n".into()),
            ("GET /watch HTTP/1.1", "Cookie: __Host-kumanda=a; __Host-kumanda=b\r\n".into()),
            ("GET / HTTP/1.0", String::new()),
            ("GET / HTTP/1.1", "Host: pc.local:26560\r\n".into()),
            ("GET / HTTP/1.1", "Content-Length: 5\r\n".into()),
            ("GET /../x HTTP/1.1", String::new()),
            ("GET /small/../../../x HTTP/1.1", String::new()),
            ("GET http://pc.local/ HTTP/1.1", String::new()),
            ("PUT / HTTP/1.1", String::new()),
        ] {
            assert_eq!(req(first, &more), None, "{first} {more}");
        }
        assert_eq!(head(b"GET / HTTP/1.1\r\nHost: evil.example:26560\r\n", &[H.into()]), None);
        assert_eq!(head(b"GET / HTTP/1.1\r\n", &[H.into()]), None);
        assert_eq!(setup(b"GET /smooth.crt HTTP/1.1\r\nHost: a:1\r\n", &["a:1".into()]), Some("/smooth.crt"));
        assert_eq!([setup(b"GET /do HTTP/1.1\r\nHost: a:1\r\n", &["a:1".into()]), setup(b"GET / HTTP/1.1\r\nHost: b:1\r\n", &["a:1".into()])], [None; 2]);
    }
    fn hash(b: &[u8]) -> [u8; 32] {
        // Good enough to tell tokens apart.
        let mut o = [0u8; 32];
        b.iter().enumerate().for_each(|(i, b)| o[i % 32] = o[i % 32].wrapping_mul(31) ^ b);
        o
    }
    fn knock(g: &mut Gate, code: &str, now: u64) -> Tried {
        g.knock(format!(r#"{{"code":"{code}"}}"#).as_bytes(), now)
    }
    #[test]
    fn a_code_lets_in_one_phone() {
        let mut g = Gate::new(hash, None);
        assert_eq!(knock(&mut g, "", 0), Tried::Shut);
        g.open(code(42), 0);
        assert_eq!([knock(&mut g, "42", 5), knock(&mut g, "000042", 5), knock(&mut g, "000042", 5)], [Tried::Wrong, Tried::Right, Tried::Shut]);
        g.open(code(42), 0);
        assert_eq!([0; 5].map(|_| knock(&mut g, "111111", 5)), [Tried::Wrong, Tried::Wrong, Tried::Wrong, Tried::Wrong, Tried::Shut]);
        assert_eq!(knock(&mut g, "000042", 5), Tried::Shut, "too late even for the right one");
        g.open(code(42), 0);
        assert!(g.is_open(OPEN - 1) && !g.is_open(OPEN));
        assert_eq!(knock(&mut g, "000042", OPEN), Tried::Shut);
    }
    #[test]
    fn the_new_phone_takes_the_place_of_the_old() {
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        let mut g = Gate::new(hash, None);
        assert!(!g.knows(Some(&a)) && !g.knows(None));
        let kept = g.admit(&a);
        assert!(g.knows(Some(&a)) && !g.knows(Some(&b)) && !g.knows(Some("")));
        assert!(Gate::new(hash, Some(kept)).knows(Some(&a)));
        g.admit(&b);
        assert!(!g.knows(Some(&a)) && g.knows(Some(&b)));
    }
    #[test]
    fn pages_hear_only_what_is_new() {
        let b = Board::default();
        b.put(Part::Now, "1".into());
        let mut s = b.join();
        let names = |v: Option<Vec<(Part, String)>>| v.map(|v| v.into_iter().map(|p| p.0).collect::<Vec<_>>());
        assert_eq!(names(b.look(&mut s, Duration::ZERO)), Some(vec![Part::Now]));
        b.put(Part::Now, "1".into());
        assert_eq!(names(b.look(&mut s, Duration::ZERO)), Some(vec![]));
        b.put(Part::Queue, "2".into());
        assert_eq!(names(b.look(&mut s, Duration::ZERO)), Some(vec![Part::Queue]));
        let _others = [b.join(), b.join()];
        assert!(b.look(&mut s, Duration::ZERO).is_some());
        b.join();
        assert!(b.look(&mut s, Duration::ZERO).is_none(), "the oldest leaves");
        let mut last = b.join();
        b.close();
        assert!(b.look(&mut last, Duration::from_secs(9)).is_none());
    }
    #[test]
    fn small_pictures_go_by_names_of_ours() {
        let b = Board::default();
        let url = "https://yt3.googleusercontent.com/a=w544-h544";
        let n = b.small([url.to_string(), "https://evil.example/a=w1".into()].into_iter());
        assert_eq!((n[0].len(), n[1].as_str()), (16, ""));
        assert_eq!((b.address(&n[0]).as_deref(), b.address("")), (Some(url), None));
    }
    #[test]
    fn moving_pictures_come_from_apple() {
        let kept = |u: &str| format!(r#"{{"abc":{{"clip":"{u}","at":1}},"no":{{"clip":null}}}}"#);
        let good = "https://mvod.itunes.apple.com/a/b_1.m3u8";
        assert_eq!(clip(kept(good).as_bytes(), "abc").as_deref(), Some(good));
        assert_eq!((clip(kept(good).as_bytes(), "no"), clip(kept(good).as_bytes(), "x"), clip(b"{", "abc")), (None, None, None));
        for bad in [
            "http://a.apple.com/a.m3u8",
            "https://apple.com.evil.example/a.m3u8",
            "https://evil.example/.apple.com/a.m3u8",
            "https://a@b.apple.com/a.m3u8",
            "https://a.apple.com/a.mp4",
            "https://a.apple.com/a' x.m3u8",
        ] {
            assert_eq!(clip(kept(bad).as_bytes(), "abc"), None, "{bad}");
        }
    }
    #[test]
    fn kept_for_as_long_as_the_phone_finds_us() {
        let ip = Ipv4Addr::new(10, 0, 0, 2);
        let k = Kept { signer: vec![], own: vec![], name: Some("a.local".into()), ip, until: 100, phone: None };
        assert!(k.fits(Some("a.local"), Ipv4Addr::LOCALHOST, 99) && !k.fits(Some("b.local"), ip, 0) && !k.fits(Some("a.local"), ip, 100));
        let n = Kept { name: None, ..k };
        assert!(n.fits(None, ip, 0) && !n.fits(None, Ipv4Addr::LOCALHOST, 0));
    }
}
