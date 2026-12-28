//! Keeping secrets. Windows encrypts them for this user of this computer; anywhere else they are noise.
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opens_only_for_what_it_was_locked_for() {
        let kept = lock(b"very secret", "a").unwrap();
        assert!(!kept.windows(6).any(|w| w == b"secret"));
        assert_eq!((unlock(&kept, "a").as_deref(), unlock(&kept, "b"), unlock(b"", "a")), (Some(&b"very secret"[..]), None, None));
    }
}
