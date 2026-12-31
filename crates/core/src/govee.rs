//! Lights of Govee, as they tell of themselves in the network at home (their LAN API), and what they are asked to do.
//! Each is a group of its own without lights in it, so that it can stand among the rooms of `hue`.
use crate::hue::{percent, Change, Group, Home, Lan};
use crate::tint::{Can, Tint};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// No answer is that long.
pub const LONGEST: usize = 2048;
/// Whoever says to be more than that is no home.
const MOST: usize = 32;
/// Nobody types more than that.
const TYPED: usize = 16;
/// So many questions in a row without an answer, and it is gone.
const PATIENCE: u8 = 3;

fn order(cmd: &str, data: Value) -> String {
    json!({ "msg": { "cmd": cmd, "data": data } }).to_string()
}
/// To all at once: who is there?
pub fn scan() -> String {
    order("scan", json!({ "account_topic": "reserve" }))
}
pub fn ask() -> String {
    order("devStatus", json!({}))
}
/// A level alone may leave it dark, so it is lit first.
pub fn orders(c: Change) -> Vec<String> {
    let turn = |on: bool| order("turn", json!({ "value": u8::from(on) }));
    let level = |v: f32| order("brightness", json!({ "value": percent(v) as u8 }));
    match c {
        Change::On(on) => vec![turn(on)],
        Change::Level(v, false) => vec![level(v)],
        Change::Level(v, true) => vec![turn(true), level(v)],
        Change::Tint(t, false) => vec![order("colorwc", t.govee())],
        Change::Tint(t, true) => vec![turn(true), order("colorwc", t.govee())],
        // One order instead of two, or it flickers. Black would be off.
        Change::Show(c, v, lit) => {
            let c = c.map(|x| (x as f32 * v.clamp(0.0, 1.0)).round() as u8);
            let c = if c.iter().all(|x| *x < 3) { [3; 3] } else { c };
            lit.then(|| turn(true)).into_iter().chain([order("colorwc", Tint::Color(c).govee())]).collect()
        }
        Change::Both(t, v) => vec![order("colorwc", t.govee()), level(v)],
        // Only `Pairs` knows how.
        Change::Sides(_) => vec![],
    }
}

/// How many parts the two bars have together, of models that are two bars on one cable. In the network they are one lamp, and they do
/// not tell which bar comes first. `name` begins with the model (`Lamps::home`).
pub fn pair(name: &str) -> Option<usize> {
    match name.split(' ').next()? {
        "H6046" | "H6047" | "H6048" => Some(20),
        "H6056" => Some(6),
        _ => None,
    }
}
/// Into so many parts at most, from top to bottom, a side of the screen is seen.
pub const ROWS: usize = 10;
/// A colour for each part of both bars, one bar after the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    of: [[u8; 3]; 2 * ROWS],
    each: usize,
}
impl Parts {
    /// `bars`: the first and the second, from top to bottom, in as many steps as there are. `flip`: their first part is at the bottom.
    pub fn new(bars: [&[[u8; 3]]; 2], each: usize, flip: bool) -> Parts {
        let each = each.clamp(1, ROWS);
        let mut of = [[0; 3]; 2 * ROWS];
        for (n, bar) in bars.iter().enumerate().filter(|b| !b.1.is_empty()) {
            let (rows, mut seen) = (bar.len(), [[0.0; 3]; ROWS]);
            for (k, c) in seen.iter_mut().enumerate().take(each) {
                // Only as much of a row as belongs to this part, or neighbours would share it and look alike.
                let mut sum = [0; 3];
                for (i, row) in bar.iter().enumerate() {
                    let share = ((k + 1) * rows).min((i + 1) * each).saturating_sub((k * rows).max(i * each));
                    (0..3).for_each(|n| sum[n] += row[n] as usize * share);
                }
                *c = sum.map(|v| v as f32 / rows as f32);
            }
            apart(&mut seen[..each]);
            for (k, c) in seen.iter().enumerate().take(each) {
                of[n * each + if flip { each - 1 - k } else { k }] = c.map(|v| v.round() as u8);
            }
        }
        Parts { of, each }
    }
    pub fn colours(&self) -> &[[u8; 3]] {
        &self.of[..2 * self.each]
    }
}
/// The parts of one bar shine into each other on the wall, so they are told more than is seen: stronger colours, and farther from what
/// they have in common. What is grey stays grey, and what is all one colour stays that.
fn apart(parts: &mut [[f32; 3]]) {
    const STRONGER: f32 = 1.4;
    const FARTHER: f32 = 1.5;
    let n = parts.len() as f32;
    let mean: [f32; 3] = std::array::from_fn(|i| parts.iter().map(|c| c[i]).sum::<f32>() / n);
    for c in parts {
        let far: [f32; 3] = std::array::from_fn(|i| (mean[i] + (c[i] - mean[i]) * FARTHER).clamp(0.0, 255.0));
        let max = far.into_iter().fold(0.0, f32::max);
        *c = far.map(|v| (max - (max - v) * STRONGER).max(0.0));
    }
}
/// Not in their papers: what they take from the program of Razer, a colour for each part.
fn parts(kind: u8, data: &[u8]) -> String {
    // What counts for the length is the data alone.
    let mut b = [&[0xbb][..], &(data.len() as u16).to_be_bytes(), &[kind], data].concat();
    b.push(b.iter().fold(0, |x, b| x ^ b));
    let mut text = crate::discord::base64url(&b).replace('-', "+").replace('_', "/");
    while text.len() % 4 != 0 {
        text.push('=');
    }
    order("razer", json!({ "pt": text }))
}
fn wake(on: bool) -> String {
    parts(0xb1, &[u8::from(on)])
}
/// The pairs that are being told a colour for each bar. After a minute without one they go back to what they did before, also when Smooth
/// is gone, so while the screen stands still they are told again.
#[derive(Default)]
pub struct Pairs(Vec<(String, String, Instant)>);
const AGAIN: Duration = Duration::from_secs(10);
impl Pairs {
    pub fn orders(&mut self, id: &str, model: &str, c: Change, now: Instant) -> Vec<String> {
        let known = self.0.iter().position(|p| p.0 == id);
        match (c, pair(model)) {
            (Change::Sides(Some(p)), Some(_)) => {
                let c = p.colours();
                let frame = parts(0xb0, &[&[0, c.len() as u8], c.as_flattened()].concat());
                match known {
                    Some(i) => {
                        self.0[i].1 = frame.clone();
                        vec![frame]
                    }
                    None => {
                        self.0.push((id.into(), frame.clone(), now));
                        vec![wake(true), frame]
                    }
                }
            }
            // How bright it is has nothing to do with it.
            (Change::Level(..), _) => orders(c),
            _ => known.map(|i| self.0.remove(i)).map(|_| wake(false)).into_iter().chain(orders(c)).collect(),
        }
    }
    /// How long until `again`.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.0.iter().map(|p| (p.2 + AGAIN).saturating_duration_since(now)).min()
    }
    pub fn again(&mut self, now: Instant) -> Vec<(String, [String; 2])> {
        let due = self.0.iter_mut().filter(|p| now >= p.2 + AGAIN);
        due.map(|p| {
            p.2 = now;
            (p.0.clone(), [wake(true), p.1.clone()])
        })
        .collect()
    }
    /// Those that still have to be let go, and how.
    pub fn end(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.0).into_iter().map(|p| (p.0, wake(false))).collect()
    }
}

/// The addresses somebody has typed, for lights that are not found by themselves. `None` if one of them is not an address at home.
pub fn addresses(s: &str) -> Option<Vec<Lan>> {
    let mut all = vec![];
    for a in s.split([',', ';', ' ']).filter(|a| !a.is_empty()) {
        let a = Lan::read(a)?;
        if !all.contains(&a) {
            all.push(a);
        }
    }
    (all.len() <= TYPED).then_some(all)
}
/// Does this rule of the Windows firewall, as it is kept in the registry, stop what comes in for the program? A lamp answers from a
/// port nobody has asked, so without leave the answer never gets here. Only the rules are looked at, not whether they count in this network.
pub fn stops(rule: &str, exe: &str) -> bool {
    let is = |k: &str, v: &str| rule.split('|').filter_map(|p| p.split_once('=')).any(|(a, b)| a.eq_ignore_ascii_case(k) && b.to_lowercase() == v.to_lowercase());
    let udp = is("Protocol", "17") || !rule.contains("|Protocol=");
    !exe.is_empty() && is("Action", "Block") && is("Active", "TRUE") && is("Dir", "In") && udp && is("App", exe)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Here { id: String, model: String },
    State { on: bool, level: Option<f32>, can: Can, tint: Option<Tint> },
}
/// Anybody in the network can send us something, so it is taken for nothing unless it is just as described.
pub fn read(b: &[u8]) -> Option<Said> {
    let v: Value = serde_json::from_slice(b.get(..b.len().min(LONGEST))?).ok()?;
    let d = v.pointer("/msg/data")?;
    let word = |k: &str, most: usize| {
        let s = d.get(k)?.as_str()?;
        let fine = (1..=most).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b':');
        fine.then(|| s.to_string())
    };
    match v.pointer("/msg/cmd")?.as_str()? {
        "scan" => Some(Said::Here { id: word("device", 40).filter(|i| i.contains(':'))?, model: word("sku", 16)? }),
        "devStatus" => {
            let on = match d.get("onOff")?.as_u64()? {
                0 => false,
                1 => true,
                _ => return None,
            };
            let level = d.get("brightness").and_then(Value::as_f64).filter(|b| (0.0..=100.0).contains(b));
            let (can, tint) = Tint::of_govee(d);
            Some(Said::State { on, level: level.map(|b| (b / 100.0) as f32), can, tint })
        }
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct State {
    on: bool,
    level: Option<f32>,
    can: Can,
    tint: Option<Tint>,
}
struct Lamp {
    id: String,
    model: String,
    at: Lan,
    state: Option<State>,
    missed: u8,
}
/// Those that have answered, and the addresses that were typed.
#[derive(Default)]
pub struct Lamps(Vec<Lamp>, Vec<Lan>);
impl Lamps {
    pub fn new(typed: Vec<Lan>) -> Lamps {
        Lamps(vec![], typed)
    }
    pub fn typed(&self) -> &[Lan] {
        &self.1
    }
    /// Where to ask next, if there is something new to know. The address is the one it came from, not the one it names.
    pub fn hear(&mut self, from: Lan, s: Said) -> Option<Lan> {
        match s {
            Said::Here { id, model } => {
                // The address was somebody else's before.
                self.0.retain(|l| l.at != from || l.id == id);
                if let Some(l) = self.0.iter_mut().find(|l| l.id == id) {
                    let moved = l.at != from;
                    l.at = from;
                    return moved.then_some(from);
                }
                (self.0.len() < MOST).then(|| self.0.push(Lamp { id, model, at: from, state: None, missed: 0 }))?;
                Some(from)
            }
            Said::State { on, level, can, tint } => {
                if let Some(l) = self.0.iter_mut().find(|l| l.at == from) {
                    (l.state, l.missed) = (Some(State { on, level, can, tint }), 0);
                } else if self.1.contains(&from) {
                    // It takes orders but does not say who it is.
                    let state = Some(State { on, level, can, tint });
                    self.0.push(Lamp { id: format!("ip:{from}"), model: "Govee".into(), at: from, state, missed: 0 });
                }
                None
            }
        }
    }
    /// All are about to be asked how they are.
    pub fn look(&mut self) -> Vec<Lan> {
        self.0.retain(|l| l.missed < PATIENCE);
        self.0.iter_mut().for_each(|l| l.missed += 1);
        let known: Vec<Lan> = self.0.iter().map(|l| l.at).collect();
        let new = self.1.iter().copied().filter(|a| !known.contains(a));
        known.iter().copied().chain(new).collect()
    }
    pub fn at(&self, id: &str) -> Option<Lan> {
        self.0.iter().find(|l| l.id == id).map(|l| l.at)
    }
    pub fn model(&self, id: &str) -> &str {
        self.0.iter().find(|l| l.id == id).map_or("", |l| &l.model)
    }
    /// They do not know the names they have in Govee's app, only their model.
    pub fn home(&self) -> Home {
        let mut groups: Vec<Group> = self
            .0
            .iter()
            .filter_map(|l| {
                let State { on, level, can, tint } = l.state?;
                let twin = self.0.iter().any(|x| x.model == l.model && x.id != l.id);
                let end = l.id.char_indices().rev().nth(4).map_or("", |c| &l.id[c.0..]);
                let name = if twin { format!("{} ({end})", l.model) } else { l.model.clone() };
                Some(Group { id: l.id.clone(), name, zone: false, on, level, lights: vec![], can, tint })
            })
            .collect();
        groups.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        Home { groups }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hue::Target;

    fn at(n: u8) -> Lan {
        Lan::read(&format!("192.168.1.{n}")).unwrap()
    }
    fn here(id: &str, model: &str) -> Said {
        Said::Here { id: id.into(), model: model.into() }
    }
    fn state(on: bool, level: f32) -> Said {
        Said::State { on, level: Some(level), can: Can::default(), tint: None }
    }

    #[test]
    fn two_bars_take_two_colours() {
        let (mut p, now) = (Pairs::default(), Instant::now());
        // Written out: BB, two bytes of length, what it is, the data, and all of it in one byte.
        assert_eq!(wake(true), order("razer", json!({ "pt": "uwABsQEK" })));
        assert_eq!(wake(false), order("razer", json!({ "pt": "uwABsQAL" })));
        let (red, blue) = ([255, 0, 0], [0, 0, 255]);
        let sides = Change::Sides(Some(Parts::new([&[red], &[blue]], 3, false)));
        let first = p.orders("a", "H6056", sides, now);
        // 2 + 6 * 3 = 0x14, and the colours cancel each other out: BB ^ 14 ^ B0 ^ 06, then three times FF twice.
        let bytes = [&[0xbb, 0, 0x14, 0xb0, 0, 6][..], &red.repeat(3), &blue.repeat(3), &[0xbb ^ 0x14 ^ 0xb0 ^ 6]].concat();
        let text = crate::discord::base64url(&bytes).replace('-', "+").replace('_', "/");
        assert_eq!(bytes.len() % 3, 1);
        assert_eq!(first, [wake(true), order("razer", json!({ "pt": format!("{text}==") }))]);
        assert_eq!(p.orders("a", "H6056", sides, now).len(), 1, "it is awake");
        // A picture that stands still.
        assert_eq!((p.wait(now), p.again(now).len()), (Some(AGAIN), 0));
        assert_eq!(p.again(now + AGAIN), [("a".to_string(), [wake(true), first[1].clone()])]);
        assert_eq!(p.wait(now + AGAIN), Some(AGAIN));
        // The level leaves it as it is, all else ends it first, once.
        assert_eq!(p.orders("a", "H6056", Change::Level(0.5, false), now).len(), 1);
        assert_eq!(p.orders("a", "H6056", Change::On(false), now), [wake(false), orders(Change::On(false)).remove(0)]);
        assert!(p.orders("a", "H6056", Change::Sides(None), now).is_empty() && p.wait(now).is_none());
        p.orders("a", "H6056", sides, now);
        assert_eq!((p.end(), p.end().len()), (vec![("a".to_string(), wake(false))], 0));
        assert!(p.orders("b", "H6076", sides, now).is_empty());
        assert_eq!([pair("H6056"), pair("H6046 (0A:1B)"), pair("H6076"), pair("")], [Some(6), Some(20), None, None]);
    }
    #[test]
    fn each_part_of_a_bar_has_its_piece_of_the_side() {
        let steps: [[u8; 3]; ROWS] = std::array::from_fn(|n| [n as u8 * 10; 3]);
        let of = |each, flip| Parts::new([&steps, &[[7; 3]]], each, flip).colours().iter().map(|c| c[0]).collect::<Vec<_>>();
        // Half as far again from their middle, 45, as they were seen.
        assert_eq!(of(5, false), [0, 15, 45, 75, 105, 7, 7, 7, 7, 7]);
        assert_eq!(of(5, true)[..5], [105, 75, 45, 15, 0]);
        assert_eq!((of(6, false).len(), of(10, false)[4..6].to_vec(), of(99, false).len(), of(0, false)), (12, vec![38, 53], 20, vec![45, 7]));
    }
    #[test]
    fn parts_of_a_bar_do_not_share_a_row_and_their_colours_are_clear() {
        // The lower half is another colour: with six parts none of them is a mixture.
        let two: [[u8; 3]; ROWS] = std::array::from_fn(|n| if n < 5 { [150, 100, 100] } else { [100, 100, 150] });
        let all = Parts::new([&two, &[[90; 3]]], 6, false);
        let c = all.colours();
        assert!(c[..3].iter().all(|x| *x == c[0]) && c[3..6].iter().all(|x| *x == c[5]));
        assert!(c[0][0] - c[0][2] > 100 && c[5][2] - c[5][0] > 100);
        // Nothing is made up where there is no colour.
        assert!(c[6..].iter().all(|x| *x == [90; 3]));
    }
    #[test]
    fn asks_in_their_words() {
        let same = |a: &str, b: &str| assert_eq!(serde_json::from_str::<Value>(a).unwrap(), serde_json::from_str::<Value>(b).unwrap());
        same(&scan(), r#"{"msg":{"cmd":"scan","data":{"account_topic":"reserve"}}}"#);
        same(&ask(), r#"{"msg":{"cmd":"devStatus","data":{}}}"#);
        let red = orders(Change::Tint(Tint::Color([255, 0, 0]), true));
        same(&red[1], r#"{"msg":{"cmd":"colorwc","data":{"color":{"r":255,"g":0,"b":0},"colorTemInKelvin":0}}}"#);
        let [off, dim, lit] = [Change::On(false), Change::Level(0.2, false), Change::Level(0.0, true)].map(orders);
        same(&off[0], r#"{"msg":{"cmd":"turn","data":{"value":0}}}"#);
        same(&dim[0], r#"{"msg":{"cmd":"brightness","data":{"value":20}}}"#);
        same(&lit[0], r#"{"msg":{"cmd":"turn","data":{"value":1}}}"#);
        same(&lit[1], r#"{"msg":{"cmd":"brightness","data":{"value":1}}}"#);
        assert_eq!((off.len(), dim.len(), lit.len()), (1, 1, 2));
    }
    #[test]
    fn reads_what_the_guide_shows() {
        let scan = br#"{"msg":{"cmd":"scan","data":{"ip":"192.168.1.23","device":"1F:80:C5:32:32:36:72:4E","sku":"H6076","bleVersionHard":"3.01.01"}}}"#;
        assert_eq!(read(scan), Some(here("1F:80:C5:32:32:36:72:4E", "H6076")));
        let status = br#"{"msg":{"cmd":"devStatus","data":{"onOff":1,"brightness":100,"color":{"r":255,"g":0,"b":0},"colorTemInKelvin":7200}}}"#;
        let can = Can { white: true, color: true };
        assert_eq!(read(status), Some(Said::State { on: true, level: Some(1.0), can, tint: Some(Tint::White(7200)) }));
    }
    #[test]
    fn addresses_are_typed_in_many_ways() {
        assert_eq!(addresses(" 192.168.1.23, 192.168.1.24;192.168.1.23  10.0.0.7 "), Some(vec![at(23), at(24), Lan::read("10.0.0.7").unwrap()]));
        assert_eq!(addresses(" "), Some(vec![]));
        for bad in ["8.8.8.8", "192.168.1", "192.168.1.23, H6076", "govee.local", "192.168.1.23:4003", "::1"] {
            assert_eq!(addresses(bad), None, "{bad}");
        }
        assert_eq!(addresses(&(0..99).map(|n| format!("10.0.0.{n} ")).collect::<String>()), None);
    }
    #[test]
    fn a_typed_one_is_asked_and_need_not_say_who_it_is() {
        let mut l = Lamps::new(vec![at(2), at(3)]);
        assert_eq!(l.look(), [at(2), at(3)]);
        l.hear(at(2), state(true, 0.4));
        l.hear(at(9), state(true, 0.4));
        assert_eq!(l.home().groups.iter().map(|g| (g.id.clone(), g.name.clone())).collect::<Vec<_>>(), [("ip:192.168.1.2".to_string(), "Govee".to_string())]);
        assert_eq!((l.at("ip:192.168.1.2"), l.look()), (Some(at(2)), vec![at(2), at(3)]));
        // Now it does.
        assert_eq!(l.hear(at(2), here("AA:1", "H1")), Some(at(2)));
        l.hear(at(2), state(true, 0.4));
        assert_eq!((l.home().groups.len(), l.home().groups[0].name.as_str()), (1, "H1"));
    }
    #[test]
    fn finds_the_rule_that_stops_us() {
        let rule = r"v2.10|Action=Block|Active=TRUE|Dir=In|Protocol=17|Profile=Public|App=C:\Users\Ayşe\Programs\Smooth\smooth.exe|Name=smooth.exe|Desc=smooth.exe|".replace(r"\\", r"\");
        let exe = r"c:\users\ayşe\programs\smooth\SMOOTH.exe".replace(r"\\", r"\");
        assert!(stops(&rule, &exe));
        for (a, b) in [("Block", "Allow"), ("TRUE", "FALSE"), ("Dir=In", "Dir=Out"), ("Protocol=17", "Protocol=6"), ("smooth.exe|Name", "other.exe|Name")] {
            assert!(!stops(&rule.replace(a, b), &exe), "{b}");
        }
        assert!(stops(&rule.replace("Protocol=17|", ""), &exe) && !stops(&rule, "") && !stops("", &exe) && !stops("App=|Action", ""));
    }
    #[test]
    fn odd_answers_are_nothing() {
        for bad in [
            "",
            "null",
            "{}",
            "{\"msg\":[]}",
            r#"{"msg":{"cmd":"scan","data":{"device":"","sku":"H1"}}}"#,
            r#"{"msg":{"cmd":"scan","data":{"device":"a:b","sku":"H1\n<b>"}}}"#,
            r#"{"msg":{"cmd":"scan","data":{"device":"abc","sku":"H1"}}}"#,
            r#"{"msg":{"cmd":"devStatus","data":{"onOff":7}}}"#,
            r#"{"msg":{"cmd":"devStatus","data":{"brightness":7}}}"#,
            r#"{"msg":{"cmd":"scan","data":{"account_topic":"reserve"}}}"#,
        ] {
            assert_eq!(read(bad.as_bytes()), None, "{bad}");
        }
        assert_eq!(read(br#"{"msg":{"cmd":"devStatus","data":{"onOff":0,"brightness":900}}}"#), Some(Said::State { on: false, level: None, can: Can::default(), tint: None }));
        assert_eq!(read(&vec![b'['; 100_000]), None);
    }
    #[test]
    fn each_is_a_card_once_its_state_is_known() {
        let mut l = Lamps::default();
        assert_eq!(l.hear(at(2), here("AA:BB:CC", "H6159")), Some(at(2)));
        assert_eq!(l.hear(at(2), here("AA:BB:CC", "H6159")), None, "known");
        assert_eq!(l.home().groups, []);
        l.hear(at(2), state(true, 0.4));
        l.hear(at(9), state(true, 0.1));
        let h = l.home();
        assert_eq!((h.groups.len(), h.groups[0].name.as_str()), (1, "H6159"));
        assert_eq!(h.state(&Target::Group("AA:BB:CC".into())), Some((true, Some(0.4))));
        l.hear(at(3), here("AA:BB:DD", "H6159"));
        l.hear(at(3), state(false, 1.0));
        assert_eq!(l.home().groups.iter().map(|g| g.name.clone()).collect::<Vec<_>>(), ["H6159 (BB:CC)", "H6159 (BB:DD)"]);
    }
    #[test]
    fn follows_one_that_moves_and_forgets_one_that_is_gone() {
        let mut l = Lamps::default();
        l.hear(at(2), here("AA:1", "H1"));
        l.hear(at(2), state(true, 0.4));
        assert_eq!((l.hear(at(5), here("AA:1", "H1")), l.at("AA:1")), (Some(at(5)), Some(at(5))));
        l.hear(at(5), here("BB:2", "H2"));
        assert_eq!((l.at("AA:1"), l.at("BB:2")), (None, Some(at(5))));
        for _ in 0..PATIENCE {
            assert_eq!(l.look(), [at(5)]);
        }
        assert_eq!(l.look(), []);
        (0..=255).for_each(|n| {
            l.hear(at(n), here(&format!("C:{n}"), "H3"));
        });
        assert_eq!(l.0.len(), MOST);
    }
}
