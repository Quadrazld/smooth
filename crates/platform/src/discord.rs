//! The line to Discord: its pipe on this computer, open only while somebody holds a `Line`.
//!
//! What is said is decided in `core/discord.rs`. One thread waits for the pipe and for us at the same time, and sleeps until either has something.
use crate::{vault, web, Post};
use smooth_core::discord::{self as talk, granted, Do, Door, Frames, Goal, NoGrant, Proof, Status, Switch, Talk, Then, Tokens, Why, SLOW};
use smooth_core::store::write_atomic;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCryptHash, BCRYPT_SHA256_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE};
use windows::Win32::System::IO::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Said(talk::Heard),
    /// There is a permission on the disk now.
    Saved,
    /// Nobody is on the line any more, and trying again would not help.
    Over,
}
enum Order {
    /// Discord may have just been started.
    Try,
    Switch(Switch),
    People(bool),
    Watch(Vec<Door>),
    Leave,
}
struct Owned(HANDLE);
// SAFETY: events and pipes belong to the whole program.
unsafe impl Send for Owned {}
unsafe impl Sync for Owned {}
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
/// Whether what lets us in may still be written.
#[derive(Clone)]
pub struct Keep(Arc<Mutex<bool>>);
impl Default for Keep {
    fn default() -> Keep {
        Keep(Arc::new(Mutex::new(true)))
    }
}
impl Keep {
    /// Deletes it. No line that was given this writes it any more, even if an answer is on its way.
    pub fn forget(&self, file: &Path) -> std::io::Result<()> {
        let mut keep = self.0.lock().unwrap_or_else(|e| e.into_inner());
        *keep = false;
        match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}
pub struct Line {
    tx: Sender<Order>,
    wake: Arc<Owned>,
}
impl Line {
    fn order(&self, o: Order) {
        let _ = self.tx.send(o);
        unsafe {
            let _ = SetEvent(self.wake.0);
        }
    }
    pub fn try_now(&self) {
        self.order(Order::Try);
    }
    /// Whether who is there and who speaks is wanted. At first it is not.
    pub fn show_people(&self, on: bool) {
        self.order(Order::People(on));
    }
    /// The channels one can go to.
    pub fn watch(&self, doors: Vec<Door>) {
        self.order(Order::Watch(doors));
    }
    pub fn switch(&self, s: Switch) {
        self.order(Order::Switch(s));
    }
}
impl Drop for Line {
    fn drop(&mut self) {
        self.order(Order::Leave);
    }
}

const PURPOSE: &str = "Smooth: Discord";
pub enum With {
    /// Discord asks the user first.
    Ask { stream: bool },
    /// What is in the file.
    Kept,
}
/// `file`: where the permission is.
pub fn open(client: &str, with: With, file: PathBuf, keep: Keep, post: Post<Heard>) -> Option<Line> {
    // A copy that is being tried out by a script leaves the real one alone.
    let test = std::env::var_os("SMOOTH_TEST").is_some();
    let world = World { pipes: if test { r"\\?\pipe\smooth-test-discord-" } else { r"\\?\pipe\discord-ipc-" }, swap: web::discord_tokens, wait: talk::wait, patience: Duration::from_secs(15) };
    open_in(world, client, with, file, keep, post)
}
/// What tests put something else in place of.
struct World {
    pipes: &'static str,
    swap: fn(&str) -> Result<(u32, String)>,
    wait: fn(usize) -> Duration,
    /// For answers that need nobody.
    patience: Duration,
}
fn open_in(world: World, client: &str, with: With, file: PathBuf, keep: Keep, post: Post<Heard>) -> Option<Line> {
    let (tx, rx) = channel();
    let wake = Arc::new(Owned(unsafe { CreateEventW(None, false, false, None) }.ok()?));
    let mut s = Serve { world, client: client.into(), file, post, rx, wake: wake.clone(), keep, people: false, stream: matches!(with, With::Ask { stream: true }), doors: vec![] };
    std::thread::Builder::new().name("discord".into()).spawn(move || s.run(with)).ok()?;
    Some(Line { tx, wake })
}
fn now() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
fn proof() -> Option<Proof> {
    let (mut b, mut sha) = ([0u8; 32], [0u8; 32]);
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok().ok()? };
    let verifier = talk::base64url(&b);
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, verifier.as_bytes(), &mut sha).ok().ok()? };
    Some(Proof { verifier, challenge: talk::base64url(&sha) })
}
fn kept(file: &Path) -> Option<Tokens> {
    // A few hundred bytes. Anything else is not ours.
    std::fs::metadata(file).ok().filter(|m| m.len() < 64 << 10)?;
    Tokens::read(&vault::unlock(&smooth_core::store::read_kept(file)?, PURPOSE)?)
}

struct Serve {
    world: World,
    client: String,
    file: PathBuf,
    post: Post<Heard>,
    rx: Receiver<Order>,
    wake: Arc<Owned>,
    keep: Keep,
    people: bool,
    stream: bool,
    doors: Vec<Door>,
}
enum End {
    /// We did.
    Left,
    /// And whether it was a good connection.
    Again(bool),
    Now,
    Stop,
}
impl Serve {
    fn tell(&self, s: Status) {
        (self.post)(Heard::Said(talk::Heard::Status(s)));
    }
    fn over(&self, s: Status) {
        self.tell(s);
        (self.post)(Heard::Over);
    }
    fn run(&mut self, with: With) {
        let mut tokens = None;
        let mut asking = matches!(with, With::Ask { .. });
        if !asking {
            tokens = kept(&self.file).filter(|t| t.client == self.client);
            if tokens.is_none() {
                return self.over(Status::Trouble(Why::Ended));
            }
        }
        let mut tries = SLOW;
        // It is there, but perhaps has only just been started. That is worth a few quick tries, once.
        let mut met = false;
        loop {
            match Pipe::open(self.world.pipes) {
                Some(p) => {
                    let goal = match (tokens.take(), proof()) {
                        (Some(t), _) => Goal::Enter(t),
                        (None, Some(p)) => Goal::Ask(p, self.stream),
                        (None, None) => return self.over(Status::Trouble(Why::Odd)),
                    };
                    self.tell(Status::Linking);
                    let end = self.talk(p, goal, &mut tokens);
                    asking = tokens.is_none();
                    if !matches!(end, End::Left) {
                        (self.post)(Heard::Said(talk::Heard::Room(None)));
                    }
                    match end {
                        End::Left => return,
                        End::Stop => return (self.post)(Heard::Over),
                        End::Now => continue,
                        End::Again(good) => {
                            if good || !met {
                                tries = 0;
                            }
                            met = !good;
                        }
                    }
                    if asking {
                        // The question was not answered. It is not asked again without being told to.
                        return (self.post)(Heard::Over);
                    }
                }
                None if asking => return self.over(Status::Closed),
                None => {
                    met = false;
                    self.tell(Status::Closed);
                }
            }
            match self.rx.recv_timeout((self.world.wait)(tries)) {
                // There is nobody to switch anything.
                Ok(Order::Switch(_)) => {}
                Ok(Order::People(on)) => self.people = on,
                Ok(Order::Watch(d)) => self.doors = d,
                Ok(Order::Try) => tries = 0,
                Err(RecvTimeoutError::Timeout) => tries += 1,
                Ok(Order::Leave) | Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
    /// Until one of the two hangs up. `tokens`: what to enter with the next time.
    fn talk(&mut self, mut p: Pipe, goal: Goal, tokens: &mut Option<Tokens>) -> End {
        let (mut t, hello) = Talk::new(&self.client, goal);
        t.show_people(self.people);
        t.watch(self.doors.clone());
        let mut frames = Frames::default();
        let mut todo = VecDeque::from([Do::Say(hello)]);
        let (mut heard, mut good) = (Instant::now(), false);
        loop {
            while let Some(d) = todo.pop_front() {
                match d {
                    Do::Say(b) => {
                        if !p.write(&b, self.world.patience) {
                            tokens.clone_from(&t.tokens().cloned());
                            self.tell(Status::Closed);
                            return End::Again(good);
                        }
                    }
                    Do::Swap(body) => {
                        let r = match (self.world.swap)(&body) {
                            Ok((code, answer)) => granted(&self.client, code, &answer, now()),
                            Err(_) => Err(NoGrant::Later),
                        };
                        if let Ok(t) = &r {
                            match self.save(t) {
                                Some(true) => (self.post)(Heard::Saved),
                                Some(false) => {
                                    self.tell(Status::Trouble(Why::Save));
                                    return End::Stop;
                                }
                                None => return End::Left,
                            }
                        }
                        todo.extend(t.swapped(r, now()));
                        heard = Instant::now();
                    }
                    Do::Tell(h) => {
                        good |= h == talk::Heard::Status(Status::Linked);
                        (self.post)(Heard::Said(h));
                    }
                    Do::HangUp(then) => {
                        tokens.clone_from(&t.tokens().cloned());
                        return match then {
                            Then::Again => End::Again(false),
                            Then::Stop => End::Stop,
                        };
                    }
                }
            }
            tokens.clone_from(&t.tokens().cloned());
            let wait = match &tokens {
                _ if t.waits() => Some(self.world.patience.saturating_sub(heard.elapsed())),
                Some(t) => Some(t.left(now())),
                None => None,
            };
            match p.read(self.wake.0, wait) {
                Got::Bytes(b) => {
                    frames.push(b);
                    heard = Instant::now();
                    loop {
                        match frames.take() {
                            Ok(Some((op, body))) => todo.extend(t.hear(op, &body, now())),
                            Ok(None) => break,
                            Err(_) => {
                                self.tell(Status::Trouble(Why::Odd));
                                return End::Again(false);
                            }
                        }
                    }
                }
                Got::Woken => loop {
                    match self.rx.try_recv() {
                        Ok(Order::Try) => {}
                        Ok(Order::Switch(s)) => todo.extend(t.switch(s)),
                        Ok(Order::People(on)) => {
                            self.people = on;
                            todo.extend(t.show_people(on));
                        }
                        Ok(Order::Watch(d)) => {
                            self.doors.clone_from(&d);
                            todo.extend(t.watch(d));
                        }
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Ok(Order::Leave) | Err(_) => return End::Left,
                    }
                },
                Got::Late if t.waits() && heard.elapsed() >= self.world.patience => {
                    self.tell(Status::Trouble(Why::Odd));
                    return End::Again(false);
                }
                // New tokens are due, and those are fetched on the way in.
                Got::Late if !t.waits() && tokens.as_ref().is_some_and(|t| t.due(now())) => return End::Now,
                Got::Late => {}
                Got::Gone => {
                    self.tell(Status::Closed);
                    return End::Again(good);
                }
            }
        }
    }
    /// `None` if it is not wanted any more.
    fn save(&self, t: &Tokens) -> Option<bool> {
        let keep = self.keep.0.lock().unwrap_or_else(|e| e.into_inner());
        keep.then(|| vault::lock(&t.write(), PURPOSE).is_some_and(|b| write_atomic(&self.file, &b).is_ok()))
    }
}

enum Got<'a> {
    Bytes(&'a [u8]),
    Woken,
    Late,
    Gone,
}
/// Reading and writing at once, which Windows only does if neither waits.
struct Pipe {
    h: Owned,
    reads: Owned,
    writes: Owned,
    // In a place of their own: Windows writes there while a read is on its way.
    o: Box<OVERLAPPED>,
    b: Box<[u8; 16384]>,
    pending: bool,
}
impl Pipe {
    /// The first of the ten that is there.
    fn open(prefix: &str) -> Option<Pipe> {
        // Whoever is at the other end learns who we are, but cannot act as us.
        let flags = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
        let one = |n| unsafe { CreateFileW(&HSTRING::from(format!("{prefix}{n}")), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_NONE, None, OPEN_EXISTING, flags, None).ok() };
        let h = Owned((0..10).find_map(one)?);
        let event = || unsafe { CreateEventW(None, true, false, None).ok().map(Owned) };
        Some(Pipe { h, reads: event()?, writes: event()?, o: Box::default(), b: Box::new([0; 16384]), pending: false })
    }
    fn read(&mut self, wake: HANDLE, wait: Option<Duration>) -> Got<'_> {
        unsafe {
            if !self.pending {
                *self.o = OVERLAPPED { hEvent: self.reads.0, ..Default::default() };
                match ReadFile(self.h.0, Some(&mut self.b[..]), None, Some(&mut *self.o)) {
                    Ok(()) => {}
                    Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {}
                    Err(_) => return Got::Gone,
                }
                self.pending = true;
            }
            // Longer than a day is as good as for ever, and the clock may be set in between.
            let ms = wait.map_or(INFINITE, |w| w.min(Duration::from_secs(86_400)).as_millis() as u32 + 1);
            let r = WaitForMultipleObjects(&[self.reads.0, wake], false, ms);
            if r == WAIT_TIMEOUT {
                return Got::Late;
            }
            if r != WAIT_OBJECT_0 {
                return Got::Woken;
            }
            self.pending = false;
            let mut n = 0;
            match GetOverlappedResult(self.h.0, &*self.o, &mut n, false) {
                Ok(()) if n > 0 => Got::Bytes(&self.b[..n as usize]),
                _ => Got::Gone,
            }
        }
    }
    fn write(&self, mut b: &[u8], patience: Duration) -> bool {
        while !b.is_empty() {
            let mut n = 0;
            unsafe {
                let mut o = OVERLAPPED { hEvent: self.writes.0, ..Default::default() };
                match WriteFile(self.h.0, Some(b), None, Some(&mut o)) {
                    Ok(()) => {}
                    Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {}
                    Err(_) => return false,
                }
                if GetOverlappedResultEx(self.h.0, &o, &mut n, patience.as_millis() as u32, false).is_err() {
                    // It must not be written from `o` and `b` any more once they are gone.
                    let _ = CancelIoEx(self.h.0, Some(&o));
                    let _ = GetOverlappedResult(self.h.0, &o, &mut n, true);
                    return false;
                }
            }
            if n == 0 {
                return false;
            }
            b = &b[(n as usize).min(b.len())..];
        }
        true
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        if self.pending {
            unsafe {
                let _ = CancelIoEx(self.h.0, Some(&*self.o));
                let _ = GetOverlappedResult(self.h.0, &*self.o, &mut 0, true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::discord::{frame, Op, Room};
    use std::io::{Read, Write};
    use std::os::windows::io::FromRawHandle;
    use windows::Win32::System::Pipes::*;

    const APP: &str = "192741864418312192";
    const SOON: Duration = Duration::from_secs(5);

    /// Stands in for Discord, at a pipe of its own.
    struct Fake(std::fs::File, Frames);
    impl Fake {
        fn wait(name: &str) -> Fake {
            unsafe {
                let h = CreateNamedPipeW(&HSTRING::from(name), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE | PIPE_WAIT, 2, 65536, 65536, 0, None);
                assert!(!h.is_invalid());
                // Fails if somebody was faster, which is as good.
                let _ = ConnectNamedPipe(h, None);
                Fake(std::fs::File::from_raw_handle(h.0), Frames::default())
            }
        }
        fn hear(&mut self) -> Option<(Op, String)> {
            loop {
                if let Some((op, b)) = self.1.take().unwrap() {
                    return Some((op, String::from_utf8(b).unwrap()));
                }
                let mut b = [0; 4096];
                match self.0.read(&mut b) {
                    Ok(n) if n > 0 => self.1.push(&b[..n]),
                    _ => return None,
                }
            }
        }
        fn expect(&mut self, what: &str) {
            let (_, b) = self.hear().unwrap();
            assert!(b.contains(what), "{what} in {b}");
        }
        fn say(&mut self, v: &str) {
            self.0.write_all(&frame(Op::Frame, v.as_bytes())).unwrap();
        }
        /// Up to where it listens to channels.
        fn let_in(&mut self) {
            self.expect("\"v\":1");
            self.say(r#"{"cmd":"DISPATCH","evt":"READY","data":{"user":{"id":"53908232506183680"}}}"#);
            self.expect("\"access_token\":\"A\"");
            self.say(r#"{"cmd":"AUTHENTICATE","data":{}}"#);
            for e in ["VOICE_CHANNEL_SELECT", "VOICE_SETTINGS_UPDATE", "GET_VOICE_SETTINGS", "GET_SELECTED_VOICE_CHANNEL"] {
                self.expect(e);
            }
        }
    }
    fn good(body: &str) -> Result<(u32, String)> {
        assert!(body.contains("code=C&") && body.contains("code_verifier=") && !body.contains("secret"));
        Ok((200, r#"{"access_token":"A","refresh_token":"R","expires_in":604800}"#.into()))
    }
    fn never(_: &str) -> Result<(u32, String)> {
        panic!("nothing to ask for")
    }
    struct Test {
        file: PathBuf,
        rx: Receiver<Heard>,
        line: Option<Line>,
        keep: Keep,
    }
    impl Test {
        fn new(name: &str, pipes: &'static str, with: With, swap: fn(&str) -> Result<(u32, String)>) -> Test {
            let file = std::env::temp_dir().join(format!("smooth-discord-{name}-{}.bin", std::process::id()));
            if matches!(with, With::Kept) {
                let t = granted(APP, 200, &good("code=C&code_verifier=").unwrap().1, now()).ok().unwrap();
                std::fs::write(&file, vault::lock(&t.write(), PURPOSE).unwrap()).unwrap();
            }
            let (tx, rx) = channel();
            let world = World { pipes, swap, wait: |_| Duration::from_millis(50), patience: Duration::from_millis(1500) };
            let keep = Keep::default();
            Test { line: open_in(world, APP, with, file.clone(), keep.clone(), Arc::new(move |h| drop(tx.send(h)))), file, rx, keep }
        }
        fn next(&self) -> Heard {
            self.rx.recv_timeout(SOON).unwrap()
        }
        fn until(&self, h: Heard) {
            while self.next() != h {}
        }
        fn status(&self, s: Status) {
            self.until(Heard::Said(talk::Heard::Status(s)));
        }
    }
    impl Drop for Test {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.file);
        }
    }

    #[test]
    fn asks_keeps_and_hears() {
        const AT: &str = r"\\.\pipe\smooth-test-ask-";
        let server = std::thread::spawn(|| {
            let mut d = Fake::wait(&format!("{AT}3"));
            d.expect("\"v\":1");
            d.say(r#"{"cmd":"DISPATCH","evt":"READY","data":{}}"#);
            d.expect("\"code_challenge_method\":\"S256\"");
            // Longer than any answer that needs nobody.
            std::thread::sleep(Duration::from_millis(1800));
            d.say(r#"{"cmd":"AUTHORIZE","data":{"code":"C"}}"#);
            d.expect("\"access_token\":\"A\"");
            d.say(r#"{"cmd":"AUTHENTICATE","data":{}}"#);
            for _ in 0..4 {
                d.hear().unwrap();
            }
            d.say("nonsense");
            d.say(r#"{"cmd":"GET_SELECTED_VOICE_CHANNEL","data":{"id":"199737254929760257","name":"Genel"}}"#);
            for _ in 0..4 {
                d.hear().unwrap();
            }
            // Then we go, and it notices.
            assert!(d.hear().is_none());
        });
        std::thread::sleep(Duration::from_millis(200));
        let mut t = Test::new("ask", AT, With::Ask { stream: false }, good);
        t.status(Status::Asking);
        t.until(Heard::Saved);
        t.status(Status::Linked);
        t.until(Heard::Said(talk::Heard::Room(Some(Room {
            door: talk::Door::new("199737254929760257", "Genel"),
            channel: "Genel".into(),
            link: talk::Link::channel(None, "199737254929760257"),
            ..Default::default()
        }))));
        let on_disk = std::fs::read(&t.file).unwrap();
        assert!(kept(&t.file).is_some_and(|t| t.client == APP) && !String::from_utf8_lossy(&on_disk).contains("access"));
        t.line = None;
        server.join().unwrap();
        assert_eq!(t.rx.recv_timeout(SOON), Err(RecvTimeoutError::Disconnected));
    }
    #[test]
    fn comes_back_when_discord_does() {
        const AT: &str = r"\\.\pipe\smooth-test-back-";
        let mut t = Test::new("back", AT, With::Kept, never);
        t.status(Status::Closed);
        for _ in 0..2 {
            let server = std::thread::spawn(|| Fake::wait(&format!("{AT}0")).let_in());
            t.status(Status::Linked);
            server.join().unwrap();
            t.until(Heard::Said(talk::Heard::Room(None)));
        }
        t.line.as_ref().unwrap().try_now();
        t.status(Status::Closed);
        t.line = None;
        while t.rx.recv_timeout(SOON) != Err(RecvTimeoutError::Disconnected) {}
    }
    #[test]
    fn waits_for_one_that_has_just_started() {
        const AT: &str = r"\\.\pipe\smooth-test-early-";
        let server = std::thread::spawn(|| {
            let mut d = Fake::wait(&format!("{AT}0"));
            d.expect("\"v\":1");
            d.0.write_all(&frame(Op::Close, br#"{"code":4000,"message":"Invalid Client ID"}"#)).unwrap();
            assert!(d.hear().is_none());
            drop(d);
            Fake::wait(&format!("{AT}0")).let_in();
        });
        std::thread::sleep(Duration::from_millis(200));
        let t = Test::new("early", AT, With::Kept, never);
        t.status(Status::Trouble(Why::Unready));
        t.status(Status::Linked);
        server.join().unwrap();
    }
    #[test]
    fn gives_up_on_one_that_says_nothing_or_too_much() {
        const AT: &str = r"\\.\pipe\smooth-test-odd-";
        for much in [false, true] {
            let server = std::thread::spawn(move || {
                let mut d = Fake::wait(&format!("{AT}0"));
                d.expect("\"v\":1");
                if much {
                    d.0.write_all(&[1, 0, 0, 0, 255, 255, 255, 255]).unwrap();
                }
                assert!(d.hear().is_none());
            });
            std::thread::sleep(Duration::from_millis(200));
            let t = Test::new(if much { "much" } else { "mute" }, AT, With::Kept, never);
            t.status(Status::Trouble(Why::Odd));
            server.join().unwrap();
        }
    }
    #[test]
    fn without_discord_or_permission_it_ends_at_once() {
        let t = Test::new("none", r"\\.\pipe\smooth-test-none-", With::Ask { stream: false }, never);
        assert_eq!((t.next(), t.next()), (Heard::Said(talk::Heard::Status(Status::Closed)), Heard::Over));
        assert_eq!(t.rx.recv_timeout(SOON), Err(RecvTimeoutError::Disconnected));
        // As it comes from another computer.
        let file = std::env::temp_dir().join(format!("smooth-discord-other-{}.bin", std::process::id()));
        std::fs::write(&file, b"from elsewhere").unwrap();
        let (tx, rx) = channel();
        let _line = open(APP, With::Kept, file.clone(), Keep::default(), Arc::new(move |h| drop(tx.send(h))));
        assert_eq!(rx.recv_timeout(SOON), Ok(Heard::Said(talk::Heard::Status(Status::Trouble(Why::Ended)))));
        let _ = std::fs::remove_file(file);
    }
    #[test]
    fn what_is_forgotten_is_not_written() {
        const AT: &str = r"\\.\pipe\smooth-test-forget-";
        fn slow(body: &str) -> Result<(u32, String)> {
            std::thread::sleep(Duration::from_millis(500));
            good(body)
        }
        let server = std::thread::spawn(|| {
            let mut d = Fake::wait(&format!("{AT}0"));
            d.expect("\"v\":1");
            d.say(r#"{"cmd":"DISPATCH","evt":"READY","data":{}}"#);
            d.expect("AUTHORIZE");
            d.say(r#"{"cmd":"AUTHORIZE","data":{"code":"C"}}"#);
            assert!(d.hear().is_none());
        });
        std::thread::sleep(Duration::from_millis(200));
        let mut t = Test::new("forget", AT, With::Ask { stream: false }, slow);
        t.status(Status::Asking);
        std::thread::sleep(Duration::from_millis(200));
        // Also when the line was gone before.
        t.line = None;
        t.keep.forget(&t.file).unwrap();
        server.join().unwrap();
        assert!(!t.file.exists());
    }
    #[test]
    fn every_proof_is_another() {
        let (a, b) = (proof().unwrap(), proof().unwrap());
        assert!(a.verifier != b.verifier && a.verifier.len() == 43 && a.challenge.len() == 43 && a.challenge != a.verifier);
    }
}
