//! The bridge of Philips Hue: a line to it while its panel is open, getting to know it, and keeping its key.
//!
//! Its certificate is signed by nobody Windows knows. So we remember it from the day we were introduced, and compare
//! it on every connection before a single byte of a request is sent.
use crate::Post;
use smooth_core::hue::*;
use std::cell::Cell;
use std::ffi::c_void;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Nobody answers at that address.
    Silent,
    /// Somebody does, but it is not the bridge we know.
    Stranger,
    /// It does not know our key any more.
    Refused,
    Busy,
    /// It said something nobody understands.
    Odd,
}
type Outcome<T> = std::result::Result<T, Trouble>;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Outcome<Handle> {
        if p.is_null() {
            Err(Trouble::Silent)
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// Looks at the certificate while a request is on its way.
struct Guard {
    known: Option<[u8; 32]>,
    seen: Cell<Option<[u8; 32]>>,
    /// The request was closed because of what was seen, or because nothing was.
    shut: Cell<bool>,
}
fn print_of(request: *mut c_void) -> Option<[u8; 32]> {
    unsafe {
        let mut cert: *const CERT_CONTEXT = std::ptr::null();
        let mut n = size_of::<*const CERT_CONTEXT>() as u32;
        WinHttpQueryOption(request, WINHTTP_OPTION_SERVER_CERT_CONTEXT, Some(&mut cert as *mut _ as _), &mut n).ok()?;
        let c = cert.as_ref()?;
        let mut out = [0; 32];
        // SAFETY: the certificate is ours until it is freed below.
        let der = std::slice::from_raw_parts(c.pbCertEncoded, c.cbCertEncoded as usize);
        let hashed = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, der, &mut out);
        let _ = CertFreeCertificateContext(Some(cert));
        hashed.is_ok().then_some(out)
    }
}
/// Windows calls this when the connection stands, and before it sends the request.
unsafe extern "system" fn sending(request: *mut c_void, guard: usize, status: u32, _: *mut c_void, _: u32) {
    if status != WINHTTP_CALLBACK_STATUS_SENDING_REQUEST || guard == 0 {
        return;
    }
    // SAFETY: `ask` keeps it until its request is closed, and the calls are made on its thread.
    let g = unsafe { &*(guard as *const Guard) };
    if g.shut.get() {
        return;
    }
    let seen = print_of(request);
    g.seen.set(seen);
    if seen.is_none() || g.known.is_some_and(|k| Some(k) != seen) {
        g.shut.set(true);
        unsafe {
            let _ = WinHttpCloseHandle(request);
        }
    }
}

struct Bridge {
    connection: Handle,
    _session: Handle,
    /// `None` until we have been introduced. From the first answer on it has to stay the same.
    known: Cell<Option<[u8; 32]>>,
    key: Option<String>,
}
impl Bridge {
    fn at(host: &str, port: u16, secret: Option<Secret>) -> Outcome<Bridge> {
        unsafe {
            let session = Handle::new(WinHttpOpen(w!("Smooth"), WINHTTP_ACCESS_TYPE_NO_PROXY, None, None, 0))?;
            // Newer versions of Windows keep connections for the whole program, long after the panel is closed. Older ones do not know the option, nor the pool.
            let _ = WinHttpSetOption(Some(session.0), WINHTTP_OPTION_DISABLE_GLOBAL_POOLING, Some(&1u32.to_ne_bytes()));
            WinHttpSetTimeouts(session.0, 3000, 3000, 3000, 5000).map_err(|_| Trouble::Silent)?;
            let connection = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
            let (known, key) = secret.map_or((None, None), |s| (Some(s.print), Some(s.key)));
            Ok(Bridge { connection, _session: session, known: Cell::new(known), key })
        }
    }
    fn open(at: Lan, secret: Option<Secret>) -> Outcome<Bridge> {
        Bridge::at(&at.to_string(), INTERNET_DEFAULT_HTTPS_PORT, secret)
    }
    /// `secretly`: with the key.
    fn ask(&self, method: PCWSTR, path: &str, body: &str, secretly: bool) -> Outcome<String> {
        let guard = Guard { known: self.known.get(), seen: Cell::new(None), shut: Cell::new(false) };
        let trouble = |_| if guard.shut.get() { Trouble::Stranger } else { Trouble::Silent };
        // Closed before the guard goes.
        let mut request = unsafe { Handle::new(WinHttpOpenRequest(self.connection.0, method, &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))? };
        let sent = unsafe { self.send(request.0, &guard, body, secretly) };
        if guard.shut.get() {
            request.0 = std::ptr::null_mut();
            return Err(Trouble::Stranger);
        }
        sent.map_err(trouble)?;
        // Without a look at the certificate no answer counts.
        let seen = guard.seen.get().ok_or(Trouble::Stranger)?;
        let answer = read(request.0);
        if guard.shut.get() {
            request.0 = std::ptr::null_mut();
            return Err(Trouble::Stranger);
        }
        self.known.set(Some(seen));
        answer
    }
    unsafe fn send(&self, r: *mut c_void, guard: &Guard, body: &str, secretly: bool) -> Result<()> {
        unsafe {
            // Of what is wrong with it only what does not matter here: who signed it, for which name and until when. The guard is stricter than all of these.
            let odd = SECURITY_FLAG_IGNORE_UNKNOWN_CA | SECURITY_FLAG_IGNORE_CERT_CN_INVALID | SECURITY_FLAG_IGNORE_CERT_DATE_INVALID | SECURITY_FLAG_IGNORE_CERT_WRONG_USAGE;
            WinHttpSetOption(Some(r), WINHTTP_OPTION_SECURITY_FLAGS, Some(&odd.to_ne_bytes()))?;
            let never = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
            WinHttpSetOption(Some(r), WINHTTP_OPTION_DISABLE_FEATURE, Some(&never.to_ne_bytes()))?;
            // This one returns what was there before, or -1 as an address.
            if WinHttpSetStatusCallback(r, Some(sending), WINHTTP_CALLBACK_STATUS_SENDING_REQUEST, 0).is_some_and(|f| f as usize == usize::MAX) {
                return Err(Error::from_thread());
            }
            let mut head = String::new();
            if !body.is_empty() {
                head += "Content-Type: application/json\r\n";
            }
            if let Some(k) = self.key.as_ref().filter(|_| secretly) {
                head += &format!("hue-application-key: {k}\r\n");
            }
            let head: Vec<u16> = head.encode_utf16().collect();
            let n = body.len() as u32;
            WinHttpSendRequest(r, (!head.is_empty()).then_some(&head[..]), (n > 0).then_some(body.as_ptr() as _), n, n, guard as *const Guard as usize)?;
            WinHttpReceiveResponse(r, std::ptr::null_mut())
        }
    }
    /// Meets the bridge without telling it anything. If Windows ever stopped calling `sending`, this would fail before the key is used.
    fn greet(&self) -> Outcome<()> {
        match self.ask(w!("GET"), "/api/config", "", false) {
            Err(e @ (Trouble::Silent | Trouble::Stranger)) => Err(e),
            _ => Ok(()),
        }
    }
    fn list<const N: usize>(&self, kinds: [&str; N]) -> Outcome<[Vec<Value>; N]> {
        let mut all = [const { vec![] }; N];
        for (into, k) in all.iter_mut().zip(kinds) {
            *into = data(&self.ask(w!("GET"), &resource(k), "", true)?).ok_or(Trouble::Odd)?;
        }
        Ok(all)
    }
    fn change(&self, t: &Target, c: &Change) -> Outcome<()> {
        self.ask(w!("PUT"), &t.path(), &c.body(), true).map(|_| ())
    }
}
fn read(r: *mut c_void) -> Outcome<String> {
    let until = Instant::now() + Duration::from_secs(8);
    let (mut code, mut n) = (0u32, 4u32);
    unsafe {
        WinHttpQueryHeaders(r, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut()).map_err(|_| Trouble::Odd)?;
    }
    match code {
        // 207: it did, with remarks, such as that the lamp has no power.
        200 | 207 => {}
        401 | 403 => return Err(Trouble::Refused),
        429 | 503 => return Err(Trouble::Busy),
        _ => return Err(Trouble::Odd),
    }
    let mut out = vec![];
    let mut b = [0u8; 16384];
    loop {
        let mut n = 0;
        unsafe { WinHttpReadData(r, b.as_mut_ptr() as _, b.len() as u32, &mut n).map_err(|_| Trouble::Silent)? };
        if n == 0 {
            return String::from_utf8(out).map_err(|_| Trouble::Odd);
        }
        out.extend_from_slice(&b[..n as usize]);
        if out.len() > LONGEST || Instant::now() > until {
            return Err(Trouble::Odd);
        }
    }
}

// Being introduced.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPair {
    /// Nobody pressed the button in time.
    Late,
    Trouble(Trouble),
}
const PATIENCE: Duration = Duration::from_secs(30);

/// Waits up to half a minute for somebody to press the button on the bridge.
pub fn pair(at: Lan) -> std::result::Result<Secret, NoPair> {
    introduce(Bridge::open(at, None).map_err(NoPair::Trouble)?, PATIENCE, Duration::from_secs(2))
}
fn introduce(b: Bridge, patience: Duration, pause: Duration) -> std::result::Result<Secret, NoPair> {
    let until = Instant::now() + patience;
    loop {
        match b.ask(w!("POST"), "/api", &introduction(), false).map(|a| welcome(&a)) {
            Ok(Welcome::Key(key)) => {
                let print = b.known.get().ok_or(NoPair::Trouble(Trouble::Odd))?;
                return Ok(Secret { key, print });
            }
            Ok(Welcome::Press) | Err(Trouble::Busy) => {}
            Ok(Welcome::No) => return Err(NoPair::Trouble(Trouble::Odd)),
            Err(e) => return Err(NoPair::Trouble(e)),
        }
        if Instant::now() + pause > until {
            return Err(NoPair::Late);
        }
        std::thread::sleep(pause);
    }
}

// The line.

#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Home(Home),
    Trouble(Trouble),
}
enum Order {
    Do(Target, Change),
    Leave,
}
pub struct Line(Sender<Order>);
impl Line {
    pub fn say(&self, t: Target, c: Change) {
        let _ = self.0.send(Order::Do(t, c));
    }
}
impl Drop for Line {
    fn drop(&mut self) {
        let _ = self.0.send(Order::Leave);
    }
}

/// How often it is looked at while somebody holds the line.
const LOOK: Duration = Duration::from_secs(4);
/// A change needs a moment until the bridge tells of it.
const SETTLE: Duration = Duration::from_millis(900);

/// Everything goes through one thread, one after the other: the bridge refuses more than three questions at a time.
pub fn open(at: Lan, secret: Secret, post: Post<Heard>) -> Line {
    let (tx, rx) = channel();
    std::thread::spawn(move || match Bridge::open(at, Some(secret)) {
        Ok(b) => serve(&b, &rx, &post),
        Err(e) => post(Heard::Trouble(e)),
    });
    Line(tx)
}
fn serve(b: &Bridge, rx: &Receiver<Order>, post: &Post<Heard>) {
    let mut met = false;
    let mut places = None;
    let mut queue = Queue::default();
    let mut look = Instant::now();
    let mut busy = 0;
    let mut hold = Instant::now();
    loop {
        // Take all that has come, and wait for more only if there is nothing to do.
        loop {
            let now = Instant::now();
            let next = queue.wait(now).map_or(look, |w| (now + w).max(hold));
            match rx.recv_timeout(next.saturating_duration_since(now)) {
                Ok(Order::Do(t, c)) => queue.push(t, c),
                Ok(Order::Leave) | Err(RecvTimeoutError::Disconnected) => {
                    // What was last asked for still counts.
                    if met {
                        for (t, c) in queue.rest() {
                            let _ = b.change(&t, &c);
                        }
                    }
                    return;
                }
                Err(RecvTimeoutError::Timeout) => break,
            }
        }
        let done = (|| {
            if !met {
                b.greet()?;
                met = true;
            }
            if let Some((t, c)) = queue.next(Instant::now()) {
                let done = b.change(&t, &c);
                look = Instant::now() + SETTLE;
                if done == Err(Trouble::Busy) && busy < 5 {
                    busy += 1;
                    hold = Instant::now() + Duration::from_millis(250) * busy;
                    queue.again(t, c);
                    return Ok(());
                }
                busy = 0;
                return done;
            }
            if queue.is_empty() && Instant::now() >= look {
                look = Instant::now() + LOOK;
                if places.is_none() {
                    places = Some(b.list(PLACES)?);
                }
                let states = b.list(STATES)?;
                post(Heard::Home(Home::read(places.as_ref().unwrap(), &states)));
            }
            Ok(())
        })();
        match done {
            // It may only be busy with somebody else.
            Ok(()) | Err(Trouble::Busy) => {}
            Err(e) => {
                post(Heard::Trouble(e));
                // Neither gets better by asking again.
                if matches!(e, Trouble::Stranger | Trouble::Refused) {
                    return;
                }
                look = Instant::now() + LOOK;
            }
        }
    }
}

// Keeping the key. Windows encrypts it for this user of this computer.

fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }
}
const PURPOSE: &[u8] = b"Smooth: Philips Hue";
fn taken(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        // SAFETY: Windows made it that long, and leaves it to us.
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
        v
    }
}
pub fn lock(s: &Secret) -> Option<Vec<u8>> {
    let plain = s.write();
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptProtectData(&blob(&plain), None, Some(&blob(PURPOSE)), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()? };
    Some(taken(out))
}
pub fn unlock(b: &[u8]) -> Option<Secret> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptUnprotectData(&blob(b), None, Some(&blob(PURPOSE)), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()? };
    Secret::read(&taken(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_key_is_kept_encrypted() {
        let s = Secret { key: "a4e08834-0893-4013-b646-738582ec15c9".into(), print: [7; 32] };
        let kept = lock(&s).unwrap();
        assert!(!String::from_utf8_lossy(&kept).contains("a4e08834"));
        assert_eq!(unlock(&kept), Some(s));
        assert_eq!((unlock(b""), unlock(b"nonsense"), unlock(&kept[..kept.len() - 1])), (None, None, None));
    }
}
