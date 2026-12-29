//! How much is left in the batteries of mice, headsets and phones, from what they and Windows say. No number is better than a wrong one:
//! what is not understood, or could belong to another device, is nothing.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    Headset,
    Mouse,
    Keyboard,
    Gamepad,
    Phone,
    #[default]
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Power {
    pub percent: u8,
    /// `false` if it was worked out from something else, such as the voltage.
    pub exact: bool,
    pub charging: bool,
}
impl Power {
    /// One to five.
    pub fn bars(&self) -> u8 {
        self.percent.div_ceil(20).clamp(1, 5)
    }
    pub fn state(&self) -> State {
        match self.percent {
            50.. => State::Good,
            26.. => State::Fair,
            _ => State::Poor,
        }
    }
    /// The current that charges a battery raises its voltage, so what is worked out from that is too much.
    fn rough(&self) -> bool {
        self.charging && !self.exact
    }
    pub fn call(&self) -> Call {
        match self.percent {
            _ if self.charging => Call::Charging,
            31.. => Call::Quiet,
            16.. => Call::Soon,
            _ => Call::Now,
        }
    }
    pub fn low(&self) -> bool {
        self.bars() == 1 && !self.charging
    }
}
/// What a small ring says about a battery. It has no colour until there is something to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Quiet,
    Charging,
    Soon,
    Now,
}
/// How well off a battery is, for its colour. The word about a low one comes later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Good,
    Fair,
    Poor,
}
/// A device whose battery is known.
#[derive(Clone, Debug, PartialEq)]
pub struct Gauge {
    /// Stays the same from one look to the next.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub power: Power,
    /// Its microphone was switched off, by the button on it.
    pub muted: bool,
}
impl Gauge {
    /// `Arctis Nova 7: %64, şarj oluyor, mikrofonu kapalı`
    pub fn said(&self) -> String {
        self.level() + if self.muted { ", mikrofonu kapalı" } else { "" }
    }
    fn level(&self) -> String {
        let p = self.power;
        if p.rough() {
            return format!("{}: şarj oluyor", self.name);
        }
        format!("{}: {}%{}{}", self.name, if p.exact { "" } else { "yaklaşık " }, p.percent, if p.charging { ", şarj oluyor" } else { "" })
    }
    pub fn warning(&self) -> String {
        let what = match self.kind {
            Kind::Headset => "Kulaklık",
            Kind::Mouse => "Fare",
            Kind::Keyboard => "Klavye",
            Kind::Gamepad => "Oyun kolu",
            Kind::Phone => "Telefon",
            Kind::Other => return format!("{} pili az", self.name),
        };
        format!("{what} pili az")
    }
}

/// What came of asking a device.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Power(Power),
    /// Nothing yet. A mouse that rests does not answer.
    Silence,
    /// It is off, or said something that nobody understands.
    Nothing,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub heard: Heard,
    /// Whether its microphone is off, if it says so in the same answer.
    pub muted: Option<bool>,
}
/// How long a level still counts for a device that is there, but silent. In seconds; a battery changes little in that time.
const REST: i64 = 15 * 60;
/// The last levels heard, by device, and when.
#[derive(Clone, Debug, Default)]
pub struct Held(Vec<(String, Power, i64)>);
impl Held {
    /// The devices whose battery is known at `now`, in the order they were read. One that is not among them any more is forgotten.
    pub fn take(&mut self, all: Vec<Reading>, now: i64) -> Vec<Gauge> {
        let mut out = vec![];
        let mut next = vec![];
        for r in all {
            let before = self.0.iter().find(|h| h.0 == r.id);
            let (power, at) = match r.heard {
                // Better what it was before it was charged.
                Heard::Power(p) if p.rough() => (Power { percent: before.map_or(p.percent, |h| h.1.percent), ..p }, now),
                Heard::Power(p) => (p, now),
                Heard::Silence => match before.filter(|h| (0..REST).contains(&(now - h.2))) {
                    // Whether it is still charged, nobody knows.
                    Some(h) => (Power { charging: false, ..h.1 }, h.2),
                    None => continue,
                },
                Heard::Nothing => continue,
            };
            next.push((r.id.clone(), power, at));
            out.push(Gauge { muted: r.muted == Some(true), id: r.id, name: r.name, kind: r.kind, power });
        }
        self.0 = next;
        out
    }
}

/// Who has been warned about. Once for each device, until it is charged or well above the line again.
#[derive(Clone, Debug, Default)]
pub struct Warned(Vec<String>);
impl Warned {
    /// Those to warn about now.
    pub fn look<'a>(&mut self, all: &'a [Gauge]) -> Vec<&'a Gauge> {
        // A level that wavers around the line must not warn again and again.
        self.0.retain(|id| !all.iter().any(|g| g.id == *id && (g.power.charging || g.power.percent > 25)));
        let new: Vec<_> = all.iter().filter(|g| g.power.low() && !self.0.contains(&g.id)).collect();
        self.0.extend(new.iter().map(|g| g.id.clone()));
        new
    }
}

// SteelSeries. The numbers of the bytes are those on Windows, where the number of the report, 0, comes first.

pub const STEELSERIES: u16 = 0x1038;
/// Arctis Nova 7 Gen 2.
pub const NOVA_7_GEN_2: u16 = 0x227e;
/// Asks how the headset is; nothing is changed by it.
pub const NOVA_ASK: [u8; 2] = [0x00, 0xb0];

pub fn nova_answers(r: &[u8]) -> bool {
    r.starts_with(&NOVA_ASK)
}
/// The first Nova 7 has five steps in this place, the second generation has hundredths.
pub fn nova(r: &[u8]) -> Option<Power> {
    let (&percent, &state) = (r.get(3)?, r.get(4)?);
    let charging = match state {
        1 | 2 => true,
        3 => false,
        // 0: the receiver is there, the headset is off.
        _ => return None,
    };
    (nova_answers(r) && percent <= 100).then_some(Power { percent, exact: true, charging })
}

/// Whether the microphone is off, from the same answer. Heard from one: the button changes this byte and no other.
pub fn nova_muted(r: &[u8]) -> Option<bool> {
    // Without the headset it says nothing about it.
    (nova_answers(r) && r.get(2) == Some(&3)).then(|| flag(r.get(10))).flatten()
}
fn flag(b: Option<&u8>) -> Option<bool> {
    b.filter(|b| **b <= 1).map(|b| *b == 1)
}
/// What a receiver says by itself, on another of its interfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The button of the microphone.
    Muted(bool),
    /// The headset came or went, and how it is now nobody has said yet.
    Link,
}
pub fn nova_event(r: &[u8]) -> Option<Event> {
    match r.get(..4)? {
        [0, 0x52, _, m] => flag(Some(m)).map(Event::Muted),
        [0, 0xb9, ..] => Some(Event::Link),
        _ => None,
    }
}
/// What the headsets have said about their microphones, by their id.
#[derive(Clone, Debug, Default)]
pub struct Mutes(Vec<(String, bool)>);
impl Mutes {
    pub fn hear(&mut self, id: &str, e: Event) {
        self.0.retain(|m| m.0 != id);
        if let Event::Muted(m) = e {
            self.0.push((id.into(), m));
        }
    }
    /// An answer counts for more than what was said before. One that does not tell gets what its button said last, while it is there.
    pub fn fill(&mut self, all: &mut [Reading]) {
        self.0.retain(|m| all.iter().any(|r| r.id == m.0 && r.heard != Heard::Nothing));
        for r in all {
            match r.muted {
                Some(m) => self.hear(&r.id, Event::Muted(m)),
                None => r.muted = self.0.iter().find(|m| m.0 == r.id).map(|m| m.1),
            }
        }
    }
}

/// Arctis Nova 4. It is asked the same, but answers in five steps, as its maker's own description says.
pub const NOVA_4: u16 = 0x12f2;
pub fn nova_4(r: &[u8]) -> Option<Power> {
    let (&link, &step, &state) = (r.get(2)?, r.get(3)?, r.get(4)?);
    // 3: the receiver hears the headset. 1: on its cable and charged, 2: on it, but not charged, 3: neither.
    let fine = nova_answers(r) && link == 3 && step <= 4 && (1..=3).contains(&state);
    fine.then(|| Power { percent: step * 25, exact: false, charging: state == 1 })
}

/// Rival 3 Wireless Gen 2, behind its receiver.
pub const RIVAL_3_GEN_2: u16 = 0x1872;
/// Asks for the battery; nothing is changed by it.
pub const RIVAL_ASK: [u8; 3] = [0x00, 0xaa, 0x01];
/// Those who have written about it do not agree whether the answer repeats the question first: rivalcfg says no, steel-mouse yes. A
/// level is never 0xaa, so both can be told apart. Without it any other report could look like an answer, and the second value is `false`.
pub fn rival(r: &[u8]) -> Option<(Power, bool)> {
    let sure = r.get(1)? == &RIVAL_ASK[1];
    let at = if sure { 2 } else { 1 };
    let (&percent, &state) = (r.get(at)?, r.get(at + 2)?);
    let fine = r[0] == 0 && (1..=100).contains(&percent) && state <= 1;
    fine.then_some((Power { percent, exact: true, charging: state == 1 }, sure))
}

// Logitech speaks HID++ 2.0: a device has features with numbers of its own for them, to be asked from feature 0.

pub const LOGITECH: u16 = 0x046d;
/// The receiver of the G PRO Wireless.
pub const G_PRO_RECEIVER: u16 = 0xc539;
/// The same mouse on its cable, which is then another device. The receiver hears nothing of it meanwhile.
pub const G_PRO_CABLE: u16 = 0xc088;
/// And the number it has over the air, by which G HUB knows it then.
pub const G_PRO_AIR: u16 = 0x4079;
/// The mouse is the first and only device of its receiver.
pub const FIRST: u8 = 1;
/// What is asked over its own cable is no device of a receiver.
pub const ITSELF: u8 = 0xff;

/// Where the state of a battery is. There is a third, 0x1004, which the G PRO Wireless does not have and which would need another function than the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feature {
    Voltage,
    Level,
}
impl Feature {
    pub const ALL: [Feature; 2] = [Feature::Voltage, Feature::Level];
    fn page(self) -> u16 {
        match self {
            Feature::Voltage => 0x1001,
            Feature::Level => 0x1000,
        }
    }
    /// Marks a question, as others ask too and all hear every answer. The answer to where a feature is does not say which one was meant, so each has its own mark:
    /// taken for that of another it would lead to a wrong place.
    fn mark(self) -> u8 {
        match self {
            Feature::Voltage => 0x0a,
            Feature::Level => 0x0b,
        }
    }
    /// Asks where the feature is.
    pub fn find(self, device: u8) -> [u8; 7] {
        let [a, b] = self.page().to_be_bytes();
        [0x11, device, 0, self.mark(), a, b, 0]
    }
    /// Asks for the state of the battery. This is the first function of both, and no other is ever used: those next to it make lights blink.
    pub fn ask(self, device: u8, at: u8) -> [u8; 7] {
        [0x11, device, at, self.mark(), 0, 0, 0]
    }
    pub fn read(self, answer: &[u8]) -> Option<Power> {
        let p = answer.get(4..8).filter(|_| answer.first() == Some(&0x11) && answer.get(2) != Some(&0xff))?;
        match self {
            Feature::Level => match (p[0], p[2]) {
                (_, 3) => Some(Power { percent: 100, exact: true, charging: true }),
                // While it is charged many say 0, which means that they do not know.
                (percent @ 1..=100, s @ (0 | 1 | 2 | 4)) => Some(Power { percent, exact: true, charging: s != 0 }),
                _ => None,
            },
            Feature::Voltage => {
                let percent = by_voltage(u16::from_be_bytes([p[0], p[1]]))?;
                match (p[2] & 0x80 != 0, p[2] & 7) {
                    (false, _) => Some(Power { percent, exact: false, charging: false }),
                    (true, 0) => Some(Power { percent, exact: false, charging: true }),
                    // It says itself that it is full.
                    (true, 1) => Some(Power { percent: 100, exact: true, charging: true }),
                    _ => None,
                }
            }
        }
    }
}
/// Is this what was asked, or the refusal of it?
pub fn hidpp_answers(asked: &[u8; 7], r: &[u8]) -> bool {
    r.len() >= 8 && r[..2] == asked[..2] && (r[2..4] == asked[2..4] || r[2] == 0xff && r[3..5] == asked[2..4])
}
/// Where the feature is; `None` if the device has no such feature.
pub fn hidpp_place(asked: &[u8; 7], r: &[u8]) -> Option<u8> {
    (hidpp_answers(asked, r) && r[2] == 0).then(|| r[4]).filter(|i| *i != 0)
}
/// Volts of a lithium cell from 100 % down to 1 %, in thousandths; from `hid-logitech-hidpp.c` in Linux.
#[rustfmt::skip]
const VOLTS: [u16; 100] = [
    4186, 4156, 4143, 4133, 4122, 4113, 4103, 4094, 4086, 4075, 4067, 4059, 4051, 4043, 4035, 4027, 4019, 4011, 4003, 3997,
    3989, 3983, 3976, 3969, 3961, 3955, 3949, 3942, 3935, 3929, 3922, 3916, 3909, 3902, 3896, 3890, 3883, 3877, 3870, 3865,
    3859, 3853, 3848, 3842, 3837, 3833, 3828, 3824, 3819, 3815, 3811, 3808, 3804, 3800, 3797, 3793, 3790, 3787, 3784, 3781,
    3778, 3775, 3772, 3770, 3767, 3764, 3762, 3759, 3757, 3754, 3751, 3748, 3744, 3741, 3737, 3734, 3730, 3726, 3724, 3720,
    3717, 3714, 3710, 3706, 3702, 3697, 3693, 3688, 3683, 3677, 3671, 3666, 3662, 3658, 3654, 3646, 3633, 3612, 3579, 3537,
];
fn by_voltage(v: u16) -> Option<u8> {
    // Anything else is no such cell.
    (3400..4500).contains(&v).then(|| VOLTS.iter().position(|x| v >= *x).map_or(0, |i| 100 - i as u8))
}

// Bluetooth. Windows keeps levels at parts of a device, and a phone is there twice: once for each kind of radio.

/// One side of a paired device.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Side {
    /// As Windows names it: `Bluetooth#Bluetooth9c:…-68:44:…`.
    pub id: String,
    pub low_energy: bool,
    pub connected: bool,
    pub phone: bool,
}
/// What kind of device it is, from the words Windows has for it: `Communication.Phone`, `Input.Gaming.Gamepad`.
pub fn kind(words: &[String]) -> Kind {
    let is = |s: &[&str]| words.iter().any(|w| s.iter().any(|s| w.to_lowercase().contains(s)));
    if is(&["phone.", ".phone"]) && !is(&["headphone"]) {
        Kind::Phone
    } else if is(&["headphone", "headset", "earbud", "handsfree"]) {
        Kind::Headset
    } else if is(&["gaming", "gamepad"]) {
        Kind::Gamepad
    } else if is(&["mouse"]) {
        Kind::Mouse
    } else if is(&["keyboard"]) {
        Kind::Keyboard
    } else {
        Kind::Other
    }
}
/// The address of a Bluetooth device in what Windows calls it or a part of it. `None` if there is none, or two.
pub fn address(id: &str) -> Option<String> {
    let id = id.to_uppercase();
    // `…-68:44:65:8b:2d:98`: the one before the line is that of the computer.
    if let Some((_, last)) = id.rsplit_once('-').filter(|(_, l)| l.len() == 17 && l.matches(':').count() == 5) {
        let a = last.replace(':', "");
        return is_address(&a).then_some(a);
    }
    let mut found = None;
    for (i, word) in id.match_indices(|c: char| !c.is_ascii_alphanumeric()).map(|(i, _)| i + 1).chain([0]).map(|i| (i, id[i..].split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or(""))) {
        // The end of a `{…-00805F9B34FB}` is as long.
        if !is_address(word) || id[i + word.len()..].starts_with('}') {
            continue;
        }
        if found.is_some_and(|f| f != word) {
            return None;
        }
        found = Some(word);
    }
    found.map(Into::into)
}
fn is_address(s: &str) -> bool {
    s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
/// The level of a device from all its sides and the parts Windows has a level for, by their ids. The battery service of the newer radio counts first. The older one says
/// what the hands-free profile heard last: steps of twenty from a phone, and it stays there after a call. So a phone is only believed about the former.
pub fn bluetooth(sides: &[Side], parts: &[(String, u8)]) -> Option<u8> {
    let of = |s: &Side| -> Vec<u8> {
        let Some(a) = address(&s.id) else { return vec![] };
        parts.iter().filter(|p| address(&p.0).as_ref() == Some(&a)).map(|p| p.1).collect()
    };
    let (new, old): (Vec<_>, Vec<_>) = sides.iter().partition(|s| s.low_energy);
    let levels: Vec<u8> = if new.iter().any(|s| !of(s).is_empty()) {
        // Not connected any more: that was some time ago.
        new.into_iter().filter(|s| s.connected).flat_map(of).collect()
    } else if sides.iter().any(|s| s.phone) {
        vec![]
    } else {
        old.into_iter().filter(|s| s.connected).flat_map(of).collect()
    };
    let first = *levels.first()?;
    (first <= 100 && levels.iter().all(|l| *l == first)).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_ring_calls_only_when_there_is_something_to_do() {
        let at = |percent, charging| Power { percent, exact: true, charging }.call();
        assert_eq!([at(100, false), at(31, false), at(30, false), at(16, false), at(15, false), at(0, false)], [Call::Quiet, Call::Quiet, Call::Soon, Call::Soon, Call::Now, Call::Now]);
        assert_eq!(at(5, true), Call::Charging);
    }

    fn long(start: &[u8], n: usize) -> Vec<u8> {
        let mut v = start.to_vec();
        v.resize(n, 0);
        v
    }
    fn power(percent: u8, exact: bool, charging: bool) -> Option<Power> {
        Some(Power { percent, exact, charging })
    }

    #[test]
    fn a_headset_says_hundredths() {
        // From an Arctis Nova 7 Gen 2 that is on and not charging.
        let real = long(&[0x00, 0xb0, 0x03, 0x40, 0x03, 0x64, 0x27, 0x00, 0x00, 0x01, 0x01], 65);
        assert_eq!(nova(&real), power(64, true, false));
        // The same one on its cable.
        assert_eq!(nova(&long(&[0x00, 0xb0, 0x03, 0x3f, 0x01, 0x64, 0x26, 0x00, 0x00, 0x01, 0x01], 65)), power(63, true, true));
        let with = |level, state| nova(&long(&[0x00, 0xb0, 0x03, level, state], 65));
        assert_eq!([with(0x40, 1), with(0x40, 0), with(101, 3), with(64, 9)], [power(64, true, true), None, None, None]);
        assert_eq!([nova(&[]), nova(&[0, 0xb0, 3, 64]), nova(&[0, 0x45, 3, 64, 3])], [None; 3]);
    }
    #[test]
    fn a_headset_says_that_its_microphone_is_off() {
        // From an Arctis Nova 7 Gen 2, before and after its button was pressed, and what it said at that moment.
        let on = long(&[0x00, 0xb0, 0x03, 0x48, 0x03, 0x64, 0x24, 0x00, 0x00, 0x01, 0x00], 65);
        let off = long(&[0x00, 0xb0, 0x03, 0x48, 0x03, 0x64, 0x24, 0x00, 0x00, 0x01, 0x01], 65);
        assert_eq!((nova_muted(&on), nova_muted(&off), nova(&off)), (Some(false), Some(true), power(72, true, false)));
        assert_eq!(nova_event(&long(&[0x00, 0x52, 0x00, 0x01], 65)), Some(Event::Muted(true)));
        assert_eq!(nova_event(&long(&[0x00, 0x52], 65)), Some(Event::Muted(false)));
        assert_eq!(nova_event(&long(&[0x00, 0xb9, 0x02], 65)), Some(Event::Link));
        for odd in [&[0u8, 0x52, 0, 7][..], &[0, 0x52, 0], &[0, 0x45, 0, 1], &[1, 0x52, 0, 1], &[]] {
            assert_eq!(nova_event(odd), None, "{odd:?}");
        }
        assert_eq!([nova_muted(&off[..10]), nova_muted(&long(&[0, 0xb0, 2, 0, 0, 0, 0, 0, 0, 1, 1], 65)), nova_muted(&long(&[0, 0xb0, 3, 0, 0, 0, 0, 0, 0, 1, 9], 65))], [None; 3]);
    }
    #[test]
    fn what_the_button_said_lasts_until_the_headset_goes() {
        let p = Heard::Power(Power { percent: 50, exact: false, charging: false });
        let mut m = Mutes::default();
        let mut fill = |e: Option<Event>, heard: &Heard, muted| {
            if let Some(e) = e {
                m.hear("nova-4", e);
            }
            let mut all = [Reading { id: "nova-4".into(), name: "Arctis Nova 4".into(), kind: Kind::Headset, heard: heard.clone(), muted }];
            m.fill(&mut all);
            all[0].muted
        };
        assert_eq!(fill(None, &p, None), None);
        assert_eq!([fill(Some(Event::Muted(true)), &p, None), fill(None, &p, None), fill(None, &Heard::Silence, None)], [Some(true); 3]);
        assert_eq!([fill(None, &p, Some(false)), fill(None, &p, None)], [Some(false); 2]);
        assert_eq!([fill(Some(Event::Muted(true)), &Heard::Nothing, None), fill(None, &p, None)], [None; 2], "switched off meanwhile");
        assert_eq!([fill(Some(Event::Muted(true)), &p, None), fill(Some(Event::Link), &p, None)], [Some(true), None]);
        let g = Gauge { muted: true, ..gauge("a", 64, true) };
        assert_eq!(g.said(), "Arctis Nova 7: %64, şarj oluyor, mikrofonu kapalı");
    }
    #[test]
    fn a_nova_4_has_five_steps() {
        // Made up after the description, not heard from one.
        let with = |link, step, state| nova_4(&long(&[0x00, 0xb0, link, step, state, 0x64, 0x64], 65));
        assert_eq!([with(3, 4, 3), with(3, 1, 3), with(3, 2, 1), with(3, 4, 2)], [power(100, false, false), power(25, false, false), power(50, false, true), power(100, false, false)]);
        // Off, a step that does not exist, a state that does not, and what another headset or nobody says.
        assert_eq!([with(2, 4, 3), with(3, 64, 3), with(3, 4, 0), nova_4(&[0, 0x45, 3, 4, 3]), nova_4(&[0, 0xb0, 3])], [None; 5]);
    }
    #[test]
    fn a_rival_answers_one_way_or_the_other() {
        assert_eq!(rival(&long(&[0x00, 0xaa, 0x4b, 0x00, 0x00], 65)), power(75, true, false).map(|p| (p, true)));
        assert_eq!(rival(&long(&[0x00, 0x4b, 0x00, 0x01], 65)), power(75, true, true).map(|p| (p, false)));
        for no in [&[0u8, 0xaa, 101, 0, 0][..], &[0, 0xaa, 0, 0, 0], &[0, 101, 0, 0], &[0, 50, 0, 7], &[0, 0, 0, 0], &[1, 50, 0, 0], &[0, 0xaa, 50], &[0], &[]] {
            assert_eq!(rival(no), None, "{no:?}");
        }
    }
    #[test]
    fn a_mouse_says_its_voltage() {
        // From a G PRO Wireless behind its receiver, which has neither 0x1000 nor 0x1004.
        assert_eq!(Feature::Level.find(FIRST), [0x11, 1, 0, 0x0b, 0x10, 0, 0]);
        assert_eq!(hidpp_place(&Feature::Level.find(FIRST), &long(&[0x11, 0x01, 0x00, 0x0b], 20)), None);
        assert_eq!(hidpp_place(&Feature::Voltage.find(FIRST), &long(&[0x11, 0x01, 0x00, 0x0a, 0x06, 0x00, 0x02], 20)), Some(6));
        let ask = Feature::Voltage.ask(FIRST, 6);
        assert_eq!(ask, [0x11, 1, 6, 0x0a, 0, 0, 0]);
        let real = long(&[0x11, 0x01, 0x06, 0x0a, 0x0f, 0xdb], 20);
        assert!(hidpp_answers(&ask, &real));
        assert_eq!(Feature::Voltage.read(&real), power(89, false, false));
        let with = |v: u16, s| Feature::Voltage.read(&long(&[0x11, 1, 6, 0x0a, (v >> 8) as u8, v as u8, s], 20));
        assert_eq!([with(4059, 0x80), with(4059, 0x81), with(4059, 0x82)], [power(89, false, true), power(100, true, true), None]);
        // The same mouse on its cable, a moment after it had 88 %.
        let ask = Feature::Voltage.ask(ITSELF, 6);
        let real = long(&[0x11, 0xff, 0x06, 0x0a, 0x10, 0x70, 0x80], 20);
        assert!(hidpp_answers(&ask, &real) && !hidpp_answers(&Feature::Voltage.ask(FIRST, 6), &real));
        assert_eq!(Feature::Voltage.read(&real), power(100, false, true));
        assert_eq!([with(4200, 0), with(3540, 0), with(3450, 0), with(0, 0), with(5000, 0)], [power(100, false, false), power(1, false, false), power(0, false, false), None, None]);
    }
    #[test]
    fn answers_to_others_are_not_ours() {
        let ask = Feature::Voltage.ask(FIRST, 6);
        for other in [&[0x11, 1, 6, 0x01, 0x0f, 0xdb, 0, 0][..], &[0x11, 2, 6, 0x0a, 0, 0, 0, 0], &[0x10, 1, 6, 0x0a, 0, 0, 0, 0], &[0x11, 1, 6, 0x0a], &[]] {
            assert!(!hidpp_answers(&ask, other), "{other:?}");
        }
        // Another copy of this program is told where the voltage is, while we look for the level.
        assert_eq!(hidpp_place(&Feature::Level.find(FIRST), &[0x11, 1, 0, 0x0a, 6, 0, 2, 0]), None);
        // Refused: that is an answer, but no number.
        let no = [0x11, 1, 0xff, 6, 0x0a, 5, 0, 0];
        assert!(hidpp_answers(&ask, &no));
        assert_eq!((Feature::Voltage.read(&no), hidpp_place(&Feature::Level.find(FIRST), &[0x11, 1, 0xff, 0, 0x0b, 5, 0, 0])), (None, None));
    }
    #[test]
    fn a_level_in_hundredths() {
        let read = |f: Feature, p: [u8; 4]| f.read(&[0x11, 1, 6, 0x0a, p[0], p[1], p[2], p[3]]);
        assert_eq!([read(Feature::Level, [55, 50, 0, 0]), read(Feature::Level, [0, 0, 1, 0]), read(Feature::Level, [0, 0, 3, 0])], [power(55, true, false), None, power(100, true, true)]);
        assert_eq!([read(Feature::Level, [55, 50, 6, 0]), read(Feature::Level, [200, 50, 0, 0])], [None; 2]);
    }

    const HANDS_FREE: &str = r"BTHENUM\{0000111F-0000-1000-8000-00805F9B34FB}_VID&0001004C_PID&7805\8&1B31DD25&0&6844658B2D98_C00000000";
    const PHONE_LE: &str = r"BTHLE\DEV_5B07FE760DC2\8&26967CA9&0&5B07FE760DC2";
    fn side(address: &str, low_energy: bool, connected: bool, phone: bool) -> Side {
        Side { id: format!("Bluetooth{0}#Bluetooth{0}9c:b6:d0:01:02:03-{address}", if low_energy { "LE" } else { "" }), low_energy, connected, phone }
    }

    #[test]
    fn addresses() {
        assert_eq!(address(HANDS_FREE).as_deref(), Some("6844658B2D98"));
        assert_eq!(address(PHONE_LE).as_deref(), Some("5B07FE760DC2"));
        assert_eq!(address(r"BTHLEDEVICE\{0000180F-0000-1000-8000-00805F9B34FB}_DEV_VID&02045E_PID&0B13_REV&0522_3CFA060D24C4\9&1D0A2976&0&0012").as_deref(), Some("3CFA060D24C4"));
        assert_eq!(address("Bluetooth#Bluetooth9c:b6:d0:01:02:03-68:44:65:8b:2d:98").as_deref(), Some("6844658B2D98"));
        assert_eq!([address(""), address(r"BTH\MS_BTHLE\7&E31AB7A&0&3"), address("5B07FE760DC2-6844658B2D98"), address("ş-68:44:65:8b:2d:9x")], [None, None, None, None]);
    }
    #[test]
    fn a_phone_is_not_its_hands_free_part() {
        // An iPhone at 71 %. Both parts were called “Batuhan …”, and the last one in the list used to win.
        let parts = [(PHONE_LE.to_string(), 71), (HANDS_FREE.to_string(), 80)];
        let (old, new) = ("68:44:65:8b:2d:98", "5b:07:fe:76:0d:c2");
        assert_eq!(bluetooth(&[side(old, false, true, true), side(new, true, true, false)], &parts), Some(71));
        // What is left when the newer radio is gone is old.
        assert_eq!(bluetooth(&[side(old, false, true, true), side(new, true, false, false)], &parts), None);
        assert_eq!(bluetooth(&[side(old, false, true, true)], &parts[1..]), None);
    }
    #[test]
    fn other_devices_by_their_address() {
        let ear = |a: &str, v| (HANDS_FREE.replace("6844658B2D98", a), v);
        let parts = [ear("AAAAAAAAAA01", 60), ear("AAAAAAAAAA02", 30)];
        let on = |a| [side(a, false, true, false)];
        assert_eq!(bluetooth(&on("aa:aa:aa:aa:aa:01"), &parts), Some(60));
        assert_eq!(bluetooth(&on("aa:aa:aa:aa:aa:02"), &parts), Some(30));
        assert_eq!(bluetooth(&on("aa:aa:aa:aa:aa:03"), &parts), None);
        assert_eq!(bluetooth(&[side("aa:aa:aa:aa:aa:01", false, false, false)], &parts), None);
        // Two answers are none.
        assert_eq!(bluetooth(&on("aa:aa:aa:aa:aa:01"), &[ear("AAAAAAAAAA01", 60), ear("AAAAAAAAAA01", 40)]), None);
        assert_eq!(bluetooth(&on("aa:aa:aa:aa:aa:01"), &[ear("AAAAAAAAAA01", 255)]), None);
        assert_eq!(bluetooth(&[], &parts), None);
    }

    fn gauge(id: &str, percent: u8, charging: bool) -> Gauge {
        Gauge { id: id.into(), name: "Arctis Nova 7".into(), kind: Kind::Headset, power: Power { percent, exact: true, charging }, muted: false }
    }
    #[test]
    fn five_bars() {
        let bars = |p| Power { percent: p, exact: true, charging: false }.bars();
        assert_eq!([bars(0), bars(1), bars(20), bars(21), bars(64), bars(80), bars(81), bars(100)], [1, 1, 1, 2, 4, 4, 5, 5]);
        assert_eq!(gauge("a", 64, true).said(), "Arctis Nova 7: %64, şarj oluyor");
        let state = |p| Power { percent: p, exact: true, charging: false }.state();
        assert_eq!([100, 50, 49, 26, 25, 0].map(state), [State::Good, State::Good, State::Fair, State::Fair, State::Poor, State::Poor]);
        let mouse = Gauge { power: Power { percent: 89, exact: false, charging: false }, kind: Kind::Mouse, ..gauge("m", 0, false) };
        assert_eq!((mouse.said().as_str(), mouse.warning().as_str()), ("Arctis Nova 7: yaklaşık %89", "Fare pili az"));
    }
    #[test]
    fn kinds() {
        let k = |s: &str| kind(&[s.to_string()]);
        assert_eq!([k("Communication.Phone"), k("Communication.Phone.Smart"), k("Audio.Headphone"), k("Communication.Headset.Bluetooth")], [Kind::Phone, Kind::Phone, Kind::Headset, Kind::Headset]);
        assert_eq!([k("Input.Gaming.Gamepad"), k("Input.Gaming"), k("Input.Mouse"), k("Computer.Desktop"), kind(&[])], [Kind::Gamepad, Kind::Gamepad, Kind::Mouse, Kind::Other, Kind::Other]);
    }
    #[test]
    fn a_resting_mouse_keeps_its_level_for_a_while() {
        let mut h = Held::default();
        let r = |heard| vec![Reading { id: "m".into(), name: "G PRO".into(), kind: Kind::Mouse, heard, muted: None }];
        let p = Power { percent: 50, exact: false, charging: false };
        assert!(h.take(r(Heard::Silence), 0).is_empty());
        assert_eq!(h.take(r(Heard::Power(p)), 100)[0].power, p);
        assert_eq!(h.take(r(Heard::Silence), 160).len(), 1);
        assert_eq!(h.take(r(Heard::Silence), 100 + REST - 1).len(), 1);
        assert!(h.take(r(Heard::Silence), 100 + REST).is_empty());
        // Switched off or unplugged: nothing is left of it.
        h.take(r(Heard::Power(p)), 2000);
        assert!(h.take(r(Heard::Nothing), 2001).is_empty() && h.take(r(Heard::Silence), 2002).is_empty());
        h.take(r(Heard::Power(p)), 3000);
        assert!(h.take(vec![], 3001).is_empty() && h.take(r(Heard::Silence), 3002).is_empty());
    }
    #[test]
    fn a_voltage_says_little_while_it_is_charged() {
        let mut h = Held::default();
        let r = |percent, exact, charging| vec![Reading { id: "m".into(), name: "G PRO".into(), kind: Kind::Mouse, heard: Heard::Power(Power { percent, exact, charging }), muted: None }];
        h.take(r(38, false, false), 0);
        let g = h.take(r(100, false, true), 300).remove(0);
        assert_eq!((g.power.percent, g.said().as_str()), (38, "G PRO: şarj oluyor"));
        assert_eq!(h.take(r(100, false, true), 600)[0].power.bars(), 2);
        // Full, by its own word; and then taken off the cable, but still.
        assert_eq!(h.take(r(100, true, true), 900)[0].said(), "G PRO: %100, şarj oluyor");
        let still = vec![Reading { heard: Heard::Silence, ..r(0, true, true).remove(0) }];
        assert_eq!(h.take(still, 1000)[0].said(), "G PRO: %100");
        assert_eq!(Held::default().take(r(100, false, true), 0)[0].said(), "G PRO: şarj oluyor");
    }
    #[test]
    fn one_warning_until_it_is_charged() {
        let mut w = Warned::default();
        let mut look = |all: &[Gauge]| w.look(all).iter().map(|g| g.id.clone()).collect::<String>();
        assert_eq!(look(&[gauge("a", 21, false), gauge("b", 50, false)]), "");
        assert_eq!(look(&[gauge("a", 20, false), gauge("b", 50, false)]), "a");
        assert_eq!(look(&[gauge("a", 22, false), gauge("b", 20, false)]), "b");
        // Out of reach for a while, and wavering.
        assert_eq!(look(&[]) + &look(&[gauge("a", 19, false), gauge("b", 5, false)]), "");
        assert_eq!(look(&[gauge("a", 19, true)]) + &look(&[gauge("a", 19, false), gauge("b", 5, false)]), "a");
        assert_eq!(look(&[gauge("b", 90, false)]) + &look(&[gauge("b", 20, false)]), "b");
        assert_eq!(look(&[gauge("c", 3, true)]), "");
    }
}
