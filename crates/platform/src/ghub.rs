//! Asking Logitech G HUB, if it runs. It is on this computer, and the mouse hears nothing of it.
use smooth_core::battery::Power;
use smooth_core::ghub::*;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// The battery of the device with one of these product numbers.
pub fn battery(products: &[u16]) -> Option<Power> {
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, PORT));
    let mut t = Talk { s: TcpStream::connect_timeout(&at, Duration::from_millis(300)).ok()?, got: vec![], until: Instant::now() + Duration::from_secs(2) };
    t.s.set_write_timeout(Some(Duration::from_secs(1))).ok()?;
    t.s.write_all(HELLO.as_bytes()).ok()?;
    let end = loop {
        if let Some(i) = t.got.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        if t.got.len() > 8192 {
            return None;
        }
        t.more()?;
    };
    if !t.got.starts_with(b"HTTP/1.1 101") {
        return None;
    }
    t.got.drain(..end);
    let id = device(&t.ask(DEVICES)?, products)?;
    power(&t.ask(&battery_of(&id))?)
}
struct Talk {
    s: TcpStream,
    got: Vec<u8>,
    until: Instant,
}
impl Talk {
    fn more(&mut self) -> Option<()> {
        let left = self.until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?;
        self.s.set_read_timeout(Some(left)).ok()?;
        let mut b = [0u8; 16384];
        let n = self.s.read(&mut b).ok().filter(|n| *n > 0)?;
        self.got.extend(&b[..n]);
        Some(())
    }
    fn ask(&mut self, path: &str) -> Option<Value> {
        self.s.write_all(&question(path)).ok()?;
        loop {
            match frame(&self.got) {
                Frame::More => self.more()?,
                Frame::Bad => return None,
                Frame::Text(said, len) => {
                    self.got.drain(..len);
                    if let Some(a) = answer(&said, path) {
                        return Some(a);
                    }
                }
            }
        }
    }
}
