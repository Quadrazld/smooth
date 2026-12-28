//! Reads gzip (RFC 1951 and 1952), for the one file that comes that way. Whatever is odd about it is `None`, and it never grows past `most`.

struct Bits<'a> {
    from: &'a [u8],
    held: u32,
    n: u32,
}
impl Bits<'_> {
    fn take(&mut self, n: u32) -> Option<u32> {
        while self.n < n {
            let (b, rest) = self.from.split_first()?;
            self.held |= (*b as u32) << self.n;
            (self.from, self.n) = (rest, self.n + 8);
        }
        let v = self.held & ((1 << n) - 1);
        (self.held, self.n) = (self.held >> n, self.n - n);
        Some(v)
    }
}

/// A Huffman code: how many symbols have each length, and the symbols in order.
struct Code {
    count: [u16; 16],
    symbols: Vec<u16>,
}
impl Code {
    fn new(lengths: &[u8]) -> Code {
        let mut count = [0; 16];
        lengths.iter().for_each(|l| count[*l as usize] += 1);
        count[0] = 0;
        let mut symbols: Vec<u16> = (0..lengths.len() as u16).filter(|s| lengths[*s as usize] > 0).collect();
        symbols.sort_by_key(|s| lengths[*s as usize]);
        Code { count, symbols }
    }
    fn read(&self, b: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut at) = (0i32, 0i32, 0i32);
        for n in &self.count[1..] {
            code |= b.take(1)? as i32;
            let n = *n as i32;
            if code - first < n {
                return self.symbols.get((at + code - first) as usize).copied();
            }
            at += n;
            first = (first + n) << 1;
            code <<= 1;
        }
        None
    }
}

/// Lengths and distances: the smallest of each kind, and how many more bits follow.
const LENGTH: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];
fn distance(s: u16) -> Option<(u32, u32)> {
    match s {
        0..=3 => Some((s as u32 + 1, 0)),
        4..=29 => {
            let more = s as u32 / 2 - 1;
            Some((((2 + (s as u32 & 1)) << more) + 1, more))
        }
        _ => None,
    }
}

pub(crate) fn inflate(from: &[u8], most: usize) -> Option<Vec<u8>> {
    let mut b = Bits { from, held: 0, n: 0 };
    let mut out: Vec<u8> = vec![];
    loop {
        let last = b.take(1)? == 1;
        let (lit, dist) = match b.take(2)? {
            0 => {
                (b.held, b.n) = (0, 0);
                let (size, not) = (b.take(16)?, b.take(16)?);
                if size != !not & 0xffff || out.len() + size as usize > most {
                    return None;
                }
                out.extend_from_slice(b.from.get(..size as usize)?);
                b.from = &b.from[size as usize..];
                if last {
                    return Some(out);
                }
                continue;
            }
            1 => {
                let l: Vec<u8> = (0..288)
                    .map(|i| {
                        if i < 144 {
                            8
                        } else if i < 256 {
                            9
                        } else if i < 280 {
                            7
                        } else {
                            8
                        }
                    })
                    .collect();
                (Code::new(&l), Code::new(&[5; 30]))
            }
            2 => {
                let (nl, nd, nc) = (b.take(5)? as usize + 257, b.take(5)? as usize + 1, b.take(4)? as usize + 4);
                let mut l = [0; 19];
                for i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].into_iter().take(nc) {
                    l[i] = b.take(3)? as u8;
                }
                let code = Code::new(&l);
                let mut l: Vec<u8> = vec![];
                while l.len() < nl + nd {
                    let (v, n) = match code.read(&mut b)? {
                        s @ 0..=15 => (s as u8, 1),
                        16 => (*l.last()?, 3 + b.take(2)?),
                        17 => (0, 3 + b.take(3)?),
                        _ => (0, 11 + b.take(7)?),
                    };
                    l.extend(std::iter::repeat_n(v, n as usize));
                }
                if l.len() > nl + nd {
                    return None;
                }
                (Code::new(&l[..nl]), Code::new(&l[nl..]))
            }
            _ => return None,
        };
        loop {
            match lit.read(&mut b)? {
                s @ 0..=255 => out.push(s as u8),
                256 => break,
                s => {
                    let (n, more) = *LENGTH.get(s as usize - 257)?;
                    let n = n as usize + b.take(more as u32)? as usize;
                    let (d, more) = distance(dist.read(&mut b)?)?;
                    let d = d as usize + b.take(more)? as usize;
                    let start = out.len().checked_sub(d)?;
                    if out.len() + n > most {
                        return None;
                    }
                    (start..start + n).for_each(|i| out.push(out[i]));
                }
            }
            if out.len() > most {
                return None;
            }
        }
        if last {
            return Some(out);
        }
    }
}

pub fn read(file: &[u8], most: usize) -> Option<Vec<u8>> {
    if file.len() < 18 || file[..3] != [0x1f, 0x8b, 8] {
        return None;
    }
    let flags = file[3];
    let mut rest = &file[10..];
    if flags & 4 != 0 {
        let n = u16::from_le_bytes([*rest.first()?, *rest.get(1)?]) as usize;
        rest = rest.get(2 + n..)?;
    }
    for name in [8, 16] {
        if flags & name != 0 {
            rest = &rest[rest.iter().position(|b| *b == 0)? + 1..];
        }
    }
    if flags & 2 != 0 {
        rest = rest.get(2..)?;
    }
    let out = inflate(rest, most)?;
    // The length stands at the end. The sum before it is left alone: what comes out has to make sense as JSON anyway.
    (out.len() as u32 == u32::from_le_bytes(file[file.len() - 4..].try_into().ok()?)).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bytes(hex: &str) -> Vec<u8> {
        (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap()).collect()
    }
    // Made with Python's `gzip`: stored, with the fixed code, and with a code of its own.
    const STORED: &str = "1f8b080000000000040a010700f8ff6d6572686162610df9df7607000000";
    const FIXED: &str = "1f8b080000000000020acb4954c8414100630d590211000000";
    const OWN: &str = "1f8b080000000000020a55d7cb7118470c45d1541442e30fd444e3146c25e61c1c98878b116e2f67a55b6a1287effcfae7afdffffdfbf7aff38cccf7214f5b7f1ffa54d4f7614f567e1ffec4c4f7114f887f1ff9b8d9f7518f857e1ffd68c9f7318fccf9f38f9e47ce26c8a37f12449ff1dad4cedcd4ea40ea71a4aa21d575533d6553adcfa6ea0c52a5916a85d448944e05527b1ca9624835ddd40cd9d4a8b3a9de83d4d348d542aae7a64ac6a6b6a3d418aaca50970daddc97781f793634a6112a8550cb0db5880dd5f20d9531848a6ea80942270e523b07a9d58dd45348d544aac7a67afaa65a1b528f225505a97e3635664ba71aa93dc55449a65a6c6ac63ec5fbc8b6a93e8a5411a4dad954f5d954c9ded4ae2d4d846a30d41da19586d06c45e81184ea41a8cd865af4866ad586ca244225f0dbef1b3a61f8312d456a8d30550e537536357c9fe27de4da54eb44ea09a4aa23d56d5353b7745a907a0e52711cdfd4bd8e6f6aee797c5363efe3791f3990baf7f14dddfb688fee7df447f63ec6b3e7319f41e8dec67edfb836b4701adf57dddbf813bac7f12774afe31bbad7511edbeba8ef153e1b2a7b1ddfd0bd8eefaf5421748fe3cf8f696c6aed697c53711adfd4bd8d6f6aec717c537dafe37bcf1a4ed98153aa704a1c4e25989a065373c0542b982a075399642a8a4cf9d02917386506a734e094149c1a3025506a0c4a7540a94a28950da5f25c4a299972275396604a1b4ce90153a260caa1d40494ea82523550aa044aa541a90832e545a86c089509a0520354e2802ae1d4349c9a03a75ae154399cca8453d1702a0ea172255466844a03504901aa8153127c7d30d501a6aac0540e984a21530aa7dce994655d7f50d1293d704a144e39989a0453dd60aa0f982a015369602a024e79412a1b4a6542a9d4289504a42a403503a8e600aa5640550ea832015534a08a03a95c219539a5d2a454d2946a0095c0a93138d501a7aae0540e9c4a81536180ca035059012a6d42a5875089122a87539370aa1b4ef58153a5702a1d4e45022a2f506503aa4c40951aa9922055e5d7ffa971a628678a70a640aa4c48150da9e2802ad7e41f2aa04a135449db35534895ca3553205507a4aa8254395c54c24565a0ca03545919670a1795705119a9724a3549a9bab9a80e179542aa744815699c295c54878b4ab9a80c5649c0aa225533d7a2926b5119a8aa300e15e550e1a2122e2a8555e6b04a13564973511d58a5a46adcaea1a2d750e1a63adc54c24d65b0ca035659c12a1d6e2ae1a6325aa51c2a720d956b539d6b5329a84a075591b0ca9b9bea7053a971a828870ab06a5835c34d25d7a6325a5541abb260550c379570539972aa08a70ab092e6a63ac04a61d538aceaa455d5d7aa3ad7aa52e554114e15606505ac74b8aa84abca8815ac9a82553d5c5572ad2a936baad0aa4860e5cd5575b8aa145aa9432b4968d5c08a9b4a855305545590aa2c5215736d2ae1a632586501abb48c53859b4a84eb1f7fff3ba8ea0455d55c55e75a554aaac2fd52d53855b8aa0e57957255d96515064081aa1eae2ae1aa32509561d754d16baa5cab4ab8aa1456a9c32a4958d5a40aa10aa8da8d4b45b95400d5ff91081efc7b140000";
    fn long() -> Vec<u8> {
        (0..400).map(|i| format!("{} satır {};", i * 7919 % 1000, i % 13)).collect::<String>().into_bytes()
    }
    #[test]
    fn reads_all_three_kinds() {
        assert_eq!(read(&bytes(STORED), 100).as_deref(), Some("merhaba".as_bytes()));
        assert_eq!(read(&bytes(FIXED), 100).as_deref(), Some("la la la la la la".as_bytes()));
        assert_eq!(read(&bytes(OWN), 100_000), Some(long()));
    }
    #[test]
    fn what_is_broken_or_too_long_is_nothing() {
        let all = bytes(OWN);
        assert_eq!(read(&all, long().len() - 1), None);
        for n in 0..all.len() {
            assert_eq!(read(&all[..n], 100_000), None);
            // Something else in one place must not hurt, whatever comes of it.
            let mut x = all.clone();
            x[n] ^= 0x55;
            let _ = read(&x, 100_000);
        }
        assert_eq!(read(b"", 10), None);
    }
}
