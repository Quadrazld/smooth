//! The door for a phone at home. It is open only while somebody holds a `Line`; one thread waits at it and sleeps until somebody knocks.
//!
//! What is believed is decided in `core/door.rs`. One caller at a time, and nobody may take long.
use crate::{vault, Post};
use smooth_core::door::{self as rules, Answer, Do, Guard, No, Request};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::{GetIpAddrTable, MIB_IPADDRROW_XP, MIB_IPADDRTABLE};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCryptHash, BCRYPT_SHA256_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
use windows::Win32::System::RemoteDesktop::*;

pub enum Heard {
    /// Somebody with the key wants this, and waits for an answer.
    Asked(Do, Sender<Answer>),
    Refused(No),
    /// Nobody waits at the door any more.
    Closed,
}
/// The whole of a request has to be here by then.
const PATIENCE: Duration = Duration::from_secs(2);
const PURPOSE: &str = "Smooth: phone";

pub fn sha256(b: &[u8]) -> [u8; 32] {
    let mut o = [0; 32];
    // It cannot fail for a buffer of this size. If it did, no signature would be right: the door has a key only if `new_key` could be checked.
    unsafe {
        let _ = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o);
    }
    o
}
pub fn new_key() -> Option<String> {
    let mut b = [0u8; 24];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok().ok()? };
    Some(rules::key(&b))
}
pub fn lock(key: &str) -> Option<Vec<u8>> {
    vault::lock(key.as_bytes(), PURPOSE)
}
pub fn unlock(b: &[u8]) -> Option<String> {
    String::from_utf8(vault::unlock(b, PURPOSE)?).ok().filter(|k| rules::is_key(k))
}

/// Where we are at home.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub own: Ipv4Addr,
    pub(crate) mask: Ipv4Addr,
    pub port: u16,
}
/// Our address in the network that leads out of the house, if that is a private one. Asking sends nothing: a line for UDP is only thought of.
pub fn place() -> Option<Place> {
    if std::env::var_os("SMOOTH_TEST").is_some() {
        return Some(Place { own: Ipv4Addr::LOCALHOST, mask: Ipv4Addr::new(255, 0, 0, 0), port: rules::PORT + 1 });
    }
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let IpAddr::V4(own) = s.local_addr().ok()?.ip() else { return None };
    let mask = masks().into_iter().find(|m| m.0 == own)?.1;
    own.is_private().then_some(Place { own, mask, port: rules::PORT })
}
/// Whether somebody is in the same network as we are.
pub(crate) fn near(from: Ipv4Addr, at: Place) -> bool {
    rules::near(from, at.own, at.mask) || (at.own.is_loopback() && from.is_loopback())
}
#[cfg(test)]
pub(crate) fn loopback() -> Place {
    Place { own: Ipv4Addr::LOCALHOST, mask: Ipv4Addr::new(255, 0, 0, 0), port: 0 }
}
fn masks() -> Vec<(Ipv4Addr, Ipv4Addr)> {
    let mut n = 0;
    unsafe {
        let _ = GetIpAddrTable(None, &mut n, false);
        // Aligned as the table wants it.
        let mut b = vec![0u32; n as usize / 4 + 1];
        if GetIpAddrTable(Some(b.as_mut_ptr() as *mut MIB_IPADDRTABLE), &mut n, false) != 0 {
            return vec![];
        }
        // SAFETY: Windows has filled the buffer with a count and that many rows, and said that they fit.
        let rows = std::slice::from_raw_parts(b.as_ptr().add(1) as *const MIB_IPADDRROW_XP, b[0] as usize);
        let ip = |v: u32| Ipv4Addr::from(v.to_ne_bytes());
        rows.iter().map(|r| (ip(r.dwAddr), ip(r.dwMask))).collect()
    }
}
/// Whether somebody is at the computer who could see what happens. When there is no telling, nobody is.
pub(crate) fn unlocked() -> bool {
    unsafe {
        let mut p = windows::core::PWSTR::null();
        let mut n = 0;
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut p, &mut n).is_err() || p.is_null() {
            return false;
        }
        // SAFETY: it is as long as Windows says, which is looked at first.
        let open = n as usize >= size_of::<WTSINFOEXW>() && {
            let i = std::ptr::read_unaligned(p.0 as *const WTSINFOEXW);
            i.Level == 1 && i.Data.WTSInfoExLevel1.SessionFlags as u32 == WTS_SESSIONSTATE_UNLOCK
        };
        WTSFreeMemory(p.0 as _);
        open
    }
}

pub struct Line {
    pub at: Place,
    over: Arc<AtomicBool>,
}
impl Drop for Line {
    fn drop(&mut self) {
        self.over.store(true, Ordering::SeqCst);
        // It sleeps until somebody knocks, so we do.
        let _ = TcpStream::connect_timeout(&SocketAddr::from((self.at.own, self.at.port)), Duration::from_millis(300));
    }
}
pub fn open(at: Place, key: String, post: Post<Heard>) -> Option<Line> {
    start(at, key, post, unlocked)
}
fn start(mut at: Place, key: String, post: Post<Heard>, free: fn() -> bool) -> Option<Line> {
    let door = TcpListener::bind((at.own, at.port)).ok()?;
    at.port = door.local_addr().ok()?.port();
    let over = Arc::new(AtomicBool::new(false));
    let shut = over.clone();
    std::thread::Builder::new()
        .name("door".into())
        .spawn(move || {
            let mut g = Guard::new(key, sha256, crate::util::now());
            let began = Instant::now();
            loop {
                let caller = door.accept();
                if shut.load(Ordering::SeqCst) {
                    return;
                }
                let Ok((s, SocketAddr::V4(from))) = caller else {
                    // Somebody hung up before we came to the door. Anything worse goes on.
                    let e = caller.err().map(|e| e.kind());
                    if matches!(e, Some(std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted | std::io::ErrorKind::Interrupted)) {
                        continue;
                    }
                    return post(Heard::Closed);
                };
                let from = *from.ip();
                let ms = || began.elapsed().as_millis() as u64;
                let welcome = near(from, at);
                if welcome && !g.silent(from, ms()) {
                    answer(s, at, |r| {
                        if !free() {
                            // Not even whether the key was right.
                            return Answer::said(false, "Bilgisayar kilitli");
                        }
                        match g.check(&r, from, crate::util::now(), ms()) {
                            Ok(d) => {
                                let (tx, rx) = channel();
                                post(Heard::Asked(d, tx));
                                rx.recv_timeout(Duration::from_secs(2)).unwrap_or_else(|_| Answer::said(false, "Smooth yanıt vermedi"))
                            }
                            Err(no) => {
                                post(Heard::Refused(no));
                                Answer::said(false, &r.why(no))
                            }
                        }
                    });
                }
            }
        })
        .ok()?;
    Some(Line { at, over })
}
/// Whoever sends something else than a request for us gets no answer at all.
fn answer(mut s: TcpStream, at: Place, f: impl FnOnce(Request) -> Answer) {
    let until = Instant::now() + PATIENCE;
    let Some(r) = request(&mut s, until, &format!("{}:{}", at.own, at.port)) else { return };
    let text = f(r).write();
    let _ = s.set_write_timeout(Some(PATIENCE));
    let _ = s.write_all(text.as_bytes());
    let _ = s.shutdown(std::net::Shutdown::Write);
}
fn request(s: &mut TcpStream, until: Instant, host: &str) -> Option<Request> {
    let mut b = Vec::with_capacity(1024);
    let mut more = |b: &mut Vec<u8>| {
        // The time left, not a new one for each piece: a letter now and then would keep us for ever.
        let left = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?;
        s.set_read_timeout(Some(left)).ok()?;
        let mut piece = [0; 1024];
        let n = s.read(&mut piece).ok().filter(|n| *n > 0)?;
        b.extend_from_slice(&piece[..n]);
        Some(())
    };
    let end = loop {
        if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if b.len() > rules::HEAD {
            return None;
        }
        more(&mut b)?;
    };
    let long = rules::head(b.get(..end).filter(|h| h.len() <= rules::HEAD)?, host)?;
    while b.len() < end + 4 + long {
        more(&mut b)?;
    }
    // No more than was announced.
    (b.len() == end + 4 + long).then(|| Request::read(&b[end + 4..])).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    const KEY: &str = "abcd-efgh-ijkm-npqr-stuv-wxyz";
    #[test]
    fn the_hash_is_the_one_phones_make() {
        // From an iPhone, for the word `deneme`.
        assert_eq!(sha256(b"deneme").iter().map(|b| format!("{b:02x}")).collect::<String>(), "25b80b3556ca3a15353dd2fd312062fad27adcf5a1de51b75bdadea1fa8214ab");
    }
    #[test]
    fn keys_are_kept_encrypted() {
        let k = new_key().unwrap();
        assert!(rules::is_key(&k) && Some(&k) != new_key().as_ref());
        let kept = lock(&k).unwrap();
        assert!(!String::from_utf8_lossy(&kept).contains(&k));
        assert_eq!((unlock(&kept), unlock(b"nonsense")), (Some(k), None));
    }
    fn time() -> String {
        let t = crate::util::now();
        let d = smooth_core::date::Date::of(t);
        let s = t.rem_euclid(86400);
        format!("{}T{:02}:{:02}:{:02}Z", d.key(), s / 3600, s / 60 % 60, s % 60)
    }
    fn body(c: &str) -> String {
        let t = time();
        format!(r#"{{"t":"{t}","c":"{c}","v":"","s":"{}"}}"#, rules::sign(sha256, KEY, &t, c, ""))
    }
    fn send(l: &Line, extra: &str, body: &str) -> String {
        let mut s = TcpStream::connect((l.at.own, l.at.port)).unwrap();
        let _ = write!(s, "POST /v1 HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\n\r\n{body}", l.at.port, body.len());
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }
    fn door(free: fn() -> bool) -> (Line, Arc<Mutex<Vec<Do>>>) {
        let asked = Arc::new(Mutex::new(vec![]));
        let to = asked.clone();
        let post: Post<Heard> = Arc::new(move |h| {
            if let Heard::Asked(d, back) = h {
                to.lock().unwrap().push(d);
                let _ = back.send(Answer::said(true, "tamam"));
            }
        });
        (start(Place { own: Ipv4Addr::LOCALHOST, mask: Ipv4Addr::new(255, 0, 0, 0), port: 0 }, KEY.into(), post, free).unwrap(), asked)
    }
    #[test]
    fn lets_in_who_has_the_key_and_closes_at_once() {
        let (l, asked) = door(|| true);
        let b = body("next");
        assert!(send(&l, "", &b).contains(r#""say":"tamam""#));
        assert!(send(&l, "", &b).contains("daha önce"));
        assert!(send(&l, "", &body("prev").replace("prev", "next")).contains("Anahtar"));
        assert_eq!(send(&l, "Origin: https://a.example\r\n", &body("prev")), "");
        assert_eq!(send(&l, "", &"x".repeat(3000)), "");
        assert_eq!(*asked.lock().unwrap(), [Do::Next]);
        let at = l.at;
        drop(l);
        let until = Instant::now() + Duration::from_secs(3);
        while TcpListener::bind((at.own, at.port)).is_err() {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    #[test]
    fn nothing_happens_at_a_locked_computer() {
        let (l, asked) = door(|| false);
        assert!(send(&l, "", &body("next")).contains("kilitli"));
        assert!(asked.lock().unwrap().is_empty());
    }
    #[test]
    fn nobody_keeps_the_others_waiting() {
        let (l, _asked) = door(|| true);
        let slow = TcpStream::connect((l.at.own, l.at.port)).unwrap();
        let t = Instant::now();
        assert!(send(&l, "", &body("next")).contains("tamam"));
        assert!(t.elapsed() < PATIENCE + Duration::from_secs(1));
        drop(slow);
    }
}
