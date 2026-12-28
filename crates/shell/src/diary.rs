//! Diaries: opening, locking and writing them down. All of it stays in one folder of this computer.
use crate::app::{file, App, Tick};
use crate::jobs::{Link, Msg};
use crate::state::*;
use crate::views::{diary as view, topic};
use smooth_core::date::minutes;
use smooth_core::diary::*;
use smooth_core::edit::{Move, TextBox};
use smooth_core::store;
use smooth_platform::seal::Key;
use smooth_platform::{clipboard, util};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// What the window shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Room {
    #[default]
    Shelf,
    /// The cover, its lock and the password of a new one or one that is there.
    Edit,
    /// The safe.
    Vault(Step),
    Open,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Enter,
    /// The question, for whoever forgot the digits.
    Answer,
    Choose,
    Again,
    Question,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Letters,
    Stickers,
    Memories,
}
/// Something that swings: a cover, a page, the door of the safe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Swing {
    /// The cover opens (or shuts), with this pair of pages in the book.
    Cover(bool, usize),
    Leaf(usize, usize),
    Door,
}
/// What is to open a book from now on.
#[derive(Clone, Default)]
pub struct Fresh {
    digits: String,
    question: String,
    answer: String,
}
/// The key of an open book, and the doors it lies behind on the disk.
pub struct Safe {
    key: Key,
    doors: Doors,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dia {
    Mood(usize),
    Add,
    Open(u64),
    /// Its cover and lock.
    Edit(u64),
    Color(usize),
    Lock(Lock),
    Paper(Paper),
    Secure,
    Unsecure,
    Forgot,
    Digit(char),
    Back,
    /// Another question.
    Question(bool),
    Save,
    Cancel,
    Delete,
    /// Turn over, forwards or back.
    Turn(bool),
    Go(usize),
    Font(usize),
    Ink(usize),
    Size(usize),
    Tool(Tool),
    Stick(usize),
    /// On which page, and which one there.
    Sticker(usize, usize),
    Grow(bool),
    Peel,
    Finish,
}

#[derive(Default)]
pub struct Desk {
    loaded: bool,
    pub shelf: Shelf,
    pub room: Room,
    /// The cover being made or changed; 0 as its number if it is new.
    pub draft: Cover,
    /// Which book it is about, and whether it is open, with all that is in it.
    pub id: u64,
    pub open: bool,
    pub book: Book,
    safe: Option<Rc<Safe>>,
    changed: bool,
    /// Which pages are seen, and which of them is written on.
    pub spread: usize,
    pub leaf: usize,
    pub tool: Tool,
    pub picked: Option<(usize, usize)>,
    /// How many digits were put in is all anybody gets to see.
    digits: String,
    first: String,
    pub question: usize,
    pub asked: String,
    pub fresh: Option<Fresh>,
    /// Its password is to go.
    pub bare: bool,
    /// The digits were forgotten: whatever is chosen now counts at once.
    lost: bool,
    pub said: String,
    pub bad: bool,
    pub busy: bool,
    pub sure: bool,
    pub swing: Option<(u32, Instant, Swing)>,
    swings: u32,
    /// Something is still on its way.
    pub flying: bool,
}
impl Desk {
    pub fn typed(&self) -> usize {
        self.digits.len()
    }
    pub fn cover(&self) -> Option<&Cover> {
        self.shelf.find(self.id)
    }
    pub fn locked(&self) -> bool {
        self.safe.is_some()
    }
    fn say(&mut self, s: &str, bad: bool) {
        (self.said, self.bad) = (s.into(), bad);
    }
    fn swing(&mut self, s: Swing) {
        self.swings += 1;
        (self.swing, self.flying) = (Some((self.swings, Instant::now(), s)), true);
    }
    fn forget_digits(&mut self) {
        (self.digits, self.first, self.fresh, self.bare) = Default::default();
    }
}

fn dir() -> PathBuf {
    file("diary")
}
fn path(id: u64) -> PathBuf {
    dir().join(format!("{id}.json"))
}
fn door(secret: &str, key: &Key) -> Option<Door> {
    let k = Key::new(secret)?;
    let (nonce, kept) = key.within(&k)?;
    Some(Door { salt: hex(&k.salt), rounds: k.rounds, nonce: hex(&nonce), key: hex(&kept) })
}
fn through(d: &Door, secret: &str) -> Option<Key> {
    let k = Key::again(secret, unhex(&d.salt)?.try_into().ok()?, d.rounds)?;
    Key::from_within(&k, &unhex(&d.nonce)?, &unhex(&d.key)?)
}
fn build(f: &Fresh) -> Option<Safe> {
    let key = Key::random()?;
    let doors = Doors { digits: door(&f.digits, &key)?, answer: door(&f.answer, &key)?, question: f.question.clone() };
    Some(Safe { key, doors })
}
fn pack(book: &Book, safe: Option<&Safe>) -> Option<Vec<u8>> {
    let plain = book.write();
    let kept = match safe {
        None => Kept::Open(Book::read(&plain)?),
        Some(s) => {
            let (nonce, data) = s.key.lock(&plain)?;
            Kept::Sealed { doors: Box::new(s.doors.clone()), nonce: hex(&nonce), data: hex(&data) }
        }
    };
    Some(kept.write())
}
enum Found {
    New,
    Odd,
    Kept(Kept),
}
fn fetch(p: &Path) -> Found {
    match std::fs::read(p) {
        Ok(b) => Kept::read(&b).map_or(Found::Odd, Found::Kept),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Found::New,
        Err(_) => Found::Odd,
    }
}
fn unpack(kept: Kept, secret: &str, by_answer: bool) -> Option<(Book, Safe)> {
    let Kept::Sealed { doors, nonce, data } = kept else { return None };
    let key = through(if by_answer { &doors.answer } else { &doors.digits }, secret)?;
    let book = Book::read(&key.unlock(&unhex(&nonce)?, &unhex(&data)?)?)?;
    Some((book, Safe { key, doors: *doors }))
}
/// Trying a key takes a moment, so it is done next to everything else.
fn aside(link: &Link, work: impl FnOnce() -> Msg + Send + 'static) {
    let link = link.clone();
    let _ = std::thread::Builder::new().name("diary".into()).spawn(move || link.send(work()));
}

impl App {
    pub fn diary_ready(&mut self) {
        let d = &mut self.st.desk;
        if !std::mem::replace(&mut d.loaded, true) {
            d.shelf = store::load(&dir().join("shelf.json"));
            // Books nobody has put on the shelf, should its list ever get lost.
            for e in std::fs::read_dir(dir()).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let Some(id) = name.strip_suffix(".json").and_then(|n| n.parse::<u64>().ok()).filter(|id| d.shelf.find(*id).is_none()) else { continue };
                if let Found::Kept(k) = fetch(&e.path()) {
                    let sealed = matches!(k, Kept::Sealed { .. });
                    d.shelf.books.push(Cover { id, title: "Bulunan günlük".into(), sealed, lock: if sealed { Lock::Padlock } else { Lock::None }, ..Default::default() });
                }
            }
        }
        d.said.clear();
        self.st.now = util::local_now();
    }
    fn shelf_changed(&mut self) {
        self.unsaved.shelf = true;
        self.after(Tick::Save, 300);
        self.dirty |= topic::VIEW;
    }
    fn book_changed(&mut self) {
        self.st.desk.changed = true;
        self.unsaved.book = true;
        self.after(Tick::Save, 1500);
        self.dirty |= topic::VIEW | topic::EDIT;
    }
    /// Get what has changed ready for the disk.
    pub fn pack_diary(&mut self) {
        let d = &mut self.st.desk;
        if !d.open || !std::mem::take(&mut d.changed) {
            return;
        }
        let (memories, last) = (d.book.memories().len(), d.book.leaves.iter().map(|l| l.day.clone()).max().unwrap_or_default());
        let id = d.id;
        if let Some(c) = d.shelf.books.iter_mut().find(|b| b.id == id) {
            if (c.memories, &c.last) != (memories, &last) {
                (c.memories, c.last) = (memories, last);
                self.unsaved.shelf = true;
            }
        }
        match pack(&d.book, d.safe.as_deref()) {
            Some(b) => {
                self.unsaved.diaries.retain(|x| x.0 != path(id));
                self.unsaved.diaries.push((path(id), b));
            }
            None => d.changed = true,
        }
    }
    pub fn write_shelf(&self) -> bool {
        store::save(&dir().join("shelf.json"), &self.st.desk.shelf).is_ok()
    }
    /// Put the book away. Nothing that was in it stays behind.
    pub fn shut_diary(&mut self) {
        if !self.st.desk.open && self.st.desk.room == Room::Shelf {
            return;
        }
        if matches!(self.st.field, Some(Field::Leaf(_) | Field::DiaryTitle | Field::DiaryAnswer)) {
            self.set_field(None);
        }
        self.pack_diary();
        self.save();
        self.cancel(Tick::Diary);
        self.st.drafts.retain(|f, _| !matches!(f, Field::Leaf(_) | Field::DiaryTitle | Field::DiaryAnswer));
        let d = &mut self.st.desk;
        (d.book, d.safe, d.open, d.changed) = Default::default();
        d.forget_digits();
        (d.room, d.id, d.spread, d.leaf, d.picked, d.swing, d.flying, d.busy, d.sure, d.lost) = Default::default();
        self.dirty |= topic::VIEW | topic::EDIT;
    }
    /// The screen was locked or went dark: a locked book does not stay open on it.
    pub fn guard_diary(&mut self) {
        if self.st.desk.locked() || matches!(self.st.desk.room, Room::Vault(_)) {
            self.shut_diary();
        }
    }
    fn show_room(&mut self, r: Room) {
        self.set_field(None);
        self.st.desk.room = r;
        self.st.desk.said.clear();
        self.st.desk.sure = false;
        self.dirty |= topic::VIEW | topic::EDIT;
        match r {
            Room::Vault(Step::Question | Step::Answer) => {
                self.st.drafts.insert(Field::DiaryAnswer, TextBox::default());
                self.set_field(Some(Field::DiaryAnswer));
            }
            Room::Edit => self.set_field(Some(Field::DiaryTitle)),
            _ => {}
        }
    }

    pub fn diary(&mut self, a: Dia) {
        let today = self.st.today();
        self.dirty |= topic::VIEW;
        // While something moves it cannot be used.
        if self.st.desk.flying || self.st.desk.busy {
            return;
        }
        match a {
            Dia::Mood(m) => {
                self.st.desk.shelf.moods.insert(today.key(), m);
                self.shelf_changed();
            }
            Dia::Add => {
                let n = self.st.desk.shelf.books.len();
                if n >= Shelf::MOST {
                    return self.st.desk.say("Rafta yer kalmadı", true);
                }
                self.st.desk.draft = Cover { color: (n * 5 + 6) % COVERS.len(), lock: Lock::Padlock, ..Default::default() };
                self.st.desk.forget_digits();
                self.st.drafts.insert(Field::DiaryTitle, TextBox::default());
                self.show_room(Room::Edit);
            }
            Dia::Edit(id) => {
                let Some(c) = self.st.desk.shelf.find(id).cloned() else { return };
                self.st.drafts.insert(Field::DiaryTitle, TextBox::new(&c.title));
                self.st.desk.draft = c;
                self.st.desk.forget_digits();
                self.st.desk.picked = None;
                self.show_room(Room::Edit);
            }
            Dia::Color(i) => self.st.desk.draft.color = i,
            Dia::Lock(l) => self.st.desk.draft.lock = l,
            Dia::Paper(p) => self.st.desk.draft.paper = p,
            Dia::Secure => {
                self.st.desk.forget_digits();
                self.show_room(Room::Vault(Step::Choose));
            }
            Dia::Unsecure => {
                let d = &mut self.st.desk;
                (d.fresh, d.bare) = (None, d.draft.sealed && d.locked());
            }
            Dia::Open(id) => self.take_diary(id),
            Dia::Forgot => {
                match fetch(&path(self.st.desk.id)) {
                    Found::Kept(Kept::Sealed { doors, .. }) => self.st.desk.asked = doors.question,
                    _ => return self.st.desk.say("Dosya okunamadı", true),
                }
                self.show_room(Room::Vault(Step::Answer));
            }
            Dia::Digit(c) => self.digit(c),
            Dia::Back => {
                self.st.desk.digits.pop();
            }
            Dia::Question(on) => {
                let n = QUESTIONS.len();
                let d = &mut self.st.desk;
                d.question = (d.question + if on { 1 } else { n - 1 }) % n;
            }
            Dia::Save => match self.st.desk.room {
                Room::Edit => self.save_cover(),
                Room::Vault(_) => self.submit_answer(),
                _ => {}
            },
            Dia::Cancel => self.leave_room(),
            Dia::Delete => {
                if !std::mem::replace(&mut self.st.desk.sure, true) {
                    return;
                }
                let id = self.st.desk.draft.id;
                let gone = std::fs::remove_file(path(id));
                if gone.is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound) {
                    return self.st.desk.say("Silinemedi, dosya meşgul", true);
                }
                self.unsaved.diaries.retain(|x| x.0 != path(id));
                self.st.desk.changed = false;
                self.st.desk.open = false;
                self.st.desk.shelf.books.retain(|b| b.id != id);
                self.shelf_changed();
                self.shut_diary();
            }
            Dia::Turn(on) => {
                let s = self.st.desk.spread;
                if on && self.st.desk.book.goes_on(s) {
                    self.turn_to(s + 1, pages(s + 1).0.unwrap_or(0));
                } else if !on && s > 0 {
                    self.turn_to(s - 1, pages(s - 1).1);
                }
            }
            Dia::Go(leaf) => self.turn_to(spread(leaf), leaf),
            Dia::Font(i) => self.restyle_leaf(|l| l.font = i),
            Dia::Ink(i) => self.restyle_leaf(|l| l.ink = i),
            Dia::Size(i) => self.restyle_leaf(|l| l.size = i),
            Dia::Tool(t) => self.st.desk.tool = t,
            Dia::Stick(kind) => {
                let leaf = self.st.desk.leaf;
                let l = self.st.desk.book.leaf(leaf);
                if l.stickers.len() < Leaf::STICKERS {
                    l.stickers.push(Sticker::new(kind, l.stickers.len()));
                    self.st.desk.picked = Some((leaf, self.st.desk.book.leaves[leaf].stickers.len() - 1));
                    self.stamp(leaf);
                }
            }
            Dia::Sticker(l, i) => {
                let d = &mut self.st.desk;
                (d.picked, d.leaf) = (Some((l, i)), l);
            }
            Dia::Grow(on) => {
                if let Some((l, i)) = self.st.desk.picked {
                    if let Some(s) = self.st.desk.book.leaf(l).stickers.get_mut(i) {
                        s.grow(if on { 8 } else { -8 });
                    }
                    self.stamp(l);
                }
            }
            Dia::Peel => {
                if let Some((l, i)) = self.st.desk.picked.take() {
                    let all = &mut self.st.desk.book.leaf(l).stickers;
                    if i < all.len() {
                        all.remove(i);
                    }
                    self.stamp(l);
                }
            }
            Dia::Finish => self.finish_diary(),
        }
    }
    /// Back to where one came from.
    fn leave_room(&mut self) {
        let d = &self.st.desk;
        match d.room {
            Room::Vault(_) if d.lost => self.enter_book(),
            Room::Vault(Step::Answer) => self.show_room(Room::Vault(Step::Enter)),
            Room::Vault(Step::Enter) => self.shut_diary(),
            Room::Vault(_) => {
                self.st.desk.forget_digits();
                self.show_room(Room::Edit)
            }
            Room::Edit if d.open => {
                self.st.desk.forget_digits();
                self.show_room(Room::Open);
                let l = self.st.desk.leaf;
                self.set_field(Some(Field::Leaf(l)));
            }
            _ => self.shut_diary(),
        }
    }
    fn take_diary(&mut self, id: u64) {
        if self.st.desk.shelf.find(id).is_none() {
            return;
        }
        // The last thing that was written may not be on the disk yet.
        self.save();
        match fetch(&path(id)) {
            Found::Odd => self.st.desk.say("Bu günlüğün dosyası okunamadı. Dosyaya dokunulmadı", true),
            Found::New => {
                self.st.desk.id = id;
                self.st.desk.book = Book::default();
                self.enter_book();
            }
            Found::Kept(Kept::Open(b)) => {
                self.st.desk.id = id;
                self.st.desk.book = b;
                self.enter_book();
            }
            Found::Kept(Kept::Sealed { .. }) => {
                self.st.desk.id = id;
                self.st.desk.forget_digits();
                self.show_room(Room::Vault(Step::Enter));
            }
        }
    }
    /// The book is there: open it where it goes on.
    fn enter_book(&mut self) {
        let today = self.st.today();
        self.st.now = util::local_now();
        self.show_room(Room::Open);
        let d = &mut self.st.desk;
        d.open = true;
        d.lost = false;
        d.forget_digits();
        d.book.tidy(today);
        d.leaf = d.book.today(today);
        d.spread = spread(d.leaf);
        d.tool = Tool::default();
        d.picked = None;
        let s = d.spread;
        d.book.leaf(pages(s).1);
        self.fly(Swing::Cover(true, s));
    }
    fn fly(&mut self, s: Swing) {
        if self.motion.reduced {
            self.st.desk.swing = None;
            self.st.desk.flying = false;
            return self.after(Tick::Diary, 0);
        }
        self.st.desk.swing(s);
        self.dirty |= topic::VIEW;
        // A little before it is taken away, so what lies under it is there by then.
        self.later(Tick::Diary, view::time(s).as_millis() as u64);
    }
    /// What was on its way has arrived.
    pub fn diary_landed(&mut self) {
        let d = &mut self.st.desk;
        let was = d.swing.take().map(|s| s.2);
        d.flying = false;
        self.dirty |= topic::VIEW;
        match (was, self.st.desk.room) {
            (Some(Swing::Cover(false, _)), _) => {
                let said = std::mem::take(&mut self.st.desk.said);
                self.shut_diary();
                self.st.desk.said = said;
            }
            (Some(Swing::Door), _) => self.enter_book(),
            (_, Room::Open) => {
                if self.st.desk.sure {
                    let said = std::mem::take(&mut self.st.desk.said);
                    self.shut_diary();
                    self.st.desk.said = said;
                } else if self.panel() == Some(&What::Diary) {
                    let l = self.st.desk.leaf;
                    self.set_field(Some(Field::Leaf(l)));
                }
            }
            _ => {}
        }
    }
    fn turn_to(&mut self, to: usize, leaf: usize) {
        self.set_field(None);
        let d = &mut self.st.desk;
        d.picked = None;
        d.leaf = leaf;
        d.book.leaf(pages(to).1.max(leaf));
        let from = std::mem::replace(&mut d.spread, to);
        if from == to {
            return self.after(Tick::Diary, 0);
        }
        self.fly(Swing::Leaf(from, to));
    }
    fn finish_diary(&mut self) {
        self.st.now = util::local_now();
        let now = self.st.now;
        self.set_field(None);
        let d = &mut self.st.desk;
        let before = d.book.memories().len();
        d.book.keep(now);
        d.picked = None;
        let said = if d.book.memories().len() > before { format!("Arşivlendi · {}", self.st.moment(now)) } else { String::new() };
        self.st.desk.say(&said, false);
        self.book_changed();
        let s = self.st.desk.spread;
        // Without motion it is the landing that has to know.
        self.st.desk.sure = self.motion.reduced;
        self.fly(Swing::Cover(false, s));
    }

    fn digit(&mut self, c: char) {
        let Room::Vault(step @ (Step::Enter | Step::Choose | Step::Again)) = self.st.desk.room else { return };
        self.st.now = util::local_now();
        let now = self.st.now;
        if step == Step::Enter {
            let left = self.st.desk.cover().map_or(0, |c| (c.until - now).min(600));
            if left > 0 {
                return self.st.desk.say(&format!("Çok fazla yanlış deneme. {left} saniye bekle"), true);
            }
        }
        let d = &mut self.st.desk;
        d.said.clear();
        d.digits.push(c);
        if d.digits.len() < DIGITS {
            return;
        }
        let digits = std::mem::take(&mut d.digits);
        match step {
            Step::Enter => self.try_key(digits, false),
            Step::Choose => {
                self.st.desk.first = digits;
                self.show_room(Room::Vault(Step::Again));
            }
            _ if self.st.desk.first == digits => self.show_room(Room::Vault(Step::Question)),
            _ => {
                self.show_room(Room::Vault(Step::Choose));
                self.st.desk.say("İki şifre aynı değildi, baştan seç", true);
            }
        }
    }
    fn try_key(&mut self, secret: String, by_answer: bool) {
        let id = self.st.desk.id;
        let Found::Kept(kept) = fetch(&path(id)) else { return self.st.desk.say("Dosya okunamadı", true) };
        self.st.desk.busy = true;
        aside(&self.link, move || Msg::DiaryOpened(id, by_answer, unpack(kept, &secret, by_answer).map(Box::new)));
    }
    pub fn diary_opened(&mut self, id: u64, by_answer: bool, r: Option<Box<(Book, Safe)>>) {
        // The window may have been closed in the meantime.
        if !self.st.desk.busy || self.st.desk.id != id || !matches!(self.st.desk.room, Room::Vault(Step::Enter | Step::Answer)) {
            return;
        }
        self.st.desk.busy = false;
        self.dirty |= topic::VIEW;
        let now = util::local_now();
        let Some(c) = self.st.desk.shelf.books.iter_mut().find(|b| b.id == id) else { return };
        let Some(r) = r else {
            c.wrong += 1;
            let left = wait(c.wrong);
            c.until = now + left;
            self.st.desk.said = if left > 0 {
                format!("Yanlış. {left} saniye bekle")
            } else if by_answer {
                "Cevap yanlış".into()
            } else {
                "Şifre yanlış".into()
            };
            self.st.desk.bad = true;
            return self.shelf_changed();
        };
        (c.wrong, c.until, c.sealed) = (0, 0, true);
        self.shelf_changed();
        let (book, safe) = *r;
        self.st.desk.book = book;
        self.st.desk.safe = Some(Rc::new(safe));
        self.st.desk.open = true;
        if by_answer {
            self.st.desk.lost = true;
            self.show_room(Room::Vault(Step::Choose));
            return self.st.desk.say("Doğru! Şimdi yeni bir şifre seç", false);
        }
        self.fly(Swing::Door);
        if !self.st.desk.flying {
            self.cancel(Tick::Diary);
            self.enter_book();
        }
    }
    fn submit_answer(&mut self) {
        let Some(a) = answer(self.st.draft(Field::DiaryAnswer)) else { return self.st.desk.say("En az 2 harf yaz", true) };
        match self.st.desk.room {
            Room::Vault(Step::Answer) => {
                let now = util::local_now();
                let left = self.st.desk.cover().map_or(0, |c| (c.until - now).min(600));
                if left > 0 {
                    return self.st.desk.say(&format!("Çok fazla yanlış deneme. {left} saniye bekle"), true);
                }
                self.try_key(a, true)
            }
            Room::Vault(Step::Question) => {
                let d = &mut self.st.desk;
                d.fresh = Some(Fresh { digits: std::mem::take(&mut d.first), question: QUESTIONS[d.question].into(), answer: a });
                if d.lost {
                    return self.lock_up();
                }
                d.bare = false;
                if d.draft.lock == Lock::None {
                    d.draft.lock = Lock::Padlock;
                }
                self.show_room(Room::Edit);
            }
            _ => {}
        }
    }
    /// Make the safe for what was chosen.
    fn lock_up(&mut self) {
        let Some(f) = self.st.desk.fresh.take() else { return };
        let id = self.st.desk.id;
        self.st.desk.busy = true;
        aside(&self.link, move || Msg::DiarySafe(id, build(&f).map(Box::new)));
    }
    pub fn diary_safe(&mut self, id: u64, s: Option<Box<Safe>>) {
        if !self.st.desk.busy || self.st.desk.id != id {
            return;
        }
        self.st.desk.busy = false;
        self.dirty |= topic::VIEW;
        let Some(s) = s else { return self.st.desk.say("Kilitlenemedi, yeniden dene", true) };
        let s = Some(Rc::new(*s));
        if self.st.desk.lost {
            self.st.desk.safe = s;
            self.book_changed();
            return self.enter_book();
        }
        self.keep_cover(s);
    }
    fn save_cover(&mut self) {
        let title = self.st.draft(Field::DiaryTitle).trim().chars().take(40).collect::<String>();
        let d = &mut self.st.desk;
        d.draft.title = if title.is_empty() { "Günlüğüm".into() } else { title };
        d.id = d.draft.id;
        if d.fresh.is_some() {
            return self.lock_up();
        }
        self.keep_cover(None);
    }
    /// The cover is done, with a new lock if there is one.
    fn keep_cover(&mut self, safe: Option<Rc<Safe>>) {
        let now = util::now();
        let d = &mut self.st.desk;
        let mut c = d.draft.clone();
        let new = c.id == 0;
        if new {
            c.id = d.shelf.fresh(now);
            d.book = Book::default();
        } else if safe.is_some() && !d.open {
            // It lies on the disk for everybody to read; from now on it does not.
            match fetch(&path(c.id)) {
                Found::Kept(Kept::Open(b)) => d.book = b,
                Found::New => d.book = Book::default(),
                _ => return d.say("Bu günlüğün dosyası okunamadı", true),
            }
        }
        let was_open = d.open;
        d.id = c.id;
        if safe.is_some() || d.bare {
            d.safe = safe;
            (c.sealed, c.wrong, c.until) = (d.safe.is_some(), 0, 0);
            d.open = true;
            self.book_changed();
        }
        let d = &mut self.st.desk;
        d.forget_digits();
        match d.shelf.books.iter_mut().find(|b| b.id == c.id) {
            Some(b) => *b = Cover { memories: b.memories, last: b.last.clone(), ..c },
            None => d.shelf.books.push(c),
        }
        self.shelf_changed();
        self.pack_diary();
        self.save();
        if new {
            self.enter_book();
        } else if was_open {
            self.show_room(Room::Open);
            let l = self.st.desk.leaf;
            self.set_field(Some(Field::Leaf(l)));
        } else {
            self.shut_diary();
        }
    }

    // On a page.

    /// Something is on it now: whose day it was, and when.
    fn stamp(&mut self, i: usize) {
        self.st.now = util::local_now();
        let (now, today) = (self.st.now, self.st.today());
        let mood = self.st.desk.shelf.mood(today);
        let l = self.st.desk.book.leaf(i);
        if l.day.is_empty() {
            (l.day, l.mood) = (today.key(), mood);
        }
        l.touched = now;
        self.book_changed();
    }
    fn restyle_leaf(&mut self, f: impl Fn(&mut Leaf)) {
        let i = self.st.desk.leaf;
        f(self.st.desk.book.leaf(i));
        let at = self.st.drafts.get(&Field::Leaf(i)).map_or(0, |t| t.caret);
        if self.st.desk.book.leaves[i].blank() {
            self.dirty |= topic::VIEW | topic::EDIT;
        } else {
            self.stamp(i);
            self.flow(i, at);
        }
    }
    /// The text of a page is another one.
    pub fn leaf_edited(&mut self, i: usize) {
        let Some(t) = self.st.drafts.get(&Field::Leaf(i)) else { return };
        let (text, at) = (t.text.clone(), t.caret);
        self.st.desk.book.leaf(i).text = text;
        self.stamp(i);
        self.flow(i, at);
    }
    fn flow(&mut self, i: usize, at: usize) {
        let sh = self.gfx.shared.clone();
        let d = &mut self.st.desk;
        let (page, caret) = d.book.flow(i, at, |l| view::fits(&sh, l));
        if self.st.desk.book.leaves[i].text == self.st.draft(Field::Leaf(i)) {
            return;
        }
        self.st.desk.picked = None;
        self.st.drafts.retain(|f, _| !matches!(f, Field::Leaf(_)));
        if spread(page) != self.st.desk.spread {
            // On to the next pages; the caret goes along.
            self.turn_to(spread(page), page);
            let mut t = TextBox::page(&self.st.desk.book.leaves[page].text);
            t.place(caret, false);
            self.st.drafts.insert(Field::Leaf(page), t);
        } else {
            self.put_caret(page, caret);
        }
    }
    /// Go on writing there.
    fn put_caret(&mut self, page: usize, at: usize) {
        self.st.field = None;
        self.st.desk.leaf = page;
        let mut t = TextBox::page(&self.st.desk.book.leaf(page).text);
        t.place(at, false);
        self.st.drafts.insert(Field::Leaf(page), t);
        self.st.field = Some(Field::Leaf(page));
        self.dirty |= topic::EDIT | topic::VIEW;
    }
    pub fn open_leaf(&mut self, i: usize) {
        let text = self.st.desk.book.leaf(i).text.clone();
        let same = self.st.drafts.get(&Field::Leaf(i)).is_some_and(|t| t.text == text);
        if !same {
            self.st.drafts.insert(Field::Leaf(i), TextBox::page(&text));
        }
        self.st.desk.leaf = i;
        self.st.desk.picked = None;
    }
    /// A key on a page. `true` if that was all there was to do.
    pub fn leaf_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let Some(Field::Leaf(i)) = self.st.field.filter(|_| self.focus.is_none()) else { return false };
        if self.st.desk.flying {
            return !matches!(k, VK_ESCAPE | VK_TAB);
        }
        let sh = self.gfx.shared.clone();
        let l = self.st.desk.book.leaf(i).clone();
        let s = view::script(&l, 1.0);
        let Some(t) = self.st.drafts.get_mut(&Field::Leaf(i)) else { return false };
        let len = t.len();
        let none = t.selection().0 == t.selection().1;
        let c = sh.script_caret(&t.text, &s, view::TEXT_W, t.caret);
        let row = |dy: f32, x: f32| sh.script_at(&t.text, &s, view::TEXT_W, x, c.cy() + dy * view::LINE);
        let last = sh.script_caret(&t.text, &s, view::TEXT_W, len).y;
        match k {
            VK_PRIOR | VK_NEXT => {
                self.diary(Dia::Turn(k == VK_NEXT));
                return true;
            }
            VK_DELETE if self.st.desk.picked.is_some() => {
                self.diary(Dia::Peel);
                return true;
            }
            VK_RETURN => t.insert("\n"),
            VK_UP if c.y < 1.0 => t.go(Move::Start, shift),
            VK_DOWN if c.y >= last - 1.0 => t.go(Move::End, shift),
            VK_UP | VK_DOWN => {
                let to = row(if k == VK_UP { -1.0 } else { 1.0 }, c.x);
                t.place(to, shift)
            }
            VK_HOME if !ctrl => {
                let to = row(0.0, -1.0);
                t.place(to, shift)
            }
            VK_END if !ctrl => {
                let to = row(0.0, 1e4);
                t.place(to, shift)
            }
            // Over the edge of a page to the one next to it.
            VK_LEFT | VK_BACK if t.caret == 0 && none && !shift && i > 0 => {
                if spread(i - 1) == self.st.desk.spread {
                    let end = self.st.desk.book.leaf(i - 1).text.chars().count();
                    self.set_field(None);
                    self.put_caret(i - 1, end);
                }
                return true;
            }
            VK_RIGHT if t.caret == len && none && !shift && spread(i + 1) == self.st.desk.spread => {
                self.set_field(None);
                self.put_caret(i + 1, 0);
                return true;
            }
            VK_C | VK_X if ctrl => {
                let cut = t.selected();
                if !cut.is_empty() {
                    // Not into the list of what was copied, nor to other devices.
                    clipboard::write_quietly(self.link_host(), &cut);
                    if k == VK_X {
                        if let Some(t) = self.st.drafts.get_mut(&Field::Leaf(i)) {
                            t.insert("");
                        }
                        self.leaf_edited(i);
                    }
                }
                return true;
            }
            _ => return false,
        }
        self.dirty |= topic::EDIT;
        if k == VK_RETURN {
            self.leaf_edited(i);
        }
        true
    }
    /// A sticker on the pointer, at a point of the window.
    pub fn drag_sticker(&mut self, size: (f32, f32), at: (f32, f32)) {
        let Some((l, i)) = self.st.desk.picked else { return };
        let places = view::Places::new(size.0, size.1);
        let (left, right) = pages(self.st.desk.spread);
        // The page it is over, or the one it was on.
        let over = if at.0 < places.right.x { left.unwrap_or(right) } else { right };
        let r = if Some(over) == left { places.left } else { places.right };
        let Some(mut s) = self.st.desk.book.leaf(l).stickers.get(i).cloned() else { return };
        s.go((at.0 - r.x) / r.w, (at.1 - r.y) / r.h);
        if over != l && self.st.desk.book.leaf(over).stickers.len() < Leaf::STICKERS {
            self.st.desk.book.leaf(l).stickers.remove(i);
            self.st.desk.book.leaf(over).stickers.push(s);
            self.st.desk.picked = Some((over, self.st.desk.book.leaves[over].stickers.len() - 1));
            self.st.desk.leaf = over;
            self.stamp(over);
        } else {
            self.st.desk.book.leaf(l).stickers[i] = s;
        }
        self.dirty |= topic::VIEW;
    }
    pub fn drop_sticker(&mut self) {
        if let Some((l, _)) = self.st.desk.picked {
            self.stamp(l);
        }
    }
    pub fn vault_key(&mut self, k: VIRTUAL_KEY) -> bool {
        if self.panel() != Some(&What::Diary) || !matches!(self.st.desk.room, Room::Vault(Step::Enter | Step::Choose | Step::Again)) || self.focus.is_some() {
            return false;
        }
        match k {
            VK_BACK => self.diary(Dia::Back),
            _ => return false,
        }
        true
    }
    /// `true` if it was a digit for the safe.
    pub fn vault_typed(&mut self, c: char) -> bool {
        let there = self.panel() == Some(&What::Diary) && matches!(self.st.desk.room, Room::Vault(Step::Enter | Step::Choose | Step::Again));
        if there && c.is_ascii_digit() {
            self.diary(Dia::Digit(c));
        }
        there
    }
}
impl State {
    /// `28 Aralık 21:45`.
    pub fn moment(&self, at: i64) -> String {
        let d = smooth_core::date::Date::of(at);
        let year = if d.y == self.today().y { String::new() } else { format!(" {}", d.y) };
        format!("{} {}{year} {}", d.d, smooth_core::i18n::month(d.m), self.clock(minutes(at)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_locked_book_opens_with_its_digits_or_its_answer() {
        let mut b = Book::default();
        *b.leaf(0) = Leaf { text: "çok gizli".into(), day: "2026-12-28".into(), ..Default::default() };
        let safe = build(&Fresh { digits: "123456".into(), question: QUESTIONS[1].into(), answer: "ayşe".into() }).unwrap();
        let file = pack(&b, Some(&safe)).unwrap();
        assert!(!String::from_utf8_lossy(&file).contains("gizli"));
        let open = |s: &str, by| unpack(Kept::read(&file).unwrap(), s, by);
        for (secret, by, opens) in [("123456", false, true), ("ayşe", true, true), ("123457", false, false), ("123456", true, false)] {
            assert_eq!(open(secret, by).map(|r| r.0 == b), opens.then_some(true), "{secret}");
        }
        // Written again with the same key, the same doors still open it.
        let (mut b, safe) = open("ayşe", true).unwrap();
        b.leaf(0).text.push('!');
        let file = pack(&b, Some(&safe)).unwrap();
        assert_eq!(unpack(Kept::read(&file).unwrap(), "123456", false).unwrap().0, b);
        assert!(matches!(Kept::read(&pack(&b, None).unwrap()), Some(Kept::Open(o)) if o == b));
    }
}
