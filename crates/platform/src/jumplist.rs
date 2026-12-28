//! Reads what programs have put into the menu of their taskbar button, when that menu opens and not before.
use crate::image::{self, Pixels};
use crate::util::{take, text};
use smooth_core::jumplist::{self as list, Entry, Kind, Section};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
use windows::core::*;
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_IsDestListSeparator, PKEY_Title};
use windows::Win32::System::Com::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

pub struct Ask {
    /// Whatever the program may be known by; the first with a file counts.
    pub ids: Vec<String>,
    /// Also the documents it had open, if it shows them.
    pub recent: bool,
    /// What the user has added.
    pub own: Vec<Entry>,
}
pub struct Answer {
    pub parts: Vec<(Kind, Section)>,
    pub own: Vec<Entry>,
}

/// The ids Windows may give to a program that says none itself: its path, written with the names of the usual folders.
pub fn ids_of(program: &str) -> Vec<String> {
    let mut v = vec![];
    for (id, name) in [
        (FOLDERID_ProgramFilesX64, "{6D809377-6AF0-444B-8957-A3773F02200E}"),
        (FOLDERID_ProgramFilesX86, "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}"),
        (FOLDERID_System, "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}"),
        (FOLDERID_SystemX86, "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}"),
        (FOLDERID_Windows, "{F38BF404-1D43-42F2-9305-67DE0B28FC23}"),
    ] {
        let Ok(dir) = (unsafe { SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None) }).map(take) else { continue };
        if let Some((a, rest)) = program.split_at_checked(dir.len()) {
            if a.eq_ignore_ascii_case(&dir) && rest.starts_with('\\') && !dir.is_empty() {
                v.push(format!("{name}{rest}"));
            }
        }
    }
    v.push(program.to_owned());
    v
}

/// Longer than that nobody waits for a menu. It then opens without, and has it the next time.
const PATIENCE: Duration = Duration::from_millis(150);
/// Larger ones are not read. The largest seen had 24 KB.
const LARGEST: u64 = 4 << 20;
const KEPT: usize = 24;

pub fn ask(what: Ask) -> Option<Answer> {
    let (tx, rx) = channel();
    // Shortcuts want a thread that does not share its objects with others.
    let _ = std::thread::Builder::new().name("jump list".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = tx.send(answer(what));
        CoUninitialize();
    });
    rx.recv_timeout(PATIENCE).ok()
}
fn answer(what: Ask) -> Answer {
    let mut parts = parts(&what.ids, what.recent);
    let mut own = what.own;
    for v in parts.iter_mut().map(|p| &mut p.1.entries).chain([&mut own]) {
        v.retain(|e| there(&e.target));
        // Pictures are cleaned up more often than the lists that name them.
        for e in v.iter_mut().filter(|e| !there(&e.icon.0)) {
            e.icon = (e.target.clone(), 0);
        }
    }
    Answer { parts, own }
}
/// Is there something to start? What is not a file on this computer cannot be told without trying.
fn there(target: &str) -> bool {
    let local = target.as_bytes().get(1..3) == Some(b":\\");
    !local || Path::new(target).exists()
}

type Stamp = [Option<(SystemTime, u64)>; 2];
type Parts = Vec<(Kind, Section)>;
type Seen = HashMap<(String, bool), (Stamp, Parts)>;
static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

fn parts(ids: &[String], recent: bool) -> Parts {
    let Some(dir) = std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Recent")) else { return vec![] };
    let stamp = |p: &Path| p.metadata().ok().map(|m| (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len()));
    for id in ids.iter().filter(|i| !i.is_empty()) {
        let name = list::file_name(id);
        let mine = dir.join(format!(r"CustomDestinations\{name}.customDestinations-ms"));
        let now: Stamp = [stamp(&mine), if recent { stamp(&dir.join(format!(r"AutomaticDestinations\{name}.automaticDestinations-ms"))) } else { None }];
        if now == [None; 2] {
            continue;
        }
        let key = (name, recent);
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((s, p)) = seen.as_ref().and_then(|m| m.get(&key)) {
            if *s == now {
                return p.clone();
            }
        }
        drop(seen);
        let file = now[0].filter(|s| s.1 <= LARGEST).and_then(|_| std::fs::read(&mine).ok()).unwrap_or_default();
        let fresh = fill(list::read(&file), id, recent, now[0].is_none());
        seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        let all = seen.get_or_insert_default();
        if all.len() >= KEPT {
            all.clear();
        }
        all.insert(key, (now, fresh.clone()));
        return fresh;
    }
    vec![]
}
/// `plain`: the program has nothing of its own. Windows then shows what it had open last.
fn fill(groups: Vec<list::Group>, id: &str, recent: bool, plain: bool) -> Parts {
    let mut out = vec![];
    for g in groups {
        let (title, entries) = match &g.kind {
            Kind::Tasks => ("Görevler".into(), g.links.iter().filter_map(|l| entry(l).ok().flatten()).collect()),
            Kind::Custom(name) => (said(name), g.links.iter().filter_map(|l| entry(l).ok().flatten()).filter(|e| recent || !e.document()).collect()),
            k if recent => documents(k, id),
            _ => continue,
        };
        out.push((g.kind, Section { title, entries }));
    }
    if plain && recent {
        let (title, entries) = documents(&Kind::Recent, id);
        out.push((Kind::Recent, Section { title, entries }));
    }
    out
}
fn documents(k: &Kind, id: &str) -> (String, Vec<Entry>) {
    let (title, which) = if *k == Kind::Frequent { ("Sık kullanılanlar", ADLT_FREQUENT) } else { ("Son açılanlar", ADLT_RECENT) };
    let read = || -> Result<Vec<Entry>> {
        unsafe {
            let l: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
            l.SetAppID(&HSTRING::from(id))?;
            let a: IObjectArray = l.GetList(which, list::EACH as u32)?;
            let one = |i| -> Option<Entry> {
                if let Ok(s) = a.GetAt::<IShellItem>(i) {
                    let target = s.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).map(take).ok()?;
                    return Some(Entry { title: s.GetDisplayName(SIGDN_NORMALDISPLAY).map(take).ok()?, icon: (target.clone(), 0), target, ..Default::default() });
                }
                from_link(&a.GetAt::<IShellLinkW>(i).ok()?).ok()?
            };
            Ok((0..a.GetCount()?).filter_map(one).collect())
        }
    };
    (title.into(), read().unwrap_or_default())
}

/// `None` for a line that only separates others.
fn entry(link: &[u8]) -> Result<Option<Entry>> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let s = SHCreateMemStream(Some(link)).ok_or(Error::empty())?;
        l.cast::<IPersistStream>()?.Load(&s)?;
        from_link(&l)
    }
}
unsafe fn from_link(l: &IShellLinkW) -> Result<Option<Entry>> {
    let store: IPropertyStore = l.cast()?;
    if store.GetValue(&PKEY_AppUserModel_IsDestListSeparator).is_ok_and(|v| bool::try_from(&v).unwrap_or(false)) {
        return Ok(None);
    }
    let mut b = vec![0u16; 32_768];
    let mut read = |f: &dyn Fn(&mut [u16]) -> Result<()>| {
        b.fill(0);
        f(&mut b).map(|_| text(&b)).unwrap_or_default()
    };
    let mut target = expand(&read(&|b| l.GetPath(b, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)));
    let args = read(&|b| l.GetArguments(b));
    let folder = expand(&read(&|b| l.GetWorkingDirectory(b)));
    let about = read(&|b| l.GetDescription(b));
    let index = std::cell::Cell::new(0);
    let icon = expand(&read(&|b| {
        let mut i = 0;
        let r = l.GetIconLocation(b, &mut i);
        index.set(i);
        r
    }));
    let mut name = String::new();
    if let Some(list) = l.GetIDList().ok().filter(|p| !p.is_null()) {
        if let Ok(i) = SHCreateItemFromIDList::<IShellItem>(list) {
            name = i.GetDisplayName(SIGDN_NORMALDISPLAY).map(take).unwrap_or_default();
            if target.is_empty() {
                // Not a file: an app from a package, or a link.
                target = i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).map(take).unwrap_or_default();
            }
        }
        CoTaskMemFree(Some(list as _));
    }
    let title = store.GetValue(&PKEY_Title).map(|v| said(&v.to_string())).unwrap_or_default();
    let title = [title, said(&about), name].into_iter().find(|t| !t.trim().is_empty()).unwrap_or_default();
    let icon = if icon.is_empty() { (target.clone(), 0) } else { (said(&icon), index.get()) };
    Ok(Some(Entry { title, target, args, folder, icon }))
}
/// Texts can be written as a place in a file, `@shell32.dll,-22` or `@{…}`.
fn said(s: &str) -> String {
    if !s.starts_with('@') {
        return s.to_owned();
    }
    let mut b = [0u16; 1024];
    unsafe { SHLoadIndirectString(&HSTRING::from(s), &mut b, None) }.map(|_| text(&b)).unwrap_or_default()
}
fn expand(s: &str) -> String {
    if !s.contains('%') {
        return s.to_owned();
    }
    let mut b = vec![0u16; 32_768];
    unsafe { ExpandEnvironmentStringsW(&HSTRING::from(s), Some(&mut b)) };
    text(&b)
}

/// Starts exactly what the line says: this target with these arguments, and no command line in between.
pub fn run(e: &Entry) -> bool {
    crate::util::run_in(&e.target, &e.args, &e.folder)
}

/// The picture of a line.
pub fn icon(file: &str, index: i32, px: i32) -> Option<Pixels> {
    let ext = Path::new(file).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(file, px as u32).ok();
    }
    unsafe {
        // By what is in it, not by its name: browsers keep the icons of sites in files ending in `.tmp`.
        let mut h = HICON::default();
        if SHDefExtractIconW(&HSTRING::from(file), index, 0, Some(&mut h), None, px as u32) == windows::Win32::Foundation::S_OK && !h.is_invalid() {
            let p = image::from_hicon(h);
            let _ = DestroyIcon(h);
            return p.map(image::trim);
        }
    }
    crate::apps::icon(file, px)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// What this computer has, without the names of anything that was opened.
    #[test]
    #[ignore = "depends on the computer"]
    fn real_lists() {
        for id in std::env::var("JUMP_IDS").unwrap_or("Brave;Valve.Steam.Client;Microsoft.WindowsTerminal_8wekyb3d8bbwe!App;Microsoft.Windows.Explorer".into()).split(';') {
            for turn in 0..2 {
                let since = std::time::Instant::now();
                let recent = std::env::var_os("JUMP_RECENT").is_some();
                let Some(a) = ask(Ask { ids: vec![id.into()], recent, own: vec![] }) else {
                    println!("{id}: too slow");
                    continue;
                };
                println!("{id}: {:?}", since.elapsed());
                for (k, s) in a.parts.iter().filter(|_| turn == 0) {
                    let tasks = *k == Kind::Tasks;
                    println!("  [{}] {} entries", s.title, s.entries.len());
                    for e in &s.entries {
                        let pic = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() } && icon(&e.icon.0, e.icon.1, 32).is_some();
                        let kind = if e.target.as_bytes().get(1) == Some(&b':') {
                            Path::new(&e.target).file_name().unwrap_or_default().to_string_lossy().into_owned()
                        } else {
                            e.target.chars().take(12).collect()
                        };
                        if tasks {
                            println!("    {:?} -> {} {:?} picture {pic}", e.title, e.target, e.args);
                        } else {
                            // Its shape only: letters and digits are hidden, but for the start of a link or a switch.
                            let (head, rest) = e.args.split_at(e.args.char_indices().nth(24).map_or(e.args.len(), |c| c.0));
                            let hide = |s: &str| s.chars().map(|c| if c.is_alphanumeric() { 'x' } else { c }).collect::<String>();
                            let link = format!("{}{}|{}", if head.contains(":\\") { hide(head) } else { head.into() }, hide(rest), hide(&e.target));
                            println!("    <{} letters> -> {} args {} ({link}…) picture {pic}", e.title.chars().count(), if kind.ends_with(".exe") { kind } else { "…".into() }, e.args.len());
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn only_what_is_there_is_offered() {
        let windows = std::env::var("SystemRoot").unwrap();
        let e = |t: String| Entry { title: "x".into(), target: t, ..Default::default() };
        let own = vec![e(format!(r"{windows}\explorer.exe")), e(format!(r"{windows}\not-there.exe")), e("steam://open/games".into())];
        let a = answer(Ask { ids: vec!["no.such.app".into(), String::new()], recent: true, own });
        assert_eq!((a.own.len(), a.parts.len()), (2, 0));
    }
    #[test]
    fn a_link_gives_what_was_put_into_it() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let windows = std::env::var("SystemRoot").unwrap();
        let at = std::env::temp_dir().join(format!("smooth-jump-{}.lnk", std::process::id()));
        crate::apps::write_link(&at, &format!(r"{windows}\explorer.exe"), "/n & calc", "Yeni pencere").unwrap();
        let bytes = std::fs::read(&at).unwrap();
        let _ = std::fs::remove_file(&at);
        let e = entry(&bytes).unwrap().unwrap();
        assert_eq!((e.title.as_str(), e.target.to_lowercase(), e.args.as_str()), ("Yeni pencere", format!(r"{windows}\explorer.exe").to_lowercase(), "/n & calc"));
        // A damaged one is an error or a line without a target, which is left out.
        for n in [0, 40, 80, bytes.len() / 2] {
            assert!(entry(&bytes[..n]).ok().flatten().is_none_or(|e| e.target.is_empty() || e.title.is_empty() || Path::new(&e.target).exists()), "cut at {n}");
        }
        assert!(ids_of(&format!(r"{windows}\System32\x\y.exe"))[0].starts_with(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\x\"));
        assert_eq!(ids_of(r"D:\a.exe"), [r"D:\a.exe"]);
    }
}
