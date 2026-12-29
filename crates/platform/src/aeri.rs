//! The line to Aeri: a web socket on this computer, open only while somebody holds a `Line`.
use crate::Post;
use smooth_core::aeri::{Reply, Snapshot, LONGEST, PORT};
use std::ffi::c_void;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Networking::WinHttp::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    State(Box<Snapshot>),
    /// An answer to what it was asked.
    Reply(Reply),
    /// Nobody answers, or not any more. It is tried again a few times.
    Lost,
    /// And then no more.
    GaveUp,
}
enum Order {
    Say(String),
    Leave,
    /// The other side has gone.
    Ended,
}
pub struct Line(Sender<Order>);
impl Line {
    /// Nothing happens if it is not connected.
    pub fn say(&self, what: String) {
        let _ = self.0.send(Order::Say(what));
    }
}
impl Drop for Line {
    fn drop(&mut self) {
        let _ = self.0.send(Order::Leave);
    }
}

/// Waits before each further try.
const WAITS: [Duration; 4] = [Duration::from_millis(500), Duration::from_secs(1), Duration::from_secs(2), Duration::from_secs(4)];
/// A connection that held for so long was a good one, and the tries start anew.
const GOOD: Duration = Duration::from_secs(10);
/// So long after an order everything it says is passed on.
const GUESS: Duration = Duration::from_secs(4);

pub fn open(post: Post<Heard>) -> Line {
    // Automatic checks bring their own.
    open_at(if std::env::var_os("SMOOTH_TEST").is_some() { PORT + 1 } else { PORT }, WAITS, post)
}
fn open_at(port: u16, waits: [Duration; 4], post: Post<Heard>) -> Line {
    let (tx, rx) = channel();
    let mine = tx.clone();
    std::thread::spawn(move || {
        let mut tries = 0;
        loop {
            let since = Instant::now();
            if let Ok(s) = Socket::connect(port) {
                if talk(&s, &mine, &rx, &post) {
                    return;
                }
                if since.elapsed() > GOOD {
                    tries = 0;
                }
            }
            post(Heard::Lost);
            let Some(wait) = waits.get(tries) else { return post(Heard::GaveUp) };
            tries += 1;
            let until = Instant::now() + *wait;
            loop {
                match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(Order::Leave) | Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => break,
                    // Too late: it was about what was on the screen then.
                    Ok(_) => {}
                }
            }
        }
    });
    Line(tx)
}
/// Until one of the two leaves; `true` if it was us.
fn talk(s: &Socket, tx: &Sender<Order>, rx: &Receiver<Order>, post: &Post<Heard>) -> bool {
    let told = std::sync::Mutex::new(None::<Instant>);
    std::thread::scope(|t| {
        t.spawn(|| {
            let mut last = None;
            while let Some(text) = s.hear() {
                if let Some(r) = Reply::read(&text) {
                    post(Heard::Reply(r));
                    continue;
                }
                let Some(state) = Snapshot::read(&text) else { continue };
                // It repeats itself every second, for the sake of the clock. That is no reason to wake anybody, except
                // right after it was told something: what is shown then is a guess.
                let guess = told.lock().unwrap().is_some_and(|t| t.elapsed() < GUESS);
                if guess || last.as_ref() != Some(&state) {
                    last = Some(state.clone());
                    post(Heard::State(Box::new(state)));
                }
            }
            let _ = tx.send(Order::Ended);
        });
        let mut ended = false;
        let left = loop {
            match rx.recv() {
                Ok(Order::Say(what)) => {
                    *told.lock().unwrap() = Some(Instant::now());
                    if !s.say(&what) {
                        break false;
                    }
                }
                Ok(Order::Ended) => {
                    ended = true;
                    break false;
                }
                Ok(Order::Leave) | Err(_) => break true,
            }
        };
        // It says goodbye, which ends the listening above. If it does not, hang up.
        if !ended {
            s.bye();
            let until = Instant::now() + Duration::from_secs(2);
            while !matches!(rx.recv_timeout(until.saturating_duration_since(Instant::now())), Ok(Order::Ended) | Err(_)) {}
            s.hang_up();
        }
        left
    })
}

struct Handle(*mut c_void);
// SAFETY: WinHTTP lets every thread use its handles.
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}
impl Handle {
    fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

struct Socket {
    /// 0 once it is closed.
    at: std::sync::atomic::AtomicUsize,
    // Closed after it, in this order.
    _connection: Handle,
    _session: Handle,
}
impl Socket {
    /// To this computer and nowhere else: by number, past any proxy, and wherever it might send us, we do not go.
    fn connect(port: u16) -> Result<Socket> {
        unsafe {
            let session = Handle::new(WinHttpOpen(w!("Smooth"), WINHTTP_ACCESS_TYPE_NO_PROXY, None, None, 0))?;
            WinHttpSetTimeouts(session.0, 2000, 2000, 2000, 3000)?;
            let connection = Handle::new(WinHttpConnect(session.0, w!("127.0.0.1"), port, 0))?;
            let request = Handle::new(WinHttpOpenRequest(connection.0, w!("GET"), w!("/"), None, None, std::ptr::null(), WINHTTP_OPEN_REQUEST_FLAGS(0)))?;
            let never = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
            WinHttpSetOption(Some(request.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&never.to_ne_bytes()))?;
            WinHttpSetOption(Some(request.0), WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, None)?;
            WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
            // While nothing plays it has nothing to say, for hours. The socket takes this over.
            WinHttpSetTimeouts(request.0, 2000, 2000, 2000, 0)?;
            // Fails unless the answer was “switching protocols”.
            let socket = Handle::new(WinHttpWebSocketCompleteUpgrade(request.0, None))?;
            let at = std::sync::atomic::AtomicUsize::new(socket.0 as usize);
            std::mem::forget(socket);
            Ok(Socket { at, _connection: connection, _session: session })
        }
    }
    fn handle(&self) -> *mut c_void {
        self.at.load(std::sync::atomic::Ordering::SeqCst) as _
    }
    /// The next message. `None` when there will be no more.
    fn hear(&self) -> Option<String> {
        let mut all = vec![];
        let mut b = [0u8; 16384];
        loop {
            let (mut n, mut kind) = (0, WINHTTP_WEB_SOCKET_BUFFER_TYPE::default());
            // SAFETY: only `hang_up` closes the handle, and by then this call is waiting or will be told that it is closed.
            let e = unsafe { WinHttpWebSocketReceive(self.handle(), b.as_mut_ptr() as _, b.len() as u32, &mut n, &mut kind) };
            if e != 0 || all.len() + n as usize > LONGEST {
                return None;
            }
            all.extend_from_slice(&b[..n as usize]);
            match kind {
                WINHTTP_WEB_SOCKET_UTF8_FRAGMENT_BUFFER_TYPE => {}
                WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE => return Some(String::from_utf8_lossy(&all).into_owned()),
                _ => return None,
            }
        }
    }
    fn say(&self, what: &str) -> bool {
        unsafe { WinHttpWebSocketSend(self.handle(), WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE, Some(what.as_bytes())) == 0 }
    }
    fn bye(&self) {
        unsafe {
            WinHttpWebSocketShutdown(self.handle(), WINHTTP_WEB_SOCKET_SUCCESS_CLOSE_STATUS.0 as u16, None, 0);
        }
    }
    fn hang_up(&self) {
        let p = self.at.swap(0, std::sync::atomic::Ordering::SeqCst);
        if p != 0 {
            unsafe {
                let _ = WinHttpCloseHandle(p as _);
            }
        }
    }
}
impl Drop for Socket {
    fn drop(&mut self) {
        self.hang_up();
    }
}

/// Where Aeri is, by what Windows starts for its links. Not while we are only being tested: that would be the one somebody uses.
pub fn program() -> Option<String> {
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;
    if std::env::var_os("SMOOTH_TEST").is_some() {
        return None;
    }
    let of = |kind: &str| crate::util::reg_text(HKEY_CURRENT_USER, &format!(r"Software\Classes\{kind}\shell\open\command"), "");
    ["aeri", "ytm-rs"].into_iter().filter_map(of).find_map(|c| smooth_core::playlist::program(&c).filter(|p| std::path::Path::new(p).is_file()).map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::Arc;
    use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA1_ALG_HANDLE};

    fn base64(b: &[u8]) -> String {
        const L: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for c in b.chunks(3) {
            let n = c.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - c.len()));
            for i in 0..4 {
                out.push(if i <= c.len() { L[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
            }
        }
        out
    }
    /// Shakes hands as Aeri does, and gives back what was asked.
    fn greet(s: &mut TcpStream) -> String {
        let (mut head, mut b) = (vec![], [0u8; 1]);
        while !head.ends_with(b"\r\n\r\n") {
            s.read_exact(&mut b).unwrap();
            head.push(b[0]);
        }
        let head = String::from_utf8(head).unwrap();
        let key = head.lines().find_map(|l| l.to_lowercase().starts_with("sec-websocket-key:").then(|| l[18..].trim().to_string())).unwrap();
        let mut sha = [0u8; 20];
        unsafe { BCryptHash(BCRYPT_SHA1_ALG_HANDLE, None, format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes(), &mut sha) }.unwrap();
        write!(s, "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: {}\r\n\r\n", base64(&sha)).unwrap();
        head
    }
    fn send(s: &mut TcpStream, text: &str) {
        // WinHTTP minds if the longer form is used without need.
        let mut f = vec![0x81, text.len().min(126) as u8];
        if text.len() >= 126 {
            f.extend((text.len() as u16).to_be_bytes());
        }
        f.extend(text.as_bytes());
        s.write_all(&f).unwrap();
    }
    /// The kind of a frame of the client and what is in it.
    fn receive(s: &mut TcpStream) -> (u8, Vec<u8>) {
        let mut h = [0u8; 6];
        s.read_exact(&mut h).unwrap();
        let mut b = vec![0; (h[1] & 0x7f) as usize];
        s.read_exact(&mut b).unwrap();
        b.iter_mut().enumerate().for_each(|(i, b)| *b ^= h[2 + i % 4]);
        (h[0], b)
    }
    fn line(port: u16) -> (Line, Receiver<Heard>) {
        let (tx, rx) = channel();
        (open_at(port, [Duration::from_millis(20); 4], Arc::new(move |h| drop(tx.send(h)))), rx)
    }
    const SOON: Duration = Duration::from_secs(5);

    #[test]
    fn hears_speaks_and_leaves() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let (line, heard) = line(server.local_addr().unwrap().port());
        let (mut s, _) = server.accept().unwrap();
        s.set_read_timeout(Some(SOON)).unwrap();
        let head = greet(&mut s);
        assert!(head.starts_with("GET / HTTP/1.1\r\n") && !head.to_lowercase().contains("origin:"), "{head}");
        // Longer than one read.
        let long = format!(r#"{{"title":"Song","artist":"A","liked":false,"volume":0.5,"up_next":"{}"}}"#, "x".repeat(40_000));
        send(&mut s, "nonsense");
        send(&mut s, &long);
        let state = Heard::State(Box::new(Snapshot { id: None, title: "Song".into(), artist: "A".into(), liked: Some(false), volume: Some(0.5), ..Default::default() }));
        assert_eq!(heard.recv_timeout(SOON), Ok(state));
        // While the other half waits for more to hear.
        std::thread::sleep(Duration::from_millis(100));
        // The same again is not news.
        send(&mut s, &long);
        assert_eq!(heard.recv_timeout(Duration::from_millis(300)), Err(RecvTimeoutError::Timeout));
        line.say(smooth_core::aeri::like(true));
        assert_eq!(receive(&mut s), (0x81, br#"{"cmd":"like","value":true}"#.to_vec()));
        // Unless it was told something and nothing came of it.
        send(&mut s, &long);
        assert!(matches!(heard.recv_timeout(SOON), Ok(Heard::State(_))));
        drop(line);
        assert_eq!(receive(&mut s).0, 0x88);
        drop(s);
        // Nothing is said after that, and nobody comes back.
        assert_eq!(heard.recv_timeout(SOON), Err(RecvTimeoutError::Disconnected));
    }
    #[test]
    fn leaves_one_that_does_not_answer() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let (line, heard) = line(server.local_addr().unwrap().port());
        let (mut s, _) = server.accept().unwrap();
        greet(&mut s);
        std::thread::sleep(Duration::from_millis(100));
        drop(line);
        assert_eq!(heard.recv_timeout(SOON), Err(RecvTimeoutError::Disconnected));
    }
    #[test]
    fn stays_through_a_long_silence() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let (_line, heard) = line(server.local_addr().unwrap().port());
        let (mut s, _) = server.accept().unwrap();
        greet(&mut s);
        // Longer than the time for the first answer.
        assert_eq!(heard.recv_timeout(Duration::from_millis(4500)), Err(RecvTimeoutError::Timeout));
        send(&mut s, &format!(r#"{{"title":"{}"}}"#, "a".repeat(200)));
        assert!(matches!(heard.recv_timeout(SOON), Ok(Heard::State(_))));
    }
    #[test]
    fn tries_a_few_times_and_gives_up() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let (_line, heard) = line(server.local_addr().unwrap().port());
        // It refuses, as for a browser.
        for _ in 0..5 {
            let (mut s, _) = server.accept().unwrap();
            let _ = s.read(&mut [0; 1024]);
            s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            assert_eq!(heard.recv_timeout(SOON), Ok(Heard::Lost));
        }
        assert_eq!(heard.recv_timeout(SOON), Ok(Heard::GaveUp));
    }
}
