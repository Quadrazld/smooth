//! Looks up in the files of qBittorrent and Steam how far their downloads are. Only to stop a torrent is qBittorrent itself asked, and
//! only through a door that needs a key and is closed to every other computer.
use crate::Post;
use smooth_core::clients::*;
use smooth_core::looks::Looks;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime};
use windows::core::HSTRING;
use windows::Win32::Foundation::{GetLastError, NO_ERROR};
use windows::Win32::Storage::FileSystem::{GetCompressedFileSizeW, INVALID_FILE_SIZE};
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
        let mut games = Games::default();
        let mut torrents = HashMap::new();
        let mut told = false;
        while WATCH.load(Relaxed) == me {
            let mut all = qbit(&mut torrents);
            all.extend(steam(&mut games));
            // Of the complete ones only those seen on their way are news.
            all.retain(|i| !i.done || under_way.contains(&(i.source == Source::Steam, i.id.clone())));
            few(&mut all);
            under_way = all.iter().filter(|i| !i.done).map(|i| (i.source == Source::Steam, i.id.clone())).collect();
            // What is stopped or waits is not looked at every second: it only changes when somebody does something.
            let (busy, moves) = (!all.is_empty(), all.iter().any(|i| !i.done && !i.paused && !i.waits));
            if busy || told {
                post(all);
            }
            told = busy;
            std::thread::sleep(Duration::from_secs(if moves { 1 } else { 4 }));
        }
    });
}

/// What runs first, and of all the rest only so many: a list of hundreds says nothing.
fn few(all: &mut Vec<Item>) {
    const MOST: usize = 40;
    all.sort_by_key(|i| (i.done, i.waits, i.paused));
    all.truncate(MOST);
}

/// A torrent as it was read, and what was seen of it since.
struct Seen {
    changed: [Option<SystemTime>; 2],
    torrent: Option<Torrent>,
    bytes: u64,
    speed: f64,
    at: Instant,
    /// Something of it has come while we looked. Those that only wait are not told of.
    moves: bool,
}
/// So much of a file is really on the disk: what has not arrived yet takes no room.
fn arrived(path: &str) -> Option<u64> {
    let mut high = 0;
    let low = unsafe { GetCompressedFileSizeW(&HSTRING::from(path), Some(&mut high)) };
    if low == INVALID_FILE_SIZE && unsafe { GetLastError() } != NO_ERROR {
        return None;
    }
    Some((high as u64) << 32 | low as u64)
}
fn qbit(seen: &mut HashMap<String, Seen>) -> Vec<Item> {
    let dir = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(r"qBittorrent\BT_backup"));
    let files = dir.as_ref().filter(|_| crate::util::runs("qbittorrent.exe")).and_then(|d| std::fs::read_dir(d).ok());
    let (Some(dir), Some(files)) = (dir, files) else {
        seen.clear();
        return vec![];
    };
    let mut there = HashSet::new();
    let mut out = vec![];
    for e in files.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(id) = hash(&name) else { continue };
        there.insert(id.to_owned());
        let about = dir.join(format!("{id}.torrent"));
        let changed = [e.path(), about.clone()].map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
        let s = seen.entry(id.to_owned()).or_insert_with(|| Seen { changed: [None; 2], torrent: None, bytes: 0, speed: 0.0, at: Instant::now(), moves: false });
        let first = s.changed == [None; 2];
        if s.changed != changed {
            s.changed = changed;
            // One that is being written just now is read when it is done.
            let read = |p| crate::util::read_bytes(p, 32 << 20);
            s.torrent = read(e.path()).zip(read(about)).and_then(|(r, a)| torrent(&r, &a));
            if s.torrent.as_ref().is_some_and(|t| t.paused) {
                s.speed = 0.0;
            }
        }
        let Some(t) = &s.torrent else { continue };
        if !t.done {
            let long = |(f, long): &(String, u64)| {
                let at = format!(r"{}\{f}", t.folder);
                arrived(&at).or_else(|| arrived(&format!("{at}.!qB"))).unwrap_or(0).min(*long)
            };
            let bytes = t.files.iter().map(long).sum();
            let past = s.at.elapsed().as_secs_f64().max(0.1);
            let now = if first { 0.0 } else { u64::saturating_sub(bytes, s.bytes) as f64 / past };
            // It is written in lumps.
            s.speed += (now - s.speed) * 0.3;
            s.moves |= now > 0.0;
            (s.bytes, s.at) = (bytes, Instant::now());
        }
        if !s.moves {
            continue;
        }
        // Where the room is taken all at once, nobody can tell how much has arrived.
        let known = t.done || s.bytes < t.total;
        let speed = if t.done || s.speed < 1024.0 { 0 } else { s.speed as u64 };
        // A new one is down as paused until qBittorrent writes the file again, which may take an hour.
        let paused = t.paused && speed == 0;
        let bytes = if t.done { t.total } else { s.bytes };
        out.push(Item {
            source: Source::Qbit,
            id: id.to_owned(),
            name: t.name.clone(),
            bytes,
            total: if known { t.total } else { 0 },
            speed,
            paused,
            done: t.done,
            path: t.path.clone(),
            ..Default::default()
        });
    }
    seen.retain(|id, _| there.contains(id));
    if !out.is_empty() && door_here().is_some() {
        out.iter_mut().for_each(|i| i.stops = true);
    }
    out
}

fn door_here() -> Option<Door> {
    let ini = PathBuf::from(std::env::var_os("APPDATA")?).join(r"qBittorrent\qBittorrent.ini");
    door(&crate::util::read(ini)?)
}
/// Stop a torrent, or let it go on.
pub fn pause(id: String, pause: bool) {
    if hash(&format!("{id}.fastresume")).is_none() {
        return;
    }
    crate::util::thread("qbit", move || {
        if let Some(d) = door_here().filter(|_| crate::util::runs("qbittorrent.exe")) {
            tell(&d, if pause { "stop" } else { "start" }, &format!("hashes={id}"));
        }
    });
}
/// Gives the status qBittorrent answers with.
fn tell(d: &Door, what: &str, body: &str) -> Option<u32> {
    let wait = Duration::from_secs(2);
    let mut c = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, d.port)), wait).ok()?;
    c.set_read_timeout(Some(wait)).ok()?;
    c.set_write_timeout(Some(wait)).ok()?;
    let head = format!("POST /api/v2/torrents/{what} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nConnection: close\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}", d.port, d.key, body.len());
    c.write_all(head.as_bytes()).ok()?;
    let mut said = [0; 64];
    let n = c.read(&mut said).ok()?;
    String::from_utf8_lossy(&said[..n]).split_whitespace().nth(1)?.parse().ok()
}

/// What is known of Steam from one look to the next.
#[derive(Default)]
struct Games {
    /// What was read of files that have not changed since.
    manifests: HashMap<PathBuf, (SystemTime, Option<Item>)>,
    log: SteamLog,
    /// So much of the log has been read.
    read: u64,
    /// Each game once, as it was when the libraries were gone through last.
    games: Vec<Item>,
    looks: Looks<u64>,
    /// For the job that began then: what Steam had written to the disk, and how much was in place.
    written: Option<(i64, u64, u64)>,
}
/// Steam's number, if it runs. The number stays behind when it ends without a word, and so does what it was busy with.
fn steam_runs() -> Option<u32> {
    let pid = crate::util::reg_u32(HKEY_CURRENT_USER, r"Software\Valve\Steam\ActiveProcess", "pid").filter(|p| *p != 0)?;
    crate::util::process_path(pid).filter(|p| p.to_lowercase().ends_with(r"\steam.exe")).map(|_| pid)
}
/// The games Steam is busy with or has on its list.
fn steam(g: &mut Games) -> Vec<Item> {
    let root = crate::util::reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath");
    let (Some(pid), Some(root)) = (steam_runs(), root) else {
        *g = Games::default();
        return vec![];
    };
    let root = root.replace('/', r"\");
    g.listen(&format!(r"{root}\logs\content_log.txt"));
    // The folders of the libraries are only gone through when Steam has written down that something happened: they may be on disks that
    // sleep.
    if g.looks.due(Some(g.read)) {
        g.list(&root);
    }
    let mut out = g.games.clone();
    let now = crate::util::local_now();
    for i in out.iter_mut().filter(|i| !i.done) {
        match (&g.log.job, g.log.rest(&i.id)) {
            (Some(j), _) if j.app == i.id => {
                let written = written(pid);
                let was = *g.written.get_or_insert((j.began, written.unwrap_or(0), j.placed(now)));
                if was.0 != j.began {
                    g.written = None;
                }
                (i.paused, i.waits, i.bytes, i.total, i.speed, i.to_place) = (false, false, j.bytes(now), j.total(), j.speed(), j.to_place());
                // What it writes is what it puts in place.
                i.placed = written.filter(|_| was.0 == j.began && was.1 > 0).map_or(j.placed(now), |w| was.2 + w.saturating_sub(was.1)).min(i.to_place);
            }
            (_, Some(r)) => (i.paused, i.waits) = (r == Rest::Stopped, r == Rest::Waits),
            _ => {}
        }
    }
    // What only waits is of interest next to something else, not by itself.
    if out.iter().all(|i| i.done || i.waits) {
        out.retain(|i| i.done);
    }
    out
}
impl Games {
    fn list(&mut self, root: &str) {
        let Some(libraries) = crate::util::read(format!(r"{root}\steamapps\libraryfolders.vdf")) else { return };
        let mut out: Vec<Item> = vec![];
        let mut there = HashSet::new();
        for library in vdf(&libraries, "path").take(32) {
            let Ok(dir) = std::fs::read_dir(format!(r"{library}\steamapps")) else { continue };
            for e in dir.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                    continue;
                }
                let Ok(changed) = e.metadata().and_then(|m| m.modified()) else { continue };
                there.insert(e.path());
                let held = self.manifests.entry(e.path()).or_insert((SystemTime::UNIX_EPOCH, None));
                if held.0 != changed {
                    *held = (changed, crate::util::read(e.path()).and_then(|t| game(&t, &library)));
                }
                out.extend(held.1.clone());
            }
        }
        once_each(&mut out);
        // Games that were taken off.
        self.manifests.retain(|p, _| there.contains(p));
        self.games = out;
    }
    /// Read what has been added to the log. The first time only the end of it.
    fn listen(&mut self, path: &str) {
        const FIRST: u64 = 1 << 20;
        let Ok(mut f) = std::fs::File::open(path) else { return };
        let Ok(long) = f.metadata().map(|m| m.len()) else { return };
        // Steam begins a new one when it is full.
        if long < self.read {
            self.read = 0;
        }
        let from = self.read.max(long.saturating_sub(FIRST));
        if from == long || f.seek(SeekFrom::Start(from)).is_err() {
            return;
        }
        let mut b = vec![];
        if f.take(FIRST).read_to_end(&mut b).is_err() {
            return;
        }
        // The last line may still be on its way.
        let Some(end) = b.iter().rposition(|c| *c == b'\n') else { return };
        String::from_utf8_lossy(&b[..end]).lines().for_each(|l| self.log.hears(l));
        self.read = from + end as u64 + 1;
    }
}
/// A game can be down in two libraries at once, in one of them complete and in the other on its way. It is one game: the one on its way
/// counts.
fn once_each(all: &mut Vec<Item>) {
    all.sort_by_key(|i| i.done);
    let mut had = HashSet::new();
    all.retain(|i| had.insert(i.id.clone()));
}
/// How much a program has written so far.
fn written(pid: u32) -> Option<u64> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::*;
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut c = IO_COUNTERS::default();
        let r = GetProcessIoCounters(p, &mut c);
        let _ = CloseHandle(p);
        r.ok().map(|_| c.WriteTransferCount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Looks at the Steam of this computer: `cargo test -p smooth-platform -- --ignored --nocapture games_here`.
    #[test]
    #[ignore]
    fn games_here() {
        let mut seen = HashMap::new();
        println!("{:?} qbit {:?} {:?}", steam(&mut Games::default()), qbit(&mut seen), seen.values().map(|s| (&s.torrent, s.bytes)).collect::<Vec<_>>());
    }
    #[test]
    fn a_game_in_two_libraries_is_one() {
        let of = |id: &str, done| Item { id: id.into(), done, waits: !done, ..Default::default() };
        let mut all = vec![of("1", true), of("2", true), of("1", false), of("1", true)];
        once_each(&mut all);
        assert_eq!(all, [of("1", false), of("2", true)]);
    }
}
