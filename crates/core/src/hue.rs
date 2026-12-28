//! Lights of Philips Hue, as their bridge tells of them (CLIP API v2), and what it is asked to do.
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
}
/// The key is for nobody's eyes, not even in a log.
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}
impl Secret {
    pub fn write(&self) -> Vec<u8> {
        let print: String = self.print.iter().map(|b| format!("{b:02x}")).collect();
        json!({ "key": self.key, "print": print }).to_string().into_bytes()
    }
    pub fn read(b: &[u8]) -> Option<Secret> {
        let v: Value = serde_json::from_slice(b).ok()?;
        let hex = v.get("print")?.as_str().filter(|p| p.len() == 64 && p.is_ascii())?;
        let mut print = [0; 32];
        for (i, b) in print.iter_mut().enumerate() {
            *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
        }
        Some(Secret { key: key(v.get("key")?.as_str()?)?, print })
    }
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
    Key(String),
    /// Nobody has pressed the button yet.
    Press,
    No,
}
pub fn welcome(text: &str) -> Welcome {
    let v: Value = serde_json::from_str(text).unwrap_or_default();
    let first = v.get(0).unwrap_or(&Value::Null);
    if let Some(k) = first.pointer("/success/username").and_then(Value::as_str).and_then(key) {
        return Welcome::Key(k);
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
    pub fn body(&self) -> String {
        match self {
            Change::On(on) => json!({ "on": { "on": on } }),
            Change::Level(v, false) => json!({ "dimming": { "brightness": percent(*v) } }),
            Change::Level(v, true) => json!({ "on": { "on": true }, "dimming": { "brightness": percent(*v) } }),
        }
        .to_string()
    }
}

/// What is still to be sent. A slider that is dragged says more than the bridge can bear, so of the levels only the last counts;
/// that one is never lost.
#[derive(Default)]
pub struct Queue {
    waiting: Vec<(Target, Change)>,
    sent: Vec<(Target, Instant)>,
}
impl Queue {
    pub fn push(&mut self, t: Target, c: Change) {
        let mut c = c;
        self.waiting.retain(|(x, old)| {
            let over = *x == t && (matches!(c, Change::On(_)) || matches!(old, Change::Level(..)));
            // The level that was to light it was never sent.
            if let (true, Change::Level(_, true), Change::Level(_, lit)) = (over, *old, &mut c) {
                *lit = true;
            }
            !over
        });
        self.waiting.push((t, c));
    }
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }
    fn left(&self, t: &Target, c: &Change, now: Instant) -> Duration {
        let last = self.sent.iter().find(|s| s.0 == *t).filter(|_| matches!(c, Change::Level(..)));
        last.map_or(Duration::ZERO, |s| (s.1 + t.gap()).saturating_duration_since(now))
    }
    /// How long until something may be sent.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.waiting.iter().map(|(t, c)| self.left(t, c, now)).min()
    }
    pub fn next(&mut self, now: Instant) -> Option<(Target, Change)> {
        let i = self.waiting.iter().position(|(t, c)| self.left(t, c, now).is_zero())?;
        let (t, c) = self.waiting.remove(i);
        self.sent.retain(|s| s.0 != t);
        self.sent.push((t.clone(), now));
        Some((t, c))
    }
    /// The bridge was too busy: later, unless something newer has come since.
    pub fn again(&mut self, t: Target, c: Change) {
        match self.waiting.iter_mut().find(|w| w.0 == t) {
            None => self.waiting.push((t, c)),
            // It was to be lit, and that still has to happen.
            Some((_, Change::Level(_, lit))) => *lit |= matches!(c, Change::On(true) | Change::Level(_, true)),
            Some(_) => {}
        }
    }
    /// All that is left, without waiting.
    pub fn rest(&mut self) -> Vec<(Target, Change)> {
        std::mem::take(&mut self.waiting)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub id: String,
    pub name: String,
    pub on: bool,
    /// 0–1; `None` if it cannot be dimmed.
    pub level: Option<f32>,
    /// The bridge can reach it. One that has no power cannot be.
    pub there: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub zone: bool,
    /// At least one of its lights is.
    pub on: bool,
    pub level: Option<f32>,
    pub lights: Vec<Light>,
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
                Some((owner, Light { id: id(l)?, name: name(l), on, level, there }))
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
                    (!lights.is_empty()).then(|| Group { id, name: name(p), zone, on, level, lights })
                })
                .collect();
            found.iter_mut().for_each(|g| g.lights.sort_by_key(|l| l.name.to_lowercase()));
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
    /// What `old` says of it counts more, because it was changed a moment ago.
    pub fn keep(&mut self, old: &Home, t: &Target) {
        let mut copy = |id: &str| {
            let Some(was) = old.groups.iter().flat_map(|g| &g.lights).find(|l| l.id == id) else { return };
            self.lights_mut().filter(|l| l.id == id).for_each(|l| (l.on, l.level) = (was.on, was.level));
        };
        match t {
            Target::Light(id) => {
                copy(id);
                self.groups.iter_mut().filter(|g| g.lights.iter().any(|l| l.id == *id)).for_each(Group::count);
            }
            Target::Group(id) => {
                let Some(was) = old.groups.iter().find(|g| g.id == *id) else { return };
                self.groups.iter_mut().filter(|g| g.id == *id).for_each(|g| (g.on, g.level) = (was.on, was.level));
                // Its lights were switched with it.
                for l in &was.lights {
                    self.lights_mut().filter(|x| x.id == l.id).for_each(|x| x.on = l.on);
                }
            }
        }
    }
    /// Show at once what was just asked for. A light can be in a room and in zones.
    pub fn apply(&mut self, t: &Target, c: Change) {
        let set = |on: &mut bool, level: &mut Option<f32>| match c {
            Change::On(v) => *on = v,
            Change::Level(v, _) => (*on, *level) = (true, level.map(|_| v)),
        };
        match t {
            Target::Group(id) => {
                let Some(g) = self.groups.iter_mut().find(|g| g.id == *id) else { return };
                set(&mut g.on, &mut g.level);
                let on = g.on;
                let ids: Vec<String> = g.lights.iter().filter(|l| l.there).map(|l| l.id.clone()).collect();
                self.lights_mut().filter(|l| ids.contains(&l.id)).for_each(|l| l.on = on);
                self.groups.iter_mut().filter(|g| g.id != *id).for_each(Group::count);
            }
            Target::Light(id) => {
                self.lights_mut().filter(|l| l.id == *id).for_each(|l| set(&mut l.on, &mut l.level));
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(welcome(r#"[{"success":{"username":"a4e08834-0893-4013-b646-738582ec15c9","clientkey":"8C7F"}}]"#) == Welcome::Key("a4e08834-0893-4013-b646-738582ec15c9".into()));
        for no in ["", "[]", "{}", r#"[{"error":{"type":7}}]"#, r#"[{"success":{"username":"a\r\nHost: evil"}}]"#, r#"[{"success":{"username":""}}]"#] {
            assert!(welcome(no) == Welcome::No, "{no}");
        }
    }
    #[test]
    fn a_secret_is_kept_and_not_told() {
        let s = Secret { key: "abcdefgh-1234".into(), print: std::array::from_fn(|i| i as u8 * 7) };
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
}
