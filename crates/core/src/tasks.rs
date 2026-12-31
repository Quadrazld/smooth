//! Which app buttons the bar shows, and matching windows to apps.

/// The app that is also the desktop.
pub const EXPLORER: &str = "Microsoft.Windows.Explorer";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    pub id: String,
    pub windows: Vec<isize>,
    pub pinned: bool,
}

/// `order` is the user's arrangement and survives between calls; new apps go to its end.
/// `windows` are `(window, app id)`, front to back.
pub fn arrange(order: &mut Vec<String>, pins: &[String], windows: &[(isize, String)], hidden: &[String]) -> Vec<Task> {
    let mut seen = std::collections::HashSet::new();
    order.retain(|id| (pins.contains(id) || windows.iter().any(|w| w.1 == *id)) && seen.insert(id.clone()));
    for p in pins {
        if !order.contains(p) {
            // After the pin before it, so that pins keep their order when nothing was moved.
            let i = pins.iter().position(|x| x == p).unwrap_or(0);
            let at = pins[..i].iter().rev().find_map(|q| order.iter().position(|o| o == q)).map_or(0, |x| x + 1);
            order.insert(at, p.clone());
        }
    }
    // Older windows are at the back.
    for (_, id) in windows.iter().rev() {
        if !order.contains(id) {
            order.push(id.clone());
        }
    }
    order.iter().filter(|id| !hidden.contains(id)).map(|id| Task { id: id.clone(), windows: windows.iter().filter(|w| w.1 == *id).map(|w| w.0).collect(), pinned: pins.contains(id) }).collect()
}

/// Apps that had no window and have one now.
pub fn opened<'a>(before: &'a [Task], now: &'a [Task]) -> impl Iterator<Item = &'a Task> {
    now.iter().filter(|t| !t.windows.is_empty() && !before.iter().any(|b| b.id == t.id && !b.windows.is_empty()))
}

/// The window of an app to bring forward when one of its messages is clicked: the one in use, or else the
/// one that was used last. `windows` are front to back.
pub fn to_show(windows: &[isize], active: isize) -> Option<isize> {
    windows.iter().find(|w| **w == active).or(windows.first()).copied()
}

/// What a click on an app does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    Show(isize),
    Hide(isize),
}
/// `windows` are front to back, each with whether it is minimised; `away` are those that were hidden, the last one at the end.
/// The one in use is hidden, or else the one that was used last is shown. If all are minimised the last one comes back first.
/// `None`: there is none.
pub fn click(windows: &[(isize, bool)], away: &[isize], active: isize) -> Option<Click> {
    if windows.contains(&(active, false)) {
        return Some(Click::Hide(active));
    }
    let open = windows.iter().find(|w| !w.1).map(|w| w.0);
    let last = || away.iter().rev().find(|a| windows.iter().any(|w| w.0 == **a)).copied();
    open.or_else(last).or(windows.first().map(|w| w.0)).map(Click::Show)
}

/// When a window of an app is shown on screen `here`, those that come forward with it: one on each other screen. `windows` as for `click`,
/// each with its screen.
pub fn beside(windows: &[(isize, bool, isize)], away: &[isize], here: isize) -> Vec<isize> {
    let mut screens: Vec<isize> = windows.iter().map(|w| w.2).filter(|m| *m != here).collect();
    screens.sort_unstable();
    screens.dedup();
    let on = |m: isize| windows.iter().filter(|w| w.2 == m).map(|w| (w.0, w.1)).collect::<Vec<_>>();
    screens
        .into_iter()
        .filter_map(|m| click(&on(m), away, 0))
        .map(|c| match c {
            Click::Show(w) | Click::Hide(w) => w,
        })
        .collect()
}

/// What is left of `tasks` for a screen that shows only its own windows. `pins`: whether pinned apps stay without one.
pub fn only(tasks: &[Task], pins: bool, here: impl Fn(isize) -> bool) -> Vec<Task> {
    let own = tasks.iter().map(|t| Task { id: t.id.clone(), windows: t.windows.iter().copied().filter(|w| here(*w)).collect(), pinned: t.pinned });
    own.filter(|t| !t.windows.is_empty() || pins && t.pinned).collect()
}

/// Whether there are pins without a window, so that leaving them out would make a difference.
pub fn any_shut(tasks: &[Task]) -> bool {
    tasks.iter().any(|t| t.windows.is_empty())
}

/// Pins first and in their order, then the rest as it was. For when the pins become known after the open windows.
pub fn pins_first(order: &mut [String], pins: &[String]) {
    order.sort_by_key(|id| pins.iter().position(|p| p == id).unwrap_or(pins.len()));
}

/// Whether a Start shortcut already lists a game found in a Steam library.
pub fn same_steam_game(id: &str, name: &str, game_id: &str, game_name: &str) -> bool {
    // The shortcut and the manifest can differ in punctuation or trailing spaces.
    if id.starts_with("steam://rungameid/") {
        id == game_id
    } else {
        name == game_name
    }
}

/// Finds the installed app a window belongs to. `apps` are `(id, program behind the shortcut)`.
pub fn match_app(aumid: &str, exe: &str, apps: &[(&str, &str)]) -> Option<usize> {
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    if !aumid.is_empty() {
        if let Some(i) = apps.iter().position(|a| same(a.0, aumid)) {
            return Some(i);
        }
    }
    if exe.is_empty() {
        return None;
    }
    // Folder windows do not say whose they are.
    if exe.to_lowercase().ends_with("\\explorer.exe") {
        if let Some(i) = apps.iter().position(|a| same(a.0, EXPLORER)) {
            return Some(i);
        }
    }
    if let Some(i) = apps.iter().position(|a| same(a.1, exe)) {
        return Some(i);
    }
    // Launchers that update themselves: `…\Name\Update.exe` or `…\Name\Name.exe` starts `…\Name\app-1.2\Name.exe`.
    let split = |p: &str| p.rfind('\\').map(|i| (p[..=i].to_lowercase(), p[i + 1..].to_lowercase()));
    let (dir, name) = split(exe)?;
    let same_name = apps.iter().position(|a| split(a.1).is_some_and(|(d, n)| (n == "update.exe" || n == name) && dir.starts_with(&d)));
    // Games are below the folder of Steam, but they are not Steam.
    if same_name.is_some() || dir.contains("\\steamapps\\") {
        return same_name;
    }
    // Programs that leave their windows to a helper further down: `…\Steam.exe` to `…\bin\steamwebhelper.exe`,
    // `…\Name.Launcher.exe` to `…\v1.2\Name.Client.exe`.
    apps.iter().position(|a| {
        split(a.1).is_some_and(|(d, n)| {
            let own = n.trim_end_matches(".exe").trim_end_matches("launcher").trim_end_matches(['.', '-', '_', ' ']);
            own.len() > 2 && name.starts_with(own) && dir.len() > d.len() && dir.starts_with(&d)
        })
    })
}

/// Which task owns a media session? Each window supplies (task, app id, executable).
/// Some players publish only a file name. Two browser profiles can share that file.
pub fn media_owner<'a>(source: &str, windows: impl Iterator<Item = (&'a str, &'a str, &'a str)> + Clone) -> Option<&'a str> {
    if source.is_empty() {
        return None;
    }
    let same = |s: &str| source.eq_ignore_ascii_case(s);
    let mut exact = windows.clone().filter_map(|(task, app, _)| (same(app) || same(task)).then_some(task));
    if let Some(first) = exact.next() {
        return exact.all(|id| id == first).then_some(first);
    }
    let file = source.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("exe"));
    let mut by_exe = windows.filter_map(|(task, _, exe)| (same(exe) || file && exe.rsplit('\\').next().is_some_and(same)).then_some(task));
    let first = by_exe.next()?;
    by_exe.all(|id| id == first).then_some(first)
}

/// The installed app behind a media session that has no window to go by, as for `match_app`.
pub fn media_app(source: &str, apps: &[(&str, &str)]) -> Option<usize> {
    // Some publish only the name of their file, and that is all `media_owner` needs.
    match_app(source, source, apps).or_else(|| {
        let id = media_owner(source, apps.iter().map(|a| (a.0, "", a.1)))?;
        apps.iter().position(|a| a.0 == id)
    })
}
/// Does that app run? `place` is the folder of a package, `programs` are the files of all that runs.
pub fn runs(app: usize, place: &str, apps: &[(&str, &str)], programs: &[String]) -> bool {
    let inside = |p: &str| !place.is_empty() && p.get(..place.len()).is_some_and(|d| d.eq_ignore_ascii_case(place)) && p[place.len()..].starts_with('\\');
    programs.iter().any(|p| inside(p) || match_app("", p, apps) == Some(app))
}
/// The tab that plays, by the title of what is playing: browsers put it into the name of the tab, with more around it. `None` if
/// there is none, or more than one that could be it.
pub fn playing_tab(tabs: &[String], title: &str) -> Option<usize> {
    let title = title.trim();
    let mut found = tabs.iter().enumerate().filter(|t| !title.is_empty() && t.1.contains(title)).map(|t| t.0);
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// Which of the windows of a browser has the tab that plays in front, or is the only one there is. `windows` are those not minimised, by
/// their titles. `None`: its tabs have to be looked through.
pub fn playing_window(windows: &[&str], title: &str) -> Option<usize> {
    let title = title.trim();
    let mut found = (0..windows.len()).filter(|i| !title.is_empty() && windows[*i].contains(title));
    match (found.next(), found.next()) {
        (Some(one), None) => Some(one),
        _ => (windows.len() == 1).then_some(0),
    }
}

/// Programs that others run in: their sound may be anybody's.
const HOSTS: &[&str] = &["msedgewebview2.exe", "java.exe", "javaw.exe", "electron.exe", "python.exe", "pythonw.exe", "applicationframehost.exe"];

/// Which program in the volume mixer is the player? `sessions` are the programs there, `apps` as in `match_app`. `None` if
/// it is not certain: nobody wants to turn down something else.
pub fn media_session<'a>(source: &str, windows: impl Iterator<Item = (&'a str, &'a str, &'a str)> + Clone, apps: &[(&str, &str)], sessions: &[&'a str]) -> Option<&'a str> {
    if source.is_empty() {
        return None;
    }
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    let name = |exe: &'a str| exe.rsplit('\\').next().unwrap_or(exe);
    let find = |mine: &dyn Fn(&str) -> bool| sessions.iter().copied().filter(|s| !s.is_empty() && mine(s)).collect::<Vec<_>>();
    let mut found = find(&|s| same(s, source));
    if found.is_empty() && source.to_lowercase().ends_with(".exe") {
        found = sessions.iter().copied().filter(|s| same(name(s), source)).collect();
    }
    if found.is_empty() {
        if let Some(task) = media_owner(source, windows.clone()) {
            found = find(&|s| windows.clone().any(|w| w.0 == task && same(w.2, s)));
        }
    }
    if found.is_empty() {
        // It may have no window at the moment.
        let app = match_app(source, source, apps)?;
        let its = |i: usize| i == app || !apps[i].1.is_empty() && same(apps[i].1, apps[app].1);
        found = find(&|s| match_app("", s, apps).is_some_and(its));
    }
    let [exe] = found[..] else { return None };
    if HOSTS.iter().any(|h| same(h, name(exe))) {
        return None;
    }
    // Windows keeps one volume for a program. With a browser that is known and said; otherwise it could be somebody else's.
    let mut tasks = windows.filter(|w| same(w.2, exe)).map(|w| w.0);
    let first = tasks.next();
    (crate::song::browser(exe) || tasks.all(|t| Some(t) == first)).then_some(exe)
}

/// Something pinned to the Windows taskbar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shortcut {
    pub id: String,
    /// What it starts, if that is all it does. With arguments it can be anything the program does, such as a web
    /// page in a window of its own or one profile of a browser.
    pub program: String,
    /// The file of the shortcut.
    pub file: String,
}

/// The pins, with those that cannot be started exchanged for the app they stand for. That is a helper pinned
/// from its window, or a name that only the shortcut on the taskbar uses. If the program is in no list of apps, it
/// goes by its path, and if there is more to it than the program, by the shortcut. A pin that nobody recognises
/// stays as it is.
pub fn mend(pins: &[String], shortcuts: &[Shortcut], apps: &[(&str, &str)]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for p in pins {
        let known = apps.iter().any(|a| a.0 == p);
        let shortcut = shortcuts.iter().find(|s| s.id == *p);
        let exe = if p.contains(":\\") { p } else { shortcut.map_or("", |s| &s.program) };
        let app = if known { None } else { match_app("", exe, apps) };
        let id = match app {
            Some(i) => apps[i].0,
            None if known || apps.is_empty() => p,
            None if exe.is_empty() => shortcut.map_or(p, |s| &s.file),
            None => exe,
        };
        let id = id.to_string();
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// A window that names itself like a shortcut on the taskbar belongs to that one: it is how the profiles of a browser
/// stay apart. Apps in the list keep their own names.
pub fn own_shortcut<'a>(aumid: &str, shortcuts: &'a [Shortcut], apps: &[(&str, &str)]) -> Option<&'a str> {
    let s = shortcuts.iter().find(|s| !aumid.is_empty() && s.id.eq_ignore_ascii_case(aumid))?;
    (s.program.is_empty() && !s.file.is_empty() && !apps.iter().any(|a| a.0.eq_ignore_ascii_case(aumid))).then_some(&s.file)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    fn ids(t: &[Task]) -> String {
        t.iter().map(|t| t.id.as_str()).collect()
    }
    #[test]
    fn steam_shortcuts_can_have_different_titles() {
        let id = "steam://rungameid/10";
        assert!(same_steam_game(id, "Game", id, "Game "));
        assert!(same_steam_game(id, "Game Edition", id, "Game: Edition"));
    }
    #[test]
    fn steam_games_can_share_a_title() {
        assert!(!same_steam_game("steam://rungameid/10", "Game", "steam://rungameid/20", "Game"));
    }
    #[test]
    fn shortcuts_without_a_steam_id_still_match_by_name() {
        let id = "steam://rungameid/10";
        assert!(same_steam_game("Shortcut", "Game", id, "Game"));
        assert!(!same_steam_game("Shortcut", "Other", id, "Game"));
    }
    #[test]
    fn a_message_shows_the_window_in_use() {
        assert_eq!(to_show(&[], 7), None);
        assert_eq!(to_show(&[1, 2], 7), Some(1));
        // Already in front: that one stays, instead of the next one coming or it being put away.
        assert_eq!(to_show(&[1], 1), Some(1));
        assert_eq!(to_show(&[1, 2], 2), Some(2));
    }
    #[test]
    fn apps_that_were_opened() {
        let t = |id: &str, windows: &[isize]| Task { id: id.into(), windows: windows.to_vec(), pinned: false };
        let before = [t("a", &[]), t("b", &[1]), t("c", &[2])];
        let now = [t("a", &[3]), t("b", &[1, 4]), t("c", &[]), t("d", &[5]), t("e", &[])];
        assert_eq!(opened(&before, &now).map(|t| t.id.as_str()).collect::<String>(), "ad");
        assert_eq!(opened(&now, &now).count(), 0);
    }
    #[test]
    fn pins_first_then_open_ones() {
        let mut o = vec![];
        let w = [(1, "x".to_string()), (2, "b".into()), (3, "y".into()), (4, "x".into())];
        let t = arrange(&mut o, &s(&["a", "b"]), &w, &[]);
        assert_eq!(ids(&t), "abxy");
        assert_eq!((t[2].windows.as_slice(), t[2].pinned, t[0].windows.len()), (&[1, 4][..], false, 0));
        // Moved by the user: the arrangement holds, a closed app leaves, a new pin finds its place.
        o = s(&["x", "a", "b", "y"]);
        let t = arrange(&mut o, &s(&["a", "c", "b"]), &w[..2], &[]);
        assert_eq!(ids(&t), "xacb");
        assert_eq!(ids(&arrange(&mut o, &s(&["a"]), &w, &s(&["x"]))), "aby");
    }
    #[test]
    fn a_screen_with_only_its_own_windows() {
        let w = [(1, "x".to_string()), (2, "b".into()), (3, "y".into()), (4, "x".into())];
        let all = arrange(&mut vec![], &s(&["a", "b"]), &w, &[]);
        let there = only(&all, false, |h| h == 3 || h == 4);
        assert_eq!(ids(&there), "xy");
        assert_eq!(there[0].windows, [4], "not the one on the other screen");
        let main = only(&all, true, |h| h == 1);
        assert_eq!((ids(&main).as_str(), main[1].windows.len()), ("abx", 0), "pins stay, without a mark");
    }
    #[test]
    fn a_helper_belongs_to_its_app() {
        let apps = [("Steam", r"C:\Steam\steam.exe"), ("Vpn", r"C:\P\Vpn\Vpn.Launcher.exe"), ("Go", r"C:\P\go.exe")];
        assert_eq!(match_app("", r"C:\Steam\bin\cef\steamwebhelper.exe", &apps), Some(0));
        assert_eq!(match_app("", r"C:\P\Vpn\v5.1\Vpn.Client.exe", &apps), Some(1));
        assert_eq!(match_app("", r"C:\Steam\steamapps\common\World\steamworld.exe", &apps), None, "a game is not Steam");
        assert_eq!(match_app("", r"C:\Steam\steamreport.exe", &apps), None, "next to the app, not below it");
        assert_eq!(match_app("", r"C:\P\Other\gopher.exe", &apps), None, "too short a name to go by");
    }
    #[test]
    fn pins_that_cannot_be_started_are_exchanged() {
        let apps = [("Edge", r"C:\Edge\msedge.exe"), ("Steam", r"C:\Steam\steam.exe"), ("Vpn", r"C:\P\Vpn\Vpn.Launcher.exe")];
        let shortcuts = [("Vpn.Taskbar", r"C:\P\Vpn\Vpn.Launcher.exe"), ("Only.Pinned", r"D:\only.exe"), ("Edge", r"C:\old.exe")];
        let shortcuts = shortcuts.map(|(id, exe)| Shortcut { id: id.into(), program: exe.into(), file: format!(r"C:\Pins\{id}.lnk") });
        let pins = s(&["Edge", r"C:\Steam\bin\cef\steamwebhelper.exe", "Vpn.Taskbar", "Gone", r"C:\other.exe", "Steam", "Only.Pinned"]);
        let good = mend(&pins, &shortcuts, &apps);
        assert_eq!(good, s(&["Edge", "Steam", "Vpn", "Gone", r"C:\other.exe", r"D:\only.exe"]));
        assert_eq!(mend(&good, &shortcuts, &apps), good);
        assert_eq!(mend(&pins, &shortcuts, &[]), pins, "before the apps are known");
    }
    #[test]
    fn profiles_of_a_browser_stay_apart() {
        let apps = [("Browser", r"C:\B\browser.exe")];
        let own = |n: u8| Shortcut { id: format!("Browser.UserData.Profile{n}"), program: String::new(), file: format!(r"C:\Pins\{n}\Browser.lnk") };
        let shortcuts = [own(1), own(2), Shortcut { id: "Browser".into(), program: String::new(), file: r"C:\Pins\Browser.lnk".into() }];
        let pins = s(&["Browser.UserData.Profile1", "Browser", "Browser.UserData.Profile2"]);
        assert_eq!(mend(&pins, &shortcuts, &apps), s(&[r"C:\Pins\1\Browser.lnk", "Browser", r"C:\Pins\2\Browser.lnk"]));
        assert_eq!(own_shortcut("Browser.UserData.Profile2", &shortcuts, &apps), Some(r"C:\Pins\2\Browser.lnk"));
        assert_eq!(own_shortcut("Browser", &shortcuts, &apps), None, "an app of its own");
        assert_eq!(own_shortcut("", &shortcuts, &apps), None);
        assert_eq!(own_shortcut("Browser.UserData.Profile3", &shortcuts, &apps), None);
    }
    #[test]
    fn pins_that_come_late_still_lead() {
        let w = [(1, "c".to_string()), (2, "x".into()), (3, "a".into())];
        let mut o = vec![];
        arrange(&mut o, &[], &w, &[]);
        let pins = s(&["a", "b", "c"]);
        pins_first(&mut o, &pins);
        assert_eq!(ids(&arrange(&mut o, &pins, &w, &[])), "abcx");
    }
    #[test]
    fn a_player_without_a_window_is_found_only_while_it_runs() {
        let apps = [("Aeri.lnk", r"C:\P\ytm-rs\ytm-rs.exe"), ("Vendor.Music_1!App", ""), ("Brave", r"C:\B\brave.exe"), ("one.lnk", r"C:\a\play.exe"), ("two.lnk", r"C:\b\play.exe")];
        assert_eq!(["ytm-rs.exe", "YTM-RS.EXE", "Vendor.Music_1!App", "Brave", r"C:\B\brave.exe"].map(|s| media_app(s, &apps)), [Some(0), Some(0), Some(1), Some(2), Some(2)]);
        // Two that could be it, one that is not installed, and nothing.
        assert_eq!(["play.exe", "other.exe", "Unknown!App", ""].map(|s| media_app(s, &apps)), [None; 4]);
        let on: Vec<String> = [r"c:\p\YTM-RS\ytm-rs.exe", r"C:\WindowsApps\Vendor.Music_1\Music.exe", r"C:\Windows\System32\svchost.exe"].map(String::from).into();
        assert!(runs(0, "", &apps, &on) && runs(1, r"C:\WindowsApps\Vendor.Music_1", &apps, &on));
        assert!(!runs(2, "", &apps, &on) && !runs(1, r"C:\WindowsApps\Vendor.Mus", &apps, &on) && !runs(1, "", &apps, &on) && !runs(0, "", &apps, &[]));
    }
    #[test]
    fn the_tab_that_plays_is_the_one_with_the_title() {
        let tabs = ["Inbox - Mail", "(3) Şarkı – Live - YouTube", "Şarkı sözleri", "Twitch"].map(String::from);
        assert_eq!(playing_tab(&tabs, " Şarkı – Live "), Some(1));
        assert_eq!(["Şarkı", "Something else", "", " "].map(|t| playing_tab(&tabs, t)), [None; 4], "two, none, and no title");
        assert_eq!(playing_tab(&[], "Şarkı"), None);
    }
    #[test]
    fn media_owner_needs_one_task_even_with_several_windows() {
        let work = ("work.lnk", "Browser.Work", r"C:\Apps\Browser.exe");
        let home = ("home.lnk", "Browser.Home", work.2);
        let windows = [work, home, work];
        assert_eq!(media_owner("browser.WORK", windows.into_iter()), Some("work.lnk"));
        assert_eq!(media_owner("browser.exe", windows.into_iter()), None);
        assert_eq!(media_owner(work.2, windows.into_iter()), None);
        assert_eq!(media_owner("BROWSER.exe", [work, work].into_iter()), Some("work.lnk"));
        assert_eq!(media_owner("", [("task", "", "")].into_iter()), None);
    }

    #[test]
    fn the_window_of_the_tab_that_plays() {
        let two = ["Haberler - Brave", "Bir Şarkı - YouTube - Brave"];
        assert_eq!((playing_window(&two, "Bir Şarkı"), playing_window(&two, "Başka"), playing_window(&two, "")), (Some(1), None, None));
        assert_eq!((playing_window(&two[..1], "Başka"), playing_window(&[], "Bir"), playing_window(&["Bir a", "Bir b"], "Bir")), (Some(0), None, None));
    }
    #[test]
    fn the_player_in_the_mixer() {
        let (aeri, brave, spotify) = (r"C:\P\ytm-rs\ytm-rs.exe", r"C:\P\Brave\brave.exe", r"C:\R\Spotify\Spotify.exe");
        let windows = [(aeri, "", aeri), ("Brave", "Brave", brave), ("Brave.Work", "Brave.Work", brave), ("308046B0AF4A39CB", "308046B0AF4A39CB", r"C:\P\Firefox\firefox.exe")];
        let apps = [("Brave", brave), (spotify, spotify), ("Discord.Discord", r"C:\L\Discord\Update.exe")];
        let discord = r"C:\L\Discord\app-1.0\Discord.exe";
        let all = ["", aeri, brave, spotify, r"C:\P\Firefox\firefox.exe", discord];
        let look = |source: &str| media_session(source, windows.into_iter(), &apps, &all);
        assert_eq!(look("ytm-rs.exe"), Some(aeri));
        // Each profile has its own name, but all of them are one program.
        assert_eq!([look("Brave"), look("brave.WORK")], [Some(brave); 2]);
        assert_eq!(look("308046B0AF4A39CB"), Some(all[4]));
        // In the background, without a window.
        assert_eq!([look(spotify), look("Spotify.exe"), look("Discord.Discord")], [Some(spotify), Some(spotify), Some(discord)]);
        assert_eq!([look(""), look("Unknown"), look("vlc.exe"), look("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify")], [None; 4]);
        // It makes no sound.
        assert_eq!(media_session("ytm-rs.exe", windows.into_iter(), &apps, &["", brave]), None);
    }
    #[test]
    fn opera_gx_is_a_browser_like_the_others() {
        // It names itself with a number of its own on each computer, and its program is called like that of Opera.
        let (id, gx) = ("OperaSoftware.OperaGXWebBrowser.1734787025", r"C:\Users\a\AppData\Local\Programs\Opera GX\opera.exe");
        let apps = [(id, gx), ("Spotify.lnk", r"C:\R\Spotify\Spotify.exe")];
        for windows in [vec![(id, id, gx)], vec![(id, id, gx), ("OperaSoftware.OperaGXWebBrowser.2", "OperaSoftware.OperaGXWebBrowser.2", gx)], vec![]] {
            assert_eq!(media_session(id, windows.into_iter(), &apps, &["", gx, apps[1].1]), Some(gx));
        }
        assert_eq!((media_app(id, &apps), media_owner(id, [(id, id, gx)].into_iter())), (Some(0), Some(id)));
        let tabs = ["GX Corner", "Şarkı - YouTube", "Discord"].map(String::from);
        assert_eq!(playing_tab(&tabs, "Şarkı"), Some(1));
    }
    #[test]
    fn a_volume_that_could_be_somebody_elses_is_left_alone() {
        let none = || std::iter::empty::<(&str, &str, &str)>();
        // Two programs of one name.
        assert_eq!(media_session("player.exe", none(), &[], &[r"C:\A\player.exe", r"C:\B\player.exe"]), None);
        assert_eq!(media_session(r"C:\a\Player.exe", none(), &[], &[r"C:\A\player.exe", r"C:\B\player.exe"]), Some(r"C:\A\player.exe"));
        // Two apps that run in one program.
        let host = r"C:\X\runner.exe";
        assert_eq!(media_session("One", [("One", "One", host), ("Two", "Two", host)].into_iter(), &[], &[host]), None);
        assert_eq!(media_session("One", [("One", "One", host), ("One", "One", host)].into_iter(), &[], &[host]), Some(host));
        assert_eq!(media_session("App", [("App", "App", r"C:\J\javaw.exe")].into_iter(), &[], &[r"C:\J\javaw.exe"]), None);
        // One app with two sounds.
        let two = [("App", "App", r"C:\X\a.exe"), ("App", "App", r"C:\X\b.exe")];
        assert_eq!(media_session("App", two.into_iter(), &[], &[r"C:\X\a.exe", r"C:\X\b.exe"]), None);
    }

    #[test]
    fn whose_window() {
        let apps = [
            ("Brave", r"C:\Brave\brave.exe"),
            ("Discord.Discord", r"C:\L\Discord\Update.exe"),
            ("Edge", r"C:\Edge\msedge.exe"),
            ("Kit", r"C:\Windows\explorer.exe"),
            ("Microsoft.Windows.Explorer", ""),
        ];
        assert_eq!(match_app("", r"C:\Windows\Explorer.EXE", &apps), Some(4));
        assert_eq!(match_app("brave", r"C:\other.exe", &apps), Some(0));
        assert_eq!(match_app("", r"c:\edge\MSEDGE.exe", &apps), Some(2));
        assert_eq!(match_app("", r"C:\L\Discord\app-1.0\Discord.exe", &apps), Some(1));
        let apps = [("Discord.Discord", r"C:\L\Discord\Discord.exe")];
        assert_eq!(match_app("", r"C:\L\discord\app-1.0\Discord.exe", &apps), Some(0));
        assert_eq!(match_app("", r"C:\L\Discord\app-1.0\Tool.exe", &apps), None);
        assert_eq!(match_app("Unknown", r"C:\L\tool.exe", &apps), None);
        assert_eq!(match_app("", "", &[("a", "")]), None);
    }

    #[test]
    fn an_app_comes_to_the_front_on_every_screen() {
        // Two on the second screen, a minimised one on the third.
        let all = [(1, false, 10), (2, false, 20), (3, false, 20), (4, true, 30)];
        assert_eq!(beside(&all, &[], 10), [2, 4]);
        assert_eq!(beside(&all, &[], 20), [1, 4]);
        assert_eq!(beside(&[(1, false, 10), (2, true, 20), (3, true, 20)], &[2, 3], 10), [3], "the one hidden last");
        assert!(beside(&all[..1], &[], 10).is_empty());
    }
    #[test]
    fn a_click_shows_an_app_or_hides_it() {
        assert_eq!(click(&[], &[1], 1), None);
        assert_eq!([click(&[(1, false)], &[], 1), click(&[(1, false)], &[], 9), click(&[(1, true)], &[1], 1)], [Some(Click::Hide(1)), Some(Click::Show(1)), Some(Click::Show(1))]);
        // Of two the one in use goes, then the other is shown, and hidden, and so on.
        assert_eq!([click(&[(1, false), (2, false)], &[], 2), click(&[(1, false), (2, true)], &[2], 9)], [Some(Click::Hide(2)), Some(Click::Show(1))]);
        assert_eq!([click(&[(1, true), (2, true)], &[1, 2], 9), click(&[(1, true), (2, true)], &[], 9)], [Some(Click::Show(2)), Some(Click::Show(1))]);
    }
}
