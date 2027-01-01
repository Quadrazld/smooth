//! Lists that the computers of a home have in common: what is missing, and what to cook. Every computer has all of it. Whatever two of
//! them know is put together thing by thing, and of each the later word counts, so it does not matter who hears of what first, or twice.
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;

/// Nobody needs more in one list.
pub const MOST: usize = 200;
/// Things that were deleted are remembered, or a computer that was off would bring them back.
const MOST_GONE: usize = 500;
const DAY: i64 = 86_400_000;
const FORGET: i64 = 60 * DAY;
pub const LONGEST: usize = 120;
pub const NAME: usize = 24;
/// All that one computer ever tells another is shorter.
pub const PACK: usize = 1 << 20;
/// The year 2099. A clock that says more is broken.
const END: i64 = 4_100_000_000_000;
const MATES: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    #[default]
    Need,
    Food,
}
impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Need, Kind::Food];
    pub fn title(self) -> &'static str {
        match self {
            Kind::Need => "Eksikler",
            Kind::Food => "Yemekler",
        }
    }
    /// Where something was added.
    fn to(self) -> &'static str {
        match self {
            Kind::Need => "eksik listesine",
            Kind::Food => "yemek listesine",
        }
    }
}
/// In the order in which it is decided which of two words on a thing counts.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Thing {
    /// When it was last changed, in milliseconds, and by which computer.
    pub stamp: i64,
    pub from: String,
    pub gone: bool,
    pub done: bool,
    pub id: String,
    pub kind: Kind,
    pub text: String,
    /// Who has added it, and when.
    pub by: String,
    pub at: i64,
}
fn is_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
/// One line of text with nothing in it that cannot be seen.
pub fn line(s: &str, most: usize) -> Option<String> {
    let words: Vec<&str> = s.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect();
    // Signs that turn the direction of a text could make it look like another.
    let s: String = words.join(" ").chars().filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')).take(most).collect();
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}
impl Thing {
    fn sound(&self) -> bool {
        let text = if self.gone { self.text.is_empty() } else { line(&self.text, LONGEST).as_ref() == Some(&self.text) };
        is_id(&self.id) && is_id(&self.from) && text && line(&self.by, NAME).as_ref() == Some(&self.by) && (0..END).contains(&self.stamp) && (0..END).contains(&self.at)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub things: Vec<Thing>,
}
/// What came of what somebody else knew.
#[derive(Debug, Default, PartialEq)]
pub struct Merged {
    pub changed: bool,
    /// The things nobody here has heard of before.
    pub new: Vec<String>,
}
impl Book {
    /// The open ones, the newest first, and then those that are done.
    pub fn of(&self, kind: Kind) -> Vec<&Thing> {
        let mut all: Vec<_> = self.things.iter().filter(|t| t.kind == kind && !t.gone).collect();
        all.sort_by_key(|t| (t.done, Reverse(t.at), &t.id));
        all
    }
    pub fn open(&self, kind: Kind) -> usize {
        self.things.iter().filter(|t| t.kind == kind && !t.gone && !t.done).count()
    }
    /// `None` if the list is full.
    pub fn add(&mut self, id: String, kind: Kind, text: &str, by: &str, from: &str, now: i64) -> Option<()> {
        let t = Thing { stamp: now, from: from.into(), gone: false, done: false, id, kind, text: line(text, LONGEST)?, by: line(by, NAME)?, at: now };
        (t.sound() && self.of(kind).len() < MOST).then(|| self.things.push(t))
    }
    /// It is done or not, or gone for good.
    pub fn change(&mut self, id: &str, from: &str, now: i64, f: impl FnOnce(&mut Thing)) -> bool {
        let Some(t) = self.things.iter_mut().find(|t| t.id == id && !t.gone) else { return false };
        f(t);
        if t.gone {
            t.text.clear();
        }
        // Later than what it answers, also where a clock is slow.
        (t.stamp, t.from) = (now.max(t.stamp + 1).min(END - 1), from.into());
        true
    }
    pub fn merge(&mut self, other: Vec<Thing>, now: i64) -> Merged {
        let was = self.clone();
        let mut new = vec![];
        for t in other.into_iter().take(2 * MOST + MOST_GONE).filter(Thing::sound) {
            match self.things.iter_mut().find(|x| x.id == t.id) {
                Some(x) => {
                    if t > *x {
                        *x = t;
                    }
                }
                None => {
                    if !t.gone {
                        new.push(t.id.clone());
                    }
                    self.things.push(t);
                }
            }
        }
        self.tidy(now);
        new.retain(|id| self.things.iter().any(|t| t.id == *id));
        Merged { changed: *self != was, new }
    }
    /// The same things leave everywhere, so that all still agree.
    pub fn tidy(&mut self, now: i64) {
        self.things.retain(|t| !t.gone || now - t.stamp < FORGET);
        self.things.sort_by(|a, b| b.cmp(a));
        let mut n = [0; 3];
        self.things.retain(|t| {
            let i = if t.gone { 2 } else { t.kind as usize };
            n[i] += 1;
            n[i] <= if t.gone { MOST_GONE } else { MOST }
        });
    }
    /// The same wherever the same is known.
    pub fn digest(&self, hash: impl Fn(&[u8]) -> [u8; 32]) -> String {
        let mut all = self.things.clone();
        all.sort();
        crate::diary::hex(&hash(&serde_json::to_vec(&all).unwrap_or_default())[..16])
    }
}

/// News of what others have added: at once, and after that no more than one in this time.
pub const EVERY: i64 = 20 * 60_000;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Herald {
    last: i64,
    waiting: Vec<String>,
}
impl Herald {
    pub fn hears(&mut self, new: Vec<String>) {
        self.waiting.extend(new);
        self.waiting.truncate(2 * MOST);
    }
    /// How long until something may be said, if there is anything.
    pub fn wait(&self, now: i64) -> Option<i64> {
        // A clock that was put back does not silence it for ever.
        let rest = (self.last + EVERY - now).max(0);
        (!self.waiting.is_empty()).then_some(if rest > EVERY { 0 } else { rest })
    }
    /// Title and text. What was crossed off meanwhile is no news.
    pub fn tell(&mut self, book: &Book, now: i64) -> Option<(String, String)> {
        if self.wait(now)? > 0 {
            return None;
        }
        let waiting = std::mem::take(&mut self.waiting);
        let all: Vec<&Thing> = book.things.iter().filter(|t| !t.gone && !t.done && waiting.contains(&t.id)).collect();
        let first = all.first()?;
        self.last = now;
        let same = |f: fn(&Thing) -> &str| all.iter().all(|t| f(t) == f(first));
        let to = if all.iter().all(|t| t.kind == first.kind) { first.kind.to() } else { "ortak listelere" };
        let who = if same(|t| &t.by) { first.by.clone() } else { "Evdekiler".into() };
        let (title, body) = match all.len() {
            1 => (format!("{who} {to} ekledi"), first.text.clone()),
            n => {
                let some: Vec<&str> = all.iter().take(3).map(|t| t.text.as_str()).collect();
                let more = if n > 3 { format!(" ve {} tane daha", n - 3) } else { String::new() };
                (format!("{who} {to} {n} şey ekledi"), format!("{}{more}", some.join(", ")))
            }
        };
        Some((title, body))
    }
}

/// Another computer with the same lists.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mate {
    pub id: String,
    pub name: String,
    /// When it was last heard of.
    pub at: i64,
}
/// What is kept on this computer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// What all computers of the home know and nobody else; `None` until there is a second one.
    pub key: Option<[u8; 32]>,
    /// This computer.
    pub id: String,
    pub book: Book,
    /// Written here and not yet sent to anybody.
    pub drafts: Vec<(Kind, String)>,
    pub herald: Herald,
    pub mates: Vec<Mate>,
}
impl Kept {
    /// `id`: for a computer that has none yet.
    pub fn sound(&mut self, id: impl FnOnce() -> String) {
        if !is_id(&self.id) {
            self.id = id();
        }
        self.drafts.truncate(MOST);
    }
    pub fn met(&mut self, id: &str, name: &str, now: i64) {
        self.mates.retain(|m| m.id != id);
        self.mates.insert(0, Mate { id: id.into(), name: name.into(), at: now });
        self.mates.truncate(MATES);
    }
}

// What the computers say to each other. All of it is locked with the key they share.

/// Said to all now and then, and when something has changed. Whoever knows something else comes and asks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub digest: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub things: Vec<Thing>,
    /// Only for one that has just been let in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<[u8; 32]>,
}
fn known(id: &str, name: &str) -> bool {
    is_id(id) && line(name, NAME).as_deref() == Some(name)
}
impl Call {
    pub fn write(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
    pub fn read(b: &[u8]) -> Option<Call> {
        serde_json::from_slice::<Call>(b).ok().filter(|c| known(&c.id, &c.name) && c.digest.len() == 32)
    }
}
impl Pack {
    pub fn write(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
    pub fn read(b: &[u8]) -> Option<Pack> {
        serde_json::from_slice::<Pack>(b.get(..b.len().min(PACK))?).ok().filter(|c| known(&c.id, &c.name))
    }
}

// Letting a computer in. One shows six digits and the other is told them. As the passkey of Bluetooth does it, both prove bit by bit that
// they know the code before either shows the bit: whoever sits in between has to guess each of them, and a wrong guess ends it. So six
// digits are enough, though they are so few. A code is good for one attempt.

pub const ROUNDS: u8 = 20;
pub const TRIES: u8 = 5;
/// How many minutes a code is good for.
pub const FRESH: u64 = 10;
pub fn code(n: u32) -> String {
    format!("{:06}", n % 1_000_000)
}
/// As somebody types it, with or without a gap.
pub fn read_code(s: &str) -> Option<u32> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    (s.len() == 6 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok())?
}
/// A promise of one bit of the code. `host`: by the one that shows it. `keys`: the public keys of both, that of the host first.
pub fn promise(hash: impl Fn(&[u8]) -> [u8; 32], host: bool, round: u8, code: u32, chance: &[u8; 32], keys: &[u8]) -> [u8; 32] {
    let bit = (code >> round.min(31) & 1) as u8;
    hash(&[&b"smooth lists, promise"[..], &[host as u8, round, bit], chance, keys].concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    fn id(n: usize) -> String {
        format!("{n:032x}")
    }
    /// Not a good one, but one.
    fn hash(b: &[u8]) -> [u8; 32] {
        use std::hash::{Hash, Hasher};
        let mut o = [0; 32];
        for (i, c) in o.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (i, b).hash(&mut h);
            *c = h.finish().to_be_bytes();
        }
        o
    }
    fn texts(b: &Book, k: Kind) -> Vec<&str> {
        b.of(k).iter().map(|t| t.text.as_str()).collect()
    }
    #[test]
    fn all_agree_whoever_hears_first() {
        let (mut a, mut b) = (Book::default(), Book::default());
        a.add(id(1), Kind::Need, " süt \n", "Ali", A, 1000).unwrap();
        a.add(id(2), Kind::Food, "mantı", "Ali", A, 1001).unwrap();
        assert_eq!(b.merge(a.things.clone(), 2000), Merged { changed: true, new: vec![id(1), id(2)] });
        assert_eq!(b.merge(a.things.clone(), 2000), Merged::default(), "twice is once");
        assert_eq!(a.digest(hash), b.digest(hash));
        // Both change the same thing while they do not hear of each other.
        b.change(&id(1), B, 3000, |t| t.done = true);
        a.change(&id(1), A, 3001, |t| t.gone = true);
        b.add(id(3), Kind::Need, "ekmek", "Ayşe", B, 3002).unwrap();
        let (x, y) = (a.clone(), b.clone());
        a.merge(y.things, 4000);
        b.merge(x.things, 4000);
        assert_eq!((a.digest(hash), texts(&a, Kind::Need), texts(&b, Kind::Food)), (b.digest(hash), vec!["ekmek"], vec!["mantı"]));
        // One that was off does not bring it back.
        let mut old = Book::default();
        old.add(id(1), Kind::Need, "süt", "Ali", A, 1000).unwrap();
        assert!(!a.merge(old.things, 5000).changed);
        // A slow clock still has the last word when it speaks last.
        assert!(a.change(&id(3), A, 10, |t| t.done = true) && b.merge(a.things.clone(), 5000).changed && b.of(Kind::Need)[0].done);
    }
    #[test]
    fn nothing_grows_for_ever_and_rubbish_stays_out() {
        let mut b = Book::default();
        (0..MOST).for_each(|n| b.add(id(n), Kind::Need, "x", "Ali", A, 1000 + n as i64).unwrap());
        assert!(b.add(id(999), Kind::Need, "x", "Ali", A, 9000).is_none(), "it is full");
        assert!(b.add(id(999), Kind::Food, "x", "Ali", A, 9000).is_some(), "the other is not");
        let more: Vec<Thing> = b.things.iter().cloned().map(|t| Thing { id: id(5000 + t.at as usize), stamp: t.stamp + 5000, ..t }).collect();
        b.merge(more, 9000);
        assert_eq!(b.of(Kind::Need).len(), MOST);
        b.change(&id(999), A, 9001, |t| t.gone = true);
        b.tidy(9001 + FORGET);
        assert!(!b.things.iter().any(|t| t.gone));
        let good = Thing { stamp: 1, from: A.into(), gone: false, done: false, id: id(7), kind: Kind::Need, text: "x".into(), by: "Ali".into(), at: 1 };
        let bad = [
            Thing { text: "a\nb".into(), ..good.clone() },
            Thing { text: "x".repeat(LONGEST + 1), ..good.clone() },
            Thing { text: "\u{202e}x".into(), ..good.clone() },
            Thing { id: "../x".into(), ..good.clone() },
            Thing { by: String::new(), ..good.clone() },
            Thing { stamp: i64::MAX, ..good.clone() },
            Thing { gone: true, ..good.clone() },
        ];
        assert_eq!(Book::default().merge(bad.into(), 10), Merged::default());
        assert!(Book::default().merge(vec![good], 10).changed);
        assert!(Call::read(b"{}").is_none() && Pack::read(b"[1,2").is_none() && Pack::read(&[]).is_none());
    }
    #[test]
    fn one_word_in_twenty_minutes() {
        let (mut b, mut h) = (Book::default(), Herald::default());
        let t = 1_000_000_000_000;
        assert_eq!((h.wait(t), h.tell(&b, t)), (None, None));
        b.add(id(1), Kind::Need, "süt", "Ali", A, t).unwrap();
        h.hears(vec![id(1)]);
        assert_eq!(h.tell(&b, t), Some(("Ali eksik listesine ekledi".into(), "süt".into())));
        for (n, x) in ["ekmek", "yumurta", "un", "şeker", "tuz"].into_iter().enumerate() {
            b.add(id(n + 2), Kind::Need, x, "Ali", A, t + n as i64).unwrap();
            h.hears(vec![id(n + 2)]);
        }
        assert_eq!((h.tell(&b, t + EVERY - 1), h.wait(t + 60_000)), (None, Some(EVERY - 60_000)));
        b.change(&id(6), A, t + 9, |t| t.done = true);
        let (title, body) = h.tell(&b, t + EVERY).unwrap();
        assert_eq!((title.as_str(), body.ends_with("ve 1 tane daha")), ("Ali eksik listesine 4 şey ekledi", true));
        b.add(id(20), Kind::Food, "mantı", "Ayşe", B, t).unwrap();
        b.add(id(21), Kind::Need, "çay", "Ali", A, t).unwrap();
        h.hears(vec![id(20), id(21)]);
        assert_eq!(h.tell(&b, t + 2 * EVERY).unwrap().0, "Evdekiler ortak listelere 2 şey ekledi");
        // What is done before it could be told is nothing, and costs nobody the next word.
        b.add(id(30), Kind::Need, "bal", "Ali", A, t).unwrap();
        h.hears(vec![id(30)]);
        b.change(&id(30), A, t, |t| t.gone = true);
        assert_eq!((h.tell(&b, t + 3 * EVERY), h.wait(t)), (None, None));
        h.hears(vec![id(20)]);
        assert_eq!(h.wait(0), Some(0), "a clock that was put back");
    }
    #[test]
    fn a_code_is_proved_bit_by_bit() {
        assert_eq!((code(42), read_code("000 042"), read_code("12345"), read_code("12345a")), ("000042".into(), Some(42), None, None));
        const { assert!(999_999 < 1 << ROUNDS, "every bit of it counts") };
        let p = |host, round, c| promise(hash, host, round, c, &[7; 32], &[1; 128]);
        assert_eq!(p(true, 1, 0b10), p(true, 1, 0b11));
        assert_ne!(p(true, 0, 0b10), p(true, 0, 0b11));
        assert_ne!(p(true, 1, 0b10), p(false, 1, 0b10), "one cannot be sent back as the other's");
    }
    #[test]
    fn what_was_kept_is_read_again() {
        let mut k = Kept::default();
        k.sound(|| A.into());
        k.book.add(id(1), Kind::Food, "çorba", "Ali", A, 5).unwrap();
        k.drafts.push((Kind::Need, "su".into()));
        k.key = Some([9; 32]);
        (0..40).for_each(|n| k.met(&id(n), "PC", n as i64));
        let back: Kept = serde_json::from_slice(&serde_json::to_vec(&k).unwrap()).unwrap();
        assert_eq!((back == k, k.mates.len()), (true, MATES));
        assert_eq!(serde_json::from_str::<Kept>("{}").unwrap(), Kept::default());
    }
}
