//! Asks qBittorrent and Steam on this computer how far their downloads are. Nothing leaves the computer.
use crate::Post;
use smooth_core::clients::*;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, SystemTime};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

static WATCH: AtomicU32 = AtomicU32::new(0);
pub fn stop() {
    WATCH.fetch_add(1, Relaxed);
}

/// What is under way or paused now, and what has just become complete.
pub fn watch(post: Post<Vec<Item>>) {
    let me = WATCH.fetch_add(1, Relaxed) + 1;
    crate::util::thread("clients", move || {
        let mut under_way: HashSet<(bool, String)> = HashSet::new();
        let mut manifests = HashMap::new();
        let mut told = false;
        while WATCH.load(Relaxed) == me {
            let mut all = qbit().unwrap_or_default();
            all.extend(steam(&mut manifests));
            // Of the complete ones only those seen on their way are news.
            all.retain(|i| !i.done || under_way.contains(&(i.source == Source::Steam, i.id.clone())));
            under_way = all.iter().filter(|i| !i.done).map(|i| (i.source == Source::Steam, i.id.clone())).collect();
            let busy = !all.is_empty();
            if busy || told {
                post(all);
            }
            told = busy;
            std::thread::sleep(Duration::from_secs(if busy { 1 } else { 4 }));
        }
    });
}

fn port() -> Option<u16> {
    let ini = PathBuf::from(std::env::var_os("APPDATA")?).join(r"qBittorrent\qBittorrent.ini");
    qbit_port(&std::fs::read_to_string(ini).ok()?)
}
/// One request to the web interface on this computer. Gives the status and the answer.
fn http(port: u16, request: &str, body: &str) -> Option<(u32, String)> {
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut c = TcpStream::connect_timeout(&at, Duration::from_millis(300)).ok()?;
    c.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    c.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
    let head = format!("{request} HTTP/1.0\r\nHost: localhost:{port}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}", body.len());
    c.write_all(head.as_bytes()).ok()?;
    let mut said = vec![];
    c.take(4 << 20).read_to_end(&mut said).ok()?;
    let said = String::from_utf8_lossy(&said);
    let (head, body) = said.split_once("\r\n\r\n")?;
    Some((head.split_whitespace().nth(1)?.parse().ok()?, body.to_owned()))
}
fn qbit() -> Option<Vec<Item>> {
    let (code, said) = http(port()?, "GET /api/v2/torrents/info", "")?;
    torrents(&said).filter(|_| code == 200).map(|all| all.into_iter().filter(|t| t.done || t.paused || t.speed > 0 || t.bytes < t.total).collect())
}
/// Stop a torrent, or let it go on.
pub fn pause(hash: String, pause: bool) {
    crate::util::thread("qbit", move || {
        let Some(port) = port() else { return };
        let body = format!("hashes={hash}");
        // Version 5 calls it stop and start, those before pause and resume.
        let (new, old) = if pause { ("stop", "pause") } else { ("start", "resume") };
        if http(port, &format!("POST /api/v2/torrents/{new}"), &body).is_some_and(|r| r.0 == 404) {
            http(port, &format!("POST /api/v2/torrents/{old}"), &body);
        }
    });
}

/// The games Steam is busy with. `seen` keeps what was read of files that have not changed since.
fn steam(seen: &mut HashMap<PathBuf, (SystemTime, Option<Item>)>) -> Vec<Item> {
    let key = r"Software\Valve\Steam";
    if crate::util::reg_u32(HKEY_CURRENT_USER, &format!(r"{key}\ActiveProcess"), "pid").unwrap_or(0) == 0 {
        return vec![];
    }
    let Some(root) = crate::util::reg_text(HKEY_CURRENT_USER, key, "SteamPath") else { return vec![] };
    let root = root.replace('/', r"\");
    let Ok(libraries) = std::fs::read_to_string(format!(r"{root}\steamapps\libraryfolders.vdf")) else { return vec![] };
    let mut out = vec![];
    for library in vdf(&libraries, "path") {
        let Ok(dir) = std::fs::read_dir(format!(r"{library}\steamapps")) else { continue };
        for e in dir.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            let Ok(changed) = e.metadata().and_then(|m| m.modified()) else { continue };
            let held = seen.entry(e.path()).or_insert((SystemTime::UNIX_EPOCH, None));
            if held.0 != changed {
                *held = (changed, std::fs::read_to_string(e.path()).ok().and_then(|t| game(&t, &library)));
            }
            out.extend(held.1.clone());
        }
    }
    if out.iter().any(|g| !g.done && !g.paused) {
        let speed = tail(&format!(r"{root}\logs\content_log.txt")).and_then(|t| steam_rate(&t)).unwrap_or(0);
        // Steam downloads one at a time.
        if let Some(g) = out.iter_mut().find(|g| !g.done && !g.paused) {
            g.speed = speed;
        }
    }
    out
}
/// The end of a file that may be long.
fn tail(path: &str) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let long = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(long.saturating_sub(8192))).ok()?;
    let mut b = vec![];
    f.read_to_end(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Looks at the Steam of this computer: `cargo test -p smooth-platform -- --ignored --nocapture games_here`.
    #[test]
    #[ignore]
    fn games_here() {
        println!("{:?} qbit {:?}", steam(&mut HashMap::new()), port());
    }
}
