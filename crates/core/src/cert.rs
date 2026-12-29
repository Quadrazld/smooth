//! Certificates for one computer at home, as bytes. Two are made at a time: one that signs, whose key is thrown away at once, and the one
//! the computer shows. The first may only ever vouch for this computer, so a phone that trusts it trusts nothing else because of it.
use crate::date::Date;
use std::net::Ipv4Addr;

/// Phones take no certificate that is good for more than 825 days.
pub const DAYS: i64 = 800;

/// What a certificate says, apart from who has signed it.
pub struct Spec<'a> {
    pub serial: [u8; 16],
    pub issuer: &'a str,
    pub subject: &'a str,
    /// In seconds, as `now`.
    pub from: i64,
    pub to: i64,
    /// The public key on the curve P-256: x and y.
    pub point: [u8; 64],
    /// What the keys of this one and of who signs it are called.
    pub id: [u8; 20],
    pub by: [u8; 20],
    pub kind: Kind<'a>,
}
pub enum Kind<'a> {
    /// It signs for this name and this address, and for no others.
    Signs { name: Option<&'a str>, ip: Ipv4Addr },
    /// It is shown by the computer of that name and address.
    Serves { name: Option<&'a str>, ip: Ipv4Addr },
}

/// A tag, a length and what is in it.
fn der(tag: u8, inside: &[u8]) -> Vec<u8> {
    let n = inside.len();
    let mut out = vec![tag];
    match n {
        0..=127 => out.push(n as u8),
        128..=255 => out.extend([0x81, n as u8]),
        _ => out.extend([0x82, (n >> 8) as u8, n as u8]),
    }
    out.extend_from_slice(inside);
    out
}
fn seq(parts: &[Vec<u8>]) -> Vec<u8> {
    der(0x30, &parts.concat())
}
/// A whole number above 0, from its bytes.
fn int(b: &[u8]) -> Vec<u8> {
    let b = &b[b.iter().take_while(|b| **b == 0).count()..];
    let mut v = if b.first().is_none_or(|b| *b >= 0x80) { vec![0] } else { vec![] };
    v.extend_from_slice(b);
    der(2, &v)
}
const ECDSA_SHA256: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2];
const EC_KEY: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 2, 1];
const P256: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 3, 1, 7];
fn algorithm() -> Vec<u8> {
    seq(&[der(6, ECDSA_SHA256)])
}
fn named(cn: &str) -> Vec<u8> {
    seq(&[der(0x31, &seq(&[der(6, &[0x55, 4, 3]), der(0x0c, cn.as_bytes())]))])
}
/// Two digits for the year do until 2049.
fn time(t: i64) -> Vec<u8> {
    let (d, s) = (Date::of(t).key(), t.rem_euclid(86400));
    der(0x17, format!("{}{:02}{:02}{:02}Z", d[2..].replace('-', ""), s / 3600, s / 60 % 60, s % 60).as_bytes())
}
fn bits(b: &[u8]) -> Vec<u8> {
    der(3, &[&[0], b].concat())
}
fn point(p: &[u8; 64]) -> Vec<u8> {
    [&[4], &p[..]].concat()
}
/// `2.5.29.x`, which has to be understood by whoever reads it if it is `critical`.
fn ext(x: u8, critical: bool, inside: Vec<u8>) -> Vec<u8> {
    let mut parts = vec![der(6, &[0x55, 0x1d, x])];
    if critical {
        parts.push(der(1, &[0xff]));
    }
    parts.push(der(4, &inside));
    seq(&parts)
}
/// The part that gets signed.
pub fn body(s: &Spec) -> Vec<u8> {
    let own = ext(14, false, der(4, &s.id));
    let by = ext(35, false, seq(&[der(0x80, &s.by)]));
    let exts = match s.kind {
        Kind::Signs { name, ip } => {
            let only = |g: Vec<u8>| seq(&[g]);
            let mut may: Vec<Vec<u8>> = name.iter().map(|n| only(der(0x82, n.as_bytes()))).collect();
            may.push(only(der(0x87, &[ip.octets(), [255; 4]].concat())));
            vec![ext(19, true, seq(&[der(1, &[0xff]), int(&[0])])), ext(15, true, der(3, &[2, 4])), ext(30, true, seq(&[der(0xa0, &may.concat())])), own]
        }
        Kind::Serves { name, ip } => {
            let mut is: Vec<Vec<u8>> = name.iter().map(|n| der(0x82, n.as_bytes())).collect();
            is.push(der(0x87, &ip.octets()));
            vec![ext(19, true, seq(&[])), ext(15, true, der(3, &[7, 0x80])), ext(37, false, seq(&[der(6, &[0x2b, 6, 1, 5, 5, 7, 3, 1])])), ext(17, false, seq(&is)), own, by]
        }
    };
    let key = seq(&[seq(&[der(6, EC_KEY), der(6, P256)]), bits(&point(&s.point))]);
    let mut serial = s.serial;
    // Above 0, and with no byte to spare.
    serial[0] = serial[0] & 0x7f | 0x40;
    seq(&[der(0xa0, &int(&[2])), int(&serial), algorithm(), named(s.issuer), seq(&[time(s.from), time(s.to)]), named(s.subject), key, der(0xa3, &seq(&exts))])
}
/// The whole of it. `sign`: r and s.
pub fn signed(body: &[u8], sign: &[u8; 64]) -> Vec<u8> {
    seq(&[body.to_vec(), algorithm(), bits(&seq(&[int(&sign[..32]), int(&sign[32..])]))])
}
/// How this computer is called in the network, if phones can find it by that.
pub fn local(name: &str) -> Option<String> {
    let n = name.to_ascii_lowercase();
    let fine = (1..=63).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !n.starts_with('-') && !n.ends_with('-');
    fine.then(|| format!("{n}.local"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lengths_and_numbers() {
        assert_eq!((der(4, &[1, 2]), der(4, &[0; 200])[..3].to_vec(), der(4, &[0; 300])[..4].to_vec()), (vec![4, 2, 1, 2], vec![4, 0x81, 200], vec![4, 0x82, 1, 44]));
        assert_eq!([int(&[0]), int(&[0, 0, 5]), int(&[0x80])], [vec![2, 1, 0], vec![2, 1, 5], vec![2, 2, 0, 0x80]]);
        assert_eq!(time(1_798_517_400), [&[0x17, 13], &b"261229041000Z"[..]].concat());
    }
    #[test]
    fn names_of_computers() {
        assert_eq!(local("DESKTOP-1A").as_deref(), Some("desktop-1a.local"));
        for bad in ["", "-a", "a-", "a.b", "köy", "a b", &"a".repeat(64)] {
            assert_eq!(local(bad), None, "{bad}");
        }
    }
    #[test]
    fn the_signer_is_bound_to_one_computer() {
        let ip = Ipv4Addr::new(192, 168, 1, 20);
        let s = |kind| body(&Spec { serial: [0; 16], issuer: "a", subject: "b", from: 0, to: 1, point: [7; 64], id: [1; 20], by: [2; 20], kind });
        let has = |b: &[u8], x: &[u8]| b.windows(x.len()).any(|w| w == x);
        let signs = s(Kind::Signs { name: Some("pc.local"), ip });
        // Name constraints, critical, with the address and its full mask.
        assert!(has(&signs, &[0x55, 0x1d, 30, 1, 1, 0xff]) && has(&signs, &[192, 168, 1, 20, 255, 255, 255, 255]) && has(&signs, b"pc.local"));
        let serves = s(Kind::Serves { name: None, ip });
        assert!(!has(&serves, &[0x55, 0x1d, 30]) && has(&serves, &[0x87, 4, 192, 168, 1, 20]));
    }
}
