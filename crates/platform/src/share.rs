//! The way between the computers of a home that have lists in common. Each is at the same port of its private address, for short calls to
//! all (UDP) and for what they have to tell each other (TCP). Everything is locked with a key that only they have; what the lists mean
//! and how a code lets another computer in is decided in `core/share.rs`.
use crate::door::{near, sha256, Place};
use crate::seal::Key;
pub use crate::tls::chance;
use crate::Post;
use smooth_core::share::{code, promise, Call, Pack, FRESH, PACK, ROUNDS, TRIES};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Security::Cryptography::*;

const PORT: u16 = 26570;
/// So long for one conversation, all of it.
const PATIENCE: Duration = Duration::from_secs(3);
const CALL: &[u8; 4] = b"SmC1";
/// Who shows a code? I do.
const WHO: &[u8; 4] = b"SmW1";
const HERE: &[u8; 4] = b"SmH1";

#[derive(Debug)]
pub enum Heard {
    /// What another computer knows.
    Book(Pack),
    /// It is there, and knows the same.
    Mate(String, String),
    /// Somebody was let in with the code.
    Let(Pack),
    /// The next code after one that was typed wrong, or none any more.
    Code(Option<String>),
    /// We were let in: what they know, and the key.
    In(Pack),
    NotIn(&'static str),
    Closed,
}
/// What the others may know of us.
#[derive(Clone, Default)]
pub struct Mine {
    pub key: Option<[u8; 32]>,
    pub pack: Option<Arc<Pack>>,
    pub digest: String,
}
#[derive(Default)]
struct Inner {
    mine: Mine,
    /// The code that is shown, until when, and how many more there may be.
    code: Option<(u32, Instant, u8)>,
    /// Somebody waits to hear who shows a code.
    asks: Option<Sender<Ipv4Addr>>,
}
struct Shared {
    at: Place,
    over: AtomicBool,
    inner: Mutex<Inner>,
    udp: UdpSocket,
    post: Post<Heard>,
}
pub struct Line(Arc<Shared>);
impl Drop for Line {
    fn drop(&mut self) {
        self.0.over.store(true, SeqCst);
        // Both wait for somebody, so it is us.
        let here = SocketAddrV4::new(self.0.at.own, self.0.at.port);
        let _ = self.0.udp.send_to(b"", here);
        let _ = TcpStream::connect_timeout(&here.into(), Duration::from_millis(300));
    }
}

/// Where we are at home. In a test each copy is another computer: `SMOOTH_TEST` says which, from 1 to 4.
pub fn place() -> Option<Place> {
    let mut p = crate::door::place()?;
    p.port = PORT;
    if p.own.is_loopback() {
        let n = std::env::var("SMOOTH_TEST").ok().and_then(|n| n.parse().ok()).filter(|n| (1..=4).contains(n)).unwrap_or(1);
        (p.own, p.port) = (Ipv4Addr::new(127, 0, 0, n), PORT + 1);
    }
    Some(p)
}
impl Line {
    pub fn open(at: Place, mine: Mine, post: Post<Heard>) -> Option<Line> {
        let door = TcpListener::bind((at.own, at.port)).ok()?;
        let udp = UdpSocket::bind((at.own, at.port)).ok()?;
        udp.set_broadcast(true).ok()?;
        let s = Arc::new(Shared { at, over: AtomicBool::new(false), inner: Mutex::new(Inner { mine, ..Default::default() }), udp, post });
        // From here on both end when it goes.
        let line = Line(s.clone());
        let t = s.clone();
        std::thread::Builder::new().name("lists".into()).spawn(move || answer(&door, &t)).ok()?;
        std::thread::Builder::new().name("lists, calls".into()).spawn(move || listen(&s)).ok()?;
        Some(line)
    }
    pub fn at(&self) -> Place {
        self.0.at
    }
    pub fn mine(&self, m: Mine) {
        self.0.inner.lock().unwrap().mine = m;
    }
    /// Tell all what we know, in so far as they can see whether it is the same.
    pub fn call(&self) {
        let m = self.0.inner.lock().unwrap().mine.clone();
        let (Some(key), Some(p)) = (m.key, m.pack) else { return };
        let c = Call { id: p.id.clone(), name: p.name.clone(), digest: m.digest };
        if let Some(b) = lock(&key, &c.write()) {
            self.0.all(&[&CALL[..], &b].concat());
        }
    }
    /// A code that lets one computer in. `None` takes it back.
    pub fn show(&self, on: bool) -> Option<String> {
        let new = if on { fresh() } else { None };
        self.0.inner.lock().unwrap().code = new.map(|c| (c, Instant::now() + Duration::from_secs(FRESH * 60), TRIES));
        new.map(code)
    }
    /// Look for the one that shows this code, and go in.
    pub fn join(&self, code: u32) {
        let s = self.0.clone();
        std::thread::spawn(move || {
            let (tx, rx) = channel();
            s.inner.lock().unwrap().asks = Some(tx);
            // Packets get lost.
            let found = (0..4).find_map(|_| {
                s.all(WHO);
                rx.recv_timeout(Duration::from_millis(700)).ok()
            });
            s.inner.lock().unwrap().asks = None;
            if s.over.load(SeqCst) {
                return;
            }
            let Some(at) = found else { return (s.post)(Heard::NotIn("Kod gösteren bilgisayar bulunamadı")) };
            (s.post)(match go_in(&s, at, code) {
                Some(p) => Heard::In(p),
                None => Heard::NotIn("Olmadı. Öbür ekranda şimdi yazan kodu gir"),
            });
        });
    }
}
fn fresh() -> Option<u32> {
    // So many that each code is as likely as any other.
    (0..64).find_map(|_| Some(u32::from_be_bytes(chance()?)).filter(|n| *n < 4_294_000_000)).map(|n| n % 1_000_000)
}
impl Shared {
    fn all(&self, b: &[u8]) {
        let (own, port) = (self.at.own, self.at.port);
        let to: Vec<Ipv4Addr> = if own.is_loopback() {
            (1..=4).map(|n| Ipv4Addr::new(127, 0, 0, n)).filter(|a| *a != own).collect()
        } else {
            vec![Ipv4Addr::from(u32::from(own) | !u32::from(self.at.mask)), Ipv4Addr::BROADCAST]
        };
        to.into_iter().for_each(|a| drop(self.udp.send_to(b, (a, port))));
    }
    fn mine(&self) -> Mine {
        self.inner.lock().unwrap().mine.clone()
    }
}
fn lock(key: &[u8; 32], b: &[u8]) -> Option<Vec<u8>> {
    let (nonce, kept) = Key::of(*key).lock(b)?;
    Some([&nonce[..], &kept].concat())
}
fn unlock(key: &[u8; 32], b: &[u8]) -> Option<Vec<u8>> {
    let (nonce, kept) = b.split_at_checked(12)?;
    Key::of(*key).unlock(nonce, kept)
}

// Calls.

fn listen(s: &Shared) {
    let mut b = [0; 1024];
    loop {
        let got = s.udp.recv_from(&mut b);
        if s.over.load(SeqCst) {
            return;
        }
        let Ok((n, SocketAddr::V4(from))) = got else {
            // Too long, or Windows tells that nobody was there for our last one.
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        let from = *from.ip();
        if from == s.at.own || !near(from, s.at) {
            continue;
        }
        match b[..n].split_first_chunk::<4>() {
            Some((CALL, rest)) => called(s, from, rest),
            Some((WHO, [])) => {
                if s.inner.lock().unwrap().code.is_some_and(|c| c.1 > Instant::now()) {
                    let _ = s.udp.send_to(HERE, (from, s.at.port));
                }
            }
            Some((HERE, [])) => {
                if let Some(tx) = s.inner.lock().unwrap().asks.take() {
                    let _ = tx.send(from);
                }
            }
            _ => {}
        }
    }
}
fn called(s: &Shared, from: Ipv4Addr, b: &[u8]) {
    let m = s.mine();
    let (Some(key), Some(own)) = (m.key, m.pack) else { return };
    let Some(c) = unlock(&key, b).and_then(|b| Call::read(&b)).filter(|c| c.id != own.id) else { return };
    if c.digest == m.digest {
        return (s.post)(Heard::Mate(c.id, c.name));
    }
    let theirs = (|| {
        let mut t = Talk::to(from, s.at.port)?;
        t.0.write_all(b"S").ok()?;
        t.say(&lock(&key, &own.write())?)?;
        Pack::read(&unlock(&key, &t.hear(PACK + 64)?)?)
    })();
    if let Some(p) = theirs.filter(|p| p.id != own.id) {
        (s.post)(Heard::Book(p));
    }
}

// Conversations.

/// It ends at a time that was set when it began: a letter now and then does not keep us for ever.
struct Talk(TcpStream, Instant);
impl Talk {
    fn new(s: TcpStream) -> Option<Talk> {
        s.set_write_timeout(Some(PATIENCE)).ok()?;
        let _ = s.set_nodelay(true);
        Some(Talk(s, Instant::now() + PATIENCE))
    }
    fn to(at: Ipv4Addr, port: u16) -> Option<Talk> {
        Talk::new(TcpStream::connect_timeout(&SocketAddrV4::new(at, port).into(), Duration::from_secs(1)).ok()?)
    }
    fn take(&mut self, mut b: &mut [u8]) -> Option<()> {
        while !b.is_empty() {
            let left = self.1.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?;
            self.0.set_read_timeout(Some(left)).ok()?;
            let n = self.0.read(b).ok().filter(|n| *n > 0)?;
            b = &mut b[n..];
        }
        Some(())
    }
    fn exactly<const N: usize>(&mut self) -> Option<[u8; N]> {
        let mut b = [0; N];
        self.take(&mut b)?;
        Some(b)
    }
    fn put(&mut self, b: &[u8]) -> Option<()> {
        self.0.write_all(b).ok()
    }
    fn say(&mut self, b: &[u8]) -> Option<()> {
        self.put(&[&(b.len() as u32).to_be_bytes()[..], b].concat())
    }
    fn hear(&mut self, most: usize) -> Option<Vec<u8>> {
        let n = u32::from_be_bytes(self.exactly()?) as usize;
        // No more room than has come, whatever somebody says will come.
        let mut b = vec![];
        while (1..=most).contains(&n) && b.len() < n {
            let had = b.len();
            b.resize((had + 65536).min(n), 0);
            self.take(&mut b[had..])?;
        }
        (!b.is_empty()).then_some(b)
    }
}
fn answer(door: &TcpListener, s: &Shared) {
    loop {
        let caller = door.accept();
        if s.over.load(SeqCst) {
            return;
        }
        match caller {
            Ok((c, SocketAddr::V4(from))) if near(*from.ip(), s.at) => {
                let Some(mut t) = Talk::new(c) else { continue };
                match t.exactly::<1>() {
                    Some([b'S']) => drop(tell(s, &mut t)),
                    Some([b'P']) => let_in(s, &mut t),
                    _ => {}
                }
                let _ = t.0.shutdown(Shutdown::Write);
            }
            Ok(_) => {}
            Err(e) if matches!(e.kind(), std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted | std::io::ErrorKind::Interrupted) => {}
            Err(_) => return (s.post)(Heard::Closed),
        }
    }
}
fn tell(s: &Shared, t: &mut Talk) -> Option<()> {
    let m = s.mine();
    let (key, own) = (m.key?, m.pack?);
    // Who cannot show that they have the key hears nothing.
    let p = Pack::read(&unlock(&key, &t.hear(PACK + 64)?)?).filter(|p| p.id != own.id)?;
    t.say(&lock(&key, &own.write())?)?;
    (s.post)(Heard::Book(p));
    Some(())
}

// Letting in.

struct Pair(BCRYPT_KEY_HANDLE);
impl Drop for Pair {
    fn drop(&mut self) {
        unsafe { _ = BCryptDestroyKey(self.0) };
    }
}
struct Agreed(BCRYPT_SECRET_HANDLE);
impl Drop for Agreed {
    fn drop(&mut self) {
        unsafe { _ = BCryptDestroySecret(self.0) };
    }
}
type Point = [u8; 64];
/// What comes before the two numbers of a public key: what it is, and how long each of them.
fn head() -> [u8; 8] {
    let mut h = [0; 8];
    h[..4].copy_from_slice(&BCRYPT_ECDH_PUBLIC_P256_MAGIC.to_le_bytes());
    h[4..].copy_from_slice(&32u32.to_le_bytes());
    h
}
impl Pair {
    fn new() -> Option<(Pair, Point)> {
        unsafe {
            let mut k = BCRYPT_KEY_HANDLE::default();
            BCryptGenerateKeyPair(BCRYPT_ECDH_P256_ALG_HANDLE, &mut k, 256, 0).ok().ok()?;
            let k = Pair(k);
            BCryptFinalizeKeyPair(k.0, 0).ok().ok()?;
            let (mut b, mut n) = ([0u8; 72], 0);
            BCryptExportKey(k.0, None, BCRYPT_ECCPUBLIC_BLOB, Some(&mut b), &mut n, 0).ok().ok()?;
            (n == 72 && b[..8] == head()).then(|| (k, b[8..].try_into().unwrap()))
        }
    }
    /// What both get and nobody who only listens. Windows refuses a point that is not on the curve.
    fn with(&self, other: &Point, keys: &[u8]) -> Option<[u8; 32]> {
        unsafe {
            let (mut k, mut a) = (BCRYPT_KEY_HANDLE::default(), BCRYPT_SECRET_HANDLE::default());
            BCryptImportKeyPair(BCRYPT_ECDH_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut k, &[&head()[..], other].concat(), 0).ok().ok()?;
            let k = Pair(k);
            BCryptSecretAgreement(self.0, k.0, &mut a, 0).ok().ok()?;
            let a = Agreed(a);
            let (mut b, mut n) = ([0u8; 32], 0);
            BCryptDeriveKey(a.0, BCRYPT_KDF_RAW_SECRET, None, Some(&mut b), &mut n, 0).ok().ok()?;
            (n == 32).then(|| sha256(&[&b"smooth lists, key"[..], &b, keys].concat()))
        }
    }
}
/// Both prove that they know the code. The host is the one that shows it, and speaks second.
fn meet(t: &mut Talk, host: bool, code: u32) -> Option<[u8; 32]> {
    let (own, here) = Pair::new()?;
    let there: Point = if host {
        let p = t.exactly()?;
        t.put(&here)?;
        p
    } else {
        t.put(&here)?;
        t.exactly()?
    };
    if here == there {
        return None;
    }
    let keys = if host { [here, there] } else { [there, here] }.concat();
    for round in 0..ROUNDS {
        let own = chance::<32>()?;
        let said = promise(sha256, host, round, code, &own, &keys);
        let right = |theirs: [u8; 32], shown: [u8; 32]| promise(sha256, !host, round, code, &shown, &keys) == theirs;
        let theirs = if host {
            let p = t.exactly()?;
            t.put(&said)?;
            p
        } else {
            t.put(&said)?;
            t.exactly()?
        };
        if host {
            let shown = t.exactly()?;
            right(theirs, shown).then_some(())?;
            t.put(&own)?;
        } else {
            t.put(&own)?;
            let shown = t.exactly()?;
            right(theirs, shown).then_some(())?;
        }
    }
    own.with(&there, &keys)
}
fn let_in(s: &Shared, t: &mut Talk) {
    // It is good for this one attempt, whatever comes of it.
    let Some((code, until, left)) = s.inner.lock().unwrap().code.take().filter(|c| c.1 > Instant::now()) else { return };
    let guest = (|| {
        let key = meet(t, true, code)?;
        let guest = Pack::read(&unlock(&key, &t.hear(PACK + 64)?)?)?;
        let m = s.mine();
        let own = m.pack?;
        let whole = Pack { key: Some(m.key?), ..(*own).clone() };
        t.say(&lock(&key, &whole.write())?)?;
        Some(guest)
    })();
    (s.post)(match guest {
        Some(p) => Heard::Let(Pack { key: None, ..p }),
        None => {
            let next = fresh().filter(|_| left > 1);
            let mut i = s.inner.lock().unwrap();
            // It may have been taken back meanwhile, or there is a new one already.
            if i.code.is_none() {
                i.code = next.map(|c| (c, until, left - 1));
            }
            Heard::Code(i.code.map(|c| smooth_core::share::code(c.0)))
        }
    });
}
fn go_in(s: &Shared, at: Ipv4Addr, code: u32) -> Option<Pack> {
    let own = s.mine().pack?;
    let mut t = Talk::to(at, s.at.port)?;
    t.put(b"P")?;
    let key = meet(&mut t, false, code)?;
    t.say(&lock(&key, &own.write())?)?;
    Pack::read(&unlock(&key, &t.hear(PACK + 64)?)?).filter(|p| p.key.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::share::{Book, Kind};
    use std::sync::mpsc::Receiver;
    const WAIT: Duration = Duration::from_secs(8);

    fn mine(n: usize, key: Option<[u8; 32]>, book: &Book) -> Mine {
        let pack = Pack { id: format!("{n:032x}"), name: format!("PC {n}"), things: book.things.clone(), key: None };
        Mine { key, pack: Some(Arc::new(pack)), digest: book.digest(sha256) }
    }
    fn open(n: u8, port: u16, m: Mine) -> (Line, Receiver<Heard>) {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let at = Place { own: Ipv4Addr::new(127, 0, 0, n), port, ..crate::door::loopback() };
        (Line::open(at, m, Arc::new(move |h| drop(tx.lock().unwrap().send(h)))).unwrap(), rx)
    }
    fn book(n: usize, text: &str) -> Book {
        let mut b = Book::default();
        b.add(format!("{n:032x}"), Kind::Need, text, "Ali", &format!("{n:032x}"), 1000).unwrap();
        b
    }
    #[test]
    fn a_code_lets_one_in_and_then_they_tell_each_other() {
        let key = [5; 32];
        let (a, heard_a) = open(1, 34570, mine(1, Some(key), &book(1, "süt")));
        let (b, heard_b) = open(2, 34570, mine(2, None, &book(2, "ekmek")));
        b.join(1);
        assert!(matches!(heard_b.recv_timeout(WAIT), Ok(Heard::NotIn(w)) if w.contains("bulunamadı")), "nobody shows a code");
        let code = smooth_core::share::read_code(&a.show(true).unwrap()).unwrap();
        b.join((code + 1) % 1_000_000);
        assert!(matches!(heard_b.recv_timeout(WAIT), Ok(Heard::NotIn(w)) if w.contains("Olmadı")));
        let Ok(Heard::Code(Some(next))) = heard_a.recv_timeout(WAIT) else { panic!("there is a new one") };
        b.join(smooth_core::share::read_code(&next).unwrap());
        let Ok(Heard::In(p)) = heard_b.recv_timeout(WAIT) else { panic!("it is right") };
        assert_eq!((p.key, p.things[0].text.as_str()), (Some(key), "süt"));
        let Ok(Heard::Let(p)) = heard_a.recv_timeout(WAIT) else { panic!("somebody came in") };
        assert_eq!((p.key, p.things[0].text.as_str()), (None, "ekmek"));
        // The code is used up.
        b.join(smooth_core::share::read_code(&next).unwrap());
        assert!(matches!(heard_b.recv_timeout(WAIT), Ok(Heard::NotIn(w)) if w.contains("bulunamadı")));
        // From now on a call is enough, and both learn.
        b.mine(mine(2, Some(key), &book(2, "ekmek")));
        a.call();
        let (Ok(Heard::Book(x)), Ok(Heard::Book(y))) = (heard_a.recv_timeout(WAIT), heard_b.recv_timeout(WAIT)) else { panic!("they know different things") };
        assert_eq!((x.things[0].text.as_str(), y.things[0].text.as_str()), ("ekmek", "süt"));
        b.mine(mine(2, Some(key), &book(1, "süt")));
        a.call();
        assert!(matches!(heard_b.recv_timeout(WAIT), Ok(Heard::Mate(..))), "and now the same");
    }
    #[test]
    fn nobody_without_the_key_hears_anything() {
        let (a, heard_a) = open(1, 34580, mine(1, Some([5; 32]), &book(1, "süt")));
        let (b, heard_b) = open(2, 34580, mine(2, Some([6; 32]), &book(2, "ekmek")));
        a.call();
        b.call();
        let ask = |first: &[u8], rest: &[u8]| {
            let s = std::net::TcpStream::connect((Ipv4Addr::LOCALHOST, 34580));
            drop(s);
            // From another address than its own, as it does not speak to itself.
            b.0.udp.send_to(&[first, rest].concat(), (Ipv4Addr::LOCALHOST, 34580)).unwrap();
        };
        ask(CALL, &[0; 40]);
        ask(CALL, b"");
        ask(b"Sm", b"");
        ask(WHO, b"");
        let mut t = Talk::to(Ipv4Addr::LOCALHOST, 34580).unwrap();
        t.put(b"S").unwrap();
        t.say(&lock(&[6; 32], b"{}").unwrap()).unwrap();
        assert!(t.hear(PACK).is_none());
        assert!(heard_a.recv_timeout(Duration::from_millis(300)).is_err() && heard_b.try_recv().is_err());
        // It is still there for those it knows, and the address is free again afterwards.
        b.mine(mine(2, Some([5; 32]), &book(2, "ekmek")));
        b.call();
        assert!(matches!(heard_a.recv_timeout(WAIT), Ok(Heard::Book(_))));
        drop(a);
        std::thread::sleep(Duration::from_millis(200));
        open(1, 34580, Mine::default());
    }
}
