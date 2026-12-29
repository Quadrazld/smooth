//! The voice channel one is in, as Discord tells it to programs on the same computer: its local RPC server.
//!
//! <https://docs.discord.com/developers/topics/rpc>. Everything that is said and understood is decided here; `platform/discord.rs` only carries it.
//! What comes in is not trusted: anything odd counts as nothing.
use crate::night::Sky;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// What is asked for: names of servers and channels, what happens in the voice channel, and to switch our microphone and sound.
pub const SCOPES: [&str; 3] = ["rpc", "rpc.voice.read", "rpc.voice.write"];
/// Asked for only if somebody wants it: whether we share our screen, and to begin or end that. It is not in Discord's own documents, but in
/// <https://docs.discord.food/topics/rpc>, and it is about ourselves alone: of the others in a channel nobody is told whether they do.
pub const STREAM: [&str; 2] = ["rpc.screenshare.read", "rpc.screenshare.write"];
/// Has to be entered for the application on Discord's site, exactly like this. Nobody is ever sent there.
pub const REDIRECT: &str = "http://127.0.0.1";

// Frames: what it is, how long, and JSON.

/// Longer ones end the connection. A full channel has some 100 KB.
pub const LONGEST: usize = 1 << 20;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Handshake,
    Frame,
    Close,
    Ping,
    Pong,
}
impl Op {
    const ALL: [Op; 5] = [Op::Handshake, Op::Frame, Op::Close, Op::Ping, Op::Pong];
}
pub fn frame(op: Op, body: &[u8]) -> Vec<u8> {
    let mut b = (op as u32).to_le_bytes().to_vec();
    b.extend((body.len() as u32).to_le_bytes());
    b.extend(body);
    b
}
/// This is not Discord, or it has gone mad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Odd;
/// Puts together what arrives in pieces.
#[derive(Default)]
pub struct Frames(Vec<u8>);
impl Frames {
    pub fn push(&mut self, b: &[u8]) {
        self.0.extend_from_slice(b);
    }
    /// The next whole one.
    pub fn take(&mut self) -> Result<Option<(Op, Vec<u8>)>, Odd> {
        let Some(head) = self.0.first_chunk::<8>() else { return Ok(None) };
        let [op, n] = [&head[..4], &head[4..]].map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
        let op = *Op::ALL.get(op).ok_or(Odd)?;
        if n > LONGEST {
            return Err(Odd);
        }
        if self.0.len() < 8 + n {
            return Ok(None);
        }
        let rest = self.0.split_off(8 + n);
        let mut body = std::mem::replace(&mut self.0, rest);
        body.drain(..8);
        Ok(Some((op, body)))
    }
}

// Names. They are of other people, and may be anything.

const NAME: usize = 64;
fn clean(s: &str) -> String {
    // Marks that turn the direction of the text would turn ours too.
    let odd = |c: char| c.is_control() || matches!(c, '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}');
    let s: String = s.chars().take(NAME * 4).filter(|c| !odd(*c)).collect();
    short(&s.split_whitespace().collect::<Vec<_>>().join(" "), NAME)
}
/// Not more than `n` characters.
pub fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_owned();
    }
    let s: String = s.chars().take(n.saturating_sub(1)).collect();
    format!("{}…", s.trim_end())
}
/// An id as Discord writes them, such as that of an application.
pub fn id(s: &str) -> Option<&str> {
    let s = s.trim();
    ((15..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())).then_some(s)
}
fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k)?.as_str().filter(|s| !s.trim().is_empty())
}
fn id_in<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    text(v, k).and_then(id)
}

// Being let in.

/// What lets us in. It has no `Debug`, so that it cannot end up in a message.
#[derive(Clone, PartialEq, Eq)]
pub struct Tokens {
    /// The application they were made for.
    pub client: String,
    access: String,
    refresh: String,
    /// When to ask for new ones, in seconds since 1970. A good while before they end.
    renew: i64,
    /// They are good for `STREAM` too.
    pub stream: bool,
}
impl Tokens {
    pub fn write(&self) -> Vec<u8> {
        json!({"client": self.client, "access": self.access, "refresh": self.refresh, "renew": self.renew, "stream": self.stream}).to_string().into_bytes()
    }
    pub fn read(b: &[u8]) -> Option<Tokens> {
        let v: Value = serde_json::from_slice(b).ok()?;
        Some(Tokens {
            client: id_in(&v, "client")?.into(),
            access: token(&v, "access")?,
            refresh: token(&v, "refresh")?,
            renew: v.get("renew")?.as_i64()?,
            stream: v.get("stream").and_then(Value::as_bool) == Some(true),
        })
    }
    pub fn due(&self, now: i64) -> bool {
        now >= self.renew
    }
    /// Until new ones are due.
    pub fn left(&self, now: i64) -> Duration {
        Duration::from_secs(self.renew.saturating_sub(now).max(0) as u64)
    }
    pub fn renewal(&self) -> String {
        form(&[("grant_type", "refresh_token"), ("refresh_token", &self.refresh), ("client_id", &self.client)])
    }
}
fn token(v: &Value, k: &str) -> Option<String> {
    text(v, k).filter(|t| t.len() <= 2048 && t.bytes().all(|b| b.is_ascii_graphic())).map(str::to_owned)
}
/// The body of a request as forms of web pages send it.
fn form(fields: &[(&str, &str)]) -> String {
    let safe = |s: &str| {
        s.bytes().fold(String::new(), |mut out, b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                out.push(b as char);
            } else {
                out += &format!("%{b:02X}");
            }
            out
        })
    };
    fields.iter().map(|(k, v)| format!("{k}={}", safe(v))).collect::<Vec<_>>().join("&")
}
/// Why there are no tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoGrant {
    /// It cannot be reached now, or is too busy.
    Later,
    /// It does not accept the code or the old token.
    Refused,
    /// The application is not set up for this.
    Setup,
}
/// The answer to a request for tokens. Of a refusal only its kind is kept, never its words.
pub fn granted(client: &str, code: u32, body: &str, now: i64) -> Result<Tokens, NoGrant> {
    let v: Value = serde_json::from_str(body).unwrap_or_default();
    if code != 200 {
        return Err(match text(&v, "error") {
            _ if code == 429 || code >= 500 => NoGrant::Later,
            Some("invalid_client" | "unauthorized_client" | "invalid_request" | "invalid_scope") => NoGrant::Setup,
            _ if code == 401 => NoGrant::Setup,
            // Somebody else has answered, such as a page to log in to a network.
            None => NoGrant::Later,
            _ => NoGrant::Refused,
        });
    }
    let read = || {
        let lasts = v.get("expires_in")?.as_i64()?.clamp(600, 30 * 86_400);
        let scope = text(&v, "scope").unwrap_or("");
        let stream = STREAM.iter().all(|s| scope.split(' ').any(|x| x == *s));
        Some(Tokens { stream, client: client.into(), access: token(&v, "access_token")?, refresh: token(&v, "refresh_token")?, renew: now.saturating_add(lasts - lasts / 7) })
    };
    read().ok_or(NoGrant::Later)
}

pub fn base64url(b: &[u8]) -> String {
    const L: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = c.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - c.len()));
        out.extend((0..=c.len()).map(|i| L[(n >> (18 - 6 * i)) as usize & 63] as char));
    }
    out
}
/// Proves that whoever turns the code into tokens is who asked for it. In place of a secret, which a program that anybody can read cannot keep.
#[derive(Clone)]
pub struct Proof {
    pub verifier: String,
    /// The SHA-256 of that, in the same letters.
    pub challenge: String,
}

// How it stands.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    /// Nobody has allowed it yet, or the permission is gone.
    #[default]
    NoAccess,
    /// It is not running.
    Closed,
    Linking,
    /// Its window with the question is open.
    Asking,
    Linked,
    Trouble(Why),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Client,
    /// The same, but it has known it before.
    Unready,
    Denied,
    /// Let in, but not to what we need.
    Scope,
    Setup,
    /// The permission has ended, or belongs to another computer.
    Ended,
    Net,
    Busy,
    Odd,
    Save,
}
impl Status {
    pub fn title(self) -> &'static str {
        match self {
            Status::NoAccess => "Yetki yok",
            Status::Closed => "Discord kapalı",
            Status::Linking => "Bağlanıyor…",
            Status::Asking => "Onay bekleniyor",
            Status::Linked => "Bağlı",
            Status::Trouble(_) => "Bağlanamadı",
        }
    }
    pub fn said(self) -> &'static str {
        match self {
            Status::NoAccess => "Discord açıkken Yetkilendir'e bas, sonra Discord'da onayla",
            Status::Closed => "Discord'un masaüstü uygulaması açılınca bağlanır",
            Status::Linking => "",
            Status::Asking => "Discord penceresinde açılan soruyu onayla",
            Status::Linked => "Ses kanalına girince ada görünür",
            Status::Trouble(w) => match w {
                Why::Client => "Discord bu uygulama kimliğini tanımadı",
                Why::Unready => "Discord henüz hazır değil, kendiliğinden yeniden denenecek",
                Why::Denied => "Onaylanmadı ya da bu hesap uygulamanın sahibi veya test kullanıcısı değil",
                Why::Scope => "Discord ses bilgisini vermedi. Yetkiyi silip yeniden dene",
                Why::Setup => "Portalda Public Client açık, Redirect http://127.0.0.1 olmalı",
                Why::Ended => "Yetki burada geçerli değil ya da süresi doldu, yeniden yetkilendir",
                Why::Net => "discord.com'a ulaşılamadı, yeniden denenecek",
                Why::Busy => "Discord biraz beklememizi istedi, yeniden denenecek",
                Why::Odd => "Discord beklenmeyen bir yanıt verdi, yeniden denenecek",
                Why::Save => "Yetki bu bilgisayara kaydedilemedi",
            },
        }
    }
}

/// A place in Discord's own program: `discord://-/…`. It is made of ids alone, so nothing anybody there has written gets into it.
#[derive(Clone, PartialEq, Eq)]
pub struct Link(String);
impl Link {
    /// Somebody's profile, from where one can write to them. The conversation itself has an id of its own, and RPC does not tell it.
    fn person(id: &str) -> Option<Link> {
        Some(Link(format!("users/{}", self::id(id)?)))
    }
    pub fn channel(server: Option<&str>, id: &str) -> Option<Link> {
        let server = match server {
            Some(s) => self::id(s)?,
            None => "@me",
        };
        Some(Link(format!("channels/{server}/{}", self::id(id)?)))
    }
    pub fn address(&self) -> String {
        format!("discord://-/{}", self.0)
    }
}
/// Ids belong to people, and what is debugged may end in a log.
impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Link")
    }
}

/// Somebody in the channel, only to say later who is meant.
#[derive(Clone, PartialEq, Eq)]
pub struct Who(String);
impl Who {
    pub fn new(s: &str) -> Option<Who> {
        id(s).map(|s| Who(s.into()))
    }
}
impl std::fmt::Debug for Who {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Who")
    }
}
/// How loud one hears somebody, in percent. It is nobody else's business.
pub const LOUDEST: u16 = 200;
pub const USUAL: u16 = 100;
/// RPC has another scale than the slider in Discord, which goes by the ear, and Discord does not say which. Measured in December 2026:
/// 35, 39 and 50 there are 5.2892065, 7.161119 and 14.358729 here, which is a power of 2.8, and 150 is 141. So above the usual it is
/// 6 dB for the second hundred, as in Discord's own `perceptual`.
const CURVE: f64 = 2.8;
const BOOST: f64 = 6.0;
/// It tells fractions, but takes whole numbers only.
const PART: f64 = 1000.0;
fn to_rpc(shown: u16) -> u16 {
    let v = shown.min(LOUDEST) as f64 / 100.0;
    let n = if v > 1.0 { 10f64.powf((v - 1.0) * BOOST / 20.0) } else { v.powf(CURVE) };
    // The lowest steps are all less than one, but not silence.
    ((n * 100.0).round() as u16).clamp((shown > 0) as u16, LOUDEST)
}
fn from_rpc(n: f64) -> u16 {
    let v = n / 100.0;
    let shown = if v > 1.0 { 1.0 + 20.0 * v.log10() / BOOST } else { v.powf(1.0 / CURVE) };
    ((shown * 100.0).round() as u16).min(LOUDEST)
}
/// `v`: how far along the slider is. The middle is what it is without any change, and easy to find again.
pub fn loudness(v: f32) -> u16 {
    let n = (v.clamp(0.0, 1.0) * LOUDEST as f32).round() as u16;
    if n.abs_diff(USUAL) <= 4 {
        USUAL
    } else {
        n
    }
}

/// A voice channel one can go to.
#[derive(Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Door {
    id: String,
    pub name: String,
}
impl Door {
    /// That many can be chosen.
    pub const MOST: usize = 8;
    pub fn new(s: &str, name: &str) -> Option<Door> {
        Some(Door { id: id(s)?.into(), name: clean(name) }).filter(|d| !d.name.is_empty())
    }
    /// The same channel, whatever it is called.
    pub fn is(&self, d: &Door) -> bool {
        self.id == d.id
    }
    /// What of a list from a file makes sense.
    pub fn sound(all: &[Door]) -> Vec<Door> {
        let mut v: Vec<Door> = vec![];
        for d in all.iter().filter_map(|d| Door::new(&d.id, &d.name)) {
            if v.len() < Door::MOST && !v.iter().any(|x| x.is(&d)) {
                v.push(d);
            }
        }
        v
    }
}
impl std::fmt::Debug for Door {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Door")
    }
}

/// The voice channel one is in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Room {
    /// Itself.
    pub door: Option<Door>,
    /// None for a call between friends.
    pub server: Option<String>,
    pub channel: String,
    pub muted: bool,
    pub deaf: bool,
    /// Not by us but by the server, so our switch does not help.
    pub silenced: bool,
    /// Those there is room for, if they are wanted at all, and how many there are besides.
    pub people: Vec<Face>,
    pub more: usize,
    /// The first of those besides.
    pub rest: Vec<Face>,
    pub link: Option<Link>,
    pub stream: Stream,
}
/// Whether we share our screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stream {
    /// We were not let in to that.
    #[default]
    Closed,
    /// Discord only says when it changes.
    Unsure,
    Off,
    On,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Face {
    pub name: String,
    pub speaks: bool,
    pub off: Off,
    /// None for oneself.
    pub link: Option<Link>,
    pub who: Option<Who>,
    pub volume: u16,
    /// We do not want to hear them. All others still do.
    pub hushed: bool,
}
/// What somebody has switched off, or the server for them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Off {
    #[default]
    Nothing,
    Mic,
    /// Whoever hears nothing says nothing either.
    Ears,
}
impl Room {
    /// Only who speaks is different. That changes with every sentence, and need not be shown at once each time.
    pub fn only_voices(&self, was: &Room) -> bool {
        let bare = |r: &Room| Room { people: vec![], rest: vec![], ..r.clone() };
        let ours = |r: &Room| r.faces().filter(|f| f.hushed || f.volume != USUAL).map(|f| (f.who.clone(), f.volume, f.hushed)).collect::<Vec<_>>();
        self.people.len() == was.people.len() && bare(self) == bare(was) && ours(self) == ours(was)
    }
    fn faces(&self) -> impl Iterator<Item = &Face> {
        self.people.iter().chain(&self.rest)
    }
    pub fn find(&self, w: &Who) -> Option<&Face> {
        self.faces().find(|f| f.who.as_ref() == Some(w))
    }
}
/// What can be switched from here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Switch {
    Mic,
    Ears,
    /// Out of the channel.
    Leave,
    /// Into one, out of any other.
    Join(Door),
    /// Somebody else, and only for us.
    Volume(Who, u16),
    Hush(Who, bool),
    /// Ends sharing our screen, or has Discord ask what to share.
    Stream,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// We may not switch anything.
    Refused,
    /// It did not let us into a channel, or out of one.
    NoEntry,
    /// Nor did it share our screen, or end that.
    NoStream,
    /// But we may.
    MayStream,
    /// The voice channels of the server.
    Doors(Vec<Door>),
    /// Who is in those one can go to.
    Inside(Vec<(Door, Vec<String>)>),
    Status(Status),
    Room(Option<Room>),
    /// Somebody came, or left.
    Moved {
        name: String,
        came: bool,
        own: bool,
    },
}

/// Waits before the next try to connect. After Discord was there, or a window of it appeared, from the start; else from `SLOW` on.
const WAITS: [u64; 6] = [5, 15, 30, 60, 120, 300];
pub const SLOW: usize = 2;
pub fn wait(tries: usize) -> Duration {
    Duration::from_secs(WAITS[tries.min(WAITS.len() - 1)])
}

// The conversation.

/// What is to be done next.
pub enum Do {
    Say(Vec<u8>),
    /// Send this to be exchanged for tokens, and pass the answer to `Talk::swapped`.
    Swap(String),
    Tell(Heard),
    HangUp(Then),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    /// Try again later.
    Again,
    /// It will not get better by itself.
    Stop,
}
pub enum Goal {
    /// `true`: for `STREAM` too.
    Ask(Proof, bool),
    Enter(Tokens),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Greeting,
    Asking,
    Swapping,
    Entering,
    In,
}
/// More than fit in any channel for talking. In a larger one, such as a stage, nobody is announced beyond that.
const PEOPLE: usize = 512;
const SERVERS: usize = 32;
/// That many of those without a place on the island can be chosen from a list.
const LISTED: usize = 16;
const VOICE: [&str; 3] = ["VOICE_STATE_CREATE", "VOICE_STATE_UPDATE", "VOICE_STATE_DELETE"];
const SPEAKING: [&str; 2] = ["SPEAKING_START", "SPEAKING_STOP"];
/// That many have a place on the island.
pub const SEATS: usize = 4;

struct Person {
    id: String,
    name: String,
    off: Off,
    speaks: bool,
    /// When they last began to, counted in such beginnings.
    spoke: u32,
    /// How we hear them, as far as Discord has said, and how we want to.
    is: Hearing,
    want: Hearing,
}
fn thousandths(n: u16) -> u32 {
    n as u32 * PART as u32
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hearing {
    /// As RPC counts, in thousandths.
    volume: u32,
    hushed: bool,
}
impl Default for Hearing {
    fn default() -> Hearing {
        Hearing { volume: thousandths(USUAL), hushed: false }
    }
}
impl Hearing {
    /// What is not said stays as it was.
    fn read(self, v: &Value) -> Hearing {
        Hearing {
            volume: v.get("volume").and_then(Value::as_f64).map_or(self.volume, |n| (n.clamp(0.0, LOUDEST as f64) * PART).round() as u32),
            hushed: v.get("mute").and_then(Value::as_bool).unwrap_or(self.hushed),
        }
    }
}
/// One change is on its way at a time. A slider wants many more than that, of which only the last matters.
struct Asked {
    nonce: u32,
    id: String,
    sent: Hearing,
}

#[derive(Default)]
struct Place {
    id: String,
    server: Option<String>,
    name: String,
    /// Until this is known nobody is new.
    people: Option<Vec<Person>>,
    /// Who is shown. They keep their places as long as they can.
    seats: Vec<String>,
    spoken: u32,
    /// We came just now, and were not here when it began.
    fresh: bool,
    /// Somebody has silenced us, there or on the server.
    silenced: bool,
}
impl Place {
    /// `false` if they were here already, or there are too many.
    fn add(&mut self, id: &str, name: String, off: Off) -> bool {
        let Some(all) = &mut self.people else { return false };
        if let Some(p) = all.iter_mut().find(|p| p.id == id) {
            (p.name, p.off) = (name, off);
            return false;
        }
        let room = all.len() < PEOPLE;
        if room {
            all.push(Person { id: id.into(), name, off, speaks: false, spoke: 0, is: Hearing::default(), want: Hearing::default() });
        }
        room
    }
    /// Discord tells how we hear them. What we are about to change counts more.
    fn heard(&mut self, id: &str, v: &Value) {
        if let Some(p) = self.people.iter_mut().flatten().find(|p| p.id == id && p.is == p.want) {
            p.is = p.is.read(v);
            p.want = p.is;
        }
    }
    fn remove(&mut self, id: &str) -> bool {
        let Some(all) = &mut self.people else { return false };
        let n = all.len();
        all.retain(|p| p.id != id);
        all.len() < n
    }
    /// Fills the places. The first is ours.
    fn seat(&mut self, me: Option<&str>) {
        let Some(all) = &self.people else { return };
        let own = |id: &str| Some(id) == me;
        self.seats.retain(|s| !own(s) && all.iter().any(|p| p.id == *s));
        if let Some(p) = all.iter().find(|p| own(&p.id)) {
            self.seats.insert(0, p.id.clone());
            // We may be the last to come.
            self.seats.truncate(SEATS);
        }
        for p in all {
            if self.seats.len() < SEATS && !self.seats.contains(&p.id) {
                self.seats.push(p.id.clone());
            }
        }
    }
    /// Whoever speaks without a place gets that of who has been silent for longest.
    fn speaks(&mut self, id: &str, on: bool, me: Option<&str>) {
        let Some(all) = &mut self.people else { return };
        let Some(p) = all.iter_mut().find(|p| p.id == id) else { return };
        p.speaks = on;
        if !on {
            // Somebody may have found all places taken by others who speak.
            let waits = all.iter().find(|p| p.speaks && Some(p.id.as_str()) != me && !self.seats.contains(&p.id));
            if let (Some(w), Some(s)) = (waits, self.seats.iter_mut().find(|s| *s == id && Some(id) != me)) {
                s.clone_from(&w.id);
            }
            return;
        }
        self.spoken = self.spoken.saturating_add(1);
        p.spoke = self.spoken;
        if Some(id) == me || self.seats.iter().any(|s| s == id) {
            return;
        }
        let spoke = |s: &String| all.iter().find(|p| p.id == *s).filter(|p| !p.speaks).map(|p| p.spoke);
        if let Some((_, n)) = self.seats.iter().enumerate().filter(|(_, s)| Some(s.as_str()) != me).filter_map(|(n, s)| Some((spoke(s)?, n))).min() {
            self.seats[n] = id.into();
        }
    }
}
/// The channels one can go to. While one is in none, Discord says when somebody comes to them or leaves. It does not say to which, so
/// then all of them are looked at again. In a channel nobody listens to the others: their people could not be told from ours.
#[derive(Default)]
struct Watch {
    doors: Vec<Door>,
    on: bool,
    inside: Vec<(Door, Vec<String>)>,
    /// Questions without an answer yet, and whether something has happened since they were asked.
    looks: Vec<(u32, Door)>,
    again: bool,
    /// Refused ones among these do no harm.
    quiet: Vec<u32>,
}
pub struct Talk {
    client: String,
    goal: Goal,
    stage: Stage,
    nonce: u32,
    me: Option<String>,
    place: Option<Place>,
    servers: HashMap<String, String>,
    /// The server whose channels were asked for last.
    doors_of: Option<String>,
    muted: bool,
    deaf: bool,
    told: Option<Room>,
    renewed: bool,
    /// Whether who is there is to be shown, and for that who speaks.
    people: bool,
    /// The last two questions to hear of that. If they are refused, the rest works all the same.
    extra: [u32; 2],
    stream: Stream,
    /// Its subscription.
    stream_asked: u32,
    asked: Option<Asked>,
    watch: Watch,
}
impl Talk {
    /// And the first thing to say.
    pub fn new(client: &str, goal: Goal) -> (Talk, Vec<u8>) {
        let t = Talk {
            client: client.into(),
            goal,
            stage: Stage::Greeting,
            nonce: 0,
            me: None,
            place: None,
            servers: HashMap::new(),
            doors_of: None,
            muted: false,
            deaf: false,
            told: None,
            renewed: false,
            people: false,
            extra: [0; 2],
            stream: Stream::Closed,
            stream_asked: 0,
            asked: None,
            watch: Watch::default(),
        };
        (t, frame(Op::Handshake, json!({"v": 1, "client_id": client}).to_string().as_bytes()))
    }
    /// An answer is due now; without one it is not worth waiting. People may take their time.
    pub fn waits(&self) -> bool {
        matches!(self.stage, Stage::Greeting | Stage::Entering)
    }
    pub fn tokens(&self) -> Option<&Tokens> {
        match &self.goal {
            Goal::Enter(t) => Some(t),
            Goal::Ask(..) => None,
        }
    }
    fn cmd(&mut self, cmd: &str, evt: Option<&str>, args: Value) -> Do {
        self.nonce += 1;
        let mut v = json!({"cmd": cmd, "args": args, "nonce": self.nonce.to_string()});
        if let Some(e) = evt {
            v["evt"] = e.into();
        }
        Do::Say(frame(Op::Frame, v.to_string().as_bytes()))
    }
    fn stop(why: Why) -> Vec<Do> {
        vec![Do::Tell(Heard::Status(Status::Trouble(why))), Do::HangUp(Then::Stop)]
    }
    fn again(why: Why) -> Vec<Do> {
        vec![Do::Tell(Heard::Status(Status::Trouble(why))), Do::HangUp(Then::Again)]
    }
    pub fn hear(&mut self, op: Op, body: &[u8], now: i64) -> Vec<Do> {
        let v: Value = serde_json::from_slice(body).unwrap_or_default();
        match op {
            Op::Ping => vec![Do::Say(frame(Op::Pong, body))],
            Op::Close => match v.get("code").and_then(Value::as_i64) {
                Some(4000) => self.stranger(),
                Some(4003) => Talk::stop(Why::Ended),
                Some(4002) => Talk::again(Why::Busy),
                _ => vec![Do::Tell(Heard::Status(Status::Closed)), Do::HangUp(Then::Again)],
            },
            Op::Frame if v.is_object() => self.message(&v, now),
            _ => vec![],
        }
    }
    fn message(&mut self, v: &Value, now: i64) -> Vec<Do> {
        let (cmd, evt, data) = (text(v, "cmd").unwrap_or(""), text(v, "evt").unwrap_or(""), v.get("data").unwrap_or(&Value::Null));
        let nonce = text(v, "nonce").and_then(|n| n.parse::<u32>().ok());
        if cmd == "SET_USER_VOICE_SETTINGS" {
            return self.turned(nonce, (evt != "ERROR").then_some(data));
        }
        if let Some(n) = nonce {
            if let Some(i) = self.watch.looks.iter().position(|l| l.0 == n) {
                let door = self.watch.looks.swap_remove(i).1;
                return self.looked(door, (evt != "ERROR").then_some(data));
            }
        }
        if evt == "ERROR" {
            if nonce.is_some_and(|n| self.watch.quiet.contains(&n)) {
                return vec![];
            }
            if nonce.is_some_and(|n: u32| self.extra.contains(&n) || n == self.stream_asked) {
                return vec![];
            }
            return self.error(cmd, data.get("code").and_then(Value::as_i64).unwrap_or(0));
        }
        match (self.stage, cmd, evt) {
            (Stage::Greeting, "DISPATCH", "READY") => {
                self.me = data.get("user").and_then(|u| id_in(u, "id")).map(str::to_owned);
                self.enter(now)
            }
            (Stage::Asking, "AUTHORIZE", _) => {
                let Goal::Ask(proof, _) = &self.goal else { return vec![] };
                let Some(code) = token(data, "code") else { return Talk::stop(Why::Odd) };
                self.stage = Stage::Swapping;
                vec![Do::Swap(form(&[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", REDIRECT), ("code_verifier", &proof.verifier), ("client_id", &self.client)]))]
            }
            (Stage::Entering, "AUTHENTICATE", _) => {
                self.stage = Stage::In;
                if let Some(me) = data.get("user").and_then(|u| id_in(u, "id")) {
                    self.me = Some(me.into());
                }
                let may = self.tokens().is_some_and(|t| t.stream);
                self.stream = if may { Stream::Unsure } else { Stream::Closed };
                let mut all = vec![
                    Do::Tell(Heard::Status(Status::Linked)),
                    self.cmd("SUBSCRIBE", Some("VOICE_CHANNEL_SELECT"), json!({})),
                    self.cmd("SUBSCRIBE", Some("VOICE_SETTINGS_UPDATE"), json!({})),
                    self.cmd("GET_VOICE_SETTINGS", None, json!({})),
                    self.cmd("GET_SELECTED_VOICE_CHANNEL", None, json!({})),
                ];
                if may {
                    all.push(Do::Tell(Heard::MayStream));
                    all.push(self.cmd("SUBSCRIBE", Some("SCREENSHARE_STATE_UPDATE"), json!({})));
                    // Without it one can still begin and end it.
                    self.stream_asked = self.nonce;
                }
                all
            }
            (Stage::In, ..) => self.news(cmd, evt, data),
            _ => vec![],
        }
    }
    /// The first thing after the greeting, and after new tokens.
    fn enter(&mut self, now: i64) -> Vec<Do> {
        let args = match &self.goal {
            Goal::Ask(p, stream) => {
                let scopes: Vec<&str> = SCOPES.into_iter().chain(STREAM.into_iter().filter(|_| *stream)).collect();
                let args = json!({"client_id": self.client, "scopes": scopes, "code_challenge": p.challenge, "code_challenge_method": "S256"});
                self.stage = Stage::Asking;
                return vec![Do::Tell(Heard::Status(Status::Asking)), self.cmd("AUTHORIZE", None, args)];
            }
            Goal::Enter(t) if t.due(now) && !self.renewed => {
                self.stage = Stage::Swapping;
                return vec![Do::Swap(t.renewal())];
            }
            Goal::Enter(t) => json!({"access_token": t.access}),
        };
        self.stage = Stage::Entering;
        vec![self.cmd("AUTHENTICATE", None, args)]
    }
    /// The answer to `Do::Swap`.
    pub fn swapped(&mut self, r: Result<Tokens, NoGrant>, now: i64) -> Vec<Do> {
        let asked = matches!(self.goal, Goal::Ask(..));
        match r {
            Ok(t) => {
                (self.goal, self.renewed) = (Goal::Enter(t), true);
                self.enter(now)
            }
            // The code is good only once, so there is nothing to try again.
            Err(NoGrant::Later) if asked => Talk::stop(Why::Net),
            Err(NoGrant::Later) => Talk::again(Why::Net),
            Err(NoGrant::Setup) => Talk::stop(Why::Setup),
            Err(NoGrant::Refused) => Talk::stop(if asked { Why::Setup } else { Why::Ended }),
        }
    }
    /// It does not know the application. But it did when it let us in, so then it has only just started and is not online yet.
    fn stranger(&self) -> Vec<Do> {
        match self.goal {
            Goal::Ask(..) => Talk::stop(Why::Client),
            Goal::Enter(_) => Talk::again(Why::Unready),
        }
    }
    fn error(&mut self, cmd: &str, code: i64) -> Vec<Do> {
        match (self.stage, cmd) {
            (_, "AUTHORIZE") => Talk::stop(if code == 4007 { Why::Client } else { Why::Denied }),
            (Stage::Entering, "AUTHENTICATE") => match &self.goal {
                _ if code == 4007 => self.stranger(),
                // Nothing is wrong with the permission. Just started, Discord cannot look it up yet.
                _ if !matches!(code, 4006 | 4009) => Talk::again(Why::Unready),
                // It may have ended early. New ones are asked for once.
                Goal::Enter(t) if !self.renewed => {
                    self.stage = Stage::Swapping;
                    vec![Do::Swap(t.renewal())]
                }
                _ => Talk::stop(Why::Ended),
            },
            (Stage::In, "SUBSCRIBE" | "GET_SELECTED_VOICE_CHANNEL") if code == 4006 => Talk::stop(Why::Scope),
            (Stage::In, "SET_VOICE_SETTINGS") => vec![Do::Tell(Heard::Refused)],
            (Stage::In, "SELECT_VOICE_CHANNEL") => vec![Do::Tell(Heard::NoEntry)],
            (Stage::In, "TOGGLE_SCREENSHARE") => vec![Do::Tell(Heard::NoStream)],
            // Without a name it is still a channel.
            (Stage::In, "GET_CHANNEL") => {
                if let Some(p) = &mut self.place {
                    p.people.get_or_insert_default();
                }
                self.tell()
            }
            (Stage::Greeting, _) => Talk::again(Why::Odd),
            _ => vec![],
        }
    }
    fn news(&mut self, cmd: &str, evt: &str, data: &Value) -> Vec<Do> {
        match (cmd, evt) {
            ("DISPATCH", "VOICE_CHANNEL_SELECT") => match id_in(data, "channel_id") {
                Some(c) => self.go(c, true),
                None => self.leave(),
            },
            ("GET_SELECTED_VOICE_CHANNEL", _) => match id_in(data, "id") {
                Some(c) => {
                    let mut all = self.go(c, false);
                    all.extend(self.listed(data));
                    all
                }
                // If one has come in the meantime, that was after this answer.
                None => self.watch_on(),
            },
            // The event says so as well, but which of the two comes first is not written anywhere.
            ("SELECT_VOICE_CHANNEL", _) if data.is_null() => self.leave(),
            ("SELECT_VOICE_CHANNEL", _) => id_in(data, "id").map(|c| self.go(c, true)).unwrap_or_default(),
            ("GET_CHANNEL", _) => self.listed(data),
            ("GET_CHANNELS", _) => {
                /// The kind of channel that is for talking.
                const VOICE: i64 = 2;
                let all = data.get("channels").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
                let voice = all.iter().filter(|c| c.get("type").and_then(Value::as_i64) == Some(VOICE));
                vec![Do::Tell(Heard::Doors(voice.filter_map(|c| Door::new(id_in(c, "id")?, text(c, "name")?)).take(LISTED * 2).collect()))]
            }
            ("GET_GUILD", _) => {
                if let (Some(id), Some(name)) = (id_in(data, "id"), text(data, "name")) {
                    if self.servers.len() >= SERVERS {
                        self.servers.clear();
                    }
                    self.servers.insert(id.into(), clean(name));
                }
                self.tell()
            }
            ("GET_VOICE_SETTINGS" | "SET_VOICE_SETTINGS", _) | ("DISPATCH", "VOICE_SETTINGS_UPDATE") => {
                let flag = |k: &str| data.get(k).and_then(Value::as_bool);
                if let Some(m) = flag("mute") {
                    self.muted = m;
                }
                if let Some(d) = flag("deaf") {
                    self.deaf = d;
                }
                // The example of the event in the documents lacks both.
                if cmd == "DISPATCH" && flag("mute").is_none() {
                    return vec![self.cmd("GET_VOICE_SETTINGS", None, json!({}))];
                }
                self.tell()
            }
            ("DISPATCH", "SCREENSHARE_STATE_UPDATE") => {
                if let Some(on) = data.get("active").and_then(Value::as_bool).filter(|_| self.stream != Stream::Closed) {
                    self.stream = if on { Stream::On } else { Stream::Off };
                }
                self.tell()
            }
            ("DISPATCH", e) if VOICE.contains(&e) => self.moved(e, data),
            ("DISPATCH", e) if SPEAKING.contains(&e) => {
                if let (Some(p), Some(id)) = (&mut self.place, id_in(data, "user_id")) {
                    p.speaks(id, e == SPEAKING[0], self.me.as_deref());
                }
                self.tell()
            }
            _ => vec![],
        }
    }
    /// The other way round than it is, as the buttons in Discord do: whoever wants to be heard while deaf wants to hear as well.
    pub fn switch(&mut self, s: Switch) -> Vec<Do> {
        let person = match &s {
            Switch::Volume(w, _) | Switch::Hush(w, _) => Some(w.0.clone()),
            _ => None,
        };
        if self.stage != Stage::In {
            return vec![];
        }
        let args = match s {
            Switch::Mic if self.deaf => json!({"mute": false, "deaf": false}),
            Switch::Mic => json!({"mute": !self.muted}),
            Switch::Ears => json!({"deaf": !self.deaf}),
            // The click is the user's word for leaving the other one, which Discord wants.
            Switch::Join(d) if self.place.as_ref().is_none_or(|p| p.id != d.id) => return vec![self.cmd("SELECT_VOICE_CHANNEL", None, json!({"channel_id": d.id, "force": true}))],
            Switch::Join(_) => return vec![],
            Switch::Stream if self.place.is_none() || self.stream == Stream::Closed => return vec![],
            // Without the number of a program Discord asks which screen or window it shall be.
            Switch::Stream => return vec![self.cmd("TOGGLE_SCREENSHARE", None, json!({}))],
            Switch::Leave if self.place.is_none() => return vec![],
            Switch::Leave => return vec![self.cmd("SELECT_VOICE_CHANNEL", None, json!({"channel_id": null}))],
            Switch::Volume(..) | Switch::Hush(..) => {
                let all = self.place.iter_mut().flat_map(|p| p.people.iter_mut().flatten());
                let Some(p) = all.into_iter().find(|p| Some(&p.id) == person.as_ref()) else { return vec![] };
                match s {
                    // Whoever turns somebody up wants to hear them.
                    Switch::Volume(_, v) => p.want = Hearing { volume: thousandths(to_rpc(v)), hushed: false },
                    Switch::Hush(_, on) => p.want.hushed = on,
                    _ => {}
                }
                let mut all = self.tell();
                all.extend(self.turn());
                return all;
            }
        };
        vec![self.cmd("SET_VOICE_SETTINGS", None, args)]
    }
    /// Asks for the next change of how we hear somebody, unless one is on its way.
    fn turn(&mut self) -> Option<Do> {
        if self.asked.is_some() {
            return None;
        }
        let p = self.place.iter().flat_map(|p| p.people.iter().flatten()).find(|p| p.is != p.want)?;
        let (id, is, sent) = (p.id.clone(), p.is, p.want);
        let mut args = json!({"user_id": id});
        if is.volume != sent.volume {
            // What we want is always whole.
            args["volume"] = (sent.volume / PART as u32).into();
        }
        if is.hushed != sent.hushed {
            args["mute"] = sent.hushed.into();
        }
        let say = self.cmd("SET_USER_VOICE_SETTINGS", None, args);
        self.asked = Some(Asked { nonce: self.nonce, id, sent });
        Some(say)
    }
    /// The answer to that; none if it was refused.
    fn turned(&mut self, nonce: Option<u32>, data: Option<&Value>) -> Vec<Do> {
        let Some(a) = self.asked.take_if(|a| Some(a.nonce) == nonce) else { return vec![] };
        let mut all = vec![];
        if let Some(p) = self.place.iter_mut().flat_map(|p| p.people.iter_mut().flatten()).find(|p| p.id == a.id) {
            match data {
                Some(v) => {
                    p.is = a.sent;
                    if p.want == a.sent {
                        // It shows what Discord made of it.
                        p.is = a.sent.read(v);
                        p.want = p.is;
                    }
                }
                None => p.want = p.is,
            }
        }
        if data.is_none() {
            all.push(Do::Tell(Heard::Refused));
        }
        all.extend(self.tell());
        all.extend(self.turn());
        all
    }
    fn follow(&mut self, on: bool, channel: &str) -> Vec<Do> {
        let mut all: Vec<Do> = VOICE.map(|e| self.cmd(if on { "SUBSCRIBE" } else { "UNSUBSCRIBE" }, Some(e), json!({"channel_id": channel}))).into();
        if self.people {
            all.extend(self.voices(on, channel));
        }
        all
    }
    fn voices(&mut self, on: bool, channel: &str) -> [Do; 2] {
        let all = SPEAKING.map(|e| self.cmd(if on { "SUBSCRIBE" } else { "UNSUBSCRIBE" }, Some(e), json!({"channel_id": channel})));
        self.extra = [self.nonce - 1, self.nonce];
        all
    }
    /// Whether the people are to be shown.
    pub fn show_people(&mut self, on: bool) -> Vec<Do> {
        if self.people == on {
            return vec![];
        }
        self.people = on;
        let Some(channel) = self.place.as_ref().map(|p| p.id.clone()) else { return vec![] };
        let mut all: Vec<Do> = self.voices(on, &channel).into();
        for p in self.place.iter_mut().flat_map(|p| p.people.iter_mut().flatten()) {
            p.speaks = false;
        }
        all.extend(self.tell());
        all
    }
    /// Which channels one can go to.
    pub fn watch(&mut self, doors: Vec<Door>) -> Vec<Do> {
        if self.watch.doors == doors {
            return vec![];
        }
        let was = self.watch.on;
        let mut all = self.watch_off();
        self.watch.doors = doors;
        if was || self.stage == Stage::In && self.place.is_none() {
            all.extend(self.watch_on());
        }
        all
    }
    fn watch_on(&mut self) -> Vec<Do> {
        if self.watch.on || self.place.is_some() || self.watch.doors.is_empty() {
            return vec![];
        }
        self.watch.on = true;
        let mut all = self.watching(true);
        all.extend(self.look());
        all
    }
    fn watch_off(&mut self) -> Vec<Do> {
        if !std::mem::take(&mut self.watch.on) {
            return vec![];
        }
        self.watch.again = false;
        self.watching(false)
    }
    fn watching(&mut self, on: bool) -> Vec<Do> {
        self.watch.quiet.clear();
        let ids: Vec<String> = self.watch.doors.iter().map(|d| d.id.clone()).collect();
        let mut all = vec![];
        for id in ids {
            for e in [VOICE[0], VOICE[2]] {
                all.push(self.cmd(if on { "SUBSCRIBE" } else { "UNSUBSCRIBE" }, Some(e), json!({"channel_id": id})));
                self.watch.quiet.push(self.nonce);
            }
        }
        all
    }
    /// Asks who is there, once more when all have answered if it was asked already.
    fn look(&mut self) -> Vec<Do> {
        if !self.watch.looks.is_empty() {
            self.watch.again = true;
            return vec![];
        }
        self.watch.again = false;
        let doors = self.watch.doors.clone();
        let ask = |d: Door| {
            let say = self.cmd("GET_CHANNEL", None, json!({"channel_id": d.id}));
            self.watch.looks.push((self.nonce, d));
            say
        };
        doors.into_iter().map(ask).collect()
    }
    fn looked(&mut self, door: Door, data: Option<&Value>) -> Vec<Do> {
        let states = data.and_then(|d| d.get("voice_states")).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        let names: Vec<String> = states.iter().filter_map(|s| person(s).map(|p| p.1)).take(PEOPLE).collect();
        let mut inside: Vec<_> = self.watch.inside.iter().filter(|(d, _)| !d.is(&door) && self.watch.doors.iter().any(|x| x.is(d))).cloned().collect();
        if !names.is_empty() && self.watch.doors.iter().any(|d| d.is(&door)) {
            inside.push((door, names));
        }
        let mut all = vec![];
        if inside.len() != self.watch.inside.len() || inside.iter().any(|x| !self.watch.inside.contains(x)) {
            self.watch.inside.clone_from(&inside);
            all.push(Do::Tell(Heard::Inside(inside)));
        }
        if self.watch.looks.is_empty() && self.watch.again && self.watch.on {
            all.extend(self.look());
        }
        all
    }
    fn go(&mut self, channel: &str, fresh: bool) -> Vec<Do> {
        if self.place.as_ref().is_some_and(|p| p.id == channel) {
            return vec![];
        }
        self.asked = None;
        // The old one stays on show until the new one is known.
        let mut all = self.place.take().map(|p| self.follow(false, &p.id)).unwrap_or_default();
        all.extend(self.watch_off());
        self.place = Some(Place { id: channel.into(), fresh, ..Default::default() });
        // First listen, then look, so that nobody is missed in between.
        all.extend(self.follow(true, channel));
        all.push(self.cmd("GET_CHANNEL", None, json!({"channel_id": channel})));
        all
    }
    fn leave(&mut self) -> Vec<Do> {
        self.asked = None;
        let Some(p) = self.place.take() else { return vec![] };
        // Nobody can share anything without a channel.
        if self.stream == Stream::On {
            self.stream = Stream::Off;
        }
        let mut all = self.follow(false, &p.id);
        all.extend(self.tell());
        all.extend(self.watch_on());
        all
    }
    /// Who and what is in the channel.
    fn listed(&mut self, data: &Value) -> Vec<Do> {
        let Some(p) = self.place.as_mut().filter(|p| id_in(data, "id") == Some(&p.id)) else { return vec![] };
        let states = data.get("voice_states").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        p.people = Some(vec![]);
        self.asked = None;
        for s in states {
            if let Some((id, name)) = person(s) {
                p.add(id, name, off(s));
                p.heard(id, s);
            }
        }
        p.name = text(data, "name").map(clean).unwrap_or_default();
        p.server = id_in(data, "guild_id").map(str::to_owned);
        if let Some(s) = states.iter().find(|s| person(s).is_some_and(|x| Some(x.0) == self.me.as_deref())) {
            p.silenced = silenced(s);
        }
        let mut all = vec![];
        if std::mem::take(&mut p.fresh) {
            all.push(Do::Tell(Heard::Moved { name: String::new(), came: true, own: true }));
        }
        let ask = p.server.clone().filter(|s| !self.servers.contains_key(s));
        let doors = p.server.clone().filter(|s| self.doors_of.as_ref() != Some(s));
        all.extend(ask.map(|s| self.cmd("GET_GUILD", None, json!({"guild_id": s}))));
        if let Some(s) = doors {
            all.push(self.cmd("GET_CHANNELS", None, json!({"guild_id": s})));
            self.doors_of = Some(s);
        }
        all.extend(self.tell());
        all
    }
    fn moved(&mut self, evt: &str, data: &Value) -> Vec<Do> {
        let Some((id, name)) = person(data) else { return vec![] };
        let own = Some(id) == self.me.as_deref();
        if self.place.is_none() && self.watch.on {
            return self.look();
        }
        let Some(p) = &mut self.place else { return vec![] };
        if own {
            p.silenced = evt != VOICE[2] && silenced(data);
        }
        let news = match evt {
            "VOICE_STATE_CREATE" => p.add(id, name.clone(), off(data)),
            "VOICE_STATE_DELETE" => p.remove(id),
            // Somebody we did not hear coming.
            _ => {
                p.add(id, name.clone(), off(data));
                false
            }
        };
        p.heard(id, data);
        let mut all = vec![];
        if news && !own {
            all.push(Do::Tell(Heard::Moved { name, came: evt == VOICE[0], own: false }));
        }
        all.extend(self.tell());
        all
    }
    /// Says where we are if that is something new.
    fn tell(&mut self) -> Vec<Do> {
        let me = self.me.as_deref();
        if let Some(p) = &mut self.place {
            p.seat(me);
        }
        let face = |p: &Place, s: &String| {
            let x = p.people.iter().flatten().find(|x| x.id == *s)?;
            let own = Some(s.as_str()) == me;
            // Of ourselves the settings know it first.
            let off = match x.off {
                _ if own && self.deaf => Off::Ears,
                Off::Ears if !own || p.silenced => Off::Ears,
                _ if own => {
                    if self.muted || p.silenced {
                        Off::Mic
                    } else {
                        Off::Nothing
                    }
                }
                off => off,
            };
            Some(Face {
                name: if own { "Sen".into() } else { x.name.clone() },
                speaks: x.speaks && off == Off::Nothing,
                off,
                link: Link::person(s).filter(|_| !own),
                who: (!own).then(|| Who(s.clone())),
                volume: from_rpc(x.want.volume as f64 / PART),
                hushed: x.want.hushed && !own,
            })
        };
        let faces = |p: &Place| if self.people { p.seats.iter().filter_map(|s| face(p, s)).collect() } else { vec![] };
        let room = self.place.as_ref().filter(|p| p.people.is_some()).map(|p| Room {
            door: Door::new(&p.id, &p.name),
            server: p.server.as_ref().and_then(|s| self.servers.get(s)).cloned(),
            channel: if !p.name.is_empty() {
                p.name.clone()
            } else if p.server.is_some() {
                "Ses kanalı".into()
            } else {
                "Görüşme".into()
            },
            muted: self.muted || self.deaf || p.silenced,
            deaf: self.deaf,
            silenced: p.silenced,
            stream: self.stream,
            people: faces(p),
            link: Link::channel(p.server.as_deref(), &p.id),
            rest: if self.people {
                p.people.iter().flatten().filter(|x| !p.seats.contains(&x.id)).take(LISTED).filter_map(|x| face(p, &x.id)).map(|f| Face { speaks: false, ..f }).collect()
            } else {
                vec![]
            },
            more: if self.people { p.people.as_ref().map_or(0, Vec::len) - p.seats.len() } else { 0 },
        });
        if room == self.told {
            return vec![];
        }
        self.told.clone_from(&room);
        vec![Do::Tell(Heard::Room(room))]
    }
}
fn person(v: &Value) -> Option<(&str, String)> {
    let user = v.get("user")?;
    let name = [text(v, "nick"), text(user, "global_name"), text(user, "username")].into_iter().flatten().map(clean).find(|n| !n.is_empty());
    Some((id_in(user, "id")?, name.unwrap_or_else(|| "Biri".into())))
}
/// By themselves or by the server.
fn off(v: &Value) -> Off {
    let is = |k: &str| v.get("voice_state").and_then(|s| s.get(k)).and_then(Value::as_bool) == Some(true);
    if is("self_deaf") || is("deaf") {
        Off::Ears
    } else if is("self_mute") || is("mute") || is("suppress") {
        Off::Mic
    } else {
        Off::Nothing
    }
}
/// By the server. What we did ourselves the settings say.
fn silenced(v: &Value) -> bool {
    let is = |k: &str| v.get("voice_state").and_then(|s| s.get(k)).and_then(Value::as_bool) == Some(true);
    ["mute", "deaf", "suppress"].into_iter().any(is)
}

// What the island says for a moment.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Came,
    Left,
    Own,
}
/// Names are hardly ever longer.
const NAMED: usize = 20;
/// Any number of people who did the same: the first two by name, the others counted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub what: Move,
    first: String,
    second: Option<String>,
    more: u32,
}
impl Note {
    fn add(&mut self, name: &str) {
        if name == self.first || self.second.as_deref() == Some(name) {
            return;
        }
        match self.second {
            None => self.second = Some(name.into()),
            Some(_) => self.more = self.more.saturating_add(1),
        }
    }
    pub fn text(&self) -> String {
        let verb = if self.what == Move::Left { "ayrıldı" } else { "katıldı" };
        match &self.second {
            _ if self.what == Move::Own => "Kanala katıldın".into(),
            None => format!("{} {verb}", short(&self.first, NAMED)),
            // Two only if both are short; the island has no room for more.
            Some(s) if self.more == 0 && self.first.chars().count() + s.chars().count() <= NAMED => format!("{} ve {s} {verb}", self.first),
            Some(_) => format!("{} ve {} kişi {verb}", short(&self.first, NAMED), self.more.saturating_add(1)),
        }
    }
}
/// One is shown, and at most one of each kind waits, however many come.
#[derive(Clone, Debug, Default)]
pub struct Notes {
    shown: Option<(Note, Instant, Instant)>,
    waiting: Vec<Note>,
}
/// While others keep coming it stays on, but no longer than so many times its time.
const HOLD: u32 = 3;
impl Notes {
    pub fn push(&mut self, what: Move, name: &str, now: Instant, time: Duration) {
        self.tick(now, time);
        if let Some((n, since, until)) = &mut self.shown {
            if n.what == what {
                n.add(name);
                *until = (now + time).min(*since + time * HOLD);
                return;
            }
        }
        match self.waiting.iter_mut().find(|n| n.what == what) {
            Some(n) => n.add(name),
            None => self.waiting.push(Note { what, first: name.into(), second: None, more: 0 }),
        }
        self.tick(now, time);
    }
    /// Goes on to the next if it is time; `true` if something changed.
    pub fn tick(&mut self, now: Instant, time: Duration) -> bool {
        let over = self.shown.as_ref().is_some_and(|s| s.2 <= now);
        if over {
            self.shown = None;
        }
        if self.shown.is_none() && !self.waiting.is_empty() {
            self.shown = Some((self.waiting.remove(0), now, now + time));
            return true;
        }
        over
    }
    pub fn shown(&self) -> Option<&Note> {
        self.shown.as_ref().map(|s| &s.0)
    }
    pub fn until(&self) -> Option<Instant> {
        self.shown.as_ref().map(|s| s.2)
    }
    pub fn clear(&mut self) {
        *self = Notes::default();
    }
}

/// The logo that comes up in the island as it is pulled up, or goes under in it. Discord goes along.
#[derive(Clone, Copy, Debug)]
pub struct Logo {
    way: Sky,
    /// How much it covers what else the island says.
    pub seen: f32,
    stays: bool,
}
impl Logo {
    /// Taken hold of to go `up` or down, perhaps while the `old` one is still to be seen.
    pub fn new(up: bool, old: Option<Logo>) -> Logo {
        Logo { way: Sky::new(!up, None).after(old.map(|o| o.way)), seen: old.map_or(0.0, |o| o.seen), stays: true }
    }
    /// 0 is below the island, 1 in the middle of it.
    pub fn up(&self) -> f32 {
        self.way.up
    }
    /// Pulled up by `dy`: whether Discord is to come now, or to go.
    pub fn pull(&mut self, dy: f32) -> Option<bool> {
        self.way.pull(dy).then_some(self.way.on)
    }
    pub fn rest(&mut self) {
        self.way.rest();
    }
    /// It has been seen for long enough. `false`: it is on its way out already.
    pub fn leave(&mut self) -> bool {
        std::mem::replace(&mut self.stays, false)
    }
    pub fn there(&self) -> bool {
        self.way.there() && self.seen == self.stays as u8 as f32
    }
    pub fn jump(&mut self) {
        self.way.jump();
        self.seen = self.stays as u8 as f32;
    }
    /// `dt` seconds later.
    pub fn step(&mut self, dt: f32) {
        self.way.step(dt * 1.5);
        let by = dt.clamp(0.0, 0.1) / 0.22;
        self.seen += (self.stays as u8 as f32 - self.seen).clamp(-by, by);
    }
}
/// Is that the window of Discord itself? A call or a stream that was popped out is called by its channel.
pub fn whole(title: &str) -> bool {
    title.trim_end().ends_with("Discord")
}
/// Which of its windows that is about. `windows` are front to back, each with whether it is minimised; `away` as with `tasks::click`.
pub fn window(windows: &[(isize, bool)], away: &[isize], up: bool) -> Option<isize> {
    if !up {
        return windows.iter().find(|w| !w.1).map(|w| w.0);
    }
    away.iter().rev().find(|a| windows.contains(&(**a, true))).copied().or(windows.first().map(|w| w.0))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_logo_comes_and_goes() {
        let go = |l: &mut Logo| (0..400).for_each(|_| l.step(0.016));
        let mut l = Logo::new(true, None);
        assert_eq!((l.up(), l.seen, l.pull(20.0), l.pull(20.0), l.pull(20.0)), (0.0, 0.0, None, Some(true), None));
        l.rest();
        go(&mut l);
        assert!(l.there() && (l.up(), l.seen) == (1.0, 1.0) && l.leave() && !l.leave() && !l.there());
        go(&mut l);
        assert!(l.there() && l.seen == 0.0);
        // Not far enough: it goes back.
        let mut l = Logo::new(false, None);
        assert_eq!((l.up(), l.pull(-20.0)), (1.0, None));
        l.rest();
        go(&mut l);
        assert_eq!(l.up(), 1.0);
        assert_eq!(Logo::new(false, None).pull(-40.0), Some(false));
        // Back beyond where it began is not the same as further.
        let mut l = Logo::new(true, None);
        assert_eq!((l.pull(5.0), l.pull(-60.0)), (None, None));
    }
    #[test]
    fn one_window_of_discord_comes_or_goes() {
        let two = [(1, false), (2, true), (3, false)];
        assert_eq!([window(&two, &[2], false), window(&two, &[2], true), window(&two, &[1], true)], [Some(1), Some(2), Some(1)]);
        assert!(whole("#genel | Sunucu - Discord") && whole("Discord") && !whole("Genel") && !whole(""));
        assert_eq!([window(&[(2, true)], &[], false), window(&[], &[2], true)], [None, None]);
    }
    use super::*;
    const APP: &str = "192741864418312192";
    const ME: &str = "53908232506183680";
    const SERVER: &str = "199737254929760256";
    const ROOM: &str = "199737254929760257";
    const NOW: i64 = 1_800_000_000;

    fn tokens(renew: i64) -> Tokens {
        Tokens { client: APP.into(), access: "acc-1".into(), refresh: "ref-1".into(), renew, stream: false }
    }
    fn proof() -> Proof {
        Proof { verifier: "v".repeat(43), challenge: "c".repeat(43) }
    }
    /// In words: what is said, told and done.
    fn read(all: Vec<Do>) -> Vec<String> {
        let line = |d| match d {
            Do::Say(b) => {
                let mut f = Frames::default();
                f.push(&b);
                let (op, body) = f.take().unwrap().unwrap();
                let v: Value = serde_json::from_slice(&body).unwrap();
                match text(&v, "cmd") {
                    Some(c) => {
                        format!("{c} {} {}", text(&v, "evt").unwrap_or("-"), text(&v["args"], "channel_id").or(text(&v["args"], "guild_id")).or(text(&v["args"], "access_token")).unwrap_or("-"))
                    }
                    None => format!("{op:?} {v}"),
                }
            }
            Do::Swap(b) => format!("swap {b}"),
            Do::Tell(h) => format!("{h:?}"),
            Do::HangUp(t) => format!("hang up {t:?}"),
        };
        all.into_iter().map(line).collect()
    }
    fn say(t: &mut Talk, v: Value) -> Vec<String> {
        read(t.hear(Op::Frame, v.to_string().as_bytes(), NOW))
    }
    fn event(t: &mut Talk, evt: &str, data: Value) -> Vec<String> {
        say(t, json!({"cmd": "DISPATCH", "evt": evt, "data": data}))
    }
    fn answer(t: &mut Talk, cmd: &str, data: Value) -> Vec<String> {
        say(t, json!({"cmd": cmd, "data": data, "nonce": "1"}))
    }
    fn error(t: &mut Talk, cmd: &str, code: i64) -> Vec<String> {
        say(t, json!({"cmd": cmd, "evt": "ERROR", "data": {"code": code, "message": "secret words"}, "nonce": "1"}))
    }
    fn greet(t: &mut Talk) -> Vec<String> {
        event(t, "READY", json!({"v": 1, "user": {"id": ME, "username": "Mason"}}))
    }
    fn inside() -> Talk {
        let (mut t, _) = Talk::new(APP, Goal::Enter(tokens(NOW + 100)));
        assert_eq!(greet(&mut t), ["AUTHENTICATE - acc-1"]);
        let first = answer(&mut t, "AUTHENTICATE", json!({"user": {"id": ME}}));
        assert_eq!(first, ["Status(Linked)", "SUBSCRIBE VOICE_CHANNEL_SELECT -", "SUBSCRIBE VOICE_SETTINGS_UPDATE -", "GET_VOICE_SETTINGS - -", "GET_SELECTED_VOICE_CHANNEL - -"]);
        t
    }
    fn who(id: u64, nick: &str) -> Value {
        json!({"voice_state": {"mute": false, "self_mute": false}, "user": {"id": (190_320_984_123_768_000 + id).to_string(), "username": "user"}, "nick": nick})
    }
    fn channel(people: Vec<Value>) -> Value {
        json!({"id": ROOM, "guild_id": SERVER, "name": "Genel", "type": 2, "voice_states": people})
    }
    /// In the channel, with one other.
    fn talking() -> Talk {
        let mut t = inside();
        event(&mut t, "VOICE_CHANNEL_SELECT", json!({"channel_id": ROOM, "guild_id": SERVER}));
        answer(&mut t, "GET_CHANNEL", channel(vec![who(1, "Ali")]));
        answer(&mut t, "GET_GUILD", json!({"id": SERVER, "name": "Sunucu"}));
        t
    }

    #[test]
    fn frames_are_as_in_the_documents() {
        let (_, hello) = Talk::new("123456789012345678", Goal::Enter(tokens(0)));
        assert_eq!(hello[..8], [0, 0, 0, 0, hello.len() as u8 - 8, 0, 0, 0]);
        let v: Value = serde_json::from_slice(&hello[8..]).unwrap();
        assert_eq!(v, json!({"v": 1, "client_id": "123456789012345678"}));
    }
    #[test]
    fn frames_come_in_any_pieces() {
        let long = vec![b'x'; 70_000];
        let all = [frame(Op::Frame, b"{}"), frame(Op::Ping, b""), frame(Op::Frame, &long)].concat();
        for piece in [1, 7, 8, 9, 4096, all.len()] {
            let (mut f, mut out) = (Frames::default(), vec![]);
            for p in all.chunks(piece) {
                f.push(p);
                while let Some(x) = f.take().unwrap() {
                    out.push(x);
                }
            }
            assert_eq!(out, [(Op::Frame, b"{}".to_vec()), (Op::Ping, vec![]), (Op::Frame, long.clone())], "{piece}");
        }
    }
    #[test]
    fn frames_that_are_none_end_it() {
        for bad in [[5u32, 0], [u32::MAX, 0], [1, LONGEST as u32 + 1], [1, u32::MAX]] {
            let mut f = Frames::default();
            f.push(&bad.map(u32::to_le_bytes).concat());
            assert!(f.take().is_err(), "{bad:?}");
        }
        let mut f = Frames::default();
        f.push(&frame(Op::Frame, b"12345")[..12]);
        assert_eq!(f.take(), Ok(None));
    }
    #[test]
    fn asks_once_and_enters_with_what_it_gets() {
        let (mut t, _) = Talk::new(APP, Goal::Ask(proof(), false));
        assert!(t.waits() && t.tokens().is_none());
        assert_eq!(greet(&mut t), ["Status(Asking)", "AUTHORIZE - -"]);
        assert!(!t.waits(), "people take their time");
        let swap = answer(&mut t, "AUTHORIZE", json!({"code": "a/b"}));
        assert_eq!(swap, [format!("swap grant_type=authorization_code&code=a%2Fb&redirect_uri=http%3A%2F%2F127.0.0.1&code_verifier={}&client_id={APP}", "v".repeat(43))]);
        assert_eq!(read(t.swapped(Ok(tokens(NOW + 9)), NOW)), ["AUTHENTICATE - acc-1"]);
        assert!(t.tokens().is_some() && t.waits());
    }
    #[test]
    fn asks_for_no_more_than_voice() {
        let (mut t, _) = Talk::new(APP, Goal::Ask(proof(), false));
        let all = t.hear(Op::Frame, json!({"cmd": "DISPATCH", "evt": "READY", "data": {}}).to_string().as_bytes(), NOW);
        let Some(Do::Say(b)) = all.last() else { panic!() };
        let v: Value = serde_json::from_slice(&b[8..]).unwrap();
        assert_eq!(v["args"], json!({"client_id": APP, "scopes": ["rpc", "rpc.voice.read", "rpc.voice.write"], "code_challenge": "c".repeat(43), "code_challenge_method": "S256"}));
    }
    #[test]
    fn a_refusal_is_the_end_of_it() {
        for (code, why) in [(4007, "Client"), (5000, "Denied"), (4006, "Denied")] {
            let (mut t, _) = Talk::new(APP, Goal::Ask(proof(), false));
            greet(&mut t);
            assert_eq!(error(&mut t, "AUTHORIZE", code), [format!("Status(Trouble({why}))"), "hang up Stop".into()]);
        }
        for (e, why) in [(NoGrant::Later, "Net"), (NoGrant::Setup, "Setup"), (NoGrant::Refused, "Setup")] {
            let (mut t, _) = Talk::new(APP, Goal::Ask(proof(), false));
            greet(&mut t);
            answer(&mut t, "AUTHORIZE", json!({"code": "x"}));
            assert_eq!(read(t.swapped(Err(e), NOW)), [format!("Status(Trouble({why}))"), "hang up Stop".into()]);
        }
    }
    #[test]
    fn old_tokens_are_renewed_before_and_refused_ones_once() {
        let renew = format!("swap grant_type=refresh_token&refresh_token=ref-1&client_id={APP}");
        let (mut t, _) = Talk::new(APP, Goal::Enter(tokens(NOW)));
        assert_eq!(greet(&mut t), [renew.as_str()]);
        // Even if the new ones were due at once.
        assert_eq!(read(t.swapped(Ok(tokens(NOW)), NOW)), ["AUTHENTICATE - acc-1"]);
        assert_eq!(error(&mut t, "AUTHENTICATE", 4009), ["Status(Trouble(Ended))", "hang up Stop"]);
        let (mut t, _) = Talk::new(APP, Goal::Enter(tokens(NOW + 5)));
        greet(&mut t);
        assert_eq!(error(&mut t, "AUTHENTICATE", 4009), [renew]);
        assert_eq!(read(t.swapped(Err(NoGrant::Later), NOW)), ["Status(Trouble(Net))", "hang up Again"]);
        let (mut t, _) = Talk::new(APP, Goal::Enter(tokens(NOW)));
        greet(&mut t);
        assert_eq!(read(t.swapped(Err(NoGrant::Refused), NOW)), ["Status(Trouble(Ended))", "hang up Stop"]);
    }
    #[test]
    fn a_discord_that_has_just_started_is_asked_again() {
        for code in [1000, 4007, 5000] {
            let (mut t, _) = Talk::new(APP, Goal::Enter(tokens(NOW + 5)));
            greet(&mut t);
            assert_eq!(error(&mut t, "AUTHENTICATE", code), ["Status(Trouble(Unready))", "hang up Again"], "{code}");
        }
        // But whoever types a wrong number hears of it.
        let (mut t, _) = Talk::new(APP, Goal::Ask(proof(), false));
        assert_eq!(read(t.hear(Op::Close, br#"{"code": 4000}"#, NOW)), ["Status(Trouble(Client))", "hang up Stop"]);
    }
    #[test]
    fn answers_with_tokens_are_read() {
        let good = r#"{"access_token": "A", "token_type": "Bearer", "expires_in": 604800, "refresh_token": "R", "scope": "rpc"}"#;
        let t = granted(APP, 200, good, NOW).ok().unwrap();
        // A day before the seven are over.
        assert!(!t.due(NOW + 518_399) && t.due(NOW + 518_400) && t.left(NOW) == Duration::from_secs(518_400) && t.left(i64::MAX).is_zero());
        assert!(Tokens::read(&t.write()) == Some(t));
        for bad in ["", "[]", r#"{"access_token": "A"}"#, r#"{"access_token": 5, "refresh_token": "R", "expires_in": 9}"#, r#"{"access_token": "a\nb", "refresh_token": "R", "expires_in": 9}"#] {
            assert!(granted(APP, 200, bad, NOW).err() == Some(NoGrant::Later) && Tokens::read(bad.as_bytes()).is_none(), "{bad}");
        }
        for (code, body, e) in [
            (400, r#"{"error": "invalid_grant"}"#, NoGrant::Refused),
            (401, r#"{"error": "invalid_client"}"#, NoGrant::Setup),
            (400, r#"{"error": "invalid_request"}"#, NoGrant::Setup),
            (429, "{}", NoGrant::Later),
            (503, "<html>", NoGrant::Later),
            (400, "x", NoGrant::Later),
            (403, "<html>", NoGrant::Later),
        ] {
            assert!(granted(APP, code, body, NOW).err() == Some(e), "{code} {body}");
        }
        assert!(granted(APP, 200, &good.replace("604800", "-5"), i64::MAX).is_ok());
    }
    #[test]
    fn the_proof_is_as_in_the_standard() {
        // RFC 7636, appendix A.
        assert_eq!(base64url(&[3, 236, 255, 224, 193]), "A-z_4ME");
        assert_eq!((base64url(&[]), base64url(&[0; 32]).len()), (String::new(), 43));
    }
    #[test]
    fn comes_into_a_channel_and_leaves() {
        let mut t = inside();
        assert_eq!(answer(&mut t, "GET_SELECTED_VOICE_CHANNEL", Value::Null), [""; 0]);
        let come = event(&mut t, "VOICE_CHANNEL_SELECT", json!({"channel_id": ROOM, "guild_id": SERVER}));
        assert_eq!(come, VOICE.map(|e| format!("SUBSCRIBE {e} {ROOM}")).into_iter().chain([format!("GET_CHANNEL - {ROOM}")]).collect::<Vec<_>>());
        // Those who are there already are no news, whichever way we hear of them.
        assert_eq!(event(&mut t, "VOICE_STATE_CREATE", who(1, "Ali")), [""; 0]);
        let list = answer(&mut t, "GET_CHANNEL", channel(vec![who(1, "Ali")]));
        assert_eq!(
            list,
            [
                r#"Moved { name: "", came: true, own: true }"#,
                &format!("GET_GUILD - {SERVER}"),
                &format!("GET_CHANNELS - {SERVER}"),
                r#"Room(Some(Room { door: Some(Door), server: None, channel: "Genel", muted: false, deaf: false, silenced: false, people: [], more: 0, rest: [], link: Some(Link), stream: Closed }))"#
            ]
        );
        assert_eq!(
            answer(&mut t, "GET_GUILD", json!({"id": SERVER, "name": "Sunucu"})),
            [
                r#"Room(Some(Room { door: Some(Door), server: Some("Sunucu"), channel: "Genel", muted: false, deaf: false, silenced: false, people: [], more: 0, rest: [], link: Some(Link), stream: Closed }))"#
            ]
        );
        assert_eq!(event(&mut t, "VOICE_STATE_CREATE", who(1, "Ali")), [""; 0]);
        assert_eq!(event(&mut t, "VOICE_CHANNEL_SELECT", json!({"channel_id": ROOM})), [""; 0], "the same again");
        for nobody in [json!({"channel_id": null, "guild_id": null}), json!({})] {
            let mut t = talking();
            let gone = event(&mut t, "VOICE_CHANNEL_SELECT", nobody);
            assert_eq!(gone, VOICE.map(|e| format!("UNSUBSCRIBE {e} {ROOM}")).into_iter().chain(["Room(None)".into()]).collect::<Vec<_>>());
        }
    }
    #[test]
    fn is_there_already_when_it_begins() {
        let mut t = inside();
        let all = answer(&mut t, "GET_SELECTED_VOICE_CHANNEL", channel(vec![who(1, "Ali")]));
        assert!(all.iter().any(|l| l.starts_with("Room(Some")) && !all.iter().any(|l| l.starts_with("Moved")), "{all:?}");
        // From one to another: the server is known by now, and answers about the old one are late.
        answer(&mut t, "GET_GUILD", json!({"id": SERVER, "name": "Sunucu"}));
        let other = "199737254929760300";
        let all = event(&mut t, "VOICE_CHANNEL_SELECT", json!({"channel_id": other}));
        assert_eq!((all[0].as_str(), all[6].as_str(), all.len()), (&*format!("UNSUBSCRIBE VOICE_STATE_CREATE {ROOM}"), &*format!("GET_CHANNEL - {other}"), 7));
        assert_eq!(answer(&mut t, "GET_CHANNEL", channel(vec![])), [""; 0]);
        let all = answer(&mut t, "GET_CHANNEL", json!({"id": other, "guild_id": SERVER, "name": "Oyun"}));
        assert_eq!(
            all[1],
            r#"Room(Some(Room { door: Some(Door), server: Some("Sunucu"), channel: "Oyun", muted: false, deaf: false, silenced: false, people: [], more: 0, rest: [], link: Some(Link), stream: Closed }))"#
        );
    }
    #[test]
    fn people_come_change_and_go() {
        let mut t = talking();
        assert_eq!(event(&mut t, "VOICE_STATE_CREATE", who(2, "Veli")), [r#"Moved { name: "Veli", came: true, own: false }"#]);
        assert_eq!(event(&mut t, "VOICE_STATE_UPDATE", who(2, "Veli")), [""; 0]);
        assert_eq!(event(&mut t, "VOICE_STATE_DELETE", who(2, "Veli")), [r#"Moved { name: "Veli", came: false, own: false }"#]);
        assert_eq!(event(&mut t, "VOICE_STATE_DELETE", who(2, "Veli")), [""; 0]);
        // Without a nickname, without any name, with a strange one, and nobody at all.
        let named = |t: &mut Talk, n: u64, nick: Value, user: &str| {
            let mut w = who(n, "");
            (w["nick"], w["user"]["username"]) = (nick, user.into());
            event(t, "VOICE_STATE_CREATE", w)
        };
        assert_eq!(named(&mut t, 3, Value::Null, "ayse"), [r#"Moved { name: "ayse", came: true, own: false }"#]);
        assert_eq!(named(&mut t, 4, "\u{202e}\n ".into(), " "), [r#"Moved { name: "Biri", came: true, own: false }"#]);
        let long = named(&mut t, 5, "ğ".repeat(5000).into(), "x");
        assert!(long[0].contains(&format!("{}…", "ğ".repeat(63))) && !long[0].contains(&"ğ".repeat(64)));
        for odd in [json!({}), json!([]), Value::Null, json!({"user": 5}), json!({"user": {"id": 7}}), json!({"user": {"id": "x"}, "nick": "a"})] {
            assert_eq!(event(&mut t, "VOICE_STATE_CREATE", odd), [""; 0]);
        }
    }
    fn faces(t: &Talk) -> String {
        let r = t.told.as_ref().unwrap();
        r.people.iter().map(|f| format!("{}{} ", if f.speaks { "*" } else { "" }, f.name)).collect::<String>() + &r.more.to_string()
    }
    fn speaks(t: &mut Talk, on: usize, id: u64) {
        event(t, SPEAKING[on], json!({"user_id": who(id, "")["user"]["id"]}));
    }
    #[test]
    fn shows_who_is_there_and_who_speaks() {
        let mut t = talking();
        let on = read(t.show_people(true));
        assert_eq!((on.len(), &*on[0], &*on[1]), (3, &*format!("SUBSCRIBE SPEAKING_START {ROOM}"), &*format!("SUBSCRIBE SPEAKING_STOP {ROOM}")));
        assert!(t.show_people(true).is_empty());
        let me = json!({"voice_state": {}, "user": {"id": ME}, "nick": "Ben"});
        event(&mut t, "VOICE_STATE_CREATE", me);
        assert_eq!(faces(&t), "Sen Ali 0");
        event(&mut t, SPEAKING[0], json!({"user_id": ME}));
        speaks(&mut t, 0, 1);
        speaks(&mut t, 0, 77);
        assert_eq!(faces(&t), "*Sen *Ali 0");
        event(&mut t, SPEAKING[1], json!({"user_id": ME}));
        for (n, name) in [(2, "Veli"), (3, "Ayşe"), (4, "Can"), (5, "Ece")] {
            event(&mut t, "VOICE_STATE_CREATE", who(n, name));
        }
        // We come first, and who is there stays where they are.
        assert_eq!(faces(&t), "Sen *Ali Veli Ayşe 2");
        // Whoever speaks is seen, in place of who has been silent for longest.
        speaks(&mut t, 0, 2);
        speaks(&mut t, 0, 5);
        assert_eq!(faces(&t), "Sen *Ali *Veli *Ece 2");
        speaks(&mut t, 0, 4);
        speaks(&mut t, 1, 1);
        assert_eq!(faces(&t), "Sen *Can *Veli *Ece 2");
        event(&mut t, "VOICE_STATE_DELETE", who(5, "Ece"));
        event(&mut t, "VOICE_STATE_UPDATE", who(2, "Veli2"));
        assert_eq!(faces(&t), "Sen *Can *Veli2 Ali 1");
        for odd in [json!({}), json!({"user_id": 5}), Value::Null] {
            assert_eq!(event(&mut t, SPEAKING[0], odd), [""; 0]);
        }
        // Being refused that is no reason to stop.
        let n = t.extra[1].to_string();
        assert_eq!(say(&mut t, json!({"cmd": "SUBSCRIBE", "evt": "ERROR", "data": {"code": 4006}, "nonce": n})), [""; 0]);
        assert_eq!(read(t.show_people(false)).len(), 3);
        assert_eq!(faces(&t), "0");
    }
    #[test]
    fn sees_who_is_in_a_channel_from_outside() {
        let mut t = talking();
        let (a, b) = (Door::new("199737254929760258", "A").unwrap(), Door::new("199737254929760259", "B").unwrap());
        assert!(t.watch(vec![a.clone(), b.clone()]).is_empty(), "not while in another one");
        let said = |all: &[Do]| -> Vec<(String, String)> {
            let one = |d: &Do| if let Do::Say(b) = d { serde_json::from_slice::<Value>(&b[8..]).ok() } else { None };
            all.iter().filter_map(one).map(|v| (v["cmd"].as_str().unwrap().into(), v["nonce"].as_str().unwrap().into())).collect()
        };
        let asked = |all: &[Do]| said(all).into_iter().filter(|s| s.0 == "GET_CHANNEL").map(|s| s.1).collect::<Vec<_>>();
        let hear = |t: &mut Talk, nonce: &str, evt: &str, names: &[&str]| {
            let all: Vec<Value> = names.iter().enumerate().map(|(i, n)| who(i as u64 + 1, n)).collect();
            t.message(&json!({"cmd": "GET_CHANNEL", "evt": evt, "nonce": nonce, "data": {"voice_states": all, "code": 4006}}), 0)
        };
        let inside = |all: &[Do]| all.iter().find_map(|d| if let Do::Tell(Heard::Inside(v)) = d { Some(v.clone()) } else { None });
        let out = t.leave();
        assert_eq!(said(&out).iter().filter(|s| s.0 == "SUBSCRIBE").count(), 4);
        let q = asked(&out);
        assert_eq!(q.len(), 2);
        assert_eq!(inside(&hear(&mut t, &q[0], "", &["Ali", "Veli"])), Some(vec![(a.clone(), vec!["Ali".into(), "Veli".into()])]));
        // Something happens while the other answer is on its way: then once more, and only once.
        assert!(t.moved("VOICE_STATE_CREATE", &who(3, "Can")).is_empty() && t.moved("VOICE_STATE_DELETE", &who(3, "Can")).is_empty());
        let q = asked(&hear(&mut t, &q[1], "ERROR", &[]));
        assert_eq!(q.len(), 2);
        assert!(hear(&mut t, &q[0], "", &["Ali", "Veli"]).is_empty(), "nothing new");
        assert_eq!(inside(&hear(&mut t, &q[1], "", &["Can"])).unwrap().len(), 2);
        let q = asked(&t.moved("VOICE_STATE_DELETE", &who(3, "Can")));
        assert_eq!(inside(&hear(&mut t, &q[0], "", &[])), Some(vec![(b, vec!["Can".into()])]));
        // In a channel it does not listen to them any more, and an answer that is late asks nothing.
        assert_eq!(said(&t.go("199737254929760258", true)).iter().filter(|s| s.0 == "UNSUBSCRIBE").count(), 4);
        assert!(asked(&hear(&mut t, &q[1], "", &[])).is_empty());
    }
    #[test]
    fn goes_where_it_is_told_to() {
        let mut t = talking();
        let all = json!({"channels": [{"id": "199737254929760258", "name": "Şömine", "type": 2}, {"id": "199737254929760259", "name": "yazı", "type": 0}, {"id": "x", "name": "a", "type": 2}, {"id": "199737254929760260", "type": 2}]});
        let doors = t.news("GET_CHANNELS", "", &all).into_iter().find_map(|d| if let Do::Tell(Heard::Doors(v)) = d { Some(v) } else { None }).unwrap();
        let there = Door::new("199737254929760258", "Şömine").unwrap();
        assert_eq!(doors, std::slice::from_ref(&there));
        let Some(Do::Say(b)) = t.switch(Switch::Join(there.clone())).pop() else { panic!() };
        let v: Value = serde_json::from_slice(&b[8..]).unwrap();
        assert_eq!((&v["cmd"], &v["args"]), (&json!("SELECT_VOICE_CHANNEL"), &json!({"channel_id": "199737254929760258", "force": true})));
        // Whether the answer comes first or the event, we are there once.
        assert!(!t.news("SELECT_VOICE_CHANNEL", "", &json!({"id": "199737254929760258"})).is_empty());
        assert!(event(&mut t, "VOICE_CHANNEL_SELECT", json!({"channel_id": "199737254929760258"})).is_empty());
        assert!(t.switch(Switch::Join(there.clone())).is_empty(), "there already");
        assert_eq!(format!("{there:?}"), "Door");
        let bad = Door { id: "12".into(), name: "a".into() };
        assert_eq!(Door::sound(&[bad, there.clone(), there.clone()]), [there]);
    }
    #[test]
    fn leaves_when_told_to() {
        let mut t = talking();
        let Some(Do::Say(b)) = t.switch(Switch::Leave).pop() else { panic!() };
        let v: Value = serde_json::from_slice(&b[8..]).unwrap();
        assert_eq!((&v["cmd"], &v["args"]), (&json!("SELECT_VOICE_CHANNEL"), &json!({"channel_id": null})));
        assert!(t.place.is_some(), "not before Discord says so");
        assert_eq!(error(&mut t, "SELECT_VOICE_CHANNEL", 5000), ["NoEntry"]);
        assert!(t.place.is_some());
        assert_eq!(answer(&mut t, "SELECT_VOICE_CHANNEL", Value::Null).last().unwrap(), "Room(None)");
        assert!(event(&mut t, "VOICE_CHANNEL_SELECT", json!({"channel_id": null})).is_empty(), "once is enough");
        assert!(t.switch(Switch::Leave).is_empty(), "nowhere to leave");
    }
    #[test]
    fn counts_as_discord_shows_it() {
        for (shown, rpc) in [(0, 0), (20, 1), (39, 7), (50, 14), (74, 43), (100, 100), (150, 141), (200, 200)] {
            assert_eq!(to_rpc(shown), rpc);
            assert!(from_rpc(rpc as f64).abs_diff(shown) <= 1, "{shown}: {}", from_rpc(rpc as f64));
        }
        // As it was told, to the last digit.
        assert_eq!([5.2892065, 5.7233067, 7.161119, 14.358729].map(from_rpc), [35, 36, 39, 50]);
        assert!((1..=LOUDEST).all(|n| to_rpc(n) >= to_rpc(n - 1) && to_rpc(n) > 0));
        // What is shown stays when it is sent once more. Several numbers may be shown as the same one.
        assert!((0..=LOUDEST).map(|n| from_rpc(n as f64)).all(|s| from_rpc(to_rpc(s) as f64).abs_diff(s) <= 1));
    }
    #[test]
    fn hears_somebody_louder_or_not_at_all() {
        let mut t = talking();
        t.show_people(true);
        let ali = (190_320_984_123_768_001u64).to_string();
        let args = |all: Vec<Do>| {
            let said = all.into_iter().filter_map(|d| match d {
                Do::Say(b) => serde_json::from_slice::<Value>(&b[8..]).ok(),
                _ => None,
            });
            said.map(|v| (v["cmd"].as_str().unwrap().to_owned(), v["args"].clone(), v["nonce"].clone())).collect::<Vec<_>>()
        };
        let face = |t: &Talk| t.told.as_ref().unwrap().people.iter().find(|f| f.name == "Ali").map(|f| (f.volume, f.hushed)).unwrap();
        let who = Who(ali.clone());
        let first = args(t.switch(Switch::Volume(who.clone(), 150)));
        assert_eq!((first.len(), &first[0].0[..], &first[0].1), (1, "SET_USER_VOICE_SETTINGS", &json!({"user_id": ali, "volume": 141})));
        assert_eq!(face(&t), (150, false), "it shows at once");
        // While that is on its way, only the last of many counts.
        for v in [160, 170, 999] {
            assert!(args(t.switch(Switch::Volume(who.clone(), v))).is_empty());
        }
        let reply = |t: &mut Talk, n: &Value, data: Value| args(t.hear(Op::Frame, json!({"cmd": "SET_USER_VOICE_SETTINGS", "data": data, "nonce": n}).to_string().as_bytes(), NOW));
        let next = reply(&mut t, &first[0].2, json!({"user_id": ali, "volume": 141, "mute": false}));
        assert_eq!(next[0].1, json!({"user_id": ali, "volume": 200}));
        assert!(reply(&mut t, &json!("9999"), json!({})).is_empty(), "not an answer to this");
        assert!(reply(&mut t, &next[0].2, json!({"user_id": ali, "volume": 200, "mute": false})).is_empty());
        let hush = args(t.switch(Switch::Hush(who.clone(), true)));
        assert_eq!(hush[0].1, json!({"user_id": ali, "mute": true}));
        // Discord does not want to.
        let no = json!({"cmd": "SET_USER_VOICE_SETTINGS", "evt": "ERROR", "data": {"code": 4006}, "nonce": hush[0].2});
        assert_eq!(say(&mut t, no)[0], "Refused");
        assert_eq!(face(&t), (200, false));
        // Changed in Discord itself.
        event(&mut t, "VOICE_STATE_UPDATE", json!({"voice_state": {}, "user": {"id": ali}, "nick": "Ali", "volume": 40.4, "mute": true}));
        assert_eq!(face(&t), (72, true));
        // Gone, or never there.
        assert!(t.switch(Switch::Volume(Who("1".into()), 10)).is_empty());
        t.leave();
        assert!(t.switch(Switch::Hush(who.clone(), false)).is_empty());
        assert!(!format!("{:?}", Switch::Hush(who, true)).contains(&ali));
        assert_eq!([0.0, 0.25, 0.49, 0.52, 1.0, 7.0].map(loudness), [0, 50, 100, 100, 200, 200]);
    }
    #[test]
    fn shows_who_has_switched_something_off() {
        let mut t = talking();
        t.show_people(true);
        let offs = |t: &Talk| t.told.as_ref().unwrap().people.iter().map(|f| (f.off, f.speaks)).collect::<Vec<_>>();
        let ali = |state: Value| json!({"voice_state": state, "user": who(1, "")["user"], "nick": "Ali"});
        speaks(&mut t, 0, 1);
        assert_eq!(offs(&t), [(Off::Nothing, true)]);
        for (state, off) in [
            (json!({"self_mute": true}), Off::Mic),
            (json!({"mute": true}), Off::Mic),
            (json!({"suppress": true}), Off::Mic),
            (json!({"self_mute": true, "self_deaf": true}), Off::Ears),
            (json!({"deaf": true}), Off::Ears),
        ] {
            assert_eq!(event(&mut t, "VOICE_STATE_UPDATE", ali(state)).len(), 1);
            assert_eq!(offs(&t), [(off, false)]);
            event(&mut t, "VOICE_STATE_UPDATE", ali(json!({"self_mute": 1})));
            assert_eq!(offs(&t), [(Off::Nothing, true)]);
        }
        // Of us it is what the settings say, whatever the channel still thinks.
        let me = |state: Value| json!({"voice_state": state, "user": {"id": ME}, "nick": "Ben"});
        event(&mut t, "VOICE_STATE_CREATE", me(json!({"self_mute": true, "self_deaf": true})));
        assert_eq!(offs(&t)[0].0, Off::Nothing);
        event(&mut t, "VOICE_SETTINGS_UPDATE", json!({"mute": true, "deaf": false}));
        assert_eq!(offs(&t)[0].0, Off::Mic);
        event(&mut t, "VOICE_SETTINGS_UPDATE", json!({"mute": true, "deaf": true}));
        assert_eq!(offs(&t)[0].0, Off::Ears);
        event(&mut t, "VOICE_SETTINGS_UPDATE", json!({"mute": false, "deaf": false}));
        event(&mut t, "VOICE_STATE_UPDATE", me(json!({"mute": true})));
        assert_eq!(offs(&t)[0].0, Off::Mic);
        // Those who were there before we came.
        answer(&mut t, "GET_CHANNEL", channel(vec![ali(json!({"self_deaf": true}))]));
        assert_eq!(offs(&t), [(Off::Ears, false)]);
    }
    #[test]
    fn we_have_the_first_place_even_if_we_come_last() {
        let mut t = talking();
        t.show_people(true);
        for (n, name) in [(2, "Veli"), (3, "Ayşe"), (4, "Can"), (5, "Ece")] {
            event(&mut t, "VOICE_STATE_CREATE", who(n, name));
        }
        assert_eq!(faces(&t), "Ali Veli Ayşe Can 1");
        event(&mut t, "VOICE_STATE_CREATE", json!({"voice_state": {}, "user": {"id": ME}, "nick": "Ben"}));
        assert_eq!(faces(&t), "Sen Ali Veli Ayşe 2");
        (0..9).for_each(|_| [2, 3, 4, 5].into_iter().for_each(|n| speaks(&mut t, 0, n)));
        assert!(faces(&t).starts_with("Sen "));
    }
    #[test]
    fn a_click_leads_to_a_person_or_the_channel() {
        let mut t = talking();
        t.show_people(true);
        event(&mut t, "VOICE_STATE_CREATE", json!({"voice_state": {}, "user": {"id": ME}, "nick": "Ben"}));
        let room = t.told.clone().unwrap();
        assert_eq!(room.link.map(|l| l.address()), Some(format!("discord://-/channels/{SERVER}/{ROOM}")));
        assert_eq!(room.people[0].link, None, "oneself");
        let ali = room.people[1].link.clone().unwrap();
        assert!(ali.address().starts_with("discord://-/users/") && format!("{ali:?}") == "Link");
        assert_eq!(Link::channel(None, ROOM).map(|l| l.address()), Some(format!("discord://-/channels/@me/{ROOM}")));
        for bad in ["", "1", "../../x", "12345678901234567 --x", "1234567890123456a"] {
            assert!(Link::person(bad).is_none() && Link::channel(Some(bad), ROOM).is_none() && Link::channel(None, bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn voices_alone_can_wait() {
        let face = |name: &str, speaks| Face { name: name.into(), speaks, off: Off::Nothing, link: None, who: None, volume: USUAL, hushed: false };
        let a = Room { people: vec![face("Ali", false)], ..Default::default() };
        let b = Room { people: vec![face("Ali", true)], ..Default::default() };
        assert!(b.only_voices(&a) && !Room { muted: true, ..b.clone() }.only_voices(&a) && !b.only_voices(&Room::default()));
    }
    #[test]
    fn a_crowd_is_not_kept() {
        let mut t = talking();
        let told: usize = (10..2000).map(|n| event(&mut t, "VOICE_STATE_CREATE", who(n, "x")).len()).sum();
        assert_eq!((told, t.place.as_ref().unwrap().people.as_ref().unwrap().len()), (PEOPLE - 1, PEOPLE));
        for n in 0..500u64 {
            answer(&mut t, "GET_GUILD", json!({"id": (199_737_254_929_760_000 + n).to_string(), "name": "x"}));
        }
        assert!(t.servers.len() <= SERVERS);
    }
    #[test]
    fn the_microphone_can_be_off_in_many_ways() {
        let mut t = talking();
        let muted = |all: Vec<String>| all.iter().any(|l| l.contains("muted: true"));
        assert!(muted(event(&mut t, "VOICE_SETTINGS_UPDATE", json!({"mute": true, "deaf": false}))));
        assert_eq!(event(&mut t, "VOICE_SETTINGS_UPDATE", json!({"mute": true, "deaf": false})), [""; 0]);
        // As in the documents, without either.
        assert_eq!(event(&mut t, "VOICE_SETTINGS_UPDATE", json!({"qos": false})), ["GET_VOICE_SETTINGS - -"]);
        assert!(!muted(answer(&mut t, "GET_VOICE_SETTINGS", json!({"mute": false, "deaf": false}))));
        assert!(event(&mut t, "VOICE_SETTINGS_UPDATE", json!({"mute": false, "deaf": true}))[0].contains("muted: true, deaf: true, silenced: false"));
        answer(&mut t, "GET_VOICE_SETTINGS", json!({"mute": false, "deaf": false}));
        // The server has silenced us. That is no news about somebody.
        let me = |mute: bool| json!({"voice_state": {"mute": mute}, "user": {"id": ME}, "nick": "Ben"});
        assert!(muted(event(&mut t, "VOICE_STATE_UPDATE", me(true))));
        let back = event(&mut t, "VOICE_STATE_CREATE", me(false));
        assert!(back.len() == 1 && back[0].contains("muted: false"));
    }
    #[test]
    fn the_buttons_do_what_those_in_discord_do() {
        fn asked(t: &mut Talk, s: Switch) -> Value {
            let all = t.switch(s);
            let [Do::Say(b)] = &all[..] else { panic!() };
            let v: Value = serde_json::from_slice(&b[8..]).unwrap();
            assert_eq!(v["cmd"], "SET_VOICE_SETTINGS");
            v["args"].clone()
        }
        let mut t = talking();
        assert_eq!(asked(&mut t, Switch::Mic), json!({"mute": true}));
        assert!(answer(&mut t, "SET_VOICE_SETTINGS", json!({"mute": true, "deaf": false}))[0].contains("muted: true, deaf: false"));
        assert_eq!((asked(&mut t, Switch::Mic), asked(&mut t, Switch::Ears)), (json!({"mute": false}), json!({"deaf": true})));
        answer(&mut t, "SET_VOICE_SETTINGS", json!({"mute": true, "deaf": true}));
        assert_eq!((asked(&mut t, Switch::Mic), asked(&mut t, Switch::Ears)), (json!({"mute": false, "deaf": false}), json!({"deaf": false})));
        assert_eq!(error(&mut t, "SET_VOICE_SETTINGS", 4006), ["Refused"]);
        // Nothing is sent before we are let in.
        assert!(Talk::new(APP, Goal::Ask(proof(), false)).0.switch(Switch::Mic).is_empty());
    }
    #[test]
    fn shares_the_screen_only_if_it_may() {
        let (mut t, _) = Talk::new(APP, Goal::Ask(proof(), true));
        let all = t.hear(Op::Frame, json!({"cmd": "DISPATCH", "evt": "READY", "data": {}}).to_string().as_bytes(), NOW);
        let Some(Do::Say(b)) = all.last() else { panic!() };
        let v: Value = serde_json::from_slice(&b[8..]).unwrap();
        assert_eq!(v["args"]["scopes"], json!(["rpc", "rpc.voice.read", "rpc.voice.write", "rpc.screenshare.read", "rpc.screenshare.write"]));
        let body = |scope: &str| json!({"access_token": "A", "refresh_token": "R", "expires_in": 604800, "scope": scope}).to_string();
        let may = |scope: &str| granted(APP, 200, &body(scope), NOW).ok().unwrap().stream;
        assert_eq!([may("rpc rpc.screenshare.read rpc.screenshare.write"), may("rpc rpc.screenshare.read"), may("rpc")], [true, false, false]);
        assert!(Tokens::read(&Tokens { stream: true, ..tokens(1) }.write()).unwrap().stream);

        let told = |t: &Talk| t.told.as_ref().map(|r| r.stream);
        let mut t = talking();
        event(&mut t, "SCREENSHARE_STATE_UPDATE", json!({"active": true}));
        assert_eq!((told(&t), t.switch(Switch::Stream).len()), (Some(Stream::Closed), 0));

        let (mut t, _) = Talk::new(APP, Goal::Enter(Tokens { stream: true, ..tokens(NOW + 9999) }));
        greet(&mut t);
        let all = answer(&mut t, "AUTHENTICATE", json!({"user": {"id": ME}}));
        assert!(all.iter().any(|l| l.contains("SCREENSHARE_STATE_UPDATE")));
        // An older Discord does not know it. That is no reason to leave.
        let odd = json!({"cmd": "SUBSCRIBE", "evt": "ERROR", "data": {"code": 4006}, "nonce": t.stream_asked.to_string()});
        assert!(say(&mut t, odd).is_empty());
        answer(&mut t, "GET_SELECTED_VOICE_CHANNEL", channel(vec![]));
        assert_eq!(told(&t), Some(Stream::Unsure));
        for (v, is) in [(json!({"active": true, "pid": 4}), Stream::On), (json!({"active": 1}), Stream::On), (json!({"active": false}), Stream::Off)] {
            event(&mut t, "SCREENSHARE_STATE_UPDATE", v);
            assert_eq!(told(&t), Some(is));
        }
        assert!(read(t.switch(Switch::Stream))[0].contains("TOGGLE_SCREENSHARE"));
        assert_eq!(error(&mut t, "TOGGLE_SCREENSHARE", 1000).len(), 1);
    }
    #[test]
    fn calls_and_channels_without_names() {
        let mut t = inside();
        let all = answer(&mut t, "GET_SELECTED_VOICE_CHANNEL", json!({"id": ROOM, "guild_id": null, "name": "", "type": 1}));
        assert!(all.last().unwrap().contains(r#"server: None, channel: "Görüşme""#), "{all:?}");
        let mut t = inside();
        event(&mut t, "VOICE_CHANNEL_SELECT", json!({"channel_id": ROOM}));
        assert!(error(&mut t, "GET_CHANNEL", 4005)[0].starts_with("Room(Some"));
        assert_eq!(error(&mut t, "GET_GUILD", 4006), [""; 0]);
        assert_eq!(error(&mut t, "SUBSCRIBE", 4006), ["Status(Trouble(Scope))", "hang up Stop"]);
    }
    #[test]
    fn survives_whatever_it_is_told() {
        let (mut t, _) = Talk::new(APP, Goal::Enter(tokens(NOW + 5)));
        assert_eq!(read(t.hear(Op::Ping, b"{\"a\":1}", NOW)), [r#"Pong {"a":1}"#]);
        for (code, all) in [(4000, "Unready Again"), (4003, "Ended Stop"), (4002, "Busy Again")] {
            let (why, then) = all.split_once(' ').unwrap();
            assert_eq!(read(t.hear(Op::Close, json!({"code": code, "message": "x"}).to_string().as_bytes(), NOW)), [format!("Status(Trouble({why}))"), format!("hang up {then}")]);
        }
        assert_eq!(read(t.hear(Op::Close, b"", NOW)), ["Status(Closed)", "hang up Again"]);
        let odd = ["", "{", "[]", "null", "5", r#"{"cmd": 5}"#, r#"{"cmd": "DISPATCH", "evt": {}, "data": []}"#, "\u{0}"];
        for mut t in [Talk::new(APP, Goal::Ask(proof(), false)).0, inside(), talking()] {
            for o in odd {
                assert_eq!(read(t.hear(Op::Frame, o.as_bytes(), NOW)), [""; 0], "{o}");
            }
            for cmd in ["AUTHORIZE", "AUTHENTICATE", "GET_CHANNEL", "GET_GUILD", "GET_SELECTED_VOICE_CHANNEL", "GET_VOICE_SETTINGS", "SUBSCRIBE", "?"] {
                for data in [Value::Null, json!([1]), json!("x"), json!({"id": 1, "voice_states": {"a": 1}})] {
                    answer(&mut t, cmd, data);
                }
            }
        }
    }
    #[test]
    fn it_is_tried_less_and_less_often() {
        assert_eq!([0, SLOW, SLOW + 1, 5, 500].map(|n| wait(n).as_secs()), [5, 30, 60, 300, 300]);
    }
    #[test]
    fn ids_are_numbers() {
        assert_eq!(id(" 192741864418312192 "), Some(APP));
        assert_eq!((id(""), id("12"), id("19274186441831219x"), id(&"1".repeat(40))), (None, None, None, None));
    }
    #[test]
    fn long_names_are_cut() {
        assert_eq!((short("Ali", 3), short("Alim", 3), short("Ali Veli", 5), short("", 0)), ("Ali".into(), "Al…".into(), "Ali…".into(), String::new()));
    }

    const T: Duration = Duration::from_secs(4);
    fn shows(n: &Notes) -> String {
        n.shown().map(Note::text).unwrap_or_default()
    }
    #[test]
    fn notes_go_by_themselves() {
        let (mut n, now) = (Notes::default(), Instant::now());
        n.push(Move::Came, "Ali", now, T);
        assert_eq!((shows(&n), n.until()), ("Ali katıldı".into(), Some(now + T)));
        assert!(!n.tick(now + T / 2, T) && n.tick(now + T, T) && n.shown().is_none() && n.until().is_none());
    }
    #[test]
    fn people_who_come_together_share_one() {
        let (mut n, now) = (Notes::default(), Instant::now());
        n.push(Move::Came, "Ali", now, T);
        n.push(Move::Came, "Ali", now, T);
        assert_eq!(shows(&n), "Ali katıldı");
        n.push(Move::Came, "Veli", now + T / 2, T);
        assert_eq!((shows(&n), n.until()), ("Ali ve Veli katıldı".into(), Some(now + T * 3 / 2)));
        n.push(Move::Came, "Ayşe", now + T / 2, T);
        assert_eq!(shows(&n), "Ali ve 2 kişi katıldı");
        // It does not stay for ever, however many come.
        for i in 1..100 {
            n.push(Move::Came, &format!("x{i}"), now + T / 100 * i, T);
        }
        assert!(n.until().unwrap() <= now + T * 3);
    }
    #[test]
    fn notes_have_room_for_usual_names() {
        let (name, now) = ("x".repeat(20), Instant::now());
        let mut n = Notes::default();
        n.push(Move::Came, &name, now, T);
        assert_eq!(shows(&n), format!("{name} katıldı"));
        n.push(Move::Came, "Veli", now, T);
        assert_eq!(shows(&n), format!("{name} ve 1 kişi katıldı"));
    }
    #[test]
    fn each_kind_waits_for_the_other() {
        let (mut n, now) = (Notes::default(), Instant::now());
        n.push(Move::Came, "Ali", now, T);
        for i in 0..1000 {
            n.push(Move::Left, &format!("x{i}"), now, T);
            n.push(Move::Own, "", now, T);
        }
        assert_eq!((shows(&n), n.waiting.len()), ("Ali katıldı".into(), 2));
        assert!(n.tick(now + T, T));
        assert_eq!(shows(&n), "x0 ve 999 kişi ayrıldı");
        assert!(n.tick(now + T * 2, T));
        assert_eq!(shows(&n), "Kanala katıldın");
        n.clear();
        assert!(n.shown().is_none() && !n.tick(now, T));
    }
}
