//! What programs add to the menu of their button on the taskbar: tasks, and categories of their own.
//!
//! Windows keeps that in one file per program, `CustomDestinations\<hash of its id>.customDestinations-ms`. Neither the name nor the format is
//! documented. Both were checked against the files of a real computer; what does not look like them is left alone.
use crate::config::Action;

/// The name of a program's files, without the ending: a CRC-64 of its id in capitals.
pub fn file_name(id: &str) -> String {
    const POLY: u64 = 0x92C6_4265_D321_39A4;
    let mut c = u64::MAX;
    for b in id.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes) {
        c ^= b as u64;
        for _ in 0..8 {
            c = if c & 1 == 1 { c >> 1 ^ POLY } else { c >> 1 };
        }
    }
    format!("{c:x}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Tasks,
    /// By its name, which may be `@…` for a text in some file.
    Custom(String),
    /// Windows fills these two itself; the file only says where they go.
    Frequent,
    Recent,
}
/// A part of the menu. Each link is a whole shortcut, as in a `.lnk` file.
#[derive(Debug, PartialEq)]
pub struct Group<'a> {
    pub kind: Kind,
    pub links: Vec<&'a [u8]>,
}

struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(a)
    }
    fn u16(&mut self) -> Option<usize> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?) as usize)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
}
/// The only kind of object that was ever seen in there. Nothing else could be skipped, as only it knows its length.
const LINK: [u8; 16] = [1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
const END: u32 = 0xBABF_FBAB;
/// No program has as many, so it is damage.
const MANY: u32 = 1000;

/// The parts of a file, in its order. From where it is damaged on there is nothing.
pub fn read(file: &[u8]) -> Vec<Group<'_>> {
    let mut b = Bytes(file);
    let mut out = vec![];
    let (Some(2), Some(n), Some(_)) = (b.u32(), b.u32(), b.u32()) else { return out };
    for _ in 0..n.min(MANY) {
        match group(&mut b) {
            Some(Some(g)) => out.push(g),
            Some(None) => {}
            None => break,
        }
    }
    out
}
/// `Some(None)`: a part of Windows that says nothing.
fn group<'a>(b: &mut Bytes<'a>) -> Option<Option<Group<'a>>> {
    let kind = match b.u32()? {
        0 => {
            let n = b.u16()?;
            let name: Vec<u16> = b.take(n * 2)?.as_chunks().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            Some(Kind::Custom(String::from_utf16_lossy(&name)))
        }
        1 => match b.u32()? {
            1 => Some(Kind::Frequent),
            2 => Some(Kind::Recent),
            _ => None,
        },
        2 => Some(Kind::Tasks),
        _ => return None,
    };
    let mut links = vec![];
    if matches!(kind, Some(Kind::Tasks | Kind::Custom(_))) {
        let n = b.u32().filter(|n| *n <= MANY)?;
        for _ in 0..n {
            if b.take(16)? != LINK {
                return None;
            }
            links.push(link(b)?);
        }
    }
    (b.u32()? == END).then_some(kind.map(|kind| Group { kind, links }))
}
/// One shortcut. Its parts say how long they are ([MS-SHLLINK]).
fn link<'a>(b: &mut Bytes<'a>) -> Option<&'a [u8]> {
    let from = b.0;
    let head = b.take(0x4C)?;
    if head[..4] != [0x4C, 0, 0, 0] {
        return None;
    }
    let flags = u32::from_le_bytes(head[20..24].try_into().ok()?);
    if flags & 1 != 0 {
        let n = b.u16()?;
        b.take(n)?;
    }
    if flags & 2 != 0 {
        let n = b.u32()? as usize;
        b.take(n.checked_sub(4)?)?;
    }
    for text in [4, 8, 16, 32, 64] {
        if flags & text != 0 {
            let n = b.u16()?;
            b.take(if flags & 128 != 0 { n * 2 } else { n })?;
        }
    }
    loop {
        let n = b.u32()? as usize;
        if n < 4 {
            break;
        }
        b.take(n - 4)?;
    }
    Some(&from[..from.len() - b.0.len()])
}

/// A line of the menu: what it is called and exactly what it starts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Entry {
    pub title: String,
    /// A program, a file, a link, or the name of an app from a package.
    pub target: String,
    pub args: String,
    pub folder: String,
    /// A file with pictures, and which of them.
    pub icon: (String, i32),
}
/// What to draw in front of a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Face {
    /// The picture that came with it.
    Own,
    /// The logo of a Steam game, by its number.
    Game(String),
    /// The icon of a program of Windows, by its place in the system folder.
    Program(&'static str),
    Sign(Sign),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Shop,
    Library,
    Community,
    Friends,
    Settings,
    Screen,
    Headset,
    Cloud,
    Exit,
}
impl Entry {
    /// Some programs put their own logo on every line, which tells nothing. What such a line starts often says more.
    pub fn face(&self) -> Face {
        if self.icon.1 != 0 || !self.icon.0.eq_ignore_ascii_case(&self.target) {
            return Face::Own;
        }
        let args = self.args.trim().to_lowercase();
        for start in ["steam://launch/", "steam://rungameid/", "steam://run/"] {
            if let Some(rest) = args.strip_prefix(start) {
                let id: String = rest.chars().take_while(char::is_ascii_digit).collect();
                return if id.is_empty() { Face::Own } else { Face::Game(id) };
            }
        }
        let sign = match args.trim_end_matches('/') {
            "steam://store" => Sign::Shop,
            "steam://open/games" => Sign::Library,
            "steam://url/communityhome" => Sign::Community,
            "steam://open/friends" => Sign::Friends,
            "steam://open/settings" => Sign::Settings,
            "steam://open/bigpicture" => Sign::Screen,
            "steam://startsteamvr" => Sign::Headset,
            "-exitsteam" => Sign::Exit,
            // The profiles every Windows Terminal comes with.
            "-p {61c54bbd-c2c6-5271-96e7-009a87ff44bf}" => return Face::Program(r"WindowsPowerShell\v1.0\powershell.exe"),
            "-p {0caa0dad-35be-5f56-a8ff-afceeeaa6101}" => return Face::Program("cmd.exe"),
            "-p {b453ae62-4e3d-5e58-b989-0a998ec441b8}" => Sign::Cloud,
            _ => return Face::Own,
        };
        Face::Sign(sign)
    }
    /// Is this about a file or a folder? Office, for one, keeps those in a category of its own.
    pub fn document(&self) -> bool {
        // Folders can be part of a link, and what is on OneDrive is one.
        const FILES: [&str; 22] = ["doc", "docx", "docm", "dot", "dotx", "xls", "xlsx", "xlsm", "xlsb", "csv", "ppt", "pptx", "pptm", "pps", "ppsx", "pdf", "txt", "rtf", "odt", "ods", "odp", "vsdx"];
        let online = |s: &str| {
            let link = |l: &str| {
                let l = l.split(|c: char| c.is_whitespace() || "\"?#".contains(c)).next().unwrap_or_default();
                l.split_once('/').and_then(|(_, p)| p.rsplit_once('.')).is_some_and(|(_, e)| FILES.contains(&e))
            };
            s.split("://").skip(1).any(link)
        };
        let path = |s: &str| {
            let s = s.to_lowercase().replace("%3a", ":").replace("%5c", "\\").replace("%2f", "/");
            s.contains(":\\") || s.contains("\\\\") || s.contains("file:") || online(&s)
        };
        let program = self.target.rsplit_once('.').is_some_and(|(_, e)| ["exe", "com"].contains(&e.to_lowercase().as_str()));
        path(&self.args) || path(&self.target) && !program
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: String,
    pub entries: Vec<Entry>,
}
/// As many lines as a category has at most. Tasks are chosen by the program, categories just grow.
pub const TASKS: usize = 10;
pub const EACH: usize = 8;

/// The parts as the menu shows them: tasks first, then the categories in the order of the program. `room`: lines there are for all of it, titles
/// among them.
pub fn arrange(mut parts: Vec<(Kind, Section)>, mut room: usize) -> Vec<Section> {
    parts.sort_by_key(|p| p.0 != Kind::Tasks);
    let mut out = vec![];
    for (kind, mut s) in parts {
        let mut seen = std::collections::HashSet::new();
        s.entries.retain(|e| !e.title.trim().is_empty() && !e.target.is_empty() && seen.insert(e.clone()));
        s.entries.truncate(if kind == Kind::Tasks { TASKS } else { EACH }.min(room.saturating_sub(1)));
        if !s.entries.is_empty() {
            room -= s.entries.len() + 1;
            out.push(s);
        }
    }
    out
}

/// What the user has added for this app, known by any of its ids or by the file of its program.
pub fn own(actions: &[Action], ids: &[&str], programs: &[&str]) -> Vec<Entry> {
    let file = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_lowercase();
    let is = |a: &str| {
        let (short, whole) = (a.to_lowercase(), a.contains(['\\', '/']));
        ids.iter().any(|i| i.eq_ignore_ascii_case(a))
            || programs.iter().any(|p| if whole { p.eq_ignore_ascii_case(a) } else { !p.is_empty() && (file(p) == short || file(p).strip_suffix(".exe") == Some(&short)) })
    };
    let entry = |a: &Action| Entry { title: a.label.clone(), target: a.run.clone(), args: a.args.clone(), ..Default::default() };
    actions.iter().filter(|a| is(&a.app)).map(entry).take(EACH).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16s(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }
    /// A shortcut with every part there can be.
    fn lnk(args: &str) -> Vec<u8> {
        let mut b = vec![0u8; 0x4C];
        b[0] = 0x4C;
        b[20..24].copy_from_slice(&(1u32 | 2 | 32 | 128).to_le_bytes());
        b.extend([4, 0, 2, 0, 0, 0]);
        b.extend([8, 0, 0, 0, 9, 9, 9, 9]);
        b.extend((args.encode_utf16().count() as u16).to_le_bytes());
        b.extend(u16s(args));
        b.extend([6, 0, 0, 0, 7, 7]);
        b.extend([0; 4]);
        b
    }
    fn part(kind: u32, name: Option<&str>, links: &[Vec<u8>]) -> Vec<u8> {
        let mut b = kind.to_le_bytes().to_vec();
        if let Some(n) = name {
            b.extend((n.encode_utf16().count() as u16).to_le_bytes());
            b.extend(u16s(n));
        }
        b.extend((links.len() as u32).to_le_bytes());
        for l in links {
            b.extend(LINK);
            b.extend(l);
        }
        b.extend(END.to_le_bytes());
        b
    }
    fn known(which: u32) -> Vec<u8> {
        [1u32, which, END].iter().flat_map(|x| x.to_le_bytes()).collect()
    }
    fn file(parts: &[Vec<u8>]) -> Vec<u8> {
        let mut b: Vec<u8> = [2u32, parts.len() as u32, 0].iter().flat_map(|x| x.to_le_bytes()).collect();
        b.extend(parts.concat());
        b
    }
    fn entry(title: &str) -> Entry {
        Entry { title: title.into(), target: r"C:\a.exe".into(), ..Default::default() }
    }

    #[test]
    fn files_are_named_by_the_id() {
        // As found on a computer. The first has a zero in front that Windows leaves out.
        for (id, name) in [
            ("Brave", "407962ce3d4220f"),
            ("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "16f2f0042ddbe0e8"),
            ("Microsoft.Windows.Explorer", "f01b4d95cf55d32a"),
            ("valve.steam.CLIENT", "d356105fac5527ef"),
            ("MSEdge", "ccba5a5986c77e43"),
        ] {
            assert_eq!(file_name(id), name, "{id}");
        }
    }
    #[test]
    fn a_file_has_parts_with_whole_links() {
        let (a, b, c) = (lnk("-new"), lnk(""), lnk("ğ --x"));
        let f = file(&[part(0, Some("Sık gidilen"), &[a.clone(), b.clone()]), known(1), known(u32::MAX), known(2), part(2, None, std::slice::from_ref(&c))]);
        let g = read(&f);
        let kinds: Vec<_> = g.iter().map(|g| g.kind.clone()).collect();
        assert_eq!(kinds, [Kind::Custom("Sık gidilen".into()), Kind::Frequent, Kind::Recent, Kind::Tasks]);
        assert_eq!((g[0].links.clone(), g[3].links.clone()), (vec![&a[..], &b[..]], vec![&c[..]]));
        assert!(read(&file(&[])).is_empty());
    }
    #[test]
    fn damage_costs_only_what_comes_after_it() {
        let f = file(&[part(2, None, &[lnk("1")]), part(0, Some("x"), &[lnk("2"), lnk("3")])]);
        assert_eq!(read(&f).len(), 2);
        let first = 12 + part(2, None, &[lnk("1")]).len();
        for n in 0..f.len() {
            assert_eq!(read(&f[..n]).len(), (n >= first) as usize, "cut at {n}");
        }
        for i in 0..f.len() {
            for v in [0, 1, 0x7F, 0xFF] {
                let mut g = f.clone();
                g[i] = v;
                let _ = read(&g);
            }
        }
        // Another kind of object, a list without end, another version.
        let mut g = f.clone();
        g[20] ^= 1;
        assert!(read(&g).is_empty());
        let mut g = f.clone();
        g[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(read(&g).is_empty());
        let mut g = f;
        g[0] = 3;
        assert!(read(&g).is_empty());
    }
    #[test]
    fn tasks_come_first_and_nothing_gets_too_long() {
        let many = |k: Kind, t: &str, n: usize| (k, Section { title: t.into(), entries: (0..n).map(|i| entry(&format!("{t}{i}"))).collect() });
        let parts = || vec![many(Kind::Custom("a".into()), "a", 12), many(Kind::Tasks, "t", 12), many(Kind::Recent, "r", 2)];
        let sizes = |v: &[Section]| v.iter().map(|s| (s.title.clone(), s.entries.len())).collect::<Vec<_>>();
        let is = |v: &[(&str, usize)]| v.iter().map(|x| (x.0.to_string(), x.1)).collect::<Vec<_>>();
        assert_eq!(sizes(&arrange(parts(), 100)), is(&[("t", 10), ("a", 8), ("r", 2)]));
        assert_eq!(sizes(&arrange(parts(), 14)), is(&[("t", 10), ("a", 2)]));
        // No title without a line below it.
        assert_eq!(sizes(&arrange(parts(), 12)), is(&[("t", 10)]));
        assert!(arrange(parts(), 1).is_empty() && arrange(parts(), 0).is_empty());
        let odd = Section { title: "x".into(), entries: vec![entry("one"), entry("one"), entry(" "), Entry { target: String::new(), ..entry("two") }] };
        assert_eq!(sizes(&arrange(vec![(Kind::Tasks, odd)], 9)), is(&[("x", 1)]));
    }
    #[test]
    fn a_line_with_the_logo_of_its_program_gets_a_better_picture() {
        let steam = r"C:\Steam\steam.exe";
        let face = |args: &str, icon: &str, n: i32| Entry { target: steam.into(), args: args.into(), icon: (icon.into(), n), ..Default::default() }.face();
        let plain = |args: &str| face(args, r"c:\steam\Steam.exe", 0);
        assert_eq!(plain("steam://launch/220/Dialog"), Face::Game("220".into()));
        assert_eq!(plain("steam://rungameid/431960"), Face::Game("431960".into()));
        assert_eq!(plain("steam://open/friends"), Face::Sign(Sign::Friends));
        assert_eq!(plain("steam://url/CommunityHome/"), Face::Sign(Sign::Community));
        assert_eq!(plain("-p {0CAA0DAD-35be-5f56-a8ff-afceeeaa6101}"), Face::Program("cmd.exe"));
        for own in ["", "steam://launch/", "steam://open/new", "--x"] {
            assert_eq!(plain(own), Face::Own, "{own}");
        }
        // One that has a picture keeps it.
        assert_eq!(face("steam://launch/220/Dialog", r"C:\Steam\games\a.ico", 0), Face::Own);
        assert_eq!(face("steam://store", steam, 3), Face::Own);
    }
    #[test]
    fn documents_are_told_from_what_an_app_offers() {
        let is = |target: &str, args: &str| Entry { target: target.into(), args: args.into(), ..Default::default() }.document();
        assert!(is(r"C:\Office\WINWORD.EXE", r#"/n "D:\İş\plan.docx""#) && is(r"C:\İş\plan.docx", "") && is(r"C:\İş", ""));
        assert!(is(r"\\server\plan.docx", "") && is(r"C:\a.exe", "file:///C:/plan.txt") && is(r"C:\a.exe", r"\\server\x"));
        assert!(is(r"C:\Office\EXCEL.EXE", "https://d.docs.live.net/1a/B%C3%BCt%C3%A7e%202.XLSX") && is(r"C:\c.exe", "claude://code/new?folder=C%3A%5CUsers%5Cx&a=b"));
        assert!(!is(r"C:\B\brave.exe", "https://a.doc") && !is(r"C:\B\brave.exe", "https://a.b/index.html?x=y.pdf"));
        assert!(!is(r"C:\Steam\steam.exe", "steam://rungameid/220") && !is(r"C:\B\brave.exe", "--x https://a.b/c") && !is("Some.App_1!App", "") && !is("https://a.b", ""));
    }
    #[test]
    fn actions_belong_to_an_id_or_a_program() {
        let a = |app: &str, label: &str| Action { app: app.into(), label: label.into(), run: "brave.exe".into(), args: "--incognito".into() };
        let all = [a("Brave", "id"), a("BRAVE.exe", "file"), a("brave", "name"), a(r"c:\b\Brave.exe", "path"), a(r"D:\brave.exe", "elsewhere"), a("rave", "no")];
        let names = |ids: &[&str], exe: &[&str]| own(&all, ids, exe).iter().map(|e| e.title.clone()).collect::<Vec<_>>();
        assert_eq!(names(&["x", "brave"], &[]), ["id", "name"]);
        assert_eq!(names(&["shortcut.lnk"], &[r"C:\B\brave.exe"]), ["id", "file", "name", "path"]);
        assert!(names(&["other"], &["", r"C:\B\other.exe"]).is_empty());
        assert_eq!(own(&all[..1], &["Brave"], &[])[0], Entry { title: "id".into(), target: "brave.exe".into(), args: "--incognito".into(), ..Default::default() });
        assert_eq!(own(&vec![a("Brave", "x"); 20], &["Brave"], &[]).len(), EACH);
    }
}
