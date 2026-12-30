//! What download programs say about their downloads: the web interface of qBittorrent, and the files of Steam.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The folder for downloads, which every browser writes to.
    Folder,
    Qbit,
    Steam,
}

#[derive(Clone, Debug, PartialEq)]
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
    pub done: bool,
    /// The file or folder it is in.
    pub path: String,
}

/// From `qBittorrent.ini`: the port of the web interface, if it is on and asks nothing of programs on this computer.
pub fn qbit_port(ini: &str) -> Option<u16> {
    let get = |key: &str| ini.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('='));
    let open = get(r"WebUI\Enabled") == Some("true") && get(r"WebUI\LocalHostAuth") == Some("false") && get(r"WebUI\HTTPS\Enabled") != Some("true");
    open.then(|| get(r"WebUI\Port").and_then(|p| p.parse().ok()).unwrap_or(8080))
}

/// The answer of `/api/v2/torrents/info`: all torrents, those that are complete marked so.
pub fn torrents(json: &str) -> Option<Vec<Item>> {
    let all: Vec<serde_json::Value> = serde_json::from_str(json).ok()?;
    let one = |t: &serde_json::Value| {
        let text = |k: &str| t.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_owned();
        let number = |k: &str| t.get(k).and_then(|v| v.as_u64()).unwrap_or(0);
        let state = text("state");
        let total = number("size");
        let left = number("amount_left");
        let done = total > 0 && left == 0;
        // Those that wait for their turn are not downloads under way.
        let paused = matches!(state.as_str(), "pausedDL" | "stoppedDL");
        Some(Item { source: Source::Qbit, id: Some(text("hash")).filter(|h| !h.is_empty())?, name: text("name"), bytes: total.saturating_sub(left), total, speed: number("dlspeed"), paused, done, path: text("content_path") })
    };
    Some(all.iter().filter_map(one).collect())
}

/// The value of a key in one of Steam's files: `"key"  "value"` on a line of its own.
pub fn vdf<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |l| {
        let mut parts = l.trim().split('"');
        let (_, k, _, v) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        k.eq_ignore_ascii_case(key).then(|| v.replace(r"\\", r"\"))
    })
}

/// A game according to its `appmanifest`: under way or paused, or complete. `None`: nothing to tell, such as an update that only waits.
pub fn game(text: &str, library: &str) -> Option<Item> {
    const INSTALLED: u64 = 4;
    const REQUIRED: u64 = 2;
    const PAUSED: u64 = 512;
    // Running, started, reconfiguring, checking, making room, downloading, putting in place.
    const RUNNING: u64 = 256 | 1024 | 65536 | 131072 | 524288 | 1048576 | 2097152 | 4194304;
    let get = |k| vdf(text, k).next();
    let number = |k| vdf(text, k).next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let state = number("StateFlags");
    let paused = state & PAUSED != 0;
    let done = state & INSTALLED != 0 && state & (REQUIRED | PAUSED | RUNNING) == 0;
    if !done && !paused && state & RUNNING == 0 {
        return None;
    }
    let total = number("BytesToDownload");
    let path = format!(r"{library}\steamapps\common\{}", get("installdir")?);
    Some(Item { source: Source::Steam, id: get("appid")?, name: get("name")?, bytes: if done { total } else { number("BytesDownloaded").min(total) }, total, speed: 0, paused, done, path })
}

/// The last thing Steam's log says about how fast it is, in bytes per second.
pub fn steam_rate(log: &str) -> Option<u64> {
    let line = log.lines().rev().find_map(|l| l.split_once("Current download rate: "))?.1;
    let mbit: f64 = line.split_whitespace().next()?.parse().ok()?;
    Some((mbit * 1_000_000.0 / 8.0) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn qbit_only_when_it_is_open_to_this_computer() {
        let on = "[Preferences]\r\nWebUI\\Enabled=true\r\nWebUI\\LocalHostAuth=false\r\nWebUI\\Port=8123\r\n";
        assert_eq!(qbit_port(on), Some(8123));
        assert_eq!(qbit_port(&on.replace("Auth=false", "Auth=true")), None);
        assert_eq!(qbit_port(""), None);
    }
    #[test]
    fn reads_torrents() {
        let all = torrents(r#"[{"hash":"ab","name":"x","size":100,"amount_left":40,"dlspeed":7,"state":"downloading","content_path":"D:\\x"},{"hash":"cd","name":"y","size":5,"amount_left":0,"state":"stalledUP"}]"#).unwrap();
        assert_eq!((all[0].bytes, all[0].total, all[0].done, all[0].paused), (60, 100, false, false));
        assert!(all[1].done);
    }
    #[test]
    fn reads_games() {
        let acf = |state: u32| format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"10\"\n\t\"name\"\t\t\"Game\"\n\t\"StateFlags\"\t\t\"{state}\"\n\t\"installdir\"\t\t\"G\"\n\t\"BytesToDownload\"\t\t\"100\"\n\t\"BytesDownloaded\"\t\t\"25\"\n}}");
        let g = game(&acf(1026), r"D:\S").unwrap();
        assert_eq!((g.bytes, g.done, g.paused, g.path.as_str()), (25, false, false, r"D:\S\steamapps\common\G"));
        assert!(game(&acf(1538), "").unwrap().paused);
        assert!(game(&acf(4), "").unwrap().done);
        assert_eq!(game(&acf(6), ""), None, "it only waits");
        assert_eq!(steam_rate("[x] Current download rate: 8.000 Mbps\n[y] other"), Some(1_000_000));
    }
}
