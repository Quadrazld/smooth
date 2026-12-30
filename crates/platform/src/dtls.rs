//! A one-way line for small packets, encrypted with a key that both sides have already: DTLS 1.2 with TLS_PSK_WITH_AES_128_GCM_SHA256, which is all
//! the bridge of Hue speaks for lights that go with a picture. Windows does not offer it to programs, only the ciphers it is made of.
//! It does just this: one suite, no certificates, no fragments, nothing read once it stands.
use std::net::{Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};
use windows::Win32::Security::Cryptography::*;

const VERSION: [u8; 2] = [0xfe, 0xfd];
const SUITE: [u8; 2] = [0x00, 0xa8];
const CHANGE: u8 = 20;
const ALERT: u8 = 21;
const HANDSHAKE: u8 = 22;
const DATA: u8 = 23;
const TAG: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Nobody answers.
    Silent,
    /// They do not take the key, or speak differently.
    Refused,
}
type Outcome<T> = std::result::Result<T, Fault>;

fn sha(b: &[u8]) -> Outcome<[u8; 32]> {
    let mut o = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o).ok().map_err(|_| Fault::Refused)? };
    Ok(o)
}
fn hmac(key: &[u8], b: &[u8]) -> Outcome<[u8; 32]> {
    let mut o = [0; 32];
    unsafe { BCryptHash(BCRYPT_HMAC_SHA256_ALG_HANDLE, Some(key), b, &mut o).ok().map_err(|_| Fault::Refused)? };
    Ok(o)
}
/// RFC 5246, section 5.
fn prf(secret: &[u8], label: &str, seed: &[u8], n: usize) -> Outcome<Vec<u8>> {
    let seed = [label.as_bytes(), seed].concat();
    let (mut a, mut out) = (hmac(secret, &seed)?, vec![]);
    while out.len() < n {
        out.extend(hmac(secret, &[&a[..], &seed].concat())?);
        a = hmac(secret, &a)?;
    }
    out.truncate(n);
    Ok(out)
}

/// One direction.
struct Cipher {
    key: BCRYPT_KEY_HANDLE,
    salt: [u8; 4],
}
// SAFETY: a key of BCrypt may be used from any thread, and only its owner has it.
unsafe impl Send for Cipher {}
impl Drop for Cipher {
    fn drop(&mut self) {
        unsafe { _ = BCryptDestroyKey(self.key) };
    }
}
impl Cipher {
    fn new(key: &[u8], salt: &[u8]) -> Outcome<Cipher> {
        let mut k = BCRYPT_KEY_HANDLE::default();
        unsafe { BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut k, None, key, 0).ok().map_err(|_| Fault::Refused)? };
        Ok(Cipher { key: k, salt: salt.try_into().map_err(|_| Fault::Refused)? })
    }
    /// `at`: epoch and number of the record. We make the nonce of them too, others need not.
    fn turn(&self, seal: bool, kind: u8, at: [u8; 8], own: [u8; 8], text: &[u8], tag: &mut [u8; TAG]) -> Outcome<Vec<u8>> {
        let mut nonce = [&self.salt[..], &own].concat();
        let mut about = [&at[..], &[kind], &VERSION, &(text.len() as u16).to_be_bytes()].concat();
        let info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: 1,
            pbNonce: nonce.as_mut_ptr(),
            cbNonce: nonce.len() as u32,
            pbAuthData: about.as_mut_ptr(),
            cbAuthData: about.len() as u32,
            pbTag: tag.as_mut_ptr(),
            cbTag: TAG as u32,
            ..Default::default()
        };
        let (mut out, mut n) = (vec![0; text.len()], 0);
        let info = Some(&raw const info as *const core::ffi::c_void);
        // SAFETY: everything `info` points to lives until the end of this function.
        let done = unsafe {
            if seal {
                BCryptEncrypt(self.key, Some(text), info, None, Some(&mut out), &mut n, BCRYPT_FLAGS(0))
            } else {
                BCryptDecrypt(self.key, Some(text), info, None, Some(&mut out), &mut n, BCRYPT_FLAGS(0))
            }
        };
        done.ok().map_err(|_| Fault::Refused)?;
        Ok(out)
    }
    fn seal(&self, kind: u8, at: [u8; 8], text: &[u8]) -> Outcome<Vec<u8>> {
        let mut tag = [0; TAG];
        let hidden = self.turn(true, kind, at, at, text, &mut tag)?;
        Ok([&at[..], &hidden, &tag].concat())
    }
    fn open(&self, kind: u8, at: [u8; 8], body: &[u8]) -> Outcome<Vec<u8>> {
        if body.len() < 8 + TAG {
            return Err(Fault::Refused);
        }
        let (own, rest) = body.split_at(8);
        let (hidden, tag) = rest.split_at(rest.len() - TAG);
        self.turn(false, kind, at, own.try_into().unwrap(), hidden, &mut tag.try_into().unwrap())
    }
}

fn record(kind: u8, epoch: u16, n: u64, body: &[u8]) -> Vec<u8> {
    [&[kind][..], &VERSION, &place(epoch, n), &(body.len() as u16).to_be_bytes(), body].concat()
}
fn place(epoch: u16, n: u64) -> [u8; 8] {
    ((epoch as u64) << 48 | n & 0xffff_ffff_ffff).to_be_bytes()
}
fn message(kind: u8, n: u16, body: &[u8]) -> Vec<u8> {
    let len = &(body.len() as u32).to_be_bytes()[1..];
    [&[kind][..], len, &n.to_be_bytes(), &[0; 3], len, body].concat()
}
/// Kind, epoch with number, and body of each record in a packet. What is cut off is left out.
fn records(mut b: &[u8]) -> Vec<(u8, [u8; 8], &[u8])> {
    let mut out = vec![];
    while b.len() >= 13 {
        let n = u16::from_be_bytes([b[11], b[12]]) as usize;
        let Some(body) = b.get(13..13 + n) else { break };
        out.push((b[0], b[3..11].try_into().unwrap(), body));
        b = &b[13 + n..];
    }
    out
}
/// Kind, number, and the whole with its head. The bridge says nothing long enough to come in pieces.
fn messages(mut b: &[u8]) -> Vec<(u8, u16, &[u8])> {
    let mut out = vec![];
    while b.len() >= 12 {
        let n = u32::from_be_bytes([0, b[1], b[2], b[3]]) as usize;
        let whole = b[6..9] == [0; 3] && b[9..12] == b[1..4];
        let Some(m) = b.get(..12 + n).filter(|_| whole) else { break };
        out.push((b[0], u16::from_be_bytes([b[4], b[5]]), m));
        b = &b[12 + n..];
    }
    out
}

fn hello(random: &[u8; 32], cookie: &[u8]) -> Vec<u8> {
    // The second suite only says that we know how to renegotiate safely, which we never do.
    [&VERSION[..], random, &[0, cookie.len() as u8], cookie, &[0, 4], &SUITE, &[0, 0xff], &[1, 0]].concat()
}
/// The random number of the other side, if it took our suite.
fn greeting(m: &[u8]) -> Option<[u8; 32]> {
    let b = m.get(12..)?;
    let sid = *b.get(34)? as usize;
    (b.get(35 + sid..38 + sid)? == [SUITE[0], SUITE[1], 0]).then(|| b[2..34].try_into().unwrap())
}

pub struct Line {
    socket: UdpSocket,
    out: Cipher,
    sent: u64,
}
impl Line {
    pub fn open(at: Ipv4Addr, port: u16, identity: &str, psk: &[u8]) -> Outcome<Line> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|s| s.connect((at, port)).map(|_| s)).map_err(|_| Fault::Silent)?;
        let mut talk = Talk { socket: &socket, n: 0 };
        let mut random = [0; 32];
        unsafe { BCryptGenRandom(None, &mut random, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok().map_err(|_| Fault::Refused)? };

        // They first want to see that we are really at this address.
        let first = [(HANDSHAKE, message(1, 0, &hello(&random, &[])))];
        let mut said = vec![];
        let mut ready = false;
        let cookie = talk.until(&first, |kind, at, body| {
            for (what, _, m) in messages(body).into_iter().filter(|_| kind == HANDSHAKE && at[..2] == [0, 0]) {
                match what {
                    3 => return Ok(Some(Some(m.get(15..15 + *m.get(14).ok_or(Fault::Refused)? as usize).ok_or(Fault::Refused)?.to_vec()))),
                    2 => return Err(Fault::Refused),
                    _ => {}
                }
            }
            Ok(None)
        })?;
        let hi = message(1, 1, &hello(&random, &cookie.unwrap_or_default()));
        let mut log = hi.clone();
        let mut next = None;
        let theirs = talk.until(&[(HANDSHAKE, hi)], |kind, at, body| {
            for (what, n, m) in messages(body).into_iter().filter(|_| kind == HANDSHAKE && at[..2] == [0, 0]) {
                // In order, and each once: a packet can come twice.
                if what == 3 || next.is_some_and(|x| x != n) || next.is_none() && what != 2 {
                    continue;
                }
                next = Some(n + 1);
                said.push(m.to_vec());
                ready |= what == 14;
            }
            Ok(ready.then(|| said.clone()))
        })?;
        let random2 = theirs.first().and_then(|m| greeting(m)).ok_or(Fault::Refused)?;
        theirs.iter().for_each(|m| log.extend(m));

        let zeros = vec![0; psk.len()];
        let len = (psk.len() as u16).to_be_bytes();
        let master = prf(&[&len[..], &zeros, &len, psk].concat(), "master secret", &[random, random2].concat(), 48)?;
        let keys = prf(&master, "key expansion", &[random2, random].concat(), 40)?;
        let (out, back) = (Cipher::new(&keys[..16], &keys[32..36])?, Cipher::new(&keys[16..32], &keys[36..40])?);
        let who = message(16, 2, &[&(identity.len() as u16).to_be_bytes()[..], identity.as_bytes()].concat());
        log.extend(&who);
        let done = message(20, 3, &prf(&master, "client finished", &sha(&log)?, 12)?);
        log.extend(&done);
        let proof = prf(&master, "server finished", &sha(&log)?, 12)?;

        // The last flight. Its encrypted part needs a number of its own each time it is sent again.
        for sent in 0..TRIES as u64 {
            talk.say(&[(HANDSHAKE, who.clone()), (CHANGE, vec![1])]);
            let _ = socket.send(&record(HANDSHAKE, 1, sent, &out.seal(HANDSHAKE, place(1, sent), &done)?));
            let good = talk.hear(|kind, at, body| {
                if kind != HANDSHAKE || at[..2] != [0, 1] {
                    return Ok(None);
                }
                let text = back.open(kind, at, body)?;
                Ok(messages(&text).first().filter(|m| m.0 == 20).map(|m| m.2[12..] == proof))
            })?;
            match good {
                Some(true) => return Ok(Line { socket, out, sent: sent + 1 }),
                Some(false) => return Err(Fault::Refused),
                None => {}
            }
        }
        // It heard us before, so it is the key that it does not like.
        Err(Fault::Refused)
    }
    pub fn send(&mut self, b: &[u8]) -> Outcome<()> {
        self.say(DATA, b)
    }
    fn say(&mut self, kind: u8, b: &[u8]) -> Outcome<()> {
        let sealed = self.out.seal(kind, place(1, self.sent), b)?;
        let packet = record(kind, 1, self.sent, &sealed);
        self.sent += 1;
        self.socket.send(&packet).map(|_| ()).map_err(|_| Fault::Silent)
    }
}
impl Drop for Line {
    fn drop(&mut self) {
        let _ = self.say(ALERT, &[1, 0]);
    }
}

const TRIES: u32 = 5;
const PATIENCE: Duration = Duration::from_millis(900);

/// Until the keys are there. Packets get lost, so what was not answered is said again.
struct Talk<'a> {
    socket: &'a UdpSocket,
    n: u64,
}
impl Talk<'_> {
    fn say(&mut self, flight: &[(u8, Vec<u8>)]) {
        for (kind, body) in flight {
            let _ = self.socket.send(&record(*kind, 0, self.n, body));
            self.n += 1;
        }
    }
    /// `None` if there was no answer in time.
    fn hear<T>(&self, mut f: impl FnMut(u8, [u8; 8], &[u8]) -> Outcome<Option<T>>) -> Outcome<Option<T>> {
        let until = Instant::now() + PATIENCE;
        let mut b = [0; 4096];
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || self.socket.set_read_timeout(Some(left)).is_err() {
                return Ok(None);
            }
            let Ok(n) = self.socket.recv(&mut b) else {
                // Windows tells at once that nobody listens there; asking again at once would not help.
                std::thread::sleep(until.saturating_duration_since(Instant::now()).min(Duration::from_millis(100)));
                continue;
            };
            for (kind, at, body) in records(&b[..n]) {
                // A fatal alert.
                if kind == ALERT && at[..2] == [0, 0] && body.first() == Some(&2) {
                    return Err(Fault::Refused);
                }
                if let Some(x) = f(kind, at, body)? {
                    return Ok(Some(x));
                }
            }
        }
    }
    fn until<T>(&mut self, flight: &[(u8, Vec<u8>)], mut f: impl FnMut(u8, [u8; 8], &[u8]) -> Outcome<Option<T>>) -> Outcome<T> {
        for _ in 0..TRIES {
            self.say(flight);
            if let Some(x) = self.hear(&mut f)? {
                return Ok(x);
            }
        }
        Err(Fault::Silent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
    }
    #[test]
    fn keys_are_made_as_everybody_does() {
        // The well-known example for P_SHA256.
        let out = prf(&hex("9bbe436ba940f017b17652849a71db35"), "test label", &hex("a0ba9f936cda311827a6f796ffd5198c"), 100).unwrap();
        assert_eq!(out[..32], hex("e3f229ba727be17b8d122620557cd453c2aab21d07c3d495329b52d4e61edb5a"));
        assert_eq!(out.len(), 100);
    }
    #[test]
    fn what_was_touched_does_not_open() {
        let c = Cipher::new(&[7; 16], &[1; 4]).unwrap();
        let mut b = c.seal(DATA, place(1, 5), b"colours").unwrap();
        assert_eq!(b.len(), 8 + 7 + TAG);
        assert_eq!(c.open(DATA, place(1, 5), &b).unwrap(), b"colours");
        assert!(c.open(ALERT, place(1, 5), &b).is_err());
        b[9] ^= 1;
        assert!(c.open(DATA, place(1, 5), &b).is_err() && c.open(DATA, place(1, 5), &b[..10]).is_err());
    }
    #[test]
    fn broken_packets_are_nothing() {
        let r = record(HANDSHAKE, 0, 3, &message(14, 2, &[]));
        assert_eq!(records(&r).len(), 1);
        assert_eq!(messages(records(&r)[0].2), [(14, 2, &r[13..])]);
        assert!(records(&r[..r.len() - 1]).is_empty() && messages(&[1, 0, 0, 9, 0, 0, 0, 0, 0, 0, 0, 9, 1]).is_empty() && greeting(&[0; 20]).is_none());
        // Nobody there.
        assert_eq!(Line::open(Ipv4Addr::LOCALHOST, 9, "a", &[1; 16]).err(), Some(Fault::Silent));
    }
    /// The one of Git for Windows, while that of MSYS does not even hear itself: `openssl s_server -dtls1_2 -accept 24433 -nocert -psk 000102030405060708090a0b0c0d0e0f -cipher PSK-AES128-GCM-SHA256`
    #[test]
    #[ignore]
    fn openssl_understands() {
        let psk = hex("000102030405060708090a0b0c0d0e0f");
        let mut l = Line::open(Ipv4Addr::LOCALHOST, 24433, "Client_identity", &psk).unwrap();
        (0..3).for_each(|n| l.send(format!("colour {n}\n").as_bytes()).unwrap());
    }
}
