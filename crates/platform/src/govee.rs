//! The way to lights of Govee: small packets in the network at home. They answer to a port of ours that is always the same.
use crate::Post;
use smooth_core::govee::{ask, orders, read, scan, Lamps, LONGEST};
use smooth_core::hue::{Change, Home, Lan, Queue, Target};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// Where they listen for the question who is there, where they answer, and where they take orders.
#[derive(Clone, Copy)]
struct Ports {
    group: Ipv4Addr,
    scan: u16,
    here: u16,
    lamp: u16,
}
const GOVEE: Ports = Ports { group: Ipv4Addr::new(239, 255, 255, 250), scan: 4001, here: 4002, lamp: 4003 };
/// A script plays the lights, and the real ones are left alone.
const TEST: Ports = Ports { group: Ipv4Addr::LOCALHOST, scan: 34001, here: 34002, lamp: 34003 };

#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// Empty if nobody has answered.
    Home(Home),
    /// Another program has the port they answer to.
    Taken,
}
enum Order {
    Do(Target, Change),
    Packet(Lan, Vec<u8>),
    Leave,
}
/// While somebody holds it, the lights are asked how they are.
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

const LOOK: Duration = Duration::from_secs(4);
/// A change needs a moment until they tell of it.
const SETTLE: Duration = Duration::from_millis(900);
/// Packets get lost, so the question is repeated soon, and then now and then for one that was just plugged in.
const SCANS: [u64; 3] = [700, 1500, 10_000];

pub fn open(post: Post<Heard>) -> Line {
    start(if std::env::var_os("SMOOTH_TEST").is_some() { TEST } else { GOVEE }, post)
}
fn start(p: Ports, post: Post<Heard>) -> Line {
    let (tx, rx) = channel();
    let packets = tx.clone();
    std::thread::spawn(move || {
        let Some(socket) = bind(p) else { return post(Heard::Taken) };
        let over = AtomicBool::new(false);
        std::thread::scope(|s| {
            s.spawn(|| listen(&socket, &over, p, &packets));
            serve(&socket, p, &rx, &post);
            over.store(true, Ordering::Relaxed);
            // It waits for a packet, so it gets one.
            let _ = socket.send_to(b"", (Ipv4Addr::LOCALHOST, p.here));
        });
    });
    Line(tx)
}
/// The line before may not be quite gone.
fn bind(p: Ports) -> Option<UdpSocket> {
    let from = if p.group.is_loopback() { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
    let socket = (0..5).find_map(|i| {
        std::thread::sleep(Duration::from_millis(if i == 0 { 0 } else { 200 }));
        UdpSocket::bind((from, p.here)).ok()
    })?;
    socket.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    if p.group.is_multicast() {
        let _ = socket.join_multicast_v4(&p.group, &Ipv4Addr::UNSPECIFIED);
    }
    Some(socket)
}
/// The fake ones are all on this computer.
fn lan(from: SocketAddr, p: Ports) -> Option<Lan> {
    match from.ip() {
        IpAddr::V4(a) if p.group.is_loopback() => a.is_loopback().then(|| Lan::read("192.168.0.1"))?,
        IpAddr::V4(a) => Lan::read(&a.to_string()),
        IpAddr::V6(_) => None,
    }
}
fn listen(s: &UdpSocket, over: &AtomicBool, p: Ports, tx: &Sender<Order>) {
    let mut b = [0; LONGEST];
    while !over.load(Ordering::Relaxed) {
        match s.recv_from(&mut b) {
            Ok((n, from)) if n > 0 => {
                if let Some(at) = lan(from, p) {
                    let _ = tx.send(Order::Packet(at, b[..n].to_vec()));
                }
            }
            Ok(_) => {}
            Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) => {}
            // Too long, or Windows tells that nobody was there for our last one.
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}
fn serve(s: &UdpSocket, p: Ports, rx: &Receiver<Order>, post: &Post<Heard>) {
    let to = |at: Lan, text: &str| {
        let ip = if p.group.is_loopback() { p.group.to_string() } else { at.to_string() };
        if let Ok(ip) = ip.parse::<Ipv4Addr>() {
            let _ = s.send_to(text.as_bytes(), (ip, p.lamp));
        }
    };
    let change = |lamps: &Lamps, t: &Target, c: Change| {
        if let Some(at) = lamps.at(match t {
            Target::Group(id) | Target::Light(id) => id,
        }) {
            orders(c).iter().for_each(|o| to(at, o));
        }
    };
    let (mut lamps, mut queue, mut told) = (Lamps::default(), Queue::default(), None);
    let (mut again, mut look, mut scans) = (Instant::now(), Instant::now() + LOOK, 0);
    loop {
        let now = Instant::now();
        let next = queue.wait(now).map_or(again.min(look), |w| (now + w).min(again).min(look));
        match rx.recv_timeout(next.saturating_duration_since(now)) {
            Ok(Order::Do(t, c)) => queue.push(t, c),
            Ok(Order::Packet(from, b)) => {
                if let Some(at) = read(&b).and_then(|x| lamps.hear(from, x)) {
                    to(at, &ask());
                }
                let home = lamps.home();
                if !home.groups.is_empty() && told.as_ref() != Some(&home) {
                    told = Some(home.clone());
                    post(Heard::Home(home));
                }
            }
            Ok(Order::Leave) | Err(RecvTimeoutError::Disconnected) => {
                // What was last asked for still counts.
                queue.rest().into_iter().for_each(|(t, c)| change(&lamps, &t, c));
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        let now = Instant::now();
        if let Some((t, c)) = queue.next(now) {
            change(&lamps, &t, c);
            look = now + SETTLE;
        }
        if now >= again {
            let _ = s.send_to(scan().as_bytes(), (p.group, p.scan));
            again = now + Duration::from_millis(SCANS[scans.min(SCANS.len() - 1)]);
            scans += 1;
        }
        if now >= look {
            look = now + LOOK;
            // An order may have been lost. Then the answer is what it was before, and has to be heard all the same.
            told = None;
            lamps.look().into_iter().for_each(|at| to(at, &ask()));
            let home = lamps.home();
            if home.groups.is_empty() && told.as_ref() != Some(&home) {
                told = Some(home.clone());
                post(Heard::Home(home));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn ports(n: u16) -> Ports {
        Ports { group: Ipv4Addr::LOCALHOST, scan: n, here: n + 1, lamp: n + 2 }
    }
    fn line(p: Ports) -> (Line, Receiver<Heard>) {
        let (tx, rx) = channel();
        let tx = std::sync::Mutex::new(tx);
        (start(p, Arc::new(move |h| drop(tx.lock().unwrap().send(h)))), rx)
    }
    fn hear(s: &UdpSocket) -> String {
        let mut b = [0; 500];
        let n = s.recv(&mut b).unwrap();
        String::from_utf8_lossy(&b[..n]).into()
    }

    #[test]
    fn finds_a_light_and_dims_it() {
        let p = ports(34101);
        let [door, lamp] = [p.scan, p.lamp].map(|n| UdpSocket::bind((Ipv4Addr::LOCALHOST, n)).unwrap());
        for s in [&door, &lamp] {
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        }
        let us = (Ipv4Addr::LOCALHOST, p.here);
        let (l, rx) = line(p);
        assert!(hear(&door).contains("reserve"));
        for junk in [&b"\xff\xfe"[..], b"{}", &[b'x'; 5000]] {
            door.send_to(junk, us).unwrap();
        }
        door.send_to(br#"{"msg":{"cmd":"scan","data":{"ip":"8.8.8.8","device":"AA:BB","sku":"H6076"}}}"#, us).unwrap();
        assert!(hear(&lamp).contains("devStatus"));
        lamp.send_to(br#"{"msg":{"cmd":"devStatus","data":{"onOff":0,"brightness":30}}}"#, us).unwrap();
        let Heard::Home(h) = rx.recv_timeout(Duration::from_secs(5)).unwrap() else { panic!() };
        assert_eq!((h.groups[0].name.as_str(), h.groups[0].on, h.groups[0].level), ("H6076", false, Some(0.3)));
        l.say(Target::Group("AA:BB".into()), Change::Level(0.8, true));
        assert!(hear(&lamp).contains(r#""turn""#));
        assert!(hear(&lamp).contains("80"));
        assert!(hear(&lamp).contains("devStatus"), "looks what came of it");
        // The last wish is still sent, and then the port is free.
        l.say(Target::Group("AA:BB".into()), Change::On(false));
        drop(l);
        assert!(hear(&lamp).contains(r#""value":0"#));
        let (_again, rx) = line(p);
        assert!(hear(&door).contains("scan"));
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn says_that_nobody_answers_or_the_port_is_taken() {
        let p = ports(34111);
        let (l, rx) = line(p);
        assert_eq!(rx.recv_timeout(Duration::from_secs(8)), Ok(Heard::Home(Home::default())));
        let (_second, other) = line(p);
        assert_eq!(other.recv_timeout(Duration::from_secs(8)), Ok(Heard::Taken));
        drop(l);
    }
}
