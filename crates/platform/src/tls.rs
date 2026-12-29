//! An encrypted line to a phone, by what Windows has for that, and the certificate this computer shows on it.
use smooth_core::cert::{self, Kind, Spec};
use smooth_core::remote::Kept;
use std::ffi::c_void;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{SEC_E_INCOMPLETE_MESSAGE, SEC_E_OK, SEC_I_CONTINUE_NEEDED};
use windows::Win32::Security::Authentication::Identity::*;
use windows::Win32::Security::Credentials::SecHandle;
use windows::Win32::Security::Cryptography::*;

pub fn chance<const N: usize>() -> Option<[u8; N]> {
    let mut b = [0u8; N];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok().ok()? };
    Some(b)
}

/// The key that signs. It is only in memory, and gone with this.
struct Signer(BCRYPT_KEY_HANDLE);
impl Drop for Signer {
    fn drop(&mut self) {
        unsafe {
            let _ = BCryptDestroyKey(self.0);
        }
    }
}
/// What comes before the two numbers of a public key.
const BEFORE: usize = 8;
impl Signer {
    fn new() -> Option<Signer> {
        unsafe {
            let mut k = BCRYPT_KEY_HANDLE::default();
            BCryptGenerateKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, &mut k, 256, 0).ok().ok()?;
            let k = Signer(k);
            BCryptFinalizeKeyPair(k.0, 0).ok().ok()?;
            Some(k)
        }
    }
    fn point(&self) -> Option<[u8; 64]> {
        let (mut b, mut n) = ([0u8; BEFORE + 64], 0);
        unsafe { BCryptExportKey(self.0, None, BCRYPT_ECCPUBLIC_BLOB, Some(&mut b), &mut n, 0).ok().ok()? };
        (n as usize == b.len()).then(|| b[BEFORE..].try_into().ok())?
    }
    fn signed(&self, body: &[u8]) -> Option<Vec<u8>> {
        let (mut s, mut n) = ([0u8; 64], 0);
        unsafe { BCryptSignHash(self.0, None, &crate::door::sha256(body), Some(&mut s), &mut n, BCRYPT_FLAGS(0)).ok().ok()? };
        (n == 64).then(|| cert::signed(body, &s))
    }
}

struct Object(usize);
impl Drop for Object {
    fn drop(&mut self) {
        unsafe {
            let _ = NCryptFreeObject(NCRYPT_HANDLE(self.0));
        }
    }
}
/// Where Windows keeps the key of this computer: for this user, and it is never given away.
fn keeper() -> Option<(NCRYPT_PROV_HANDLE, Object)> {
    let mut p = NCRYPT_PROV_HANDLE::default();
    unsafe { NCryptOpenStorageProvider(&mut p, MS_KEY_STORAGE_PROVIDER, 0).ok()? };
    Some((p, Object(p.0)))
}
fn new_key(name: &str) -> Option<[u8; 64]> {
    let (p, _p) = keeper()?;
    unsafe {
        let mut k = NCRYPT_KEY_HANDLE::default();
        NCryptCreatePersistedKey(p, &mut k, NCRYPT_ECDSA_P256_ALGORITHM, &HSTRING::from(name), CERT_KEY_SPEC(0), NCRYPT_OVERWRITE_KEY_FLAG).ok()?;
        let _k = Object(k.0);
        NCryptFinalizeKey(k, NCRYPT_SILENT_FLAG).ok()?;
        let (mut b, mut n) = ([0u8; BEFORE + 64], 0);
        NCryptExportKey(k, None, BCRYPT_ECCPUBLIC_BLOB, None, Some(&mut b), &mut n, NCRYPT_SILENT_FLAG).ok()?;
        (n as usize == b.len()).then(|| b[BEFORE..].try_into().ok())?
    }
}
pub fn drop_key(name: &str) {
    let Some((p, _p)) = keeper() else { return };
    unsafe {
        let mut k = NCRYPT_KEY_HANDLE::default();
        // Deleting frees the handle as well.
        if NCryptOpenKey(p, &mut k, &HSTRING::from(name), CERT_KEY_SPEC(0), NCRYPT_SILENT_FLAG).is_ok() && NCryptDeleteKey(k, NCRYPT_SILENT_FLAG.0).is_err() {
            let _ = NCryptFreeObject(NCRYPT_HANDLE(k.0));
        }
    }
}
/// Two new certificates for this computer. Whatever had the key of that name before is not worth anything any more.
pub fn make(key: &str, name: Option<String>, ip: Ipv4Addr, now: i64) -> Option<Kept> {
    const SIGNER: &str = "Smooth kumanda";
    let signer = Signer::new()?;
    let (top, own) = (signer.point()?, new_key(key)?);
    let id = |p: &[u8; 64]| crate::door::sha256(p)[..20].try_into().unwrap_or([0; 20]);
    // Clocks are not always right.
    let (from, until) = (now - 86400, now + cert::DAYS * 86400);
    let n = name.as_deref();
    let first = Spec { serial: chance()?, issuer: SIGNER, subject: SIGNER, from, to: until, point: top, id: id(&top), by: id(&top), kind: Kind::Signs { name: n, ip } };
    let second = Spec { serial: chance()?, issuer: SIGNER, subject: "Smooth", from, to: until, point: own, id: id(&own), by: id(&top), kind: Kind::Serves { name: n, ip } };
    let (a, b) = (signer.signed(&cert::body(&first))?, signer.signed(&cert::body(&second))?);
    Some(Kept { signer: a, own: b, name, ip, until, phone: None })
}

/// What this computer shows to whoever calls.
pub struct Card(SecHandle);
// SAFETY: Windows lets every thread use its handles for this.
unsafe impl Send for Card {}
unsafe impl Sync for Card {}
impl Drop for Card {
    fn drop(&mut self) {
        unsafe {
            let _ = FreeCredentialsHandle(&self.0);
        }
    }
}
impl Card {
    pub fn new(der: &[u8], key: &str) -> Option<Card> {
        let (mut key, mut by): (Vec<u16>, Vec<u16>) = (key.encode_utf16().chain([0]).collect(), unsafe { MS_KEY_STORAGE_PROVIDER.as_wide() }.iter().copied().chain([0]).collect());
        unsafe {
            let c = CertCreateCertificateContext(X509_ASN_ENCODING, der);
            if c.is_null() {
                return None;
            }
            let info = CRYPT_KEY_PROV_INFO { pwszContainerName: PWSTR(key.as_mut_ptr()), pwszProvName: PWSTR(by.as_mut_ptr()), ..Default::default() };
            let mut all = [c];
            // TLS 1.2, and only with what is still held to be strong.
            let want = SCHANNEL_CRED {
                dwVersion: SCHANNEL_CRED_VERSION,
                cCreds: 1,
                paCred: all.as_mut_ptr(),
                grbitEnabledProtocols: SP_PROT_TLS1_2_SERVER,
                dwFlags: SCH_USE_STRONG_CRYPTO | SCH_CRED_NO_SYSTEM_MAPPER,
                ..Default::default()
            };
            let mut h = SecHandle::default();
            let done = CertSetCertificateContextProperty(c, CERT_KEY_PROV_INFO_PROP_ID, 0, Some(&info as *const _ as *const c_void))
                .and_then(|_| AcquireCredentialsHandleW(PCWSTR::null(), UNISP_NAME_W, SECPKG_CRED_INBOUND, None, Some(&want as *const _ as *const c_void), None, None, &mut h, None));
            let _ = CertFreeCertificateContext(Some(c));
            done.ok().map(|_| Card(h))
        }
    }
}

fn buffer(kind: u32, b: &mut [u8]) -> SecBuffer {
    SecBuffer { cbBuffer: b.len() as u32, BufferType: kind, pvBuffer: b.as_mut_ptr() as _ }
}
fn list(b: &mut [SecBuffer]) -> SecBufferDesc {
    SecBufferDesc { ulVersion: SECBUFFER_VERSION, cBuffers: b.len() as u32, pBuffers: b.as_mut_ptr() }
}
/// No message is longer than 16 KB and a little; a greeting is shorter.
const LONGEST: usize = 40 << 10;

/// One caller. Whoever holds it talks and listens in turn.
pub struct Talk {
    s: TcpStream,
    h: SecHandle,
    /// Came in and is not read yet.
    raw: Vec<u8>,
    sizes: SecPkgContext_StreamSizes,
}
impl Drop for Talk {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteSecurityContext(&self.h);
        }
    }
}
fn more(s: &mut TcpStream, raw: &mut Vec<u8>, until: Instant) -> Option<()> {
    if raw.len() > LONGEST {
        return None;
    }
    // The time left, not a new one for each piece: a letter now and then would keep us for ever.
    let left = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?;
    s.set_read_timeout(Some(left)).ok()?;
    let mut b = [0u8; 8192];
    let n = s.read(&mut b).ok().filter(|n| *n > 0)?;
    raw.extend_from_slice(&b[..n]);
    Some(())
}
impl Talk {
    pub fn answer(card: &Card, mut s: TcpStream, until: Instant) -> Option<Talk> {
        let _ = s.set_nodelay(true);
        s.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
        // Dropped on every way out, once there is one.
        let mut talk: Option<Talk> = None;
        let mut raw = vec![];
        loop {
            more(&mut s, &mut raw, until)?;
            loop {
                let mut inn = [buffer(SECBUFFER_TOKEN, &mut raw), SecBuffer::default()];
                let mut out = [SecBuffer { BufferType: SECBUFFER_TOKEN, ..Default::default() }];
                let (inn_all, mut out_all) = (list(&mut inn), list(&mut out));
                let want = ASC_REQ_ALLOCATE_MEMORY | ASC_REQ_STREAM | ASC_REQ_CONFIDENTIALITY | ASC_REQ_REPLAY_DETECT | ASC_REQ_SEQUENCE_DETECT | ASC_REQ_EXTENDED_ERROR;
                let (mut h, mut got) = (talk.as_ref().map(|t| t.h).unwrap_or_default(), 0);
                let old = h;
                // SAFETY: the buffers outlive the call, and what Windows allocates is given back below.
                let e = unsafe { AcceptSecurityContext(Some(&card.0), talk.as_ref().map(|_| &old as *const _), Some(&inn_all), want, 0, Some(&mut h), Some(&mut out_all), &mut got, None) };
                if e == SEC_E_INCOMPLETE_MESSAGE {
                    break;
                }
                let reply = out[0];
                let sent = if reply.pvBuffer.is_null() {
                    true
                } else {
                    unsafe {
                        let ok = s.write_all(std::slice::from_raw_parts(reply.pvBuffer as *const u8, reply.cbBuffer as usize)).is_ok();
                        let _ = FreeContextBuffer(reply.pvBuffer);
                        ok
                    }
                };
                if e != SEC_E_OK && e != SEC_I_CONTINUE_NEEDED {
                    return None;
                }
                if talk.is_none() {
                    talk = Some(Talk { s: s.try_clone().ok()?, h, raw: vec![], sizes: Default::default() });
                }
                if !sent {
                    return None;
                }
                // What belongs to the next message.
                let rest = if inn[1].BufferType == SECBUFFER_EXTRA { inn[1].cbBuffer as usize } else { 0 };
                raw.drain(..raw.len() - rest.min(raw.len()));
                if e == SEC_E_OK {
                    let mut t = talk.take()?;
                    t.raw = raw;
                    unsafe { QueryContextAttributesW(&t.h, SECPKG_ATTR_STREAM_SIZES, &mut t.sizes as *mut _ as *mut c_void).ok()? };
                    return Some(t);
                }
                if raw.is_empty() {
                    break;
                }
            }
        }
    }
    /// The next piece, once it is here. `None`: there will be no more, or not in time.
    pub fn hear(&mut self, until: Instant) -> Option<Vec<u8>> {
        loop {
            if !self.raw.is_empty() {
                let mut b = [buffer(SECBUFFER_DATA, &mut self.raw), SecBuffer::default(), SecBuffer::default(), SecBuffer::default()];
                let all = list(&mut b);
                let e = unsafe { DecryptMessage(&self.h, &all, 0, None) };
                if e == SEC_E_OK {
                    // SAFETY: Windows points into `raw`, which has not been touched since.
                    let copy =
                        |kind| b.iter().find(|x| x.BufferType == kind && !x.pvBuffer.is_null()).map(|x| unsafe { std::slice::from_raw_parts(x.pvBuffer as *const u8, x.cbBuffer as usize).to_vec() });
                    let (said, rest) = (copy(SECBUFFER_DATA).unwrap_or_default(), b.iter().find(|x| x.BufferType == SECBUFFER_EXTRA).map_or(0, |x| x.cbBuffer as usize));
                    self.raw.drain(..self.raw.len() - rest.min(self.raw.len()));
                    if !said.is_empty() {
                        return Some(said);
                    }
                    continue;
                }
                // It says goodbye, wants to begin anew, or somebody has touched it.
                if e != SEC_E_INCOMPLETE_MESSAGE {
                    return None;
                }
            }
            more(&mut self.s, &mut self.raw, until)?;
        }
    }
    pub fn say(&mut self, what: &[u8]) -> Option<()> {
        let (head, tail, most) = (self.sizes.cbHeader as usize, self.sizes.cbTrailer as usize, self.sizes.cbMaximumMessage.max(1) as usize);
        for piece in what.chunks(most) {
            let mut b = vec![0u8; head + piece.len() + tail];
            b[head..head + piece.len()].copy_from_slice(piece);
            let (h, rest) = b.split_at_mut(head);
            let (d, t) = rest.split_at_mut(piece.len());
            let mut parts = [buffer(SECBUFFER_STREAM_HEADER, h), buffer(SECBUFFER_DATA, d), buffer(SECBUFFER_STREAM_TRAILER, t), SecBuffer::default()];
            let all = list(&mut parts);
            if unsafe { EncryptMessage(&self.h, 0, &all, 0) } != SEC_E_OK {
                return None;
            }
            let long: usize = parts[..3].iter().map(|p| p.cbBuffer as usize).sum();
            self.s.write_all(b.get(..long)?).ok()?;
        }
        Some(())
    }
}
