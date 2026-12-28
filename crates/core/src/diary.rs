//! Diaries: what is on the shelf, what is in a book, and how a book is written down, locked or not.
use crate::date::Date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The covers there are to choose from, and what they are called.
pub const COVERS: [(u32, &str); 12] = [
    (0xb5473c, "Kiremit"),
    (0xd9803a, "Turuncu"),
    (0xd9ad3c, "Hardal"),
    (0x6f9a52, "Yeşil"),
    (0x2f7d6b, "Zümrüt"),
    (0x3a93a8, "Turkuaz"),
    (0x3b6cb0, "Mavi"),
    (0x2c3a66, "Lacivert"),
    (0x7654a8, "Mor"),
    (0xc9648e, "Pembe"),
    (0x7a5238, "Kahverengi"),
    (0x35363c, "Siyah"),
];
/// The inks, all dark enough for the paper.
pub const INKS: [(u32, &str); 12] = [
    (0x2b2a33, "Siyah"),
    (0x23408e, "Mavi"),
    (0x1b2a55, "Lacivert"),
    (0xb3261e, "Kırmızı"),
    (0x8c1d40, "Bordo"),
    (0xb4441a, "Turuncu"),
    (0x7a5a00, "Hardal"),
    (0x2e6b34, "Yeşil"),
    (0x0f6a6a, "Turkuaz"),
    (0x6a3aa2, "Mor"),
    (0xae2f74, "Pembe"),
    (0x6b4226, "Kahverengi"),
];
/// The hands to write in: the family Windows has, what it is called here, and by how much its letters differ in size from the others.
pub const FONTS: [(&str, &str, f32); 9] = [
    ("Segoe Print", "El yazısı", 0.92),
    ("Segoe Script", "Bitişik", 0.92),
    ("Ink Free", "Kalem", 1.08),
    ("Gabriola", "Süslü", 1.3),
    ("Comic Sans MS", "Çizgi roman", 0.95),
    ("Georgia", "Kitap", 1.0),
    ("Palatino Linotype", "Klasik", 1.04),
    ("Segoe UI", "Düz", 1.0),
    ("Consolas", "Daktilo", 0.98),
];
/// Letters small, middling and large.
pub const SIZES: [f32; 3] = [14.0, 16.0, 19.0];
pub const MOODS: [(&str, &str); 8] = [("😄", "Harika"), ("🙂", "İyi"), ("🥰", "Sevgi dolu"), ("😌", "Huzurlu"), ("😐", "Şöyle böyle"), ("😴", "Yorgun"), ("😢", "Üzgün"), ("😡", "Kızgın")];
pub const STICKERS: [&str; 32] =
    ["⭐", "❤️", "💔", "🌈", "☀️", "🌙", "⚡", "🔥", "🌸", "🌻", "🍀", "🍂", "❄️", "☕", "🍕", "🎂", "🎈", "🎁", "🎵", "🎮", "⚽", "📚", "📷", "✈️", "🏠", "🚗", "🐱", "🐶", "🦋", "🐢", "👑", "✅"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lock {
    #[default]
    None,
    Padlock,
    Heart,
    Round,
    Digits,
    Buckle,
    Star,
}
impl Lock {
    pub const ALL: [(Lock, &'static str); 7] =
        [(Lock::None, "Kilitsiz"), (Lock::Padlock, "Asma kilit"), (Lock::Heart, "Kalp"), (Lock::Round, "Yuvarlak"), (Lock::Digits, "Rakamlı"), (Lock::Buckle, "Kemer"), (Lock::Star, "Yıldız")];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Paper {
    #[default]
    Lines,
    Squares,
    Dots,
    Plain,
}
impl Paper {
    pub const ALL: [(Paper, &'static str); 4] = [(Paper::Lines, "Çizgili"), (Paper::Squares, "Kareli"), (Paper::Dots, "Noktalı"), (Paper::Plain, "Düz")];
}

/// How a book looks from outside. Everybody who can open this computer can see that.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cover {
    pub id: u64,
    pub title: String,
    pub color: usize,
    pub lock: Lock,
    pub paper: Paper,
    /// It opens only with its password.
    pub sealed: bool,
    /// How often something was finished in it.
    pub memories: usize,
    /// The day it was last written in, as `2026-12-28`.
    pub last: String,
    /// How often somebody was wrong since it was last opened, and until when nobody may try.
    pub wrong: u32,
    pub until: i64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shelf {
    pub books: Vec<Cover>,
    /// How somebody felt, by the day.
    pub moods: BTreeMap<String, usize>,
}
impl Shelf {
    pub const MOST: usize = 60;
    pub fn find(&self, id: u64) -> Option<&Cover> {
        self.books.iter().find(|b| b.id == id)
    }
    /// A number no book has had, as far as anybody remembers.
    pub fn fresh(&self, utc: i64) -> u64 {
        let least = self.books.iter().map(|b| b.id + 1).max().unwrap_or(1);
        least.max(utc.max(1) as u64)
    }
    pub fn mood(&self, day: Date) -> Option<usize> {
        self.moods.get(&day.key()).copied().filter(|m| *m < MOODS.len())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sticker {
    pub kind: usize,
    /// Its middle, in thousandths of the page.
    pub x: i32,
    pub y: i32,
    pub size: i32,
}
impl Sticker {
    const SIZES: (i32, i32) = (18, 110);
    pub fn new(kind: usize, n: usize) -> Sticker {
        // Not all on the same place.
        Sticker { kind, x: 500 + (n as i32 % 5 - 2) * 90, y: 480 + (n as i32 / 5 % 4) * 90, size: 40 }
    }
    pub fn grow(&mut self, by: i32) {
        self.size = (self.size + by).clamp(Self::SIZES.0, Self::SIZES.1);
    }
    /// Move it, but never off the page.
    pub fn go(&mut self, x: f32, y: f32) {
        (self.x, self.y) = ((x * 1000.0).clamp(0.0, 1000.0) as i32, (y * 1000.0).clamp(0.0, 1000.0) as i32);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Leaf {
    /// The day it was begun, as `2026-12-28`; empty as long as nothing is on it.
    pub day: String,
    pub mood: Option<usize>,
    pub text: String,
    pub font: usize,
    pub ink: usize,
    pub size: usize,
    pub stickers: Vec<Sticker>,
    /// When something was last changed on it, in seconds of the clock on the wall.
    pub touched: i64,
    /// When it was finished, the same for all pages of that time; 0 if it is not yet.
    pub kept: i64,
}
/// Something that was finished: when, on which page it begins, and how the day was.
#[derive(Clone, Debug, PartialEq)]
pub struct Memory {
    pub at: i64,
    pub leaf: usize,
    pub mood: Option<usize>,
}
impl Leaf {
    pub const STICKERS: usize = 40;
    pub fn blank(&self) -> bool {
        self.text.trim().is_empty() && self.stickers.is_empty()
    }
    /// An empty one that is written like this one.
    fn like(&self) -> Leaf {
        Leaf { font: self.font, ink: self.ink, size: self.size, ..Default::default() }
    }
    fn sane(&mut self) {
        self.font = self.font.min(FONTS.len() - 1);
        self.ink = self.ink.min(INKS.len() - 1);
        self.size = self.size.min(SIZES.len() - 1);
        self.mood = self.mood.filter(|m| *m < MOODS.len());
        self.stickers.retain(|s| s.kind < STICKERS.len());
        self.stickers.truncate(Self::STICKERS);
        self.stickers.iter_mut().for_each(|s| s.grow(0));
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub leaves: Vec<Leaf>,
}
/// Two pages lie open at a time. The first page is alone on the right, next to the inside of the cover.
pub fn spread(leaf: usize) -> usize {
    leaf.div_ceil(2)
}
/// The pages of a spread: left, if there is one, and right.
pub fn pages(spread: usize) -> (Option<usize>, usize) {
    ((spread * 2).checked_sub(1), spread * 2)
}
impl Book {
    pub const MOST: usize = 4000;
    pub fn read(json: &[u8]) -> Option<Book> {
        let mut b: Book = serde_json::from_slice(json).ok()?;
        b.leaves.iter_mut().for_each(Leaf::sane);
        Some(b)
    }
    /// Without the empty pages at its end.
    pub fn write(&self) -> Vec<u8> {
        let b = Book { leaves: self.leaves[..self.written()].to_vec() };
        serde_json::to_vec(&b).unwrap_or_default()
    }
    /// How far it has been written in.
    pub fn written(&self) -> usize {
        self.leaves.iter().rposition(|l| !l.blank()).map_or(0, |i| i + 1)
    }
    /// The page, with all before it, even if nobody has written that far.
    pub fn leaf(&mut self, i: usize) -> &mut Leaf {
        while self.leaves.len() <= i {
            let next = self.leaves.last().map(Leaf::like).unwrap_or(Leaf { size: 1, ..Default::default() });
            self.leaves.push(next);
        }
        &mut self.leaves[i]
    }
    /// What was written up to now is finished.
    pub fn keep(&mut self, now: i64) {
        self.leaves.iter_mut().filter(|l| l.kept == 0 && !l.blank()).for_each(|l| l.kept = now);
    }
    /// What nobody finished on another day was finished when it was last touched.
    pub fn tidy(&mut self, day: Date) {
        let today = day.key();
        self.leaves.iter_mut().filter(|l| l.kept == 0 && !l.blank() && l.day != today).for_each(|l| l.kept = l.touched.max(1));
    }
    /// All that was finished, the latest first.
    pub fn memories(&self) -> Vec<Memory> {
        let mut all: Vec<Memory> = vec![];
        for (leaf, l) in self.leaves.iter().enumerate().filter(|(_, l)| l.kept != 0 && !l.blank()) {
            if all.iter().all(|m| m.at != l.kept) {
                all.push(Memory { at: l.kept, leaf, mood: l.mood });
            }
        }
        all.sort_by_key(|m| std::cmp::Reverse((m.at, m.leaf)));
        all
    }
    /// Where to go on: on the last page if that is of today and not finished, else on the one after it.
    pub fn today(&self, day: Date) -> usize {
        match self.written() {
            0 => 0,
            n if self.leaves[n - 1].day == day.key() && self.leaves[n - 1].kept == 0 => n - 1,
            n => n,
        }
    }
    /// Whether one can turn over from here: to one empty pair of pages, so nobody gets lost in them.
    pub fn goes_on(&self, at: usize) -> bool {
        at <= spread(self.written()) && pages(at + 1).1 < Self::MOST
    }
    /// What no longer fits on a page goes on to the next. `fits` tells how many letters of a page have room there.
    /// Returns the page the caret is on now, and where.
    pub fn flow(&mut self, at: usize, caret: usize, fits: impl Fn(&Leaf) -> usize) -> (usize, usize) {
        let (mut page, mut caret, mut i) = (at, caret, at);
        while i + 1 < Self::MOST {
            let leaf = self.leaf(i);
            let n = fits(leaf);
            if n >= leaf.text.chars().count() {
                break;
            }
            // Even if not one letter had room, this has to come to an end.
            let n = n.max(1);
            let rest: String = leaf.text.chars().skip(n).collect();
            // The end of the page takes the place of the end of a line.
            let (rest, cut) = rest.strip_prefix('\n').map_or((rest.clone(), 0), |r| (r.to_string(), 1));
            leaf.text = leaf.text.chars().take(n).collect();
            let (next, day, mood, times) = (leaf.like(), leaf.day.clone(), leaf.mood, (leaf.touched, leaf.kept));
            if page == i && caret > n {
                (page, caret) = (i + 1, caret - n - cut.min(caret - n));
            }
            // What is written there already stays there.
            if !self.leaf(i + 1).blank() {
                self.leaves.insert(i + 1, next);
            }
            let to = &mut self.leaves[i + 1];
            (to.text, to.day, to.mood, (to.touched, to.kept)) = (rest, day, mood, times);
            i += 1;
        }
        (page, caret)
    }
}

/// The key of a book, locked in with one of the things that open it. All of it is in hexadecimal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Door {
    pub salt: String,
    pub rounds: u32,
    pub nonce: String,
    pub key: String,
}
/// The two ways to that key: six digits, or the answer to a question for whoever forgot them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Doors {
    pub digits: Door,
    pub answer: Door,
    pub question: String,
}
/// A book as it lies on the disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kept {
    Open(Book),
    /// Encrypted with AES-256 (GCM). The key is random; what opens it is made from the digits or the answer by PBKDF2 with SHA-256.
    Sealed {
        doors: Box<Doors>,
        nonce: String,
        data: String,
    },
}
impl Kept {
    /// More than anybody asks for; it would only take for ever.
    pub const ROUNDS: u32 = 10_000_000;
    pub fn read(json: &[u8]) -> Option<Kept> {
        match serde_json::from_slice(json).ok()? {
            Kept::Open(b) => Book::read(&serde_json::to_vec(&b).ok()?).map(Kept::Open),
            Kept::Sealed { doors, .. } if [&doors.digits, &doors.answer].iter().any(|d| !(1..=Self::ROUNDS).contains(&d.rounds)) => None,
            k => Some(k),
        }
    }
    pub fn write(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let (two, rest) = s.as_bytes().as_chunks::<2>();
    rest.is_empty().then(|| two.iter().map(|p| Some(digit(p[0])? << 4 | digit(p[1])?)).collect())?
}
/// So many digits open a book.
pub const DIGITS: usize = 6;
/// What somebody can be asked who forgot them.
pub const QUESTIONS: [&str; 6] =
    ["İlk evcil hayvanının adı ne?", "İlkokul öğretmeninin adı ne?", "Çocukken en sevdiğin oyuncak neydi?", "Annen hangi şehirde doğdu?", "En sevdiğin yemek ne?", "İlk telefonunun markası neydi?"];
/// An answer without what nobody remembers or what slips in while typing: large or small letters, the marks on Turkish ones,
/// spaces and signs, and a letter that was pressed twice. Only its key is kept, so "nearly right" cannot be judged later.
pub fn answer(s: &str) -> Option<String> {
    let plain = |c: char| match c {
        'ı' | 'İ' | 'I' | 'î' | 'Î' => 'i',
        'ş' | 'Ş' => 's',
        'ğ' | 'Ğ' => 'g',
        'ç' | 'Ç' => 'c',
        'ö' | 'Ö' => 'o',
        'ü' | 'Ü' | 'û' | 'Û' => 'u',
        'â' | 'Â' => 'a',
        c => c,
    };
    let mut all: Vec<char> = s.chars().map(plain).flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric()).collect();
    if all.len() < 2 {
        return None;
    }
    // A year keeps its digits.
    all.dedup_by(|a, b| a == b && !a.is_numeric());
    Some(all.into_iter().collect())
}
/// How many seconds nobody may try after so many wrong attempts.
pub fn wait(wrong: u32) -> i64 {
    match wrong {
        0..=4 => 0,
        n => (30i64 << (n - 5).min(5)).min(600),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn leaf(t: &str) -> Leaf {
        Leaf { text: t.into(), day: "2026-12-28".into(), ..Default::default() }
    }
    fn texts(b: &Book) -> Vec<&str> {
        b.leaves.iter().map(|l| l.text.as_str()).collect()
    }
    #[test]
    fn pages_lie_side_by_side() {
        assert_eq!([0, 1, 2, 3, 4].map(spread), [0, 1, 1, 2, 2]);
        assert_eq!([0, 1, 2].map(pages), [(None, 0), (Some(1), 2), (Some(3), 4)]);
        for i in 0..50 {
            let (l, r) = pages(spread(i));
            assert!(l == Some(i) || r == i);
        }
    }
    #[test]
    fn what_does_not_fit_goes_on_to_the_next_page() {
        let five = |l: &Leaf| l.text.chars().count().min(5);
        let mut b = Book { leaves: vec![leaf("şşşşşabcdefg")] };
        assert_eq!(b.flow(0, 12, five), (2, 2));
        assert_eq!(texts(&b), ["şşşşş", "abcde", "fg"]);
        assert!(b.leaves.iter().all(|l| l.day == "2026-12-28"));
        // The caret stays where it is if it is not in what moved, and what was there already is not mixed up with it.
        let mut b = Book { leaves: vec![leaf("abcdefg"), leaf("later")] };
        assert_eq!(b.flow(0, 3, five), (0, 3));
        assert_eq!(texts(&b), ["abcde", "fg", "later"]);
        assert_eq!(b.flow(0, 5, five), (0, 5));
        // A new line below the last one begins the next page.
        let mut b = Book { leaves: vec![leaf("abcde\n")] };
        assert_eq!((b.flow(0, 6, five), texts(&b)), ((1, 0), vec!["abcde", ""]));
        // Not even one letter fits: no endless loop.
        let mut b = Book { leaves: vec![leaf("abc")] };
        b.flow(0, 0, |_| 0);
        assert_eq!(texts(&b).concat().len(), 3);
    }
    #[test]
    fn a_new_day_begins_on_a_new_page() {
        let day = Date::new(2026, 12, 28);
        let mut b = Book::default();
        assert_eq!((b.today(day), b.goes_on(0), b.goes_on(1), b.written()), (0, true, false, 0));
        b.leaves = vec![leaf("a"), leaf("")];
        assert_eq!((b.today(day), b.today(day.add(1)), b.goes_on(1), b.goes_on(2)), (0, 1, true, false));
        b.leaf(4).text = "x".into();
        assert_eq!((b.leaves.len(), b.written(), b.goes_on(3), b.goes_on(4)), (5, 5, true, false));
    }
    #[test]
    fn what_is_finished_can_be_found_by_its_time() {
        let day = Date::new(2026, 12, 28);
        let mut b = Book { leaves: vec![leaf("a"), leaf("b"), leaf(" ")] };
        b.leaves[0].mood = Some(2);
        assert_eq!((b.memories(), b.today(day)), (vec![], 1));
        b.keep(100);
        // Two pages, one moment; and what comes now is another one, on a new page.
        assert_eq!((b.memories(), b.today(day)), (vec![Memory { at: 100, leaf: 0, mood: Some(2) }], 2));
        b.keep(150);
        assert_eq!(b.memories().len(), 1, "nothing new was written");
        *b.leaf(2) = leaf("c");
        b.leaves[2].touched = 170;
        b.tidy(day);
        assert_eq!(b.memories().len(), 1, "today is not over");
        b.tidy(day.add(1));
        assert_eq!(b.memories().iter().map(|m| (m.at, m.leaf)).collect::<Vec<_>>(), [(170, 2), (100, 0)]);
        // A page that comes in between moves the later ones, and they are still found.
        let long = |l: &Leaf| l.text.chars().count().min(3);
        b.leaves[1].text = "bbbbb".into();
        b.flow(1, 0, long);
        assert_eq!(b.memories().iter().map(|m| m.leaf).collect::<Vec<_>>(), [3, 0]);
    }
    #[test]
    fn is_the_same_after_reading() {
        let mut b = Book { leaves: vec![leaf("Güzel bir gün\nydı 😀")] };
        b.leaf(0).stickers.push(Sticker::new(3, 0));
        let whole = b.clone();
        b.leaf(6);
        assert_eq!(Kept::read(&Kept::Open(Book::read(&b.write()).unwrap()).write()), Some(Kept::Open(whole)));
        let door = Door { salt: "00".into(), rounds: 5, nonce: "11".into(), key: "33".into() };
        let doors = Doors { digits: door.clone(), answer: door.clone(), question: QUESTIONS[0].into() };
        let shut = Kept::Sealed { doors: Box::new(doors.clone()), nonce: "11".into(), data: "22".into() };
        assert_eq!(Kept::read(&shut.write()), Some(shut));
        for rounds in [0, 4_000_000_000] {
            let doors = Doors { answer: Door { rounds, ..door.clone() }, ..doors.clone() };
            assert_eq!(Kept::read(&Kept::Sealed { doors: Box::new(doors), nonce: "11".into(), data: "22".into() }.write()), None);
        }
    }
    #[test]
    fn odd_files_do_no_harm() {
        for bad in ["", "7", "{}", "{\"open\":7}", "{\"sealed\":{}}", r#"{"sealed":{"salt":"","rounds":0,"nonce":"","data":""}}"#, r#"{"sealed":{"salt":"","rounds":4000000000,"nonce":"","data":""}}"#]
        {
            assert_eq!(Kept::read(bad.as_bytes()), None, "{bad}");
        }
        let b = Book::read(r#"{"leaves":[{"font":99,"ink":99,"size":9,"mood":77,"stickers":[{"kind":999,"x":0,"y":0,"size":1},{"kind":1,"x":0,"y":0,"size":9999}]}]}"#.as_bytes()).unwrap();
        let l = &b.leaves[0];
        assert!(l.font < FONTS.len() && l.ink < INKS.len() && l.size < SIZES.len() && l.mood.is_none());
        assert_eq!((l.stickers.len(), l.stickers[0].size), (1, 110));
        assert_eq!((unhex(&hex(&[0, 7, 255])), unhex("abc"), unhex("zz"), unhex("ş")), (Some(vec![0, 7, 255]), None, None, None));
    }
    #[test]
    fn stickers_stay_on_the_page() {
        let mut s = Sticker::new(0, 7);
        s.go(-0.1, 1.2);
        assert_eq!((s.x, s.y), (0, 1000));
        s.grow(-500);
        assert_eq!(s.size, 18);
    }
    #[test]
    fn passwords_and_numbers() {
        for (a, b) in [("  KARA  ışık ", "Kara IŞIK"), ("annem", "Annemm "), ("Vega", "vega"), ("Çiçek", "cicek."), ("İzmir", "ızmir"), ("Mercedes-Benz", "mercedes benz")] {
            assert_eq!(answer(a), answer(b), "{a} {b}");
        }
        assert_eq!((answer(" a "), answer("?!"), answer("aa")), (None, None, Some("a".into())));
        assert_ne!(answer("1990"), answer("190"));
        assert_ne!(answer("annem"), answer("babam"));
        assert_eq!([0, 4, 5, 6, 9, 10, 400].map(wait), [0, 0, 30, 60, 480, 600, 600]);
        let mut s = Shelf::default();
        assert_eq!((s.fresh(1000), s.fresh(-5)), (1000, 1));
        s.books.push(Cover { id: 2000, ..Default::default() });
        assert_eq!(s.fresh(1000), 2001);
        s.moods.insert("2026-12-28".into(), 99);
        assert_eq!(s.mood(Date::new(2026, 12, 28)), None);
    }
    #[test]
    fn inks_can_be_read_on_paper() {
        use smooth_shapes::color::rgb;
        for (c, name) in INKS {
            assert!(rgb(c).contrast(rgb(0xfbf6ea)) >= 4.5, "{name}");
        }
    }
}
