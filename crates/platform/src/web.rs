//! Fetching documents, and new versions of the program.
use smooth_core::traffic::{host, Log, Why};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

const LIMIT: usize = 8 << 20;

// SAFETY: WinHTTP lets any thread use the handle of a session.
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}
/// Many small things from the same few hosts go over one connection: to open a new one for each takes longer than the thing itself.
fn shared() -> Result<*mut c_void> {
    static ONE: std::sync::OnceLock<Handle> = std::sync::OnceLock::new();
    if let Some(h) = ONE.get() {
        return Ok(h.0);
    }
    let new = session()?;
    Ok(ONE.get_or_init(|| new).0)
}
fn session() -> Result<Handle> {
    unsafe {
        let agent = HSTRING::from(concat!("Smooth/", env!("CARGO_PKG_VERSION")));
        let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 10000)?;
        Ok(s)
    }
}

/// All that was asked for since the start. It is only for the settings and never written down.
static LOG: Mutex<Log> = Mutex::new(BTreeMap::new());
pub fn log() -> Log {
    LOG.lock().map(|l| l.clone()).unwrap_or_default()
}
fn sent(why: Why, host: &str) {
    if let Ok(mut l) = LOG.lock() {
        l.entry(why).or_default().sent(host, crate::util::now());
    }
}
fn heard(why: Why, host: &str) {
    if let Ok(mut l) = LOG.lock() {
        l.entry(why).or_default().heard(host);
    }
}
/// The host that has answered in the end, which another one may have named.
unsafe fn answered_by(r: &Handle) -> String {
    let mut b = [0u16; 2048];
    let mut n = size_of_val(&b) as u32;
    let got = WinHttpQueryOption(r.0, WINHTTP_OPTION_URL, Some(b.as_mut_ptr() as _), &mut n).is_ok();
    let url = String::from_utf16_lossy(&b[..if got { (n as usize / 2).min(b.len()) } else { 0 }]);
    host(url.trim_end_matches('\0')).to_owned()
}

pub fn get(why: Why, url: &str) -> Result<String> {
    fetch(why, url, LIMIT, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// The server has answered that there is no such thing.
pub fn missing(e: &Error) -> bool {
    e.code() == status(404)
}
fn status(code: u32) -> HRESULT {
    HRESULT(0x8019_0000u32 as i32 | code as i32)
}

/// Not more than about `limit` bytes. `why` is shown in the settings. `so_far` hears how many there are.
pub fn fetch(why: Why, url: &str, limit: usize, mut so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    unsafe {
        let wide: Vec<u16> = url.encode_utf16().collect();
        // A length of 0 tells WinHTTP to look for a terminating NUL, which wide does not have.
        if wide.is_empty() {
            return Err(E_INVALIDARG.into());
        }
        let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
        WinHttpCrackUrl(&wide, 0, &mut u)?;
        // Nothing the shell fetches has a reason to travel unencrypted.
        if u.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
            return Err(E_INVALIDARG.into());
        }
        let host = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize));
        // SAFETY: the host pointer lies inside wide, which outlives this block.
        let after = u.lpszHostName.0.offset_from(wide.as_ptr()) as usize + u.dwHostNameLength as usize;
        let path = HSTRING::from_wide(&request_path(&wide[after..]));
        let own = if matches!(why, Why::Covers | Why::Songs) { None } else { Some(session()?) };
        let s = own.as_ref().map_or_else(shared, |h| Ok(h.0))?;
        // No compression: with it, reading fails on some machines, and the documents are small.
        let c = Handle::new(WinHttpConnect(s, &host, u.nPort, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &path, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        if matches!(why, Why::Covers | Why::Lists) {
            // Their hosts are fixed, so nobody sends us on to another, and nobody recognises us by a cookie.
            let off = (WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES).to_ne_bytes();
            WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off))?;
        }
        sent(why, &host.to_string_lossy());
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        heard(why, &answered_by(&r));
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if code != 200 {
            return Err(Error::new(status(code), format!("HTTP {code}")));
        }
        let mut out = vec![];
        let mut b = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 || out.len() > limit {
                break;
            }
            out.extend_from_slice(&b[..n as usize]);
            so_far(out.len());
        }
        Ok(out)
    }
}

/// Discord's answer to "may I", to be turned into what lets us in. Gives the status and what was said, which is secret: it never
/// goes into an error.
pub fn discord_tokens(form: &str) -> Result<(u32, String)> {
    post(Why::Discord, "discord.com", "/api/oauth2/token", "application/x-www-form-urlencoded", form, 64 << 10).map(|(code, b)| (code, String::from_utf8_lossy(&b).into_owned()))
}
/// Songs for these words. See `core/find.rs`.
pub fn songs(words: &str) -> Option<Vec<smooth_core::aeri::Next>> {
    use smooth_core::find;
    let (code, said) = post(Why::Songs, find::HOST, find::PATH, "application/json\r\nAccept-Encoding: gzip", &find::body(words), find::LONGEST).ok()?;
    let plain = smooth_core::gzip::read(&said, find::LONGEST).unwrap_or(said);
    find::read(&plain).filter(|_| code == 200)
}
/// The few things that are sent rather than fetched. Each address is written in the program and cannot be chosen, nor changed by the
/// server, and nobody recognises us by a cookie.
fn post(why: Why, host: &'static str, path: &'static str, kind: &str, body: &str, limit: usize) -> Result<(u32, Vec<u8>)> {
    unsafe {
        let own = if matches!(why, Why::Covers | Why::Songs) { None } else { Some(session()?) };
        let s = own.as_ref().map_or_else(shared, |h| Ok(h.0))?;
        let c = Handle::new(WinHttpConnect(s, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("POST"), &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        let never = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
        WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&never.to_ne_bytes()))?;
        let head: Vec<u16> = format!("Content-Type: {kind}\r\n").encode_utf16().collect();
        let n = body.len() as u32;
        sent(why, host);
        WinHttpSendRequest(r.0, Some(&head), Some(body.as_ptr() as _), n, n, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        heard(why, host);
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        let mut out = vec![];
        let mut b = [0u8; 4096];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 {
                return Ok((code, out));
            }
            out.extend_from_slice(&b[..n as usize]);
            if out.len() > limit {
                return Err(E_INVALIDARG.into());
            }
        }
    }
}

/// What follows the host in a URL, as the path of a request: `:port` is dropped, a missing path
/// becomes `/` (also before a query), and the `#fragment` is never sent.
fn request_path(rest: &[u16]) -> Vec<u16> {
    let rest = rest.strip_prefix(&[b':' as u16]).map_or(rest, |r| {
        let n = r.iter().take_while(|c| (b'0' as u16..=b'9' as u16).contains(c)).count();
        &r[n..]
    });
    let rest = &rest[..rest.iter().position(|c| *c == b'#' as u16).unwrap_or(rest.len())];
    let mut out = vec![];
    if rest.first() != Some(&(b'/' as u16)) {
        out.push(b'/' as u16);
    }
    out.extend_from_slice(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn path(s: &str) -> String {
        String::from_utf16(&request_path(&s.encode_utf16().collect::<Vec<_>>())).unwrap()
    }
    #[test]
    fn a_missing_path_is_the_root() {
        assert_eq!(path(""), "/");
        assert_eq!(path("?ics=1"), "/?ics=1");
        assert_eq!(path(":8443"), "/");
        assert_eq!(path(":8443?x=1#f"), "/?x=1");
    }
    #[test]
    fn paths_stay_and_fragments_go() {
        assert_eq!(path("/a/b?x=1#frag"), "/a/b?x=1");
        assert_eq!(path(":443/cal.ics#top"), "/cal.ics");
    }
    #[test]
    fn only_https_is_fetched() {
        assert!(fetch(Why::Weather, "http://example.com/a", 10, |_| {}).is_err());
        assert!(fetch(Why::Weather, "", 10, |_| {}).is_err());
        assert!(log().is_empty(), "nothing was sent");
    }
    /// Goes online: `cargo test -p smooth-platform -- --ignored discord_says_no`.
    #[test]
    #[ignore]
    fn discord_says_no_to_nonsense() {
        let (code, said) = discord_tokens("grant_type=refresh_token&refresh_token=nonsense&client_id=100000000000000000").unwrap();
        println!("{code} {said}");
        assert!((400..500).contains(&code) && said.contains("error"));
    }
}
