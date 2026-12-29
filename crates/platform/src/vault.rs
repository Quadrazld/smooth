//! Keeping secrets. Windows encrypts them for this user of this computer; anywhere else they are noise.
use crate::util::data_dir;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }
}
fn taken(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        // SAFETY: Windows made it that long, and leaves it to us.
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
        v
    }
}
/// `purpose`: what it is for; it opens for nothing else.
pub fn lock(plain: &[u8], purpose: &str) -> Option<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptProtectData(&blob(plain), None, Some(&blob(purpose.as_bytes())), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()? };
    Some(taken(out))
}
pub fn unlock(kept: &[u8], purpose: &str) -> Option<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptUnprotectData(&blob(kept), None, Some(&blob(purpose.as_bytes())), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()? };
    Some(taken(out))
}

/// In front of everything sealed. Whatever comes without it is read as it is: it is from before.
const MARK: &[u8] = b"Smooth sealed 1\n";
const COPIED: &str = "Smooth: copied";

/// What was copied, for the disk. Not in a folder somebody chose: that may be on a stick, and another computer does not have the key.
pub fn seal(plain: Vec<u8>) -> Vec<u8> {
    let sealed = std::env::var_os("SMOOTH_HOME").is_none().then(|| lock(&plain, COPIED)).flatten();
    sealed.map_or(plain, |s| [MARK, &s].concat())
}
/// An error if it was sealed by another user, or on another computer.
pub fn unseal(b: Vec<u8>) -> Result<Vec<u8>> {
    match b.strip_prefix(MARK) {
        Some(s) => unlock(s, COPIED).ok_or(Error::from(ErrorKind::InvalidData)),
        None => Ok(b),
    }
}
pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
    unseal(std::fs::read(path)?)
}
/// Is this one of the pictures that were copied?
pub fn ours(path: &str) -> bool {
    Path::new(path).starts_with(data_dir().join("stash"))
}
/// Before another program gets to see a file. One of ours becomes an ordinary picture then, and stays one:
/// nobody knows how long the other program comes back to it.
pub fn lend(path: &str) {
    if ours(path) {
        open_up(Path::new(path));
    }
}
fn open_up(path: &Path) {
    if let Some(plain) = std::fs::read(path).ok().filter(|b| b.starts_with(MARK)).and_then(|b| unseal(b).ok()) {
        let _ = smooth_core::store::write_atomic(path, &plain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opens_only_for_what_it_was_locked_for() {
        let kept = lock(b"very secret", "a").unwrap();
        assert!(!kept.windows(6).any(|w| w == b"secret"));
        assert_eq!((unlock(&kept, "a").as_deref(), unlock(&kept, "b"), unlock(b"", "a")), (Some(&b"very secret"[..]), None, None));
    }
    #[test]
    fn only_what_is_sealed_is_opened() {
        let sealed = [MARK, &lock(b"a secret", COPIED).unwrap()].concat();
        assert_eq!(unseal(sealed.clone()).unwrap(), b"a secret");
        assert_eq!(unseal(b"[]".to_vec()).unwrap(), b"[]");
        assert!(unseal(sealed[..sealed.len() - 4].to_vec()).is_err());
        let file = std::env::temp_dir().join(format!("smooth-vault-{}", std::process::id()));
        std::fs::write(&file, &sealed).unwrap();
        assert_eq!(read(&file).unwrap(), b"a secret");
        open_up(&file);
        assert_eq!(std::fs::read(&file).unwrap(), b"a secret");
        let _ = std::fs::remove_file(file);
    }
}
