//! Locking with a password. Windows does the arithmetic: PBKDF2 with SHA-256 makes the key, AES-256 (GCM) locks, and notices when something was changed.
use windows::Win32::Security::Cryptography::*;

/// So often is the password stirred. It takes a moment here, and for ever to whoever tries them all.
const ROUNDS: u32 = 600_000;

/// What a password became. It is wiped when it is no longer needed.
pub struct Key {
    key: [u8; 32],
    pub salt: [u8; 16],
    pub rounds: u32,
}
impl Drop for Key {
    fn drop(&mut self) {
        for b in &mut self.key {
            // SAFETY: it is ours. An ordinary write to what nobody reads again could be left out.
            unsafe { std::ptr::write_volatile(b, 0) }
        }
    }
}
fn random<const N: usize>() -> Option<[u8; N]> {
    let mut b = [0; N];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok().ok()? };
    Some(b)
}
struct Made(BCRYPT_KEY_HANDLE);
impl Drop for Made {
    fn drop(&mut self) {
        unsafe {
            let _ = BCryptDestroyKey(self.0);
        }
    }
}
fn about(nonce: &mut [u8; 12], tag: &mut [u8; 16]) -> BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
    BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
        cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
        dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
        pbNonce: nonce.as_mut_ptr(),
        cbNonce: nonce.len() as u32,
        pbTag: tag.as_mut_ptr(),
        cbTag: tag.len() as u32,
        ..Default::default()
    }
}
impl Key {
    /// Takes a few tenths of a second.
    pub fn new(password: &str) -> Option<Key> {
        Key::again(password, random()?, ROUNDS)
    }
    /// The one something was locked with.
    pub fn again(password: &str, salt: [u8; 16], rounds: u32) -> Option<Key> {
        let mut k = Key { key: [0; 32], salt, rounds };
        unsafe { BCryptDeriveKeyPBKDF2(BCRYPT_HMAC_SHA256_ALG_HANDLE, Some(password.as_bytes()), Some(&salt), rounds as u64, &mut k.key, 0).ok().ok()? };
        Some(k)
    }
    /// One that is known already.
    pub fn of(key: [u8; 32]) -> Key {
        Key { key, salt: [0; 16], rounds: 0 }
    }
    /// One that comes from nothing.
    pub fn random() -> Option<Key> {
        Some(Key { key: random()?, salt: [0; 16], rounds: 0 })
    }
    /// This key, locked in with another one.
    pub fn within(&self, other: &Key) -> Option<([u8; 12], Vec<u8>)> {
        other.lock(&self.key)
    }
    /// And taken out again.
    pub fn from_within(other: &Key, nonce: &[u8], kept: &[u8]) -> Option<Key> {
        Some(Key { key: other.unlock(nonce, kept)?.try_into().ok()?, salt: [0; 16], rounds: 0 })
    }
    fn made(&self) -> Option<Made> {
        let mut h = BCRYPT_KEY_HANDLE::default();
        unsafe { BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut h, None, &self.key, 0).ok().ok()? };
        Some(Made(h))
    }
    /// The number that was used once, and the rest with the seal at its end.
    pub fn lock(&self, plain: &[u8]) -> Option<([u8; 12], Vec<u8>)> {
        let (mut nonce, mut tag, mut n) = (random::<12>()?, [0; 16], 0);
        let mut out = vec![0; plain.len()];
        let info = about(&mut nonce, &mut tag);
        unsafe { BCryptEncrypt(self.made()?.0, Some(plain), Some(&info as *const _ as _), None, Some(&mut out), &mut n, BCRYPT_FLAGS(0)).ok().ok()? };
        out.truncate(n as usize);
        out.extend_from_slice(&tag);
        Some((nonce, out))
    }
    /// Nothing if the password was another, or if a single bit has changed.
    pub fn unlock(&self, nonce: &[u8], kept: &[u8]) -> Option<Vec<u8>> {
        let mut nonce: [u8; 12] = nonce.try_into().ok()?;
        let (data, tag) = kept.split_last_chunk::<16>()?;
        let (mut tag, mut n) = (*tag, 0);
        let mut out = vec![0; data.len()];
        let info = about(&mut nonce, &mut tag);
        unsafe { BCryptDecrypt(self.made()?.0, Some(data), Some(&info as *const _ as _), None, Some(&mut out), &mut n, BCRYPT_FLAGS(0)).ok().ok()? };
        out.truncate(n as usize);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(b: &[u8]) -> String {
        b.iter().map(|b| format!("{b:02x}")).collect()
    }
    #[test]
    fn opens_only_with_the_same_password() {
        let k = Key::again("şifre", [7; 16], 1000).unwrap();
        let (nonce, kept) = k.lock("Sevgili günlük".as_bytes()).unwrap();
        assert!(!kept.windows(7).any(|w| w == b"Sevgili"));
        let open = |k: &Key, kept: &[u8]| k.unlock(&nonce, kept);
        assert_eq!(open(&Key::again("şifre", [7; 16], 1000).unwrap(), &kept).as_deref(), Some("Sevgili günlük".as_bytes()));
        assert_eq!(open(&Key::again("Şifre", [7; 16], 1000).unwrap(), &kept), None);
        assert_eq!(open(&Key::again("şifre", [8; 16], 1000).unwrap(), &kept), None);
        let mut other = kept.clone();
        other[0] ^= 1;
        assert_eq!((open(&k, &other), open(&k, &kept[..10]), k.unlock(&[1], &kept)), (None, None, None));
        // The same twice does not look the same.
        assert_ne!(k.lock(b"a").unwrap(), k.lock(b"a").unwrap());
        assert_eq!(k.lock(b"").and_then(|(n, d)| k.unlock(&n, &d)), Some(vec![]));
    }
    #[test]
    fn a_key_in_a_key() {
        let (k, outer) = (Key::random().unwrap(), Key::again("123456", [1; 16], 10).unwrap());
        let (nonce, kept) = k.within(&outer).unwrap();
        let (n, data) = k.lock(b"text").unwrap();
        assert_eq!(Key::from_within(&outer, &nonce, &kept).unwrap().unlock(&n, &data).as_deref(), Some(&b"text"[..]));
        assert!(Key::from_within(&Key::again("123457", [1; 16], 10).unwrap(), &nonce, &kept).is_none());
    }
    #[test]
    fn makes_the_keys_others_make() {
        // A well-known example for PBKDF2 with HMAC-SHA-256: “password”, “salt”, 4096 rounds.
        let mut out = [0u8; 32];
        unsafe { BCryptDeriveKeyPBKDF2(BCRYPT_HMAC_SHA256_ALG_HANDLE, Some(b"password"), Some(b"salt"), 4096, &mut out, 0).ok().unwrap() };
        assert_eq!(hex(&out), "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a");
    }
}
