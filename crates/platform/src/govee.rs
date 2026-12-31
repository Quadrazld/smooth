//! The way to lights of Govee: small packets in the network at home. They answer to a port of ours that is always the same.
use crate::util::reg_values;
use crate::Post;
use smooth_core::govee::{ask, read, scan, stops, Lamps, Pairs, LONGEST};
use smooth_core::hue::{Change, Home, Lan, Queue, Target};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::os::windows::io::AsRawSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::{GetIpAddrTable, MIB_IPADDRROW_XP, MIB_IPADDRTABLE};
use windows::Win32::Networking::WinSock::{setsockopt, IPPROTO_IP, IP_MULTICAST_IF, SOCKET};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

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
    /// The firewall of Windows has a rule against what comes in for us. Said before the empty home.
    Stopped,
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

/// Also those at the addresses in `typed`, which may not hear a question to all.
pub fn open(typed: Vec<Lan>, post: Post<Heard>) -> Line {
    start(if std::env::var_os("SMOOTH_TEST").is_some() { TEST } else { GOVEE }, typed, post)
}
fn start(p: Ports, typed: Vec<Lan>, post: Post<Heard>) -> Line {
    let (tx, rx) = channel();
    let packets = tx.clone();
    std::thread::spawn(move || {
        let Some(socket) = bind(p) else { return post(Heard::Taken) };
        let over = AtomicBool::new(false);
        std::thread::scope(|s| {
            s.spawn(|| listen(&socket, &over, p, &packets));
            serve(&socket, p, typed, &rx, &post);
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
    let _ = socket.set_broadcast(true);
    if p.group.is_multicast() {
        let _ = socket.join_multicast_v4(&p.group, &Ipv4Addr::UNSPECIFIED);
    }
    Some(socket)
}
/// The fake ones are all on this computer: 127.0.0.2 stands for 192.168.0.2, and so on.
fn lan(from: SocketAddr, p: Ports) -> Option<Lan> {
    match from.ip() {
        IpAddr::V4(a) if p.group.is_loopback() => a.is_loopback().then(|| Lan::read(&format!("192.168.0.{}", a.octets()[3])))?,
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
/// Our addresses in networks at home, each with the one that reaches everybody there.
fn networks() -> Vec<(Ipv4Addr, Ipv4Addr)> {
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
        rows.iter().map(|r| (ip(r.dwAddr), ip(r.dwAddr | !r.dwMask))).filter(|a| a.0.is_private()).collect()
    }
}
/// Ask everybody. Windows sends such a question into one network only, which may be that of a VPN or a virtual machine, so it is asked in
/// each. Some routers do not pass it on, but do pass on what goes to all.
fn call(s: &UdpSocket, p: Ports, typed: &[Lan]) {
    let question = scan();
    let send = |to: Ipv4Addr| drop(s.send_to(question.as_bytes(), (to, p.scan)));
    if p.group.is_multicast() {
        for (own, all) in networks() {
            unsafe { setsockopt(SOCKET(s.as_raw_socket() as usize), IPPROTO_IP.0, IP_MULTICAST_IF, Some(&own.octets())) };
            send(p.group);
            send(all);
        }
    } else {
        send(p.group);
    }
    typed.iter().for_each(|a| send(home(*a, p)));
}
fn home(at: Lan, p: Ports) -> Ipv4Addr {
    if p.group.is_loopback() {
        match at.ip().octets() {
            [192, 168, 0, n] => Ipv4Addr::new(127, 0, 0, n),
            _ => Ipv4Addr::LOCALHOST,
        }
    } else {
        at.ip()
    }
}
const RULES: &str = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules";
fn stopped() -> bool {
    let exe = std::env::current_exe().unwrap_or_default().to_string_lossy().into_owned();
    reg_values(HKEY_LOCAL_MACHINE, RULES).iter().any(|r| stops(r, &exe))
}
fn serve(s: &UdpSocket, p: Ports, typed: Vec<Lan>, rx: &Receiver<Order>, post: &Post<Heard>) {
    let to = |at: Lan, text: &str| {
        let _ = s.send_to(text.as_bytes(), (home(at, p), p.lamp));
    };
    let change = |lamps: &Lamps, pairs: &mut Pairs, t: &Target, c: Change| {
        let (Target::Group(id) | Target::Light(id)) = t;
        if let Some(at) = lamps.at(id) {
            pairs.orders(id, lamps.model(id), c, Instant::now()).iter().for_each(|o| to(at, o));
        }
    };
    let (mut lamps, mut queue, mut told) = (Lamps::new(typed), Queue::default(), None);
    let (mut looked, mut pairs) = (false, Pairs::default());
    let (mut again, mut look, mut scans) = (Instant::now(), Instant::now() + LOOK, 0);
    loop {
        let now = Instant::now();
        let next = [queue.wait(now), pairs.wait(now)].into_iter().flatten().fold(again.min(look), |n, w| n.min(now + w));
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
                for (n, (t, c)) in queue.rest().into_iter().enumerate() {
                    // They miss what comes too soon after another.
                    std::thread::sleep(Duration::from_millis(if n == 0 { 0 } else { 80 }));
                    change(&lamps, &mut pairs, &t, c);
                }
                for (id, o) in pairs.end() {
                    lamps.at(&id).into_iter().for_each(|at| to(at, &o));
                }
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        let now = Instant::now();
        if let Some((t, c)) = queue.next(now) {
            change(&lamps, &mut pairs, &t, c);
            look = now + SETTLE;
        }
        for (id, all) in pairs.again(now) {
            lamps.at(&id).into_iter().for_each(|at| all.iter().for_each(|o| to(at, o)));
        }
        if now >= again {
            call(s, p, lamps.typed());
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
                if !std::mem::replace(&mut looked, true) && stopped() {
                    post(Heard::Stopped);
                }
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
        line_to(p, vec![])
    }
    fn line_to(p: Ports, typed: Vec<Lan>) -> (Line, Receiver<Heard>) {
        let (tx, rx) = channel();
        let tx = std::sync::Mutex::new(tx);
        (start(p, typed, Arc::new(move |h| drop(tx.lock().unwrap().send(h)))), rx)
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
    fn two_bars_are_woken_and_let_go() {
        let p = ports(34151);
        let [door, lamp] = [p.scan, p.lamp].map(|n| UdpSocket::bind((Ipv4Addr::LOCALHOST, n)).unwrap());
        for s in [&door, &lamp] {
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        }
        let (l, rx) = line(p);
        hear(&door);
        door.send_to(br#"{"msg":{"cmd":"scan","data":{"device":"AA:BB","sku":"H6056"}}}"#, (Ipv4Addr::LOCALHOST, p.here)).unwrap();
        hear(&lamp);
        lamp.send_to(br#"{"msg":{"cmd":"devStatus","data":{"onOff":1,"brightness":30}}}"#, (Ipv4Addr::LOCALHOST, p.here)).unwrap();
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        l.say(Target::Group("AA:BB".into()), Change::Sides(Some(smooth_core::govee::Parts::new([&[[255, 0, 0]], &[[0, 0, 255]]], 3, false))));
        // Nothing but the questions how it is may come between.
        let next = || std::iter::repeat_with(|| hear(&lamp)).find(|h| !h.contains("devStatus")).unwrap();
        assert!(next().contains("uwABsQEK"));
        assert!(next().contains("razer"));
        drop(l);
        assert!(next().contains("uwABsQAL"));
    }
    /// Nobody is at the address of the group, as behind a router that keeps the question to itself.
    #[test]
    fn finds_one_by_its_address_alone() {
        let p = Ports { group: Ipv4Addr::new(127, 0, 0, 2), ..ports(34131) };
        let [door, lamp] = [p.scan, p.lamp].map(|n| UdpSocket::bind((Ipv4Addr::LOCALHOST, n)).unwrap());
        door.set_read_timeout(Some(Duration::from_millis(900))).unwrap();
        lamp.set_read_timeout(Some(Duration::from_secs(6))).unwrap();
        let (l, _rx) = line(p);
        assert!(door.recv(&mut [0; 500]).is_err(), "not reached without");
        drop(l);
        let (_l, rx) = line_to(p, vec![Lan::read("192.168.0.1").unwrap()]);
        assert!(hear(&door).contains("scan"));
        // This one does not answer that, only how it is.
        assert!(hear(&lamp).contains("devStatus"));
        lamp.send_to(br#"{"msg":{"cmd":"devStatus","data":{"onOff":1,"brightness":30}}}"#, (Ipv4Addr::LOCALHOST, p.here)).unwrap();
        let found = std::iter::from_fn(|| rx.recv_timeout(Duration::from_secs(5)).ok()).find_map(|h| match h {
            Heard::Home(h) if !h.groups.is_empty() => Some(h),
            _ => None,
        });
        assert_eq!(found.unwrap().groups[0].name, "Govee");
    }
    /// Really asks in the network, at ports no lamp listens to.
    #[test]
    #[ignore]
    fn asks_in_every_network() {
        let p = Ports { group: GOVEE.group, ..ports(34141) };
        let all = networks();
        println!("{all:?}");
        assert!(reg_values(HKEY_LOCAL_MACHINE, RULES).iter().filter(|r| r.contains("|Action=")).count() > 50);
        let ear = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, p.scan)).unwrap();
        ear.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        all.iter().for_each(|a| ear.join_multicast_v4(&p.group, &a.0).unwrap());
        let s = bind(p).unwrap();
        call(&s, p, &[]);
        let mut from = vec![];
        while let Ok((_, a)) = ear.recv_from(&mut [0; 500]) {
            from.push(a.ip());
        }
        println!("{from:?}");
        assert!(all.iter().all(|a| from.contains(&IpAddr::V4(a.0))));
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
