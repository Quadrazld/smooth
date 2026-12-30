//! What download programs say about their downloads: the files that qBittorrent and Steam keep about them. They are only read.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Source {
    /// The folder for downloads, which every browser writes to.
    #[default]
    Folder,
    Qbit,
    Steam,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub source: Source,
    /// The hash of a torrent, the number of a game.
    pub id: String,
    pub name: String,
    pub bytes: u64,
    /// 0 if nobody knows.
    pub total: u64,
    pub speed: u64,
    pub paused: bool,
    /// Its turn has not come yet.
    pub waits: bool,
    pub done: bool,
    /// How much of a game has been put in place, and of how much. 0 where that is not a thing of its own.
    pub placed: u64,
    pub to_place: u64,
    /// Whether it can be stopped from here.
    pub stops: bool,
    /// The file or folder it is in.
    pub path: String,
}

/// A value of a `.torrent` or `.fastresume` file.
enum Ben<'a> {
    Int(i64),
    Text(&'a [u8]),
    List(Vec<Ben<'a>>),
    Dict(Vec<(&'a [u8], Ben<'a>)>),
}
impl<'a> Ben<'a> {
    /// These files come from strangers: nothing in them is trusted to be whole, or not to be nested without end.
    fn read(b: &'a [u8]) -> Option<Ben<'a>> {
        Self::next(&mut &b[..], 16)
    }
    fn text(b: &mut &'a [u8]) -> Option<&'a [u8]> {
        let n = b.iter().take(12).position(|c| *c == b':')?;
        let long: usize = std::str::from_utf8(&b[..n]).ok()?.parse().ok()?;
        let (text, rest) = b[n + 1..].split_at_checked(long)?;
        *b = rest;
        Some(text)
    }
    fn next(b: &mut &'a [u8], deep: usize) -> Option<Ben<'a>> {
        let deep = deep.checked_sub(1)?;
        let first = *b.first()?;
        if first.is_ascii_digit() {
            return Self::text(b).map(Ben::Text);
        }
        *b = &b[1..];
        match first {
            b'i' => {
                let n = b.iter().take(24).position(|c| *c == b'e')?;
                let v = std::str::from_utf8(&b[..n]).ok()?.parse().ok()?;
                *b = &b[n + 1..];
                Some(Ben::Int(v))
            }
            b'l' => {
                let mut all = vec![];
                while *b.first()? != b'e' {
                    all.push(Self::next(b, deep)?);
                }
                *b = &b[1..];
                Some(Ben::List(all))
            }
            b'd' => {
                let mut all = vec![];
                while *b.first()? != b'e' {
                    all.push((Self::text(b)?, Self::next(b, deep)?));
                }
                *b = &b[1..];
                Some(Ben::Dict(all))
            }
            _ => None,
        }
    }
    fn get(&self, key: &str) -> Option<&Ben<'a>> {
        match self {
            Ben::Dict(all) => all.iter().find(|x| x.0 == key.as_bytes()).map(|x| &x.1),
            _ => None,
        }
    }
    fn int(&self, key: &str) -> i64 {
        match self.get(key) {
            Some(Ben::Int(v)) => *v,
            _ => 0,
        }
    }
    fn words(&self) -> String {
        match self {
            Ben::Text(t) => String::from_utf8_lossy(t).into_owned(),
            _ => String::new(),
        }
    }
    fn list(&self, key: &str) -> &[Ben<'a>] {
        match self.get(key) {
            Some(Ben::List(all)) => all,
            _ => &[],
        }
    }
}

/// A torrent according to the two files qBittorrent keeps about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Torrent {
    pub name: String,
    /// The folder it is put in, and what it is called there.
    pub folder: String,
    pub path: String,
    pub paused: bool,
    pub done: bool,
    pub total: u64,
    /// The files that are wanted, below `folder`, and how long each will be. Empty once it is complete.
    pub files: Vec<(String, u64)>,
}
/// A path below the folder, or nothing if it would lead out of it: to another folder, a drive or another computer.
fn below<'a>(parts: impl Iterator<Item = &'a str>) -> Option<String> {
    let parts: Vec<&str> = parts.collect();
    let fine = |p: &&str| !p.is_empty() && !matches!(*p, "." | "..") && !p.contains(['\\', '/', ':', '\0']);
    (!parts.is_empty() && parts.iter().all(fine)).then(|| parts.join("\\"))
}
/// `resume`: the `.fastresume` file, `about`: the `.torrent` file next to it, which is not there before it is known what a link leads to.
pub fn torrent(resume: &[u8], about: &[u8]) -> Option<Torrent> {
    let (resume, about) = (Ben::read(resume)?, Ben::read(about)?);
    let info = about.get("info")?;
    let real = info.get("name")?.words();
    let given = resume.get("qBt-name").map(Ben::words).unwrap_or_default();
    let mut t = Torrent {
        name: if given.is_empty() { real.clone() } else { given },
        folder: resume.get("save_path")?.words().replace('/', "\\").trim_end_matches('\\').to_owned(),
        paused: resume.int("paused") != 0,
        done: resume.int("completed_time") > 0,
        ..Default::default()
    };
    // Only what lies on a drive of this computer is looked at.
    let drive = t.folder.as_bytes();
    if !(drive.len() >= 2 && drive[0].is_ascii_alphabetic() && drive[1] == b':') {
        return None;
    }
    let (wanted, moved, many) = (resume.list("file_priority"), resume.list("mapped_files"), info.list("files"));
    let mut top = None;
    let mut add = |n: usize, long: i64, own: Option<String>| {
        let other = moved.get(n).map(Ben::words).filter(|m| !m.is_empty()).and_then(|m| below(m.split(['\\', '/'])));
        let Some(at) = other.or(own) else { return };
        top.get_or_insert_with(|| at.split('\\').next().unwrap_or_default().to_owned());
        if !matches!(wanted.get(n), Some(Ben::Int(0))) {
            t.total += long.max(0) as u64;
            t.files.push((at, long.max(0) as u64));
        }
    };
    if many.is_empty() {
        add(0, info.int("length"), below([real.as_str()].into_iter()));
    }
    for (n, f) in many.iter().enumerate() {
        // Some are only there to fill up a piece.
        if f.get("attr").is_some_and(|a| a.words().contains('p')) {
            continue;
        }
        let parts: Vec<String> = [real.clone()].into_iter().chain(f.list("path").iter().map(Ben::words)).collect();
        add(n, f.int("length"), below(parts.iter().map(String::as_str)));
    }
    t.path = format!("{}\\{}", t.folder, top?.trim_end_matches(".!qB"));
    if t.done {
        t.files = vec![];
    }
    (t.total > 0).then_some(t)
}
/// The hash that the name of a file of qBittorrent consists of.
pub fn hash(file: &str) -> Option<&str> {
    file.strip_suffix(".fastresume").filter(|h| matches!(h.len(), 40 | 64) && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The value of a key in one of Steam's files: `"key"  "value"` on a line of its own.
pub fn vdf<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |l| {
        let mut parts = l.trim().split('"');
        let (_, k, _, v) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        k.eq_ignore_ascii_case(key).then(|| v.replace(r"\\", r"\"))
    })
}

/// A game according to its `appmanifest`, which Steam writes when it begins or stops with one, not in between: complete, stopped on the
/// way, or waiting. Which one it is busy with only `SteamLog` knows. `None`: nothing to tell.
pub fn game(text: &str, library: &str) -> Option<Item> {
    const REQUIRED: u64 = 2;
    const INSTALLED: u64 = 4;
    const PAUSED: u64 = 512;
    const STARTED: u64 = 1024;
    let get = |k| vdf(text, k).next();
    let number = |k| get(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let state = number("StateFlags");
    let done = state & INSTALLED != 0 && state & (REQUIRED | PAUSED | STARTED) == 0;
    let total = number("BytesToDownload");
    if !done && (state & (REQUIRED | STARTED) == 0 || total == 0) {
        return None;
    }
    let to_place = number("BytesToStage");
    let (bytes, placed) = if done { (total, to_place) } else { (number("BytesDownloaded").min(total), number("BytesStaged").min(to_place)) };
    let paused = !done && state & STARTED != 0;
    let path = format!(r"{library}\steamapps\common\{}", get("installdir")?);
    Some(Item { source: Source::Steam, id: get("appid")?, name: get("name")?, bytes, total, paused, waits: !done && !paused, done, placed, to_place, path, ..Default::default() })
}

/// What Steam is busy with at present, from what it writes down in its `content_log.txt`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Job {
    pub app: String,
    /// In seconds: when it began, and when `bytes` was so.
    pub began: i64,
    at: i64,
    bytes: f64,
    /// What was there when it began.
    from: f64,
    total: f64,
    placed: f64,
    to_place: f64,
    /// Bytes per second; nothing before Steam has said it for the first time.
    rate: Option<f64>,
    /// Everything is there and is only put in place.
    whole: bool,
}
impl Job {
    /// How much there is by now, counted on from what Steam said last.
    pub fn bytes(&self, now: i64) -> u64 {
        let more = self.rate.unwrap_or(0.0) * (now - self.at).max(0) as f64;
        if self.whole {
            self.total as u64
        } else {
            (self.bytes + more).min(self.total) as u64
        }
    }
    pub fn total(&self) -> u64 {
        self.total as u64
    }
    pub fn to_place(&self) -> u64 {
        self.to_place as u64
    }
    pub fn speed(&self) -> u64 {
        if self.whole {
            0
        } else {
            self.rate.unwrap_or(0.0) as u64
        }
    }
    /// What arrives is put in place at once, so the one tells about the other.
    pub fn placed(&self, now: i64) -> u64 {
        let part = if self.total > self.from { (self.bytes(now) as f64 - self.from) / (self.total - self.from) } else { 0.0 };
        (self.placed + (self.to_place - self.placed) * part.clamp(0.0, 1.0)) as u64
    }
}
/// How it stands with a game that Steam is not busy with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    /// Somebody stopped it.
    Stopped,
    Waits,
}
#[derive(Clone, Debug, Default)]
pub struct SteamLog {
    pub job: Option<Job>,
    rests: std::collections::HashMap<String, Rest>,
}
impl SteamLog {
    pub fn rest(&self, app: &str) -> Option<Rest> {
        self.rests.get(app).copied()
    }
    /// One line of it: `[2026-12-30 06:49:18] AppID 10 state changed : …`
    pub fn hears(&mut self, line: &str) {
        let Some((when, what)) = line.strip_prefix('[').and_then(|l| l.split_once("] ")) else { return };
        let Some(at) = moment(when) else { return };
        if let Some(rate) = what.strip_prefix("Current download rate: ") {
            let mbit = rate.split_whitespace().next().and_then(|r| r.parse::<f64>().ok()).filter(|r| r.is_finite() && *r >= 0.0);
            if let (Some(j), Some(mbit)) = (&mut self.job, mbit) {
                let rate = mbit * 1_000_000.0 / 8.0;
                // It was somewhere between the two meanwhile.
                let mean = j.rate.map_or(rate, |old| (old + rate) / 2.0);
                j.bytes = (j.bytes + mean * (at - j.at).max(0) as f64).min(j.total);
                (j.rate, j.at) = (Some(rate), at);
            }
            return;
        }
        let Some((app, what)) = what.strip_prefix("AppID ").and_then(|w| w.split_once(' ')) else { return };
        if let Some(sizes) = what.strip_prefix("update started : ") {
            let pair = |name: &str| {
                let (a, b) = sizes.split(", ").find_map(|p| p.trim().strip_prefix(name))?.trim().split_once('/')?;
                Some((a.parse::<u64>().ok()? as f64, b.parse::<u64>().ok()? as f64))
            };
            if let (Some((bytes, total)), Some((placed, to_place))) = (pair("download "), pair("stage ")) {
                self.job = Some(Job { app: app.into(), began: at, at, bytes, from: bytes, total, placed, to_place, rate: None, whole: bytes >= total });
            }
        } else if let Some(step) = what.strip_prefix("App update changed : ") {
            if let Some(j) = self.job.as_mut().filter(|j| j.app == app && step.contains("Staging") && !step.contains("Stopping")) {
                j.whole |= !step.contains("Downloading");
            }
        } else if let Some(state) = what.strip_prefix("state changed : ") {
            if state.contains("Update Running") {
                self.rests.remove(app);
                return;
            }
            self.job.take_if(|j| j.app == app);
            if !state.contains("Update Required") && !state.contains("Update Queued") {
                self.rests.remove(app);
            } else {
                // Nobody has so many games on the way.
                if self.rests.len() >= 500 {
                    self.rests.clear();
                }
                let stopped = state.contains("Update Started");
                self.rests.insert(app.into(), if stopped { Rest::Stopped } else { Rest::Waits });
            }
        }
    }
}
/// `2026-12-30 06:49:18` in seconds, by the clock on the wall.
fn moment(s: &str) -> Option<i64> {
    let (day, time) = s.split_once(' ')?;
    let mut t = time.split(':').map(|p| p.parse::<i64>().ok());
    let (h, m, s) = (t.next()??, t.next()??, t.next()??);
    Some(crate::date::Date::parse(day)?.days() * crate::date::DAY + h * 3600 + m * 60 + s)
}

/// The door to qBittorrent, to stop a torrent or let it go on.
#[derive(Clone, Debug, PartialEq)]
pub struct Door {
    pub port: u16,
    pub key: String,
}
/// From `qBittorrent.ini`. Only a door that is open to nobody but this computer, and only with a key, is used: one without either would
/// be open to every program, or to the whole network, and Smooth is not to be the reason for that.
pub fn door(ini: &str) -> Option<Door> {
    let get = |key: &str| ini.lines().find_map(|l| l.trim().strip_prefix("WebUI\\")?.strip_prefix(key)?.strip_prefix('=')).map(|v| v.trim_matches('"'));
    let here = matches!(get("Address"), Some("127.0.0.1" | "localhost"));
    let locked = get("LocalHostAuth") != Some("false") && get("HTTPS\\Enabled") != Some("true");
    let key = get("APIKey").filter(|k| k.len() >= 20 && k.len() <= 128 && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))?;
    let port = get("Port").map_or(Some(8080), |p| p.parse().ok()).filter(|p| *p > 0)?;
    (get("Enabled") == Some("true") && here && locked).then(|| Door { port, key: key.into() })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn resume(more: &str) -> Vec<u8> {
        format!("d14:completed_timei0e13:file_priorityli1ei0ei4ee6:pausedi1e8:qBt-name0:9:save_path5:D:/In{more}e").into_bytes()
    }
    const ABOUT: &[u8] = b"d4:infod5:filesld6:lengthi70e4:pathl1:a5:b.mkveed6:lengthi5e4:pathl5:c.txteed6:lengthi30e4:pathl5:d.srteee4:name4:Filmee";
    #[test]
    fn reads_torrents() {
        let t = torrent(&resume(""), ABOUT).unwrap();
        assert_eq!((t.name.as_str(), t.path.as_str(), t.total, t.paused, t.done), ("Film", r"D:\In\Film", 100, true, false));
        assert_eq!(t.files, [(r"Film\a\b.mkv".to_owned(), 70), (r"Film\d.srt".to_owned(), 30)], "the one in the middle is not wanted");
        let one = torrent(&resume(""), b"d4:infod6:lengthi9e4:name5:x.isoee").unwrap();
        assert_eq!((one.path.as_str(), one.files.len()), (r"D:\In\x.iso", 1));
        assert_eq!(hash("ab.fastresume"), None);
    }
    #[test]
    fn torrents_do_not_lead_elsewhere() {
        for name in [r"\\evil\share", "..", "C:x", "a/b", ""] {
            let about = format!("d4:infod6:lengthi9e4:name{}:{name}ee", name.len());
            assert_eq!(torrent(&resume(""), about.as_bytes()), None, "{name}");
        }
        let far = String::from_utf8(resume("")).unwrap().replace("5:D:/In", "7://evil/");
        assert_eq!(torrent(far.as_bytes(), ABOUT), None);
    }
    #[test]
    fn broken_files_are_nothing() {
        for n in 0..ABOUT.len() {
            assert_eq!(torrent(&resume(""), &ABOUT[..n]), None);
        }
        assert!(Ben::read(&b"l".repeat(100_000)).is_none() && Ben::read(b"99999999999:x").is_none() && Ben::read(b"i99999999999999999999e").is_none());
    }
    #[test]
    fn reads_games() {
        let acf = |state: u32| {
            format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"10\"\n\t\"name\"\t\t\"Game\"\n\t\"StateFlags\"\t\t\"{state}\"\n\t\"installdir\"\t\t\"G\"\n\t\"BytesToDownload\"\t\t\"100\"\n\t\"BytesDownloaded\"\t\t\"25\"\n\t\"BytesToStage\"\t\t\"200\"\n\t\"BytesStaged\"\t\t\"40\"\n}}")
        };
        let g = game(&acf(1026), r"D:\S").unwrap();
        assert_eq!((g.bytes, g.placed, g.to_place, g.done, g.paused, g.path.as_str()), (25, 40, 200, false, true, r"D:\S\steamapps\common\G"));
        assert!(game(&acf(4), "").unwrap().done);
        assert!(game(&acf(6), "").unwrap().waits);
        assert!(game(&acf(68), "").unwrap().done);
        assert_eq!(game(&acf(2).replace("100", "0"), ""), None, "nothing to download");
    }
    /// What Steam wrote on 30 December 2026: the first one ends at 2574550080, the second at 4991835248.
    const LOG: &str = "[2026-12-30 06:43:08] AppID 286160 update started : download 0/2573136, store 0/0, reuse 0/1161513593, delta 0/51225689, stage 0/1166756779 
[2026-12-30 06:43:08] AppID 286160 state changed : Update Required,Fully Installed,Update Queued,Update Running,Update Started,
[2026-12-30 06:43:09] AppID 286160 App update changed : Running Update,Staging,
[2026-12-30 06:43:18] AppID 1217060 state changed : Update Required,Fully Installed,Update Queued,
[2026-12-30 06:43:19] AppID 286160 state changed : Update Required,Fully Installed,Update Queued,Update Started, (Suspended)
[2026-12-30 06:49:18] AppID 3768760 update started : download 2785975232/53568311696, store 0/0, reuse 0/0, delta 0/0, stage 3309574326/57796299355 
[2026-12-30 06:49:18] AppID 3768760 App update changed : Running Update,Downloading,Staging,
[2026-12-30 06:49:30] Current download rate: 153.405 Mbps
[2026-12-30 06:50:31] Current download rate: 159.904 Mbps";
    #[test]
    fn follows_steam() {
        let mut log = SteamLog::default();
        LOG.lines().for_each(|l| log.hears(l));
        let end = moment("2026-12-30 06:51:09").unwrap();
        let j = log.job.clone().unwrap();
        assert_eq!((j.app.as_str(), j.speed()), ("3768760", 19_988_000));
        assert!(j.bytes(end).abs_diff(4_991_835_248) < 60_000_000, "{}", j.bytes(end));
        assert!(j.placed(end) > 5_600_000_000 && j.placed(end) < 6_100_000_000);
        assert_eq!((log.rest("286160"), log.rest("1217060")), (Some(Rest::Stopped), Some(Rest::Waits)));
        assert_eq!(j.bytes(end + 1_000_000), j.total());
        log.hears("[2026-12-30 06:51:09] AppID 3768760 state changed : Update Required,Update Queued,Update Started, (Suspended)");
        assert_eq!((&log.job, log.rest("3768760")), (&None, Some(Rest::Stopped)));
        for odd in ["", "[", "[x] AppID", "[2026-12-30 06:51:09] AppID 1 update started : download 1", "[2026-99-99 1:1:1] Current download rate: NaN Mbps"] {
            log.hears(odd);
        }
    }
    #[test]
    fn only_a_locked_door_on_this_computer_is_used() {
        let ini = "[Preferences]\r\nWebUI\\Enabled=true\r\nWebUI\\Address=127.0.0.1\r\nWebUI\\Port=8123\r\nWebUI\\APIKey=qbt_abcdefghijklmnopqrstuvwxyz01\r\n";
        assert_eq!(door(ini).unwrap().port, 8123);
        for (was, now) in
            [("Enabled=true", "Enabled=false"), ("127.0.0.1", "*"), ("127.0.0.1", "0.0.0.0"), ("APIKey", "Other"), ("qbt_a", "a b\\r"), ("WebUI\\Port", "WebUI\\LocalHostAuth=false\r\nWebUI\\Port")]
        {
            assert_eq!(door(&ini.replace(was, now)), None, "{now}");
        }
    }
}
