//! Where the page for the phone is served. It is there only while somebody holds a `Line`, and only for neighbours at home.
//!
//! Who is believed, and what may be asked for, is decided in `core/remote.rs`.
use crate::door::{near, place as home, sha256, unlocked, Place};
use crate::tls::{self, chance, Card, Talk};
use crate::{vault, Post};
use smooth_core::remote::{self as rules, Ask, Board, Gate, Kept, Said, Seen, Tried, Want};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::core::PWSTR;
use windows::Win32::System::SystemInformation::{ComputerNameDnsHostname, GetComputerNameExW};

pub enum Heard {
    /// The phone wants this, and waits for an answer.
    Asked(Ask, Sender<Said>),
    /// Somebody looks at the page, or nobody does any more.
    Watched(bool),
    /// A phone was let in, and this is what to keep of it.
    Paired([u8; 32]),
    /// The code is not good for anything any more: too many were wrong.
    Shut,
    /// Nobody waits at the door any more.
    Closed,
}
const PURPOSE: &str = "Smooth: remote";
/// So long may greeting us take, or saying what is wanted.
const PATIENCE: Duration = Duration::from_secs(5);
/// So long a line stays that nothing is said on.
const IDLE: Duration = Duration::from_secs(20);
/// A page that watches is told that we are still there. So we also hear that it has gone.
const BEAT: Duration = Duration::from_secs(20);
/// No more callers than this at a time, and from one address.
const CALLERS: usize = 24;
const EACH: usize = 12;

fn key_name() -> String {
    if std::env::var_os("SMOOTH_TEST").is_some() { "Smooth kumanda deneme" } else { "Smooth kumanda" }.into()
}
/// How this computer is called at home, if phones can find it by that.
fn name() -> Option<String> {
    let (mut b, mut n) = ([0u16; 256], 256);
    unsafe { GetComputerNameExW(ComputerNameDnsHostname, Some(PWSTR(b.as_mut_ptr())), &mut n).ok()? };
    smooth_core::cert::local(&String::from_utf16_lossy(&b[..(n as usize).min(256)]))
}
/// The door for shortcuts has the next number in tests, and so has this.
pub fn place() -> Option<Place> {
    let p = home()?;
    Some(Place { port: if p.own.is_loopback() { rules::PORT + 2 } else { rules::PORT }, ..p })
}
/// Certificates that a phone can trust from now on.
pub fn make(at: Place) -> Option<Kept> {
    tls::make(&key_name(), name(), at.own, crate::util::now())
}
/// Nobody can pass for this computer any more, not even we.
pub fn forget() {
    tls::drop_key(&key_name());
}
pub fn lock(k: &Kept) -> Option<Vec<u8>> {
    vault::lock(&k.write()?, PURPOSE)
}
pub fn unlock(b: &[u8]) -> Option<Kept> {
    Kept::read(&vault::unlock(b, PURPOSE)?)
}
/// Whether the phone still finds us with what is kept.
pub fn fits(k: &Kept, at: Place) -> bool {
    k.fits(name().as_deref(), at.own, crate::util::now())
}

/// The small picture at an address the board knows.
pub type Small = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;
struct Shared {
    /// How we are called, with the port: here, and on the page that says how to trust us.
    hosts: Vec<String>,
    setup: Vec<String>,
    signer: Vec<u8>,
    card: Card,
    gate: Mutex<Gate>,
    board: Arc<Board>,
    small: Small,
    post: Post<Heard>,
    free: fn() -> bool,
    began: Instant,
    callers: Mutex<HashMap<Ipv4Addr, usize>>,
    watching: AtomicUsize,
    /// The second we are in, and how much was asked for in it.
    pace: Mutex<(u64, u32)>,
}
impl Shared {
    fn ms(&self) -> u64 {
        self.began.elapsed().as_millis() as u64
    }
    fn gate(&self) -> MutexGuard<'_, Gate> {
        self.gate.lock().unwrap_or_else(|e| e.into_inner())
    }
}
/// Sleeps at a door until it is dropped.
struct Ear {
    at: SocketAddr,
    over: Arc<AtomicBool>,
}
impl Drop for Ear {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
        // It sleeps until somebody knocks, so we do.
        let _ = TcpStream::connect_timeout(&self.at, Duration::from_millis(300));
    }
}
/// `f` gets every neighbour that knocks; `ends` is told when the door is gone without us.
fn listen(own: Ipv4Addr, port: u16, place: Place, mut f: impl FnMut(TcpStream, Ipv4Addr) + Send + 'static, ends: impl FnOnce() + Send + 'static) -> Option<Ear> {
    let door = TcpListener::bind((own, port)).ok()?;
    let at = door.local_addr().ok()?;
    let over = Arc::new(AtomicBool::new(false));
    let shut = over.clone();
    crate::util::thread("remote", move || loop {
        let caller = door.accept();
        if shut.load(SeqCst) {
            return;
        }
        match caller {
            Ok((s, SocketAddr::V4(from))) => {
                if near(*from.ip(), place) {
                    f(s, *from.ip());
                }
            }
            // Somebody hung up before we came to the door. Anything worse goes on.
            Err(e) if matches!(e.kind(), std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted | std::io::ErrorKind::Interrupted) => {}
            _ => return ends(),
        }
    });
    Some(Ear { at, over })
}
/// One of the callers, as long as it is here.
struct Caller(Arc<Shared>, Ipv4Addr);
impl Caller {
    fn new(s: &Arc<Shared>, from: Ipv4Addr) -> Option<Caller> {
        let mut c = s.callers.lock().unwrap_or_else(|e| e.into_inner());
        if c.values().sum::<usize>() >= CALLERS || c.get(&from).is_some_and(|n| *n >= EACH) {
            return None;
        }
        *c.entry(from).or_default() += 1;
        Some(Caller(s.clone(), from))
    }
}
impl Drop for Caller {
    fn drop(&mut self) {
        let mut c = self.0.callers.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = c.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                c.remove(&self.1);
            }
        }
    }
}

pub struct Line {
    pub at: Place,
    shared: Arc<Shared>,
    setup: Option<Ear>,
    _ear: Ear,
}
impl Drop for Line {
    fn drop(&mut self) {
        self.shared.board.close();
    }
}
impl Line {
    /// The address of the page, best by name: that stays when the network gives this computer another number.
    pub fn address(&self) -> String {
        format!("https://{}", self.shared.hosts[0])
    }
    /// Let a phone in: the code it has to say, and the address of the page that says how.
    pub fn let_in(&mut self) -> Option<(String, String)> {
        let code = rules::code(u64::from_le_bytes(chance()?));
        self.setup = None;
        let s = self.shared.clone();
        let port = self.shared.setup[0].rsplit_once(':')?.1.parse().ok()?;
        // One at a time, and nobody may take long: there is nothing to see but how to trust us.
        self.setup = Some(listen(self.at.own, port, self.at, move |t, _| _ = greet(&s, t), || {})?);
        self.shared.gate().open(code.clone(), self.shared.ms());
        // By number: a phone that does not trust us yet should not have to know our name as well.
        Some((code, format!("http://{}", self.shared.setup.last()?)))
    }
    pub fn close_setup(&mut self) {
        self.setup = None;
        self.shared.gate().shut();
    }
    pub fn board(&self) -> &Board {
        &self.shared.board
    }
}
pub fn open(k: &Kept, at: Place, small: Small, post: Post<Heard>) -> Option<Line> {
    start(k, at, &key_name(), small, post, unlocked)
}
fn start(k: &Kept, mut at: Place, key: &str, small: Small, post: Post<Heard>, free: fn() -> bool) -> Option<Line> {
    let card = Card::new(&k.own, key)?;
    let called = |port: u16| k.name.iter().cloned().chain([at.own.to_string()]).map(|n| format!("{n}:{port}")).collect::<Vec<_>>();
    let shared = Arc::new(Shared {
        hosts: called(at.port),
        setup: called(at.port + 1),
        signer: k.signer.clone(),
        card,
        gate: Mutex::new(Gate::new(sha256, k.phone)),
        board: Arc::default(),
        small,
        post: post.clone(),
        free,
        began: Instant::now(),
        callers: Mutex::default(),
        watching: AtomicUsize::new(0),
        pace: Mutex::default(),
    });
    let s = shared.clone();
    let take = move |t: TcpStream, from| {
        if let Some(c) = Caller::new(&s, from) {
            crate::util::thread("phone", move || _ = serve(&c.0, t));
        }
    };
    let ear = listen(at.own, at.port, at, take, move || post(Heard::Closed))?;
    at.port = ear.at.port();
    Some(Line { at, shared, setup: None, _ear: ear })
}

const HTML: &str = "text/html; charset=utf-8";
/// The page, as it is in this program. It holds nothing of anybody.
fn page(name: &str) -> (&'static str, &'static [u8]) {
    match name {
        "/kumanda.js" => ("text/javascript; charset=utf-8", include_bytes!("remote/kumanda.js")),
        "/kumanda.css" => ("text/css; charset=utf-8", include_bytes!("remote/kumanda.css")),
        "/sw.js" => ("text/javascript; charset=utf-8", include_bytes!("remote/sw.js")),
        "/app.webmanifest" => ("application/manifest+json", include_bytes!("remote/app.webmanifest")),
        "/icon.png" => ("image/png", include_bytes!("remote/icon.png")),
        _ => (HTML, include_bytes!("remote/kumanda.html")),
    }
}
/// How to trust us, over an open line. Nothing that is said here is believed.
fn greet(s: &Shared, mut t: TcpStream) -> Option<()> {
    if !s.gate().is_open(s.ms()) {
        return None;
    }
    let until = Instant::now() + Duration::from_secs(2);
    let mut b = vec![];
    while !b.windows(4).any(|w| w == b"\r\n\r\n") {
        let left = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero() && b.len() <= rules::HEAD)?;
        t.set_read_timeout(Some(left)).ok()?;
        let mut piece = [0; 2048];
        let n = t.read(&mut piece).ok().filter(|n| *n > 0)?;
        b.extend_from_slice(&piece[..n]);
    }
    let (kind, body, more) = match rules::setup(&b, &s.setup)? {
        "/smooth.crt" => ("application/x-x509-ca-cert", s.signer.clone(), "Connection: close\r\n"),
        _ => {
            let own = format!("https://{}", s.hosts[0]);
            (HTML, include_str!("remote/kur.html").replace("@ADRES", &own).into_bytes(), "Connection: close\r\n")
        }
    };
    let _ = t.set_write_timeout(Some(Duration::from_secs(2)));
    // The same rules as for the page, but its few looks are written in it.
    let head = rules::begins("200 OK", kind, Some(body.len()), more).replace("style-src 'self'", "style-src 'unsafe-inline'");
    t.write_all(head.as_bytes()).ok()?;
    t.write_all(&body).ok()?;
    let _ = t.shutdown(std::net::Shutdown::Write);
    Some(())
}
/// One line from a phone, for as many requests as it likes.
fn serve(s: &Shared, t: TcpStream) -> Option<()> {
    let mut t = Talk::answer(&s.card, t, Instant::now() + PATIENCE)?;
    let mut b = vec![];
    loop {
        if b.is_empty() {
            b = t.hear(Instant::now() + IDLE)?;
        }
        let until = Instant::now() + PATIENCE;
        let end = loop {
            if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") {
                break i;
            }
            if b.len() > rules::HEAD {
                return None;
            }
            b.extend(t.hear(until)?);
        };
        let h = rules::head(b.get(..end).filter(|h| h.len() <= rules::HEAD)?, &s.hosts)?;
        while b.len() < end + 4 + h.long {
            b.extend(t.hear(until)?);
        }
        let body = b[end + 4..end + 4 + h.long].to_vec();
        b.drain(..end + 4 + h.long);
        let mut said = |status: &str, kind: &str, more: &str, body: &[u8]| {
            let mut all = rules::begins(status, kind, Some(body.len()), more).into_bytes();
            all.extend_from_slice(body);
            t.say(&all)
        };
        const JSON: &str = "application/json";
        let brief = |ok: bool, say: &str| Said::new(ok, say).write();
        if let Want::Page(name) = h.want {
            let (kind, body) = page(name);
            said("200 OK", kind, "", body)?;
            continue;
        }
        if h.want.private() && !s.gate().knows(h.token.as_deref()) {
            said("401 Unauthorized", JSON, "", &brief(false, "Bu telefon eşleştirilmemiş"))?;
            continue;
        }
        // Nothing of what plays, and nothing can be done, while nobody is there to see it.
        if !(s.free)() {
            said("423 Locked", JSON, "", &brief(false, "Bilgisayar kilitli"))?;
            continue;
        }
        match h.want {
            Want::Page(_) => {}
            // The cookie lasts for so long again.
            Want::Me => said("200 OK", JSON, &rules::cookie(h.token.as_deref()?), &brief(true, ""))?,
            Want::Cover => said("200 OK", "image/jpeg", "", &s.board.cover())?,
            Want::Small(name) => match s.board.address(&name).and_then(|u| (s.small)(&u)) {
                Some(p) => said("200 OK", "image/jpeg", "", &p)?,
                None => said("404 Not Found", JSON, "", b"{}")?,
            },
            Want::Pair => {
                let tried = s.gate().knock(&body, s.ms());
                match tried {
                    Tried::Right => {
                        let token: String = chance::<32>()?.iter().map(|b| format!("{b:02x}")).collect();
                        let keep = s.gate().admit(&token);
                        (s.post)(Heard::Paired(keep));
                        // The phone before this one leaves.
                        s.board.ring();
                        said("200 OK", JSON, &rules::cookie(&token), &brief(true, "Eşleşti"))?;
                    }
                    Tried::Wrong => said("403 Forbidden", JSON, "", &brief(false, "Kod yanlış"))?,
                    Tried::Shut => {
                        (s.post)(Heard::Shut);
                        said("403 Forbidden", JSON, "", &brief(false, "Kod geçersiz. Bilgisayarda yeni kod al"))?;
                    }
                }
            }
            Want::Do => {
                let quick = {
                    let mut p = s.pace.lock().unwrap_or_else(|e| e.into_inner());
                    let now = s.ms() / 1000;
                    *p = if p.0 == now { (now, p.1 + 1) } else { (now, 1) };
                    p.1 > rules::QUICK
                };
                let a = match Ask::read(&body) {
                    _ if quick => Said::new(false, "Çok hızlı"),
                    None => Said::new(false, "Böyle bir komut yok"),
                    Some(a) => {
                        let (tx, rx) = channel();
                        (s.post)(Heard::Asked(a, tx));
                        rx.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| Said::new(false, "Yanıt gelmedi"))
                    }
                };
                said("200 OK", JSON, "", &a.write())?;
            }
            Want::Watch => {
                t.say(rules::begins("200 OK", "text/event-stream", None, "").as_bytes())?;
                if s.watching.fetch_add(1, SeqCst) == 0 {
                    (s.post)(Heard::Watched(true));
                }
                let _ = watch(s, &mut t, h.token.as_deref());
                if s.watching.fetch_sub(1, SeqCst) == 1 {
                    (s.post)(Heard::Watched(false));
                }
                return None;
            }
        }
    }
}
/// Tells a page what is new, as long as it is there and may know.
fn watch(s: &Shared, t: &mut Talk, token: Option<&str>) -> Option<()> {
    let mut seen: Seen = s.board.join();
    let mut free = true;
    let mut out = String::from("retry: 2000\n\n");
    loop {
        if !s.gate().knows(token) {
            return None;
        }
        let was = std::mem::replace(&mut free, (s.free)());
        let news = s.board.look(&mut seen, if was != free || !out.is_empty() { Duration::ZERO } else { BEAT })?;
        // It may have been locked, or the phone sent away, while we slept.
        free = (s.free)();
        if !s.gate().knows(token) {
            return None;
        }
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
        out += &format!("event: time\ndata: {ms}\n\n");
        if free {
            out += "event: lock\ndata: 0\n\n";
            for (part, text) in news.iter().filter(|p| !p.1.is_empty()) {
                out += &format!("event: {}\ndata: {text}\n\n", part.name());
            }
        } else {
            out += "event: lock\ndata: 1\n\n";
            seen.forget();
        }
        t.say(out.as_bytes())?;
        out.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    /// A phone, played by the program of Windows that gets pages. It trusts our certificate and no other.
    struct Phone {
        ca: std::path::PathBuf,
        at: String,
        cookie: String,
    }
    impl Phone {
        fn get(&self, path: &str, more: &[&str]) -> String {
            let mut c = Command::new("curl.exe");
            c.args(["-s", "-i", "--max-time", "4", "--ssl-no-revoke", "--cacert"]).arg(&self.ca);
            if !self.cookie.is_empty() {
                c.args(["-H", &format!("Cookie: {}", self.cookie)]);
            }
            let o = c.args(more).arg(format!("{}{path}", self.at)).output().unwrap();
            String::from_utf8_lossy(&o.stdout).into_owned()
        }
        fn post(&self, path: &str, body: &str) -> String {
            self.get(path, &["-H", &format!("Origin: {}", self.at), "-H", "Content-Type: application/json", "-d", body])
        }
    }
    fn pem(der: &[u8]) -> String {
        const L: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in der.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            (0..4).for_each(|i| s.push(if i <= c.len() { L[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }));
        }
        let lines: Vec<_> = s.as_bytes().chunks(64).map(|l| String::from_utf8_lossy(l).into_owned()).collect();
        format!("-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n", lines.join("\n"))
    }
    static FREE: AtomicBool = AtomicBool::new(true);
    #[test]
    fn a_phone_is_let_in_and_nobody_else() {
        let key = format!("Smooth test {}", std::process::id());
        let ip = Ipv4Addr::LOCALHOST;
        // Any that is free now: the page has to know its own number.
        let port = (20000..40000).step_by(7).map(|p| p + (std::process::id() % 5000) as u16).find(|p| TcpListener::bind((ip, *p)).is_ok() && TcpListener::bind((ip, *p + 1)).is_ok()).unwrap();
        let at = Place { port, ..crate::door::loopback() };
        let kept = tls::make(&key, None, ip, crate::util::now()).unwrap();
        assert_eq!(unlock(&lock(&kept).unwrap()), Some(kept.clone()));
        let heard = Arc::new(Mutex::new(vec![]));
        let to = heard.clone();
        let post: Post<Heard> = Arc::new(move |h| match h {
            Heard::Asked(a, back) => {
                to.lock().unwrap().push(format!("{a:?}"));
                let _ = back.send(Said::new(true, "tamam"));
            }
            Heard::Paired(_) => to.lock().unwrap().push("paired".into()),
            _ => {}
        });
        let mut l = start(&kept, at, &key, Arc::new(|_| Some(b"small".to_vec())), post, || FREE.load(SeqCst)).unwrap();
        let ca = std::env::temp_dir().join(format!("smooth-{}.pem", std::process::id()));
        std::fs::write(&ca, pem(&kept.signer)).unwrap();
        let mut p = Phone { ca: ca.clone(), at: l.address(), cookie: String::new() };

        let page = p.get("/", &[]);
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("Content-Security-Policy") && page.contains("kumanda.js"), "{page}");
        for path in ["/me", "/watch", "/cover", "/small/0123456789abcdef"] {
            assert!(p.get(path, &[]).starts_with("HTTP/1.1 401"), "{path}");
        }
        assert!(p.post("/do", r#"{"c":"next"}"#).starts_with("HTTP/1.1 401"));
        assert_eq!(p.get("/", &["-H", "Host: evil.example"]), "");
        assert!(p.post("/pair", r#"{"code":"000000"}"#).starts_with("HTTP/1.1 403"));

        let (code, setup) = l.let_in().unwrap();
        let o = Phone { ca: ca.clone(), at: setup.clone(), cookie: String::new() }.get("/", &[]);
        assert!(o.contains(&p.at) && !o.contains(&code), "{o}");
        let wrong = if code == "111111" { "222222" } else { "111111" };
        assert!(p.post("/pair", &format!(r#"{{"code":"{wrong}"}}"#)).contains("yanlış"));
        let right = p.post("/pair", &format!(r#"{{"code":"{code}"}}"#));
        assert!(right.starts_with("HTTP/1.1 200") && right.contains("HttpOnly; SameSite=Strict"), "{right}");
        assert!(p.post("/pair", &format!(r#"{{"code":"{code}"}}"#)).starts_with("HTTP/1.1 403"));
        p.cookie = right.split("Set-Cookie: ").nth(1).unwrap().split(';').next().unwrap().into();
        l.close_setup();
        assert_eq!(Phone { ca: ca.clone(), at: setup, cookie: String::new() }.get("/", &[]), "");

        assert!(p.get("/me", &[]).starts_with("HTTP/1.1 200"));
        assert!(p.post("/do", r#"{"c":"next"}"#).contains("tamam"));
        assert!(p.post("/do", r#"{"c":"shutdown"}"#).contains("Böyle bir komut yok"));
        assert_eq!(p.get("/do", &["-H", "Origin: https://evil.example", "-H", "Content-Type: application/json", "-d", r#"{"c":"prev"}"#]), "");
        l.board().put(rules::Part::Now, r#"{"title":"Şarkı"}"#.into());
        let seen = p.get("/watch", &["-N", "--max-time", "1"]);
        assert!(seen.contains("event: now\ndata: {\"title\":\"Şarkı\"}\n\n"), "{seen}");
        // A long one goes in more than one piece.
        l.board().picture(vec![b'x'; 50_000]);
        assert!(p.get("/cover", &[]).ends_with(&"x".repeat(50_000)));

        FREE.store(false, SeqCst);
        assert!(p.post("/do", r#"{"c":"next"}"#).starts_with("HTTP/1.1 423"));
        let seen = p.get("/watch", &[]);
        assert!(seen.starts_with("HTTP/1.1 423") && !seen.contains("Şarkı"));
        FREE.store(true, SeqCst);
        assert_eq!(*heard.lock().unwrap(), ["paired", "Next"]);

        // Somebody who does not trust us, or speaks without encryption, gets nowhere, and does not keep others waiting.
        let slow = TcpStream::connect((ip, port)).unwrap();
        let mut plain = TcpStream::connect((ip, port)).unwrap();
        let _ = plain.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n");
        assert!(p.get("/me", &[]).starts_with("HTTP/1.1 200"));
        drop((slow, l));
        assert_eq!(p.get("/me", &[]), "");
        tls::drop_key(&key);
        assert!(Card::new(&kept.own, &key).is_none(), "the key is gone");
        let _ = std::fs::remove_file(ca);
    }
}
