//! Lights of Philips Hue, as their bridge tells of them (CLIP API v2), and what it is asked to do.
use crate::tint::{Can, Tint};
use serde::{Deserialize, Serialize};
use serde_json::json;
pub use serde_json::Value;
use std::collections::HashMap;
use std::fmt;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

/// No answer is that long.
pub const LONGEST: usize = 2 << 20;

/// An address at home. There is no other way to make one, so nothing is ever sent anywhere else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lan(Ipv4Addr);
impl Lan {
    /// Numbers only: a name could lead anywhere.
    pub fn read(s: &str) -> Option<Lan> {
        s.trim().parse().ok().filter(|a: &Ipv4Addr| a.is_private() || a.is_link_local()).map(Lan)
    }
    pub fn ip(self) -> Ipv4Addr {
        self.0
    }
}
impl fmt::Display for Lan {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// What lets us in, and how we know the bridge again: the SHA-256 of its certificate.
#[derive(Clone, PartialEq)]
pub struct Secret {
    pub key: String,
    pub print: [u8; 32],
    /// Shared with the bridge for the quick way (`Area`). Who was introduced before 2.0 has none.
    pub stream: Option<[u8; 16]>,
}
/// The key is for nobody's eyes, not even in a log.
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}
impl Secret {
    pub fn write(&self) -> Vec<u8> {
        let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02x}")).collect::<String>();
        json!({ "key": self.key, "print": hex(&self.print), "stream": self.stream.map(|s| hex(&s)) }).to_string().into_bytes()
    }
    pub fn read(b: &[u8]) -> Option<Secret> {
        let v: Value = serde_json::from_slice(b).ok()?;
        Some(Secret { key: key(v.get("key")?.as_str()?)?, print: bytes(v.get("print")?.as_str()?)?, stream: v.get("stream").and_then(Value::as_str).and_then(bytes) })
    }
}
fn bytes<const N: usize>(hex: &str) -> Option<[u8; N]> {
    let mut out = [0; N];
    if hex.len() != 2 * N || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}
/// It goes into a header, so it must not be able to end one.
fn key(s: &str) -> Option<String> {
    let fine = (8..=128).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    fine.then(|| s.into())
}

/// Asked again and again until somebody presses the button on the bridge.
pub fn introduction() -> String {
    json!({ "devicetype": "smooth#pc", "generateclientkey": true }).to_string()
}
#[derive(Clone, PartialEq)]
pub enum Welcome {
    /// The key, and the one for the quick way.
    Key(String, Option<[u8; 16]>),
    /// Nobody has pressed the button yet.
    Press,
    No,
}
pub fn welcome(text: &str) -> Welcome {
    let v: Value = serde_json::from_str(text).unwrap_or_default();
    let first = v.get(0).unwrap_or(&Value::Null);
    if let Some(k) = first.pointer("/success/username").and_then(Value::as_str).and_then(key) {
        return Welcome::Key(k, first.pointer("/success/clientkey").and_then(Value::as_str).and_then(bytes));
    }
    match first.pointer("/error/type").and_then(Value::as_i64) {
        Some(101) => Welcome::Press,
        _ => Welcome::No,
    }
}

/// A light, or all of a room or zone at once.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Light(String),
    Group(String),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    On(bool),
    /// 0–1. If it is off now it has to be lit as well: a level alone changes nothing that can be seen.
    Level(f32, bool),
    /// Lit as well if it is off.
    Tint(Tint, bool),
    /// Colour and level at once, for lights that go with a screen, where the next one is never far.
    Show([u8; 3], f32, bool),
    /// The same for a pair of bars that is one lamp, a colour for each part; `None` when that is over (`govee::Pairs`).
    Sides(Option<crate::govee::Parts>),
    /// Colour and level in one order, so that neither can get lost without the other.
    Both(Tint, f32),
}
impl Target {
    pub fn path(&self) -> String {
        match self {
            Target::Light(id) => format!("/clip/v2/resource/light/{id}"),
            Target::Group(id) => format!("/clip/v2/resource/grouped_light/{id}"),
        }
    }
    /// How soon the next level may follow. A group makes the bridge speak to every lamp in it.
    fn gap(&self) -> Duration {
        Duration::from_millis(match self {
            Target::Light(_) => 200,
            Target::Group(_) => 400,
        })
    }
}
/// In percent. The bridge has no 0: that would be its darkest, and off is something else.
pub fn percent(v: f32) -> f64 {
    let v = if v.is_finite() { v.clamp(0.0, 1.0) as f64 } else { 1.0 };
    (v * 100.0).round().max(1.0)
}
impl Change {
    /// Of two such changes only the later counts.
    fn over(&self, old: &Change) -> bool {
        // The end of it has to be heard whatever comes next.
        if matches!(old, Change::Sides(None)) {
            return false;
        }
        if old.shows() || (self.shows() || matches!(self, Change::Both(..))) && matches!(old, Change::Level(..) | Change::Tint(..) | Change::Both(..)) {
            return true;
        }
        matches!((old, self), (_, Change::On(_)) | (Change::Level(..), Change::Level(..)) | (Change::Tint(..), Change::Tint(..)))
    }
    /// One of those that go with a screen.
    fn shows(&self) -> bool {
        matches!(self, Change::Show(..) | Change::Sides(Some(_)))
    }
    fn lit(&mut self) -> Option<&mut bool> {
        match self {
            Change::Level(_, lit) | Change::Tint(_, lit) | Change::Show(_, _, lit) => Some(lit),
            Change::On(_) | Change::Sides(_) | Change::Both(..) => None,
        }
    }
    pub fn body(&self) -> String {
        match self {
            Change::On(on) => json!({ "on": { "on": on } }),
            Change::Both(t, v) => {
                let mut o = t.hue();
                o["dimming"] = json!({ "brightness": percent(*v) });
                o
            }
            // The bridge has no such lamps.
            Change::Sides(_) => json!({}),
            Change::Level(v, false) => json!({ "dimming": { "brightness": percent(*v) } }),
            Change::Level(v, true) => json!({ "on": { "on": true }, "dimming": { "brightness": percent(*v) } }),
            Change::Show(c, level, lit) => {
                let mut v = Tint::Color(*c).hue();
                v["dimming"] = json!({ "brightness": percent(*level) });
                // The lamp goes there by itself, so that there are no steps.
                v["dynamics"] = json!({ "duration": 300 });
                if *lit {
                    v["on"] = json!({ "on": true });
                }
                v
            }
            Change::Tint(t, lit) => {
                let mut v = t.hue();
                if *lit {
                    v["on"] = json!({ "on": true });
                }
                v
            }
        }
        .to_string()
    }
}

/// What is still to be sent. A slider that is dragged says more than the bridge can bear, so of the levels only the last counts;
/// that one is never lost.
#[derive(Default)]
pub struct Queue {
    waiting: Vec<(Target, Change)>,
    sent: Vec<(Target, Instant, bool)>,
}
impl Queue {
    pub fn push(&mut self, t: Target, c: Change) {
        let mut c = c;
        self.waiting.retain_mut(|(x, old)| {
            // Govee is told how bright and which colour apart, so the one does not stand for the other.
            let apart = matches!((&t, &*old), (Target::Group(_), Change::Level(..))) && c.shows();
            let over = *x == t && c.over(old) && !apart;
            // What was to light it was never sent.
            if over && old.lit().is_some_and(|l| *l) {
                if let Some(lit) = c.lit() {
                    *lit = true;
                }
            }
            !over
        });
        self.waiting.push((t, c));
    }
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }
    fn left(&self, t: &Target, c: &Change, now: Instant) -> Duration {
        let gap = match c {
            Change::Level(..) => t.gap(),
            // The bridge takes about ten orders a second, for all lamps together. A lamp of Govee, which is a group here, is spoken to directly.
            Change::Show(..) if matches!(t, Target::Light(_)) => {
                let busy = self.sent.iter().filter(|s| now.saturating_duration_since(s.1) < Duration::from_secs(2)).count() as u64;
                Duration::from_millis((busy * 110).clamp(150, 1500))
            }
            Change::Show(..) => Duration::from_millis(80),
            // One packet for all its parts, made for games. It comes that often only if somebody wants it quick.
            Change::Sides(Some(_)) => Duration::from_millis(35),
            _ => return Duration::ZERO,
        };
        self.sent.iter().find(|s| s.0 == *t && s.2 == c.shows()).map_or(Duration::ZERO, |s| (s.1 + gap).saturating_duration_since(now))
    }
    /// How long until something may be sent.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.waiting.iter().map(|(t, c)| self.left(t, c, now)).min()
    }
    pub fn next(&mut self, now: Instant) -> Option<(Target, Change)> {
        let i = self.waiting.iter().position(|(t, c)| self.left(t, c, now).is_zero())?;
        let (t, c) = self.waiting.remove(i);
        self.sent.retain(|s| s.0 != t || s.2 != c.shows());
        self.sent.push((t.clone(), now, c.shows()));
        Some((t, c))
    }
    /// The bridge was too busy: later, unless something newer has come since.
    pub fn again(&mut self, t: Target, c: Change) {
        match self.waiting.iter_mut().find(|w| w.0 == t && (matches!(c, Change::On(_)) || w.1.over(&c))) {
            None => self.waiting.push((t, c)),
            // It was to be lit, and that still has to happen.
            Some((_, new)) => {
                if let Some(lit) = new.lit() {
                    *lit |= matches!(c, Change::On(true) | Change::Level(_, true) | Change::Tint(_, true) | Change::Show(_, _, true));
                }
            }
        }
    }
    /// All that is left, without waiting.
    pub fn rest(&mut self) -> Vec<(Target, Change)> {
        std::mem::take(&mut self.waiting)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Light {
    pub id: String,
    pub name: String,
    pub on: bool,
    /// 0–1; `None` if it cannot be dimmed.
    pub level: Option<f32>,
    /// The bridge can reach it. One that has no power cannot be.
    pub there: bool,
    pub can: Can,
    pub tint: Option<Tint>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub zone: bool,
    /// At least one of its lights is.
    pub on: bool,
    pub level: Option<f32>,
    pub lights: Vec<Light>,
    /// What at least one of them can.
    pub can: Can,
    /// `None` if they differ.
    pub tint: Option<Tint>,
}
/// The rooms, then the zones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Home {
    pub groups: Vec<Group>,
}

/// The kinds of things a home is made of. Rooms and zones are asked for once, the rest again and again.
pub const PLACES: [&str; 2] = ["room", "zone"];
pub const STATES: [&str; 3] = ["light", "grouped_light", "zigbee_connectivity"];
pub fn resource(kind: &str) -> String {
    format!("/clip/v2/resource/{kind}")
}
/// The list in an answer.
pub fn data(text: &str) -> Option<Vec<Value>> {
    match serde_json::from_str::<Value>(text).ok()?.get_mut("data")?.take() {
        Value::Array(v) => Some(v),
        _ => None,
    }
}
fn text<'a>(v: &'a Value, at: &str) -> Option<&'a str> {
    v.pointer(at)?.as_str()
}
/// It becomes part of a path.
fn id(v: &Value) -> Option<String> {
    text(v, "/id").filter(|i| (1..=64).contains(&i.len()) && i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).map(Into::into)
}
fn name(v: &Value) -> String {
    text(v, "/metadata/name").map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Adsız").chars().take(64).collect()
}
fn state(v: &Value) -> Option<(bool, Option<f32>)> {
    let level = v.pointer("/dimming/brightness").and_then(Value::as_f64).filter(|b| (0.0..=100.0).contains(b));
    Some((v.pointer("/on/on")?.as_bool()?, level.map(|b| (b / 100.0) as f32)))
}

impl Home {
    /// Out of the lists named in `PLACES` and `STATES`. What is not understood is left out.
    pub fn read(places: &[Vec<Value>; 2], [lights, grouped, zigbee]: &[Vec<Value>; 3]) -> Home {
        let link: HashMap<&str, &str> = zigbee.iter().filter_map(|z| Some((text(z, "/owner/rid")?, text(z, "/status")?))).collect();
        let lights: Vec<(&str, Light)> = lights
            .iter()
            .filter_map(|l| {
                let (on, level) = state(l)?;
                let owner = text(l, "/owner/rid").unwrap_or_default();
                let there = link.get(owner).is_none_or(|s| *s == "connected");
                let (can, tint) = Tint::of_hue(l);
                Some((owner, Light { id: id(l)?, name: name(l), on, level, there, can, tint }))
            })
            .collect();
        let states: HashMap<String, (bool, Option<f32>)> = grouped.iter().filter_map(|g| Some((id(g)?, state(g)?))).collect();
        let mut groups = vec![];
        for (zone, list) in [(false, &places[0]), (true, &places[1])] {
            let mut found: Vec<Group> = list
                .iter()
                .filter_map(|p| {
                    let refs = |at: &str| p.pointer(at).and_then(Value::as_array).into_iter().flatten().filter_map(|r| Some((text(r, "/rtype")?, text(r, "/rid")?)));
                    let id = refs("/services").find(|r| r.0 == "grouped_light").map(|r| r.1.to_string())?;
                    let (on, level) = *states.get(&id)?;
                    // Rooms are made of devices, zones of lights.
                    let mine = |owner: &str, light: &str| refs("/children").any(|(t, rid)| t == "device" && rid == owner || t == "light" && rid == light);
                    let lights: Vec<Light> = lights.iter().filter(|(o, l)| mine(o, &l.id)).map(|l| l.1.clone()).collect();
                    (!lights.is_empty()).then(|| Group { id, name: name(p), zone, on, level, lights, ..Default::default() })
                })
                .collect();
            found.iter_mut().for_each(|g| g.lights.sort_by_key(|l| l.name.to_lowercase()));
            found.iter_mut().for_each(Group::shine);
            found.sort_by_key(|g| g.name.to_lowercase());
            groups.append(&mut found);
        }
        Home { groups }
    }
    pub fn state(&self, t: &Target) -> Option<(bool, Option<f32>)> {
        match t {
            Target::Group(id) => self.groups.iter().find(|g| g.id == *id).map(|g| (g.on, g.level)),
            Target::Light(id) => self.groups.iter().flat_map(|g| &g.lights).find(|l| l.id == *id).map(|l| (l.on, l.level)),
        }
    }
    /// Whether it is as it was asked to be. Lamps round their level a little.
    pub fn is(&self, t: &Target, on: bool, level: Option<f32>) -> bool {
        self.state(t).is_some_and(|s| s.0 == on && (!on || level.zip(s.1).is_none_or(|(a, b)| (a - b).abs() < 0.02)))
    }
    /// What `old` says of it counts more, because it was changed a moment ago.
    pub fn keep(&mut self, old: &Home, t: &Target) {
        let mut copy = |id: &str| {
            let Some(was) = old.groups.iter().flat_map(|g| &g.lights).find(|l| l.id == id) else { return };
            self.lights_mut().filter(|l| l.id == id).for_each(|l| (l.on, l.level, l.tint) = (was.on, was.level, was.tint));
        };
        match t {
            Target::Light(id) => {
                copy(id);
                self.groups.iter_mut().filter(|g| g.lights.iter().any(|l| l.id == *id)).for_each(Group::count);
            }
            Target::Group(id) => {
                let Some(was) = old.groups.iter().find(|g| g.id == *id) else { return };
                self.groups.iter_mut().filter(|g| g.id == *id).for_each(|g| (g.on, g.level, g.tint) = (was.on, was.level, was.tint));
                // Its lights were switched and dimmed with it.
                for l in &was.lights {
                    self.lights_mut().filter(|x| x.id == l.id).for_each(|x| (x.on, x.level) = (l.on, l.level));
                }
            }
        }
    }
    /// Show at once what was just asked for. A light can be in a room and in zones.
    pub fn apply(&mut self, t: &Target, c: Change) {
        let set = |on: &mut bool, level: &mut Option<f32>, tint: &mut Option<Tint>| match c {
            Change::On(v) => *on = v,
            Change::Level(v, _) => (*on, *level) = (true, level.map(|_| v)),
            Change::Tint(t, _) => (*on, *tint) = (true, Some(t)),
            // One that is off is only told how it is to be the next time.
            Change::Both(t, v) => (*tint, *level) = (Some(t), level.map(|_| v)),
            // What it had before stays known, as it comes back to that.
            Change::Show(..) | Change::Sides(_) => {}
        };
        match t {
            Target::Group(id) => {
                let Some(g) = self.groups.iter_mut().find(|g| g.id == *id) else { return };
                let was = g.on;
                set(&mut g.on, &mut g.level, &mut g.tint);
                // A level does not light the ones that are off while others are on.
                let all = !was || matches!(c, Change::On(_));
                let ids: Vec<String> = g.lights.iter().filter(|l| l.there && (all || l.on)).map(|l| l.id.clone()).collect();
                self.lights_mut().filter(|l| ids.contains(&l.id)).for_each(|l| set(&mut l.on, &mut l.level, &mut l.tint));
                self.groups.iter_mut().filter(|g| g.id != *id).for_each(Group::count);
                self.groups.iter_mut().filter(|g| g.id == *id).for_each(Group::shine);
            }
            Target::Light(id) => {
                self.lights_mut().filter(|l| l.id == *id).for_each(|l| set(&mut l.on, &mut l.level, &mut l.tint));
                self.groups.iter_mut().filter(|g| g.lights.iter().any(|l| l.id == *id)).for_each(Group::count);
            }
        }
    }
    fn lights_mut(&mut self) -> impl Iterator<Item = &mut Light> {
        self.groups.iter_mut().flat_map(|g| &mut g.lights)
    }
}
impl Group {
    fn count(&mut self) {
        self.on = self.lights.iter().any(|l| l.on && l.there);
        // What the bridge says of the room may be from while its lights went with a screen.
        let levels: Vec<f32> = self.lights.iter().filter(|l| l.there && l.on == self.on).filter_map(|l| l.level).collect();
        if self.level.is_some() && !levels.is_empty() {
            self.level = Some(levels.iter().sum::<f32>() / levels.len() as f32);
        }
        self.shine();
    }
    fn shine(&mut self) {
        if !self.lights.is_empty() {
            (self.can, self.tint) = shades(self.lights.iter().filter(|l| l.there).map(|l| (l.on, l.can, l.tint)));
        }
    }
}

/// What some of them can, and the colour they have in common. Those that are off do not count while others are on, as nothing is said to them.
fn shades(all: impl Iterator<Item = (bool, Can, Option<Tint>)>) -> (Can, Option<Tint>) {
    let all: Vec<_> = all.collect();
    let any = all.iter().any(|s| s.0);
    let all: Vec<_> = all.into_iter().filter(|s| s.0 == any && s.1.any()).map(|s| (s.1, s.2)).collect();
    let first = all.first().and_then(|s| s.1);
    let same = first.filter(|f| all.iter().all(|s| s.1.is_some_and(|t| t.like(*f))));
    (all.iter().fold(Can::default(), |a, s| a.or(s.0)), same)
}
/// The colour goes to every lamp by itself: not every bridge takes one for a room. `any`: some are on, and only those get it.
fn paint(g: &Group, t: Tint, any: bool) -> Vec<(Target, Change)> {
    if any && !g.on {
        return vec![];
    }
    if g.lights.is_empty() {
        return g.can.show(t).then(|| (Target::Group(g.id.clone()), Change::Tint(t, !g.on))).into_iter().collect();
    }
    g.lights.iter().filter(|l| l.there && (l.on || !any) && l.can.show(t)).map(|l| (Target::Light(l.id.clone()), Change::Tint(t, !l.on))).collect()
}
/// What has to be said to whom, if it is not just this to `t`.
pub fn spread<'a>(mut groups: impl Iterator<Item = &'a Group>, t: &Target, c: Change) -> Option<Vec<(Target, Change)>> {
    match (t, c) {
        (Target::Group(id), _) if id == ALL => Some(each(groups, c)),
        (Target::Group(id), Change::Tint(tint, _)) => groups.find(|g| g.id == *id && !g.lights.is_empty()).map(|g| paint(g, tint, g.on)),
        _ => None,
    }
}

/// An entertainment area of the Hue app. For lights in one the bridge takes colours many times a second, over a line of its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Area {
    pub id: String,
    /// Another program has it.
    pub busy: bool,
    pub channels: Vec<Channel>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Channel {
    pub id: u8,
    /// From -1, left of the screen, to 1.
    pub x: f32,
    pub lights: Vec<String>,
}
/// What the areas are read from.
pub const AREAS: [&str; 3] = ["entertainment_configuration", "entertainment", "light"];
impl Area {
    pub fn read([areas, services, lights]: &[Vec<Value>; 3]) -> Vec<Area> {
        let owner = |v: &Value| text(v, "/owner/rid").map(str::to_string);
        let of = |service: &str| {
            let device = services.iter().find(|s| text(s, "/id") == Some(service)).and_then(owner);
            lights.iter().filter(|l| device.is_some() && owner(l) == device).filter_map(id).collect::<Vec<_>>()
        };
        let channel = |c: &Value| {
            let members = c.get("members").and_then(Value::as_array).into_iter().flatten().filter_map(|m| text(m, "/service/rid"));
            let x = c.pointer("/position/x").and_then(Value::as_f64).unwrap_or(0.0).clamp(-1.0, 1.0) as f32;
            let mut lights: Vec<String> = members.flat_map(of).collect();
            lights.dedup();
            Some(Channel { id: c.get("channel_id")?.as_u64()?.try_into().ok()?, x, lights })
        };
        areas
            .iter()
            .filter_map(|a| {
                let channels = a.get("channels")?.as_array()?.iter().filter_map(channel).take(CHANNELS).collect();
                Some(Area { id: id(a).filter(|i| i.len() == 36)?, busy: text(a, "/status") == Some("active"), channels })
            })
            .collect()
    }
    fn has(&self, light: &str) -> bool {
        self.channels.iter().any(|c| c.lights.iter().any(|l| l == light))
    }
    /// The one with the most of these lights, and of those the one with the fewest others.
    pub fn best(all: Vec<Area>, wanted: &[String]) -> Option<Area> {
        let score = |a: &Area| {
            let others: std::collections::HashSet<_> = a.channels.iter().flat_map(|c| &c.lights).filter(|l| !wanted.contains(l)).collect();
            (wanted.iter().filter(|w| a.has(w)).count(), std::cmp::Reverse(others.len()))
        };
        all.into_iter().filter(|a| score(a).0 > 0).max_by_key(score)
    }
    /// One message of the stream: a colour for each of these channels.
    pub fn frame(&self, n: u8, colours: &[(u8, [f32; 3])]) -> Vec<u8> {
        let mut out = b"HueStream".to_vec();
        // Version 2.0, the number, two that mean nothing, colours in RGB, one more.
        out.extend([2, 0, n, 0, 0, 0, 0]);
        out.extend(self.id.as_bytes());
        for (channel, c) in colours.iter().take(CHANNELS) {
            out.push(*channel);
            c.iter().for_each(|v| out.extend(((v.clamp(0.0, 1.0) * 65535.0) as u16).to_be_bytes()));
        }
        out
    }
}
/// More than that the bridge does not take in one message.
const CHANNELS: usize = 20;

/// Lights the user put together under a name, of whatever maker. Neither the bridge nor Govee knows of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Merged {
    pub id: String,
    pub name: String,
    /// The ids of its lights; one of Govee is a group without lights.
    pub of: Vec<String>,
    /// The cards that had nothing else in them when it was made, for the settings, which do not see the lights.
    pub whole: Vec<String>,
}
/// Every light once, with the room it is in; with a zone only if it is in no room.
pub fn singles<'a>(groups: impl Iterator<Item = &'a Group>) -> Vec<(&'a Group, Light)> {
    let (zones, rooms): (Vec<_>, Vec<_>) = groups.partition(|g| g.zone);
    let mut out: Vec<(&Group, Light)> = vec![];
    for g in rooms.into_iter().chain(zones) {
        if g.lights.is_empty() {
            out.push((g, Light { id: g.id.clone(), name: g.name.clone(), on: g.on, level: g.level, there: true, can: g.can, tint: g.tint }));
        }
        for l in &g.lights {
            if !out.iter().any(|o| o.1.id == l.id) {
                out.push((g, l.clone()));
            }
        }
    }
    out
}
/// Whom to tell something meant for this light.
pub fn target<'a>(mut groups: impl Iterator<Item = &'a Group>, id: &str) -> Target {
    if groups.any(|g| g.id == id) {
        Target::Group(id.into())
    } else {
        Target::Light(id.into())
    }
}
impl Merged {
    /// Nothing is left of that card beside this one.
    pub fn swallows(&self, g: &Group) -> bool {
        let has = |id: &String| self.of.contains(id);
        if g.lights.is_empty() {
            has(&g.id)
        } else {
            g.lights.iter().all(|l| has(&l.id))
        }
    }
    /// As if it were a room. `None` while none of its lights has answered.
    pub fn group<'a>(&self, groups: impl Iterator<Item = &'a Group>) -> Option<Group> {
        let lights: Vec<Light> = singles(groups).into_iter().map(|s| s.1).filter(|l| self.of.contains(&l.id)).collect();
        let on = lights.iter().any(|l| l.on && l.there);
        let levels: Vec<f32> = lights.iter().filter(|l| l.there && l.on == on).filter_map(|l| l.level).collect();
        let level = (!levels.is_empty()).then(|| levels.iter().sum::<f32>() / levels.len() as f32);
        let mut g = Group { id: self.id.clone(), name: self.name.clone(), on, level, lights, ..Default::default() };
        g.shine();
        (!g.lights.is_empty()).then_some(g)
    }
    /// Each light is told by itself, so that a level still on its way to one cannot come after what was said to its room.
    pub fn each<'a>(&self, groups: impl Iterator<Item = &'a Group> + Clone, c: Change) -> Vec<(Target, Change)> {
        let own = |l: &Light| match c {
            Change::On(_) => Some(c),
            Change::Level(v, _) if l.level.is_some() => Some(Change::Level(v, !l.on)),
            Change::Level(..) => (!l.on).then_some(Change::On(true)),
            Change::Tint(t, _) => l.can.show(t).then_some(Change::Tint(t, !l.on)),
            Change::Show(..) | Change::Sides(_) | Change::Both(..) => l.can.color.then_some(c),
        };
        // One that is off stays so while others are on.
        let only = matches!(c, Change::Level(..) | Change::Tint(..));
        let (any, lights) = self.group(groups.clone()).map_or((false, vec![]), |g| (g.on, g.lights));
        lights.iter().filter(|l| l.there && (l.on || !any || !only)).filter_map(|l| Some((target(groups.clone(), &l.id), own(l)?))).collect()
    }
}

/// All lights of all makers at once: the id of a group that no bridge has.
pub const ALL: &str = "all";
/// The groups that together are all lights. A light can be in several zones, but in one room only.
fn parts<'a>(groups: impl Iterator<Item = &'a Group>) -> Vec<&'a Group> {
    let (zones, mut rooms): (Vec<_>, Vec<_>) = groups.partition(|g| g.zone);
    if !rooms.iter().any(|g| !g.lights.is_empty()) {
        rooms.extend(zones);
    }
    rooms
}
/// How many there are to be switched together, whether one of them is on, and how bright those are that are. `None` if there is
/// nothing to keep together.
pub fn together<'a>(groups: impl Iterator<Item = &'a Group>) -> Option<(usize, bool, Option<f32>)> {
    let all = parts(groups);
    let on = all.iter().any(|g| g.on);
    let levels: Vec<f32> = all.iter().filter(|g| g.on == on).filter_map(|g| g.level).collect();
    let level = (!levels.is_empty()).then(|| levels.iter().sum::<f32>() / levels.len() as f32);
    (all.len() > 1).then_some((all.len(), on, level))
}
pub fn together_tint<'a>(groups: impl Iterator<Item = &'a Group>) -> (Can, Option<Tint>) {
    shades(parts(groups).into_iter().map(|g| (g.on, g.can, g.tint)))
}
/// What each of them has to be told for all to be the same. A level or a colour lights them only if all are off; else
/// those that are off stay so.
pub fn each<'a>(groups: impl Iterator<Item = &'a Group>, c: Change) -> Vec<(Target, Change)> {
    let all = parts(groups);
    let any = all.iter().any(|g| g.on);
    if let Change::Tint(t, _) = c {
        return all.into_iter().flat_map(|g| paint(g, t, any)).collect();
    }
    let own = |g: &Group| match c {
        Change::Level(..) if any && !g.on => None,
        Change::On(_) | Change::Tint(..) | Change::Show(..) | Change::Sides(_) | Change::Both(..) => Some(c),
        Change::Level(v, _) if g.level.is_some() => Some(Change::Level(v, !g.on)),
        Change::Level(..) => (!g.on).then_some(Change::On(true)),
    };
    all.into_iter().filter_map(|g| Some((Target::Group(g.id.clone()), own(g)?))).collect()
}

fn bright(on: bool, level: Option<f32>) -> f32 {
    if on {
        level.unwrap_or(1.0)
    } else {
        0.0
    }
}
/// How bright the lights were when that was last known, and which ones. Their button goes on showing it, as nobody asks them all the time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Last {
    pub of: String,
    pub percent: Option<u32>,
}
impl Last {
    /// Now it is about those `of` that name. `dial` is what somebody turns at the moment, `state` what they said themselves.
    pub fn now(&self, of: &str, dial: Option<Dial>, state: Option<(bool, Option<f32>)>) -> Last {
        let turned = dial.filter(|d| d.moved);
        let said = || state.filter(|_| turned.is_none()).map(|(on, level)| (bright(on, level).clamp(0.0, 1.0) * 100.0).round() as u32);
        let kept = || self.percent.filter(|p| self.of == of && *p <= 100);
        Last { of: of.into(), percent: turned.and_then(|d| d.percent()).or_else(said).or_else(kept) }
    }
}

/// All lights turned up or down by pulling at their button. How bright they are is only heard a moment after that began.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dial {
    level: Option<f32>,
    turned: f32,
    /// Somebody has pulled at it: until then nothing is said to anybody.
    pub moved: bool,
}
impl Dial {
    /// From one end to the other, in units of the interface.
    pub const LONG: f32 = 200.0;
    /// Pulled up by `dy`. Whether there is another level to be told.
    pub fn pull(&mut self, dy: f32) -> bool {
        self.moved = true;
        let was = self.percent();
        let by = dy / Self::LONG;
        match &mut self.level {
            Some(l) => *l = (*l + by).clamp(0.0, 1.0),
            None => self.turned = (self.turned + by).clamp(-1.0, 1.0),
        }
        self.percent() != was
    }
    /// How bright they are. Only what is heard first counts, from then on they follow.
    pub fn learn(&mut self, on: bool, level: Option<f32>) {
        if self.level.is_none() {
            self.level = Some((bright(on, level) + self.turned).clamp(0.0, 1.0));
        }
    }
    pub fn percent(&self) -> Option<u32> {
        self.level.map(|l| (l * 100.0).round() as u32)
    }
    /// What they have to be told, by whether they are lit now. At the very bottom they go out, and come back from there.
    pub fn says(&self, on: bool) -> Option<Change> {
        let p = self.percent().filter(|_| self.moved)?;
        Some(if p == 0 { Change::On(false) } else { Change::Level(p as f32 / 100.0, !on) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_level_is_kept() {
        let l = Last::default().now("a", None, None);
        assert_eq!(l.percent, None);
        let mut d = Dial::default();
        d.pull(20.0);
        assert_eq!(l.now("a", Some(d), Some((true, Some(0.3)))).percent, None, "it is turned, and will be known in a moment");
        d.learn(true, Some(0.3));
        let l = l.now("a", Some(d), Some((true, Some(0.9))));
        assert_eq!((l.percent, l.now("a", None, None).percent, l.now("b", None, None).percent), (Some(40), Some(40), None));
        assert_eq!([l.now("a", None, Some((true, None))).percent, l.now("a", None, Some((false, Some(0.5)))).percent], [Some(100), Some(0)]);
        assert_eq!(Last { of: "a".into(), percent: Some(900) }.now("a", None, None).percent, None);
    }
    #[test]
    fn a_dial_turns_from_where_the_lights_are() {
        let mut d = Dial::default();
        assert!(!d.pull(20.0) && d.percent().is_none() && d.says(true).is_none(), "nobody knows yet how bright they are");
        d.learn(true, Some(0.35));
        d.learn(true, Some(0.9));
        assert_eq!((d.percent(), d.says(true)), (Some(45), Some(Change::Level(0.45, false))));
        assert!(d.pull(500.0) && !d.pull(500.0) && d.pull(-20.0), "it does not go past the end");
        assert_eq!(d.percent(), Some(90));
        d.pull(-1000.0);
        assert_eq!((d.percent(), d.says(true)), (Some(0), Some(Change::On(false))));
        let mut off = Dial::default();
        off.learn(false, Some(0.8));
        assert_eq!((off.percent(), off.says(false)), (Some(0), None), "nothing is said before somebody pulls");
        off.pull(20.0);
        assert_eq!(off.says(false), Some(Change::Level(0.1, true)), "a level alone does not light them");
    }

    /// Made up after the public descriptions of the API, with fields we do not look at.
    fn home() -> ([Vec<Value>; 2], [Vec<Value>; 3]) {
        let list = |s: &str| data(&format!(r#"{{"errors":[],"data":[{s}]}}"#)).unwrap();
        let room = |id: &str, name: &str, kids: &str, group: &str| {
            format!(r#"{{"id":"{id}","type":"room","metadata":{{"name":"{name}","archetype":"living_room"}},"children":[{kids}],"services":[{{"rid":"{group}","rtype":"grouped_light"}}]}}"#)
        };
        let light = |id: &str, dev: &str, name: &str, on: bool, dim: &str| {
            format!(r#"{{"id":"{id}","id_v1":"/lights/1","type":"light","owner":{{"rid":"{dev}","rtype":"device"}},"metadata":{{"name":"{name}","archetype":"sultan_bulb"}},"on":{{"on":{on}}}{dim}}}"#)
        };
        let dim = r#","dimming":{"brightness":50.2,"min_dim_level":0.2}"#;
        let rooms =
            [room("r1", "Salon", r#"{"rid":"d1","rtype":"device"},{"rid":"d2","rtype":"device"}"#, "g1"), room("r2", "Mutfak", r#"{"rid":"d3","rtype":"device"}"#, "g2"), room("r3", "Boş", "", "g3")];
        let zones = room("z1", "Köşe", r#"{"rid":"l2","rtype":"light"},{"rid":"l3","rtype":"light"}"#, "g4");
        let lights = [light("l1", "d1", "Tavan", true, dim), light("l2", "d2", "Abajur", false, dim), light("l3", "d3", "Priz", true, "")];
        let grouped = [("g1", true, dim), ("g2", true, ""), ("g3", false, dim), ("g4", true, dim)].map(|(i, on, d)| format!(r#"{{"id":"{i}","type":"grouped_light","on":{{"on":{on}}}{d}}}"#));
        let zigbee = [("d1", "connected"), ("d2", "connectivity_issue")].map(|(d, s)| format!(r#"{{"id":"q{d}","owner":{{"rid":"{d}","rtype":"device"}},"status":"{s}"}}"#));
        ([list(&rooms.join(",")), list(&zones)], [list(&lights.join(",")), list(&grouped.join(",")), list(&zigbee.join(","))])
    }

    #[test]
    fn only_addresses_at_home() {
        for ok in ["192.168.1.20", " 10.0.0.2 ", "172.16.0.1", "172.31.255.1", "169.254.3.4"] {
            assert!(Lan::read(ok).is_some(), "{ok}");
        }
        for no in [
            "",
            "8.8.8.8",
            "172.32.0.1",
            "172.15.0.1",
            "127.0.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "192.168.1",
            "192.168.1.20:443",
            "192.168.1.20/x",
            "bridge.local",
            "http://192.168.1.20",
            "::1",
            "fe80::1",
            "192.168.1.20@evil.test",
        ] {
            assert_eq!(Lan::read(no), None, "{no}");
        }
    }
    #[test]
    fn a_bridge_lets_us_in_or_not() {
        assert_eq!(introduction(), r#"{"devicetype":"smooth#pc","generateclientkey":true}"#);
        assert!(welcome(r#"[{"error":{"type":101,"address":"","description":"link button not pressed"}}]"#) == Welcome::Press);
        assert!(welcome(r#"[{"success":{"username":"a4e08834-0893-4013-b646-738582ec15c9","clientkey":"8C7F"}}]"#) == Welcome::Key("a4e08834-0893-4013-b646-738582ec15c9".into(), None));
        for no in ["", "[]", "{}", r#"[{"error":{"type":7}}]"#, r#"[{"success":{"username":"a\r\nHost: evil"}}]"#, r#"[{"success":{"username":""}}]"#] {
            assert!(welcome(no) == Welcome::No, "{no}");
        }
    }
    #[test]
    fn a_secret_is_kept_and_not_told() {
        let s = Secret { key: "abcdefgh-1234".into(), print: std::array::from_fn(|i| i as u8 * 7), stream: Some([9; 16]) };
        assert_eq!(Secret::read(&s.write()), Some(s.clone()));
        assert!(!format!("{s:?}").contains("abcd"));
        for bad in [&b""[..], b"{}", br#"{"key":"abcdefgh","print":"00"}"#, &s.write()[1..]] {
            assert_eq!(Secret::read(bad), None);
        }
    }
    #[test]
    fn a_home_is_put_together() {
        let (places, states) = home();
        let h = Home::read(&places, &states);
        let names: Vec<_> = h.groups.iter().map(|g| (g.name.as_str(), g.zone, g.lights.iter().map(|l| l.name.as_str()).collect::<Vec<_>>())).collect();
        assert_eq!(names, [("Mutfak", false, vec!["Priz"]), ("Salon", false, vec!["Abajur", "Tavan"]), ("Köşe", true, vec!["Abajur", "Priz"])]);
        let salon = &h.groups[1];
        assert_eq!((salon.id.as_str(), salon.on, salon.level), ("g1", true, Some(0.502)));
        assert_eq!((salon.lights[0].there, salon.lights[1].there, h.groups[0].lights[0].there), (false, true, true));
        assert_eq!((h.groups[0].level, h.groups[0].lights[0].level), (None, None));
        assert_eq!(Home::read(&Default::default(), &states), Home::default());
    }
    #[test]
    fn odd_answers_are_no_data() {
        for bad in ["", "null", "[]", "{}", r#"{"data":{}}"#, r#"{"errors":[{"description":"x"}]}"#] {
            assert_eq!(data(bad), None, "{bad}");
        }
        let (places, mut states) = home();
        for l in &mut states[0] {
            l["id"] = json!("../../api");
        }
        assert_eq!(Home::read(&places, &states).groups, []);
        states[0] = vec![json!(7), json!({"id": "l1"}), json!({"id": "l1", "on": {"on": "yes"}}), Value::Null];
        states[1].push(json!([]));
        assert_eq!(Home::read(&places, &states).groups, []);
    }
    #[test]
    fn asks_in_its_words() {
        assert_eq!(Target::Light("l1".into()).path(), "/clip/v2/resource/light/l1");
        assert_eq!(Target::Group("g1".into()).path(), "/clip/v2/resource/grouped_light/g1");
        let bodies = [Change::On(false), Change::Level(0.5, false), Change::Level(0.5, true), Change::Level(0.0, false), Change::Level(7.0, false)].map(|c| c.body());
        assert_eq!(
            bodies,
            [
                r#"{"on":{"on":false}}"#,
                r#"{"dimming":{"brightness":50.0}}"#,
                r#"{"on":{"on":true},"dimming":{"brightness":50.0}}"#,
                r#"{"dimming":{"brightness":1.0}}"#,
                r#"{"dimming":{"brightness":100.0}}"#
            ]
        );
    }
    #[test]
    fn a_dragged_slider_does_not_flood_the_bridge() {
        let (t, start) = (Target::Light("l1".into()), Instant::now());
        let mut q = Queue::default();
        let mut sent = vec![];
        // A second of dragging, a value every ten milliseconds, and then it is let go.
        for i in 0..200u64 {
            let now = start + Duration::from_millis(i * 10);
            if i <= 100 {
                q.push(t.clone(), Change::Level(i as f32 / 100.0, i == 0));
            }
            sent.extend(q.next(now).map(|s| s.1));
        }
        assert!(sent.len() <= 7, "{sent:?}");
        assert_eq!((sent.first(), sent.last()), (Some(&Change::Level(0.0, true)), Some(&Change::Level(1.0, false))));
        assert!(q.is_empty() && q.wait(start).is_none());
    }
    #[test]
    fn a_switch_does_not_wait_and_overrides() {
        let (t, now) = (Target::Group("g1".into()), Instant::now());
        let mut q = Queue::default();
        q.push(t.clone(), Change::Level(0.3, true));
        assert!(q.next(now).is_some());
        q.push(t.clone(), Change::Level(0.4, true));
        q.push(t.clone(), Change::Level(0.6, false));
        assert_eq!(q.waiting, [(t.clone(), Change::Level(0.6, true))], "still has to be lit");
        assert_eq!((q.next(now), q.wait(now)), (None, Some(Duration::from_millis(400))));
        q.push(t.clone(), Change::On(false));
        assert_eq!((q.next(now), q.wait(now)), (Some((t.clone(), Change::On(false))), None));
        // Refused by a busy bridge: again, but not over something newer.
        q.again(t.clone(), Change::On(false));
        q.again(t.clone(), Change::On(true));
        assert_eq!(q.rest(), [(t.clone(), Change::On(false))]);
        q.push(t.clone(), Change::Level(0.7, false));
        q.again(t.clone(), Change::Level(0.2, true));
        assert_eq!(q.rest(), [(t, Change::Level(0.7, true))]);
    }
    #[test]
    fn a_colour_goes_to_every_lamp_that_can_show_it() {
        let (both, white) = (Can { white: true, color: true }, Can { white: true, color: false });
        let (warm, red) = (Tint::White(2700), Tint::Color([255, 0, 0]));
        let l = |id: &str, on, there, can| Light { id: id.into(), on, there, can, tint: Some(warm), ..Default::default() };
        let mut room = Group {
            id: "g".into(),
            on: true,
            lights: vec![l("a", true, true, both), l("b", false, true, both), l("c", true, true, white), l("d", true, false, both), l("e", true, true, Can::default())],
            ..Default::default()
        };
        room.shine();
        assert_eq!((room.can, room.tint), (both, Some(warm)));
        let lamp = Group { id: "A:1".into(), on: true, can: both, tint: Some(red), ..Default::default() };
        let mut h = Home { groups: vec![room, lamp] };
        assert_eq!(together_tint(h.groups.iter()), (both, None), "they differ");
        let to = |id: &str, lit| (Target::Light(id.into()), Change::Tint(red, lit));
        assert_eq!(spread(h.groups.iter(), &Target::Group("g".into()), Change::Tint(red, false)), Some(vec![to("a", false)]), "the one that is off stays off");
        let mut dark = h.groups[0].clone();
        dark.on = false;
        dark.lights.iter_mut().for_each(|l| l.on = false);
        assert_eq!(spread([dark].iter(), &Target::Group("g".into()), Change::Tint(red, false)), Some(vec![to("a", true), to("b", true)]));
        assert_eq!(spread(h.groups.iter(), &Target::Group("A:1".into()), Change::Tint(red, false)), None);
        assert_eq!(spread(h.groups.iter(), &Target::Group("g".into()), Change::On(true)), None);
        let all = spread(h.groups.iter(), &Target::Group(ALL.into()), Change::Tint(warm, false)).unwrap();
        assert_eq!(all.len(), 3);
        for (t, c) in all {
            h.apply(&t, c);
        }
        assert_eq!((together_tint(h.groups.iter()).1, h.groups[0].lights[1].on), (Some(warm), false));
        // Red but for the one that has only white.
        h.apply(&Target::Light("a".into()), Change::Tint(red, false));
        assert_eq!((h.groups[0].tint, h.groups[0].lights[0].tint), (None, Some(red)));
        assert_eq!(Change::Tint(warm, true).body(), r#"{"color_temperature":{"mirek":370},"on":{"on":true}}"#);
    }
    #[test]
    fn a_colour_and_a_level_do_not_push_each_other_out() {
        let (t, now) = (Target::Light("l".into()), Instant::now());
        let (warm, red) = (Tint::White(2700), Tint::Color([255, 0, 0]));
        let mut q = Queue::default();
        q.push(t.clone(), Change::Level(0.3, true));
        q.push(t.clone(), Change::Tint(warm, true));
        q.push(t.clone(), Change::Tint(red, false));
        assert_eq!(q.waiting, [(t.clone(), Change::Level(0.3, true)), (t.clone(), Change::Tint(red, true))]);
        assert!(q.next(now).is_some());
        q.again(t.clone(), Change::Level(0.3, true));
        assert_eq!(q.waiting.len(), 2);
        q.push(t.clone(), Change::On(false));
        assert_eq!(q.rest(), [(t, Change::On(false))]);
    }
    #[test]
    fn all_lights_go_together() {
        let light = Light { id: "l".into(), name: "l".into(), on: true, level: None, there: true, ..Default::default() };
        let g = |id: &str, zone, on, level, lights: &[&Light]| Group { id: id.into(), name: id.into(), zone, on, level, lights: lights.iter().map(|l| (*l).clone()).collect(), ..Default::default() };
        // A room and a zone of the bridge, a plug, and two of another maker.
        let all = [
            g("room", false, true, Some(0.4), &[&light]),
            g("zone", true, true, Some(0.9), &[&light]),
            g("plug", false, false, None, &[&light]),
            g("A:1", false, true, Some(0.8), &[]),
            g("B:2", false, false, Some(0.1), &[]),
        ];
        let (n, on, level) = together(all.iter()).unwrap();
        assert_eq!((n, on, (level.unwrap() * 100.0).round()), (4, true, 60.0));
        let t = |id: &str| Target::Group(id.into());
        let level = |on| Change::Level(0.5, on);
        assert_eq!(each(all.iter(), level(false)), [(t("room"), level(false)), (t("A:1"), level(false))]);
        let dark: Vec<_> = all.iter().cloned().map(|g| Group { on: false, ..g }).collect();
        assert_eq!(each(dark.iter(), level(true)), [(t("room"), level(true)), (t("plug"), Change::On(true)), (t("A:1"), level(true)), (t("B:2"), level(true))]);
        assert_eq!(each(all.iter(), Change::On(false)).len(), 4);
        // Without a room the zones have to do; one alone needs nobody to go with.
        assert_eq!(each([&all[1], &all[3]].into_iter(), Change::On(true)).len(), 2);
        assert_eq!((together(all[..2].iter()), together([].iter())), (None, None));
        // All off: where they were.
        assert_eq!(together([g("A:1", false, false, Some(0.2), &[]), g("B:2", false, false, Some(0.4), &[])].iter()).map(|x| (x.1, x.2.is_some())), Some((false, true)));
    }
    #[test]
    fn what_was_asked_shows_at_once() {
        let (places, states) = home();
        let mut h = Home::read(&places, &states);
        h.apply(&Target::Group("g1".into()), Change::On(false));
        let on = |h: &Home| h.groups.iter().map(|g| (g.on, g.lights.iter().map(|l| l.on).collect::<Vec<_>>())).collect::<Vec<_>>();
        assert_eq!(on(&h), [(true, vec![true]), (false, vec![false, false]), (true, vec![false, true])]);
        // In the room and in the zone.
        h.apply(&Target::Light("l3".into()), Change::On(false));
        assert_eq!(on(&h), [(false, vec![false]), (false, vec![false, false]), (false, vec![false, false])]);
        h.apply(&Target::Light("l1".into()), Change::Level(0.9, true));
        assert_eq!((h.state(&Target::Light("l1".into())), h.groups[1].on), (Some((true, Some(0.9))), true));
        h.apply(&Target::Light("l3".into()), Change::Level(0.9, true));
        assert_eq!(h.state(&Target::Light("l3".into())), Some((true, None)), "it has no level");
        h.apply(&Target::Light("nobody".into()), Change::On(true));
        // The bridge still tells how it was.
        let mut late = Home::read(&places, &states);
        late.keep(&h, &Target::Light("l1".into()));
        assert_eq!(late.state(&Target::Light("l1".into())), Some((true, Some(0.9))));
        h.apply(&Target::Group("g4".into()), Change::Level(0.1, true));
        late.keep(&h, &Target::Group("g4".into()));
        assert_eq!(late.state(&Target::Group("g4".into())), Some((true, Some(0.1))));
        assert_eq!(late.state(&Target::Light("l3".into())), Some((true, None)));
    }
    #[test]
    fn a_room_is_as_bright_as_its_lights_after_they_went_with_a_screen() {
        let l = |id: &str, level| Light { id: id.into(), on: true, level: Some(level), there: true, ..Default::default() };
        let room = |v| Home { groups: vec![Group { id: "g".into(), on: true, level: Some(v), lights: vec![l("a", v), l("b", v)], ..Default::default() }] };
        let (before, mut seen, g) = (room(0.8), room(0.1), Target::Group("g".into()));
        ["a", "b"].into_iter().for_each(|id| seen.keep(&before, &Target::Light(id.into())));
        assert!(seen.is(&g, true, Some(0.8)), "while they do");
        let mut after = room(0.1);
        assert!(!after.is(&Target::Light("a".into()), true, Some(0.8)));
        ["a", "b"].into_iter().for_each(|id| after.apply(&Target::Light(id.into()), Change::Both(Tint::White(2700), 0.8)));
        assert!(after.is(&g, true, Some(0.79)) && !after.is(&g, false, None), "and when they have it back");
    }
    #[test]
    fn a_lamp_that_is_off_stays_off_when_its_room_is_dimmed() {
        let l = |id: &str, on, level| Light { id: id.into(), on, level: Some(level), there: true, ..Default::default() };
        let room = |id: &str, zone, on| Group { id: id.into(), zone, on, level: Some(0.8), lights: vec![l("a", on, 0.8), l("b", false, 0.3)], ..Default::default() };
        let before = Home { groups: vec![room("g", false, true), room("z", true, true)] };
        let lamps = |h: &Home| h.groups.iter().flat_map(|g| &g.lights).map(|l| (l.on, l.level.unwrap())).collect::<Vec<_>>();
        let t = Target::Group("g".into());
        let mut h = before.clone();
        h.apply(&t, Change::Level(0.5, false));
        assert_eq!((lamps(&h), h.state(&t)), ([(true, 0.5), (false, 0.3)].repeat(2), Some((true, Some(0.5)))));
        // The bridge still tells how it was.
        let mut late = before.clone();
        late.keep(&h, &t);
        assert_eq!(lamps(&late), lamps(&h));
        // A room that is dark is lit as a whole, and so it is by its switch.
        let mut dark = Home { groups: vec![room("g", false, false)] };
        dark.apply(&t, Change::Level(0.5, true));
        assert_eq!(lamps(&dark), [(true, 0.5), (true, 0.5)]);
        h.apply(&Target::Light("b".into()), Change::Both(Tint::White(2700), 0.3));
        assert_eq!(lamps(&h), [(true, 0.5), (false, 0.3)].repeat(2));
        h.apply(&t, Change::On(true));
        assert_eq!(lamps(&h), [(true, 0.5), (true, 0.3)].repeat(2));
    }
    #[test]
    fn an_area_knows_its_lights_and_where_they_are() {
        let list = |s: &str| serde_json::from_str::<Vec<Value>>(s).unwrap();
        let id = "1a8d99cc-967b-44f2-9202-43f976c0fa6b";
        let areas = list(&format!(
            r#"[{{"id":"{id}","status":"active","channels":[{{"channel_id":0,"position":{{"x":-0.8,"y":1,"z":0}},"members":[{{"service":{{"rid":"e1"}}}}]}},{{"channel_id":1,"position":{{"x":7}},"members":[{{"service":{{"rid":"e2"}}}},{{"service":{{"rid":"gone"}}}}]}}]}},{{"id":"short","channels":[]}},{{"id":"{id}"}}]"#
        ));
        let services = list(r#"[{"id":"e1","owner":{"rid":"d1"}},{"id":"e2","owner":{"rid":"d2"}}]"#);
        let lights = list(r#"[{"id":"l1","owner":{"rid":"d1"}},{"id":"l2","owner":{"rid":"d2"}},{"id":"l3"}]"#);
        let all = Area::read(&[areas, services, lights]);
        let channel = |id, x, l: &str| Channel { id, x, lights: vec![l.into()] };
        assert_eq!(all, [Area { id: id.into(), busy: true, channels: vec![channel(0, -0.8, "l1"), channel(1, 1.0, "l2")] }]);
        let of = |name: &str, ids: &[&str]| Area { id: name.into(), channels: ids.iter().map(|i| channel(0, 0.0, i)).collect(), ..Default::default() };
        let best = |wanted: &[&str]| Area::best(vec![of("wide", &["l1", "l2", "l3"]), of("two", &["l1", "l2"])], &wanted.iter().map(|w| w.to_string()).collect::<Vec<_>>()).map(|a| a.id);
        assert_eq!([best(&["l1"]), best(&["l1", "l3"]), best(&["x"])], [Some("two".into()), Some("wide".into()), None]);
        let f = all[0].frame(5, &[(1, [1.0, 0.0, 0.5])]);
        assert_eq!((f.len(), &f[..16], &f[52..]), (16 + 36 + 7, &b"HueStream\x02\x00\x05\x00\x00\x00\x00"[..], &[1, 255, 255, 0, 0, 127, 255][..]));
    }
    #[test]
    fn an_older_key_still_opens() {
        let old = format!(r#"{{"key":"abcdefgh-1234","print":"{}"}}"#, "07".repeat(32));
        assert_eq!(Secret::read(old.as_bytes()), Some(Secret { key: "abcdefgh-1234".into(), print: [7; 32], stream: None }));
    }
    #[test]
    fn a_lamp_that_goes_with_the_screen_hears_only_the_last() {
        let (mut q, now, t) = (Queue::default(), Instant::now(), Target::Light("a".into()));
        q.push(t.clone(), Change::Show([255, 0, 0], 0.5, true));
        q.push(t.clone(), Change::Show([0, 0, 255], 1.0, false));
        let (_, c) = q.next(now).unwrap();
        assert_eq!(c, Change::Show([0, 0, 255], 1.0, true), "it still has to be lit");
        let v: Value = serde_json::from_str(&c.body()).unwrap();
        assert_eq!((v["dimming"]["brightness"].as_f64(), v["on"]["on"].as_bool(), v["dynamics"]["duration"].as_u64()), (Some(100.0), Some(true), Some(300)));
        let sides = Change::Sides(Some(crate::govee::Parts::new([&[[1; 3]], &[[2; 3]]], 3, false)));
        // What it had comes back in one order, whatever was still waiting, and only a later level counts after it.
        let mut back = Queue::default();
        let both = Change::Both(Tint::White(2700), 0.47);
        [Change::Level(0.9, false), Change::Show([1; 3], 0.1, false), both, both, Change::Level(0.5, false)].into_iter().for_each(|c| back.push(t.clone(), c));
        assert_eq!(back.rest(), [(t.clone(), both), (t.clone(), Change::Level(0.5, false))]);
        let v: Value = serde_json::from_str(&both.body()).unwrap();
        assert_eq!((v["color_temperature"]["mirek"].as_u64(), v["dimming"]["brightness"].as_f64()), (Some(370), Some(47.0)));
        let mut two = Queue::default();
        // Dimmed by hand while the colours keep coming.
        let group = Target::Group("g".into());
        two.push(group.clone(), sides);
        assert_eq!(two.next(now).unwrap().1, sides);
        two.push(group.clone(), Change::Level(0.3, false));
        two.push(group.clone(), sides);
        assert_eq!(two.next(now + Duration::from_millis(10)).unwrap().1, Change::Level(0.3, false));
        assert_eq!(two.rest().len(), 1);
        [sides, sides, Change::Sides(None), Change::Level(0.4, false)].into_iter().for_each(|c| two.push(t.clone(), c));
        assert_eq!(two.rest(), [(t.clone(), Change::Sides(None)), (t.clone(), Change::Level(0.4, false))], "the end of it is not lost");
        q.push(t.clone(), Change::Show([9, 9, 9], 0.2, false));
        assert_eq!(q.next(now), None, "not so fast");
        // At the end it gets back what it had, and nothing of the screen comes after that.
        q.push(t.clone(), Change::Tint(Tint::White(2700), false));
        q.push(t.clone(), Change::Level(0.4, false));
        assert_eq!(q.rest().iter().map(|w| w.1).collect::<Vec<_>>(), [Change::Tint(Tint::White(2700), false), Change::Level(0.4, false)]);
    }
    #[test]
    fn lights_of_two_makers_become_one() {
        let light = |id: &str, on, level, there| Light { id: id.into(), name: id.into(), on, level, there, ..Default::default() };
        let room = |id: &str, zone, lights: Vec<Light>| Group { id: id.into(), name: id.into(), zone, lights, ..Default::default() };
        let groups = [
            room("zone", true, vec![light("a", true, Some(0.4), true), light("z", true, None, true)]),
            room("room", false, vec![light("a", true, Some(0.4), true), light("b", false, None, true)]),
            room("hall", false, vec![light("c", true, Some(1.0), true), light("d", true, Some(1.0), false)]),
            Group { on: true, level: Some(0.8), ..room("AA:BB", false, vec![]) },
        ];
        let all = || groups.iter();
        assert_eq!(
            singles(all()).iter().map(|s| (s.0.id.as_str(), s.1.id.as_str())).collect::<Vec<_>>(),
            [("room", "a"), ("room", "b"), ("hall", "c"), ("hall", "d"), ("AA:BB", "AA:BB"), ("zone", "z")]
        );
        let of = |ids: &[&str]| Merged { id: "m".into(), name: "B".into(), of: ids.iter().map(|i| i.to_string()).collect(), whole: vec![] };
        let m = of(&["a", "b", "AA:BB", "gone"]);
        assert_eq!(groups.iter().map(|g| m.swallows(g)).collect::<Vec<_>>(), [false, true, false, true]);
        let g = m.group(all()).unwrap();
        assert_eq!((g.lights.len(), g.on, (g.level.unwrap() * 10.0).round()), (3, true, 6.0));
        let (l, bulb) = (|i: &str| Target::Light(i.into()), Target::Group("AA:BB".into()));
        // What is off stays off, and nobody says anything to the rest of the home.
        assert_eq!(m.each(all(), Change::Level(0.5, false)), [(l("a"), Change::Level(0.5, false)), (bulb.clone(), Change::Level(0.5, false))]);
        // Without any that is on they are lit, also what cannot be dimmed.
        let dark = [room("room", false, vec![light("a", false, Some(0.4), true), light("b", false, None, true)])];
        assert_eq!(m.each(dark.iter(), Change::Level(0.5, false)), [(l("a"), Change::Level(0.5, true)), (l("b"), Change::On(true))]);
        assert_eq!(m.each(all(), Change::On(false)), [(l("a"), Change::On(false)), (l("b"), Change::On(false)), (bulb, Change::On(false))]);
        assert!(of(&["d"]).each(all(), Change::On(true)).is_empty(), "it has no power");
        assert_eq!(of(&["gone"]).group(all()), None);
    }
}
