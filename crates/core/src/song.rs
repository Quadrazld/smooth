//! Which song is playing, from what a player says about it. Players repeat what stands on YouTube, and that
//! is a title with half an advertisement around it.
use crate::search::fold;

/// What to look a song up by.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Song {
    pub title: String,
    pub artist: String,
    /// Whole seconds; 0 if the player does not say.
    pub seconds: u32,
}

/// Two lengths of the same recording differ by this much at most.
pub const NEAR: u32 = 2;
/// Up to here the words of another recording under the same name nearly always come at the same time: only the end is cut differently.
pub const FAR: u32 = 8;
/// These are sung at other times, or not at all, so the title without them is of something else.
const OTHERS: &[&str] = &[
    "live",
    "canlı",
    "konser",
    "concert",
    "acoustic",
    "akustik",
    "unplugged",
    "remix",
    "mix",
    "demo",
    "instrumental",
    "enstrümantal",
    "karaoke",
    "sped",
    "slowed",
    "reverb",
    "cover",
    "orchestral",
    "session",
    "sessions",
    "piano",
    "extended",
    "club",
    "dub",
];

/// Words about the video rather than the song.
const EXTRAS: &[&str] = &[
    "official",
    "offical",
    "officiel",
    "oficial",
    "offizielles",
    "resmi",
    "music",
    "müzik",
    "video",
    "videosu",
    "videoclip",
    "vidéo",
    "clip",
    "clipe",
    "klip",
    "klibi",
    "audio",
    "ses",
    "lyric",
    "lyrics",
    "letra",
    "sözleri",
    "sözlü",
    "şarkı",
    "visualizer",
    "visualiser",
    "visual",
    "mv",
    "m/v",
    "hd",
    "hq",
    "4k",
    "8k",
    "uhd",
    "1080p",
    "720p",
    "remaster",
    "remastered",
    "explicit",
    "clean",
    "version",
    "yeni",
    "new",
    "with",
    "full",
    "full-length",
    "original",
];
/// Of these one is enough to know that the words around it are extras as well.
const SURE: &[&str] = &[
    "official",
    "offical",
    "officiel",
    "oficial",
    "offizielles",
    "resmi",
    "lyric",
    "lyrics",
    "sözleri",
    "letra",
    "visualizer",
    "visualiser",
    "remaster",
    "remastered",
    "mv",
    "m/v",
    "videoclip",
    "klip",
    "klibi",
    "hd",
    "hq",
    "4k",
    "8k",
    "uhd",
    "1080p",
    "720p",
];
const GUESTS: &[&str] = &["feat", "feat.", "ft", "ft.", "featuring"];

fn is(list: &[&str], word: &str) -> bool {
    let w = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    list.contains(&w.as_str())
}
fn number(word: &str) -> bool {
    let w = word.trim_matches(|c: char| !c.is_alphanumeric());
    !w.is_empty() && w.chars().all(|c| c.is_ascii_digit())
}
fn guest(word: &str) -> bool {
    GUESTS.contains(&word.to_lowercase().as_str())
}
/// Nothing in it is about the song.
fn all_extras(s: &str) -> bool {
    let mut words = s.split_whitespace().peekable();
    words.peek().is_some() && s.split_whitespace().any(|w| is(EXTRAS, w)) && words.all(|w| is(EXTRAS, w) || number(w) || w.chars().all(|c| !c.is_alphanumeric()))
}
fn tidy(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(|c: char| c.is_whitespace() || "-–—|·•,:".contains(c)).to_string()
}

/// What is left of the inside of a pair of brackets.
fn inside(s: &str) -> Option<String> {
    if all_extras(s) || s.split_whitespace().next().is_none_or(guest) {
        return None;
    }
    if !s.split_whitespace().any(|w| is(SURE, w)) {
        return Some(s.to_string());
    }
    // “Official Live Video” still says that it is another recording.
    let rest: Vec<_> = s.split_whitespace().filter(|w| !is(EXTRAS, w) && !number(w)).collect();
    (!rest.is_empty()).then(|| rest.join(" "))
}
fn brackets(s: &str) -> String {
    const PAIRS: [(char, char); 4] = [('(', ')'), ('[', ']'), ('【', '】'), ('{', '}')];
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((at, open)) = rest.char_indices().find(|(_, c)| PAIRS.iter().any(|p| p.0 == *c)) {
        out.push_str(&rest[..at]);
        let shut = PAIRS.iter().find(|p| p.0 == open).map_or(')', |p| p.1);
        let from = at + open.len_utf8();
        // The one that belongs to it; one that was never closed goes to the end.
        let mut depth = 1;
        let end = rest[from..].char_indices().find(|(_, c)| {
            depth += if *c == open { 1 } else { 0 } - if *c == shut { 1 } else { 0 };
            depth == 0
        });
        let end = end.map_or(rest.len(), |(i, _)| from + i);
        if let Some(kept) = inside(&rest[from..end]) {
            out.push(open);
            out.push_str(&kept);
            out.push(shut);
        }
        rest = rest.get(end + shut.len_utf8()..).unwrap_or("");
    }
    out + rest
}
/// Everything from “feat.” on.
fn guests(s: &str) -> String {
    s.split_whitespace().enumerate().take_while(|(i, w)| *i == 0 || !guest(w)).map(|w| w.1).collect::<Vec<_>>().join(" ")
}
/// `Song Official Video HD` → `Song`.
fn tail(s: &str) -> &str {
    let mut left = s;
    while let Some((head, word)) = left.trim_end().rsplit_once(char::is_whitespace) {
        if !is(EXTRAS, word) && !number(word) {
            break;
        }
        left = head;
    }
    if s[left.len()..].split_whitespace().any(|w| is(SURE, w)) {
        left
    } else {
        s
    }
}

/// `Artist - Title`, however the line between them was typed.
fn halves(s: &str) -> Option<(&str, &str)> {
    let (at, line) = [" - ", " – ", " — "].iter().filter_map(|l| Some((s.find(l)?, l))).min()?;
    Some((s[..at].trim(), s[at + line.len()..].trim())).filter(|(a, b)| !a.is_empty() && !b.is_empty())
}

/// The title without what is not part of it.
pub fn title(raw: &str) -> String {
    let s = brackets(raw);
    let parts: Vec<&str> = s.split('|').collect();
    let mut kept: Vec<&str> = parts.iter().copied().enumerate().filter(|(i, p)| *i == 0 || !all_extras(p) && !p.trim().is_empty()).map(|p| p.1).collect();
    // `Song - Official Video`
    let last = kept.pop().unwrap_or("");
    let last = [" - ", " – ", " — "].iter().find_map(|l| last.rsplit_once(l).filter(|(_, b)| all_extras(b))).map_or(last, |(a, _)| a);
    kept.push(last);
    let s = tidy(&kept.join("|"));
    let whole = tidy(tail(&s));
    // Guests belong to the half they stand in.
    let s = match halves(&whole) {
        Some((a, b)) => format!("{} - {}", tidy(&guests(a)), tidy(&guests(b))),
        None => tidy(&guests(&whole)),
    };
    // A song may well be called “Video”.
    if s.is_empty() {
        tidy(raw)
    } else {
        s
    }
}

/// The artist behind the name of a channel: `X - Topic`, `XVEVO`.
pub fn artist(raw: &str) -> String {
    let s = raw.trim();
    let s = [" - Topic", " – Topic", " - topic"].iter().find_map(|t| s.strip_suffix(t)).unwrap_or(s);
    let s = match s.strip_suffix("VEVO").map(str::trim_end).filter(|s| !s.is_empty()) {
        // `RickAstleyVEVO`: channels have no spaces in their names.
        Some(s) => {
            let mut out = String::new();
            let mut before = ' ';
            for c in s.chars() {
                if c.is_uppercase() && before.is_lowercase() {
                    out.push(' ');
                }
                out.push(c);
                before = c;
            }
            out
        }
        None => s.to_string(),
    };
    let s = tidy(&guests(&brackets(&s)));
    if s.is_empty() {
        raw.trim().to_string()
    } else {
        s
    }
}
/// The first of several artists.
pub fn first(artist: &str) -> &str {
    let at = [", ", " & ", "; ", " x ", " X ", " / ", " • "].iter().filter_map(|s| artist.find(s)).min().unwrap_or(artist.len());
    artist[..at].trim()
}

fn letters(s: &str) -> String {
    // Of the Turkish letters only this one has no counterpart in `fold`.
    s.chars().filter(|c| c.is_alphanumeric()).map(fold).map(|c| if c == 'ı' { 'i' } else { c }).collect()
}
/// Do both name the same artist, or one of the same?
pub fn same_artist(a: &str, b: &str) -> bool {
    let (a, b) = (letters(a), letters(b));
    !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
}
/// Is it the same title, extras aside?
pub fn same_title(a: &str, b: &str) -> bool {
    let (a, b) = (letters(&title(a)), letters(&title(b)));
    !a.is_empty() && a == b
}

/// What the song could be, the likeliest first. Empty if there is nothing to go by.
pub fn guesses(raw_title: &str, raw_artist: &str, seconds: f64) -> Vec<Song> {
    let (t, a) = (title(raw_title), artist(raw_artist));
    let seconds = if seconds.is_finite() && seconds > 0.0 { seconds.round() as u32 } else { 0 };
    let song = |title: &str, artist: &str| Song { title: title.into(), artist: artist.into(), seconds };
    let mut v = vec![];
    match halves(&t) {
        Some((left, right)) if same_artist(left, &a) => v.push(song(right, &a)),
        // The channel may be a label: then the title says who sings.
        Some((left, right)) => {
            if !a.is_empty() {
                v.push(song(&t, &a));
            }
            v.push(song(right, left));
        }
        None if !a.is_empty() => v.push(song(&t, &a)),
        None => {}
    }
    v.retain(|s| !s.title.is_empty());
    v
}

/// Is it still the same song, although the length has changed? Spotify tells that of the recording first, and a moment
/// later a shorter one: 4:20 becomes 4:13. The words found by the first are right.
pub fn only_cut(was: &[Song], is: &[Song]) -> bool {
    /// It lets songs run into each other for twelve seconds at most.
    const CUT: u32 = 15;
    let near = |a: &Song, b: &Song| a.title == b.title && a.artist == b.artist && a.seconds > 0 && (b.seconds == 0 || a.seconds.abs_diff(b.seconds) <= CUT);
    !is.is_empty() && was.len() == is.len() && was.iter().zip(is).all(|(a, b)| near(a, b))
}

/// The title without where the song is from or who else sings: `Lose My Mind (From “F1”)`. Spotify hangs anything of the
/// kind on with a line: `Sunflower - Spider-Man: Into the Spider-Verse`.
fn shorter(title: &str, line: bool) -> Option<String> {
    let mut s = title;
    if let Some((a, b)) = halves(s).filter(|_| line) {
        if b.split_whitespace().any(|w| is(OTHERS, w)) {
            return None;
        }
        s = a;
    }
    if let Some(i) = s.find(['(', '[']).filter(|i| *i > 0) {
        let first = s[i + 1..].split_whitespace().next().unwrap_or("").to_lowercase();
        if ["from", "with"].contains(&first.as_str()) && s.ends_with([')', ']']) {
            s = &s[..i];
        }
    }
    let s = tidy(s);
    (!s.is_empty() && s != title).then_some(s)
}
/// The same, knowing who plays it.
pub fn guesses_from(source: &str, raw_title: &str, raw_artist: &str, seconds: f64) -> Vec<Song> {
    let from = player(source);
    // Apple Music writes the album behind the artist: “Artist — Album”.
    let raw_artist = raw_artist.split_once(" — ").filter(|_| from == APPLE).map_or(raw_artist, |a| a.0);
    let mut v = guesses(raw_title, raw_artist, seconds);
    let spotify = from == SPOTIFY || from == APPLE;
    if spotify && !artist(raw_artist).is_empty() {
        // It keeps title and artist apart, so nobody stands in front of the line.
        let t = title(raw_title);
        v = vec![Song { title: t, artist: artist(raw_artist), ..v.first().cloned().unwrap_or_default() }];
    }
    let more: Vec<Song> = v.iter().filter_map(|s| Some(Song { title: shorter(&s.title, spotify)?, ..s.clone() })).collect();
    v.extend(more);
    v.retain(|s| !s.title.is_empty());
    v
}

/// A player under a short name of its own, whatever Windows calls it: `C:\…\ytm-rs.exe` and `Aeri` are both `aeri`.
pub fn player(source: &str) -> String {
    let s = source.rsplit(['\\', '/']).next().unwrap_or(source).to_lowercase();
    let s = s.strip_suffix(".exe").unwrap_or(&s);
    // What Aeri was called before, and what its program still is.
    if s == "ytm-rs" || s == "aeri" || s.ends_with(".aeri") {
        return AERI.into();
    }
    // From the Store it is `SpotifyAB.SpotifyMusic_…!Spotify`.
    if s.starts_with("spotify") {
        return SPOTIFY.into();
    }
    // `AppleInc.AppleMusicWin_…!App`
    if s.starts_with("appleinc.applemusic") || s == "applemusic" {
        return APPLE.into();
    }
    // `Chrome.UserData.Profile1`, `Brave._crx_…`, `OperaSoftware.OperaGXWebBrowser.…`
    if s.split(|c: char| !c.is_alphanumeric()).next().is_some_and(|w| BROWSERS.contains(&w)) {
        return BROWSER.into();
    }
    s.into()
}
pub const AERI: &str = "aeri";
pub const SPOTIFY: &str = "spotify";
pub const APPLE: &str = "applemusic";
/// Whichever browser it is: people change them, and the song is the same.
pub const BROWSER: &str = "browser";
/// How far a song is, from 0 to 1; nothing if nobody says how long it is.
pub fn part(now: f64, length: f64) -> Option<f32> {
    (length.is_finite() && length > 0.0 && now.is_finite()).then(|| (now / length).clamp(0.0, 1.0) as f32)
}
/// How far something is on its way there or back, `dt` seconds later; it takes a third of a second.
pub fn on_its_way(now: f32, there: bool, dt: f32) -> f32 {
    let by = dt.clamp(0.0, 0.1) / 0.34;
    now + (there as u8 as f32 - now).clamp(-by, by)
}
/// That with a soft start and end.
pub fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Seconds until a picture of that in so many `steps` changes, at least one; nothing at the end.
pub fn next_step(now: f64, length: f64, steps: u32) -> Option<f64> {
    part(now, length)?;
    let at = (now / length).clamp(0.0, 1.0) * steps as f64;
    (at < steps as f64).then(|| ((at.floor() + 1.0 - at) * length / steps as f64).max(1.0))
}
/// Is this program a browser?
pub fn browser(exe: &str) -> bool {
    player(exe) == BROWSER
}
/// How the ids of browsers begin. Firefox and Zen are known to Windows by a number.
const BROWSERS: &[&str] = &[
    "brave",
    "chrome",
    "chromium",
    "msedge",
    "microsoftedge",
    "firefox",
    "308046b0af4a39cb",
    "zen",
    "f0dc299d809b9700",
    "opera",
    "operasoftware",
    "vivaldi",
    "thebrowsercompany",
    "arc",
    "librewolf",
    "waterfox",
];

/// Nothing longer is asked about: that is a film, a stream or a podcast.
const LONGEST: f64 = 15.0 * 60.0;
/// Could it be a song? Aeri plays nothing else, and Spotify at times forgets to say how long it is; the others have to.
pub fn likely(source: &str, seconds: f64) -> bool {
    let p = player(source);
    p == AERI || (1.0..=LONGEST).contains(&seconds) || p == SPOTIFY && seconds == 0.0
}

/// Which way somebody turns to another song by pulling the player sideways: to the left comes the next, as on a phone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Next,
    Previous,
}
impl Turn {
    /// How far it has to be pulled.
    pub const FAR: f32 = 60.0;
    pub fn of(dx: f32) -> Option<Turn> {
        match dx {
            d if d <= -Self::FAR => Some(Turn::Next),
            d if d >= Self::FAR => Some(Turn::Previous),
            _ => None,
        }
    }
    /// How far the player gives way to that: less and less, and hardly at all if there is no song on that side.
    pub fn gives(dx: f32, there: bool) -> f32 {
        (dx / 90.0).tanh() * if there { 30.0 } else { 8.0 }
    }
}

/// The player in a hand that pulls it aside. Taken back without letting go it ends where it began, however far the hand goes: the song on the
/// other side takes a pull of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tug {
    from: f32,
    /// So far it is from there.
    pub by: f32,
    /// The way it went first, once that was more than a hand that trembles: 1 or -1.
    side: f32,
}
impl Tug {
    const SURE: f32 = 9.0;
    pub fn new(x: f32) -> Tug {
        Tug { from: x, by: 0.0, side: 0.0 }
    }
    /// The hand is there now. `free`: it may go both ways, as for winding.
    pub fn to(&mut self, x: f32, free: bool) -> f32 {
        if !free && (x - self.from) * self.side < 0.0 {
            // Pulled again it follows at once.
            self.from = x;
        }
        self.by = x - self.from;
        if self.side == 0.0 && self.by.abs() >= Self::SURE {
            self.side = self.by.signum();
        }
        self.by
    }
}

/// Winding: the player is held where it was pulled to, to the right for forwards and to the left for backwards, as on the line of a player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wind {
    /// Where the song would go on, in seconds.
    pub at: f64,
    pub length: f64,
    /// The way it goes at the moment.
    pub forward: bool,
    /// For so many seconds, as it gets faster.
    held: f64,
}
impl Wind {
    /// Nearer to where it was pressed it stands still, so that a place can be found.
    const REST: f32 = 30.0;
    pub fn new(at: f64, length: f64, dx: f32) -> Wind {
        Wind { at, length, forward: dx > 0.0, held: 0.0 }
    }
    /// It is pulled so far, and `dt` seconds have gone by.
    pub fn step(&mut self, dx: f32, dt: f64) {
        if dx.abs() < Self::REST {
            self.held = 0.0;
            return;
        }
        if self.forward != (dx > 0.0) {
            (self.forward, self.held) = (dx > 0.0, 0.0);
        }
        self.held += dt;
        let by = (8.0 + 8.0 * self.held).min(40.0) * dt;
        // Not to the very end: that would be another song.
        self.at = (self.at + if self.forward { by } else { -by }).clamp(0.0, (self.length - 2.0).max(0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pull_aside_that_is_taken_back_ends_where_it_began() {
        let mut t = Tug::new(500.0);
        // A hand that trembles has not chosen a side yet.
        assert_eq!([t.to(503.0, false), t.to(480.0, false), t.to(400.0, false)], [3.0, -20.0, -100.0]);
        assert_eq!([t.to(520.0, false), t.to(600.0, false), t.to(590.0, false)], [0.0, 0.0, -10.0]);
        assert_eq!(Turn::of(t.to(700.0, false)), None);
        // Winding goes both ways.
        assert_eq!(t.to(800.0, true), 100.0);
        assert_eq!(Tug::new(0.0).to(60.0, false), 60.0);
    }
    #[test]
    fn a_sign_comes_and_goes() {
        let mut t = 0.0;
        for there in [true, false] {
            for _ in 0..30 {
                let next = on_its_way(t, there, 0.016);
                assert!((0.0..=1.0).contains(&next) && (eased(next) >= eased(t)) == (there || next == t));
                t = next;
            }
            assert_eq!(eased(t), there as u8 as f32);
        }
    }

    #[test]
    fn a_song_is_turned_only_by_a_clear_pull() {
        assert_eq!([-200.0, -60.0, -59.0, 0.0, 59.0, 60.0].map(Turn::of), [Some(Turn::Next), Some(Turn::Next), None, None, None, Some(Turn::Previous)]);
        assert!(Turn::gives(-60.0, true) < -15.0 && Turn::gives(5000.0, true) <= 30.0 && Turn::gives(5000.0, false) <= 8.0);
    }
    #[test]
    fn a_player_that_is_held_aside_winds() {
        let mut w = Wind::new(60.0, 200.0, 80.0);
        let run = |w: &mut Wind, dx, n| (0..n).for_each(|_| w.step(dx, 0.05));
        run(&mut w, 80.0, 20);
        let first = w.at - 60.0;
        assert!((8.0..20.0).contains(&first), "{first}");
        run(&mut w, 80.0, 20);
        assert!(w.at - 60.0 - first > first, "it gets faster");
        // Back near the start it stands still, on the other side it goes back, slowly at first.
        let at = w.at;
        run(&mut w, -10.0, 40);
        assert_eq!(w.at, at);
        w.step(-70.0, 0.05);
        assert!(!w.forward && at - w.at < 1.0 && w.at < at);
        run(&mut w, -70.0, 1000);
        assert_eq!(w.at, 0.0);
        run(&mut w, 70.0, 1000);
        assert_eq!(w.at, 198.0);
        let mut short = Wind::new(0.5, 1.0, 70.0);
        run(&mut short, 70.0, 10);
        assert_eq!(short.at, 0.0);
    }
    #[test]
    fn titles_lose_what_is_not_part_of_them() {
        for (raw, clean) in [
            ("Kuzu Kuzu", "Kuzu Kuzu"),
            ("Never Gonna Give You Up (Official Video)", "Never Gonna Give You Up"),
            ("Never Gonna Give You Up (Official Music Video) [4K Remaster]", "Never Gonna Give You Up"),
            ("Blinding Lights [Lyrics]", "Blinding Lights"),
            ("Blinding Lights (Official Audio) HD", "Blinding Lights"),
            ("Gülümse (Official Video) [HD]", "Gülümse"),
            ("Geri Dönüş Olsa (Resmi Klip)", "Geri Dönüş Olsa"),
            ("Bir Derdim Var (Şarkı Sözleri)", "Bir Derdim Var"),
            ("Song Official Video", "Song"),
            ("Song Lyrics", "Song"),
            ("Song - Official Video", "Song"),
            ("Song | Official Music Video", "Song"),
            ("Bohemian Rhapsody (Remastered 2011)", "Bohemian Rhapsody"),
            ("Bohemian Rhapsody - 2011 Remaster", "Bohemian Rhapsody"),
            ("Stay (feat. Mikky Ekko)", "Stay"),
            ("Stay ft. Mikky Ekko", "Stay"),
            ("Stay feat. Mikky Ekko (Official Video)", "Stay"),
            ("Eminem ft. Rihanna - Love The Way You Lie", "Eminem - Love The Way You Lie"),
            ("【MV】アイドル", "アイドル"),
            ("Song (Official Video", "Song"),
            ("  Song   (Audio)  ", "Song"),
        ] {
            assert_eq!(title(raw), clean, "{raw}");
        }
    }
    #[test]
    fn what_makes_it_another_recording_stays() {
        for (raw, clean) in [
            ("Creep (Acoustic)", "Creep (Acoustic)"),
            ("Creep (Live at Reading) [Official Video]", "Creep (Live at Reading)"),
            ("Creep (Official Live Video)", "Creep (Live)"),
            ("Love Story (Taylor’s Version)", "Love Story (Taylor’s Version)"),
            ("(I Can't Get No) Satisfaction", "(I Can't Get No) Satisfaction"),
            ("Song (Part (Two) Three)", "Song (Part (Two) Three)"),
            ("1999", "1999"),
            ("Summer of 69", "Summer of 69"),
            ("Video Games", "Video Games"),
            ("My Video", "My Video"),
            ("Video Killed the Radio Star", "Video Killed the Radio Star"),
        ] {
            assert_eq!(title(raw), clean, "{raw}");
        }
        // Nothing may be left with no name at all.
        assert_eq!([title("Lyrics"), title("(Official Video)"), title("ft. Me"), title("")], ["Lyrics", "(Official Video)", "ft. Me", ""]);
    }
    #[test]
    fn channels_become_artists() {
        for (raw, clean) in [
            ("Tarkan - Topic", "Tarkan"),
            ("Tarkan", "Tarkan"),
            ("RickAstleyVEVO", "Rick Astley"),
            ("ABBAVEVO", "ABBA"),
            ("VEVO", "VEVO"),
            ("maNga ft. Göksel", "maNga"),
            ("Topic", "Topic"),
            ("Topic & A7S", "Topic & A7S"),
            ("", ""),
        ] {
            assert_eq!(artist(raw), clean, "{raw}");
        }
        assert_eq!([first("ROSÉ & Bruno Mars"), first("Sezen Aksu, Tarkan"), first("maNga"), first("")], ["ROSÉ", "Sezen Aksu", "maNga", ""]);
    }
    #[test]
    fn a_title_can_name_the_artist() {
        let song = |t: &str, a: &str, seconds| Song { title: t.into(), artist: a.into(), seconds };
        assert_eq!(guesses("Radio", "Bershy", 202.0), [song("Radio", "Bershy", 202)]);
        assert_eq!(guesses("Tarkan - Kuzu Kuzu (Official Video)", "Tarkan - Topic", 232.6), [song("Kuzu Kuzu", "Tarkan", 233)]);
        assert_eq!(guesses("TARKAN – Kuzu Kuzu", "TarkanVEVO", 233.0), [song("Kuzu Kuzu", "Tarkan", 233)]);
        // Put up by a label.
        assert_eq!(guesses("Duman - Senden Daha Güzel", "netd müzik", 250.0), [song("Duman - Senden Daha Güzel", "netd müzik", 250), song("Senden Daha Güzel", "Duman", 250)]);
        assert_eq!(guesses("Duman - Senden Daha Güzel", "", f64::NAN), [song("Senden Daha Güzel", "Duman", 0)]);
        assert!(guesses("Just a video", "", 10.0).is_empty() && guesses("", "Tarkan", 10.0).is_empty());
    }
    #[test]
    fn a_shorter_length_is_no_other_song() {
        let s = |t: &str, seconds| guesses_from("Spotify.exe", t, "Travis Scott", seconds);
        let was = s("Burn This Shit Down (from GTAVI: The Album)", 260.0);
        assert!(only_cut(&was, &s("Burn This Shit Down (from GTAVI: The Album)", 253.866)));
        assert!(only_cut(&was, &s("Burn This Shit Down (from GTAVI: The Album)", 0.0)));
        // Of another recording, of another song, now that the length is known at last, and nothing.
        assert!(!only_cut(&was, &s("Burn This Shit Down (from GTAVI: The Album)", 200.0)) && !only_cut(&was, &s("FE!N", 260.0)));
        assert!(!only_cut(&s("FE!N", 0.0), &s("FE!N", 191.0)) && !only_cut(&was, &[]) && !only_cut(&[], &[]));
    }
    #[test]
    fn a_title_can_say_too_much() {
        let titles = |source: &str, t: &str| guesses_from(source, t, "Post Malone", 158.0).into_iter().map(|s| (s.title, s.artist)).collect::<Vec<_>>();
        let by = |t: &[&str]| t.iter().map(|t| (t.to_string(), "Post Malone".to_string())).collect::<Vec<_>>();
        let film = "Sunflower - Spider-Man: Into the Spider-Verse";
        assert_eq!(titles("Spotify.exe", film), by(&[film, "Sunflower"]));
        assert_eq!(titles("Spotify.exe", "Circles - Radio Edit"), by(&["Circles - Radio Edit", "Circles"]));
        assert_eq!(titles("Spotify.exe", "Circles - Remastered 2011"), by(&["Circles"]));
        assert_eq!(titles("Spotify.exe", "Circles (with SZA) - From the Film"), by(&["Circles (with SZA) - From the Film", "Circles"]));
        assert_eq!(titles("Spotify.exe", "Circles - Live at Reading"), by(&["Circles - Live at Reading"]));
        assert_eq!(titles("Spotify.exe", "Circles (Acoustic)"), by(&["Circles (Acoustic)"]));
        assert_eq!(titles("aeri", "Lose My Mind [From F1 The Movie]"), by(&["Lose My Mind [From F1 The Movie]", "Lose My Mind"]));
        assert_eq!(titles("aeri", "(With You) Circles"), by(&["(With You) Circles"]));
        // Elsewhere what stands in front of the line may be who sings.
        assert_eq!(titles("Brave", "Duman - Kolay"), [("Duman - Kolay".into(), "Post Malone".into()), ("Kolay".into(), "Duman".to_string())]);
        assert!(guesses_from("Spotify.exe", "", "", 0.0).is_empty() && guesses_from("Spotify.exe", "", "Duman", 0.0).is_empty());
    }
    #[test]
    fn names_are_compared_by_their_letters() {
        assert!(same_artist("The Weeknd", "weeknd") && same_artist("ROSÉ & Bruno Mars", "Rosé") && same_artist("Şebnem Ferah", "Sebnem Ferah"));
        assert!(!same_artist("Queen", "Duman") && !same_artist("", "Duman") && !same_artist("!!!", "Duman"));
        assert!(same_title("APT.", "Apt") && same_title("Song (Official Video)", "song") && same_title("Işıklar", "ISIKLAR"));
        assert!(!same_title("Creep (Acoustic)", "Creep") && !same_title("", ""));
    }
    #[test]
    fn a_song_fills_in_steps() {
        assert_eq!([part(50.0, 200.0), part(300.0, 200.0), part(-1.0, 200.0), part(5.0, 0.0), part(5.0, f64::NAN)], [Some(0.25), Some(1.0), Some(0.0), None, None]);
        assert_eq!([next_step(0.0, 200.0, 50), next_step(3.0, 200.0, 50), next_step(6.0, 200.0, 50)], [Some(4.0), Some(1.0), Some(2.0)]);
        assert_eq!([next_step(200.0, 200.0, 50), next_step(1.0, 10.0, 50), next_step(1.0, 0.0, 50)], [None, Some(1.0), None]);
    }
    #[test]
    fn players_have_one_name() {
        for s in ["ytm-rs.exe", "YTM-RS.EXE", r"C:\Users\x\Programs\ytm-rs\ytm-rs.exe", "Aeri", "aeri.exe", "app.aeri"] {
            assert_eq!(player(s), AERI, "{s}");
        }
        assert_eq!([player("foobar2000.exe"), player("Spotify.exe"), player("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), player("")], ["foobar2000", SPOTIFY, SPOTIFY, ""]);
        for s in ["Brave", "Chrome.UserData.Profile1", "Brave._crx_abc", "MSEdge", "308046B0AF4A39CB", "firefox.exe", "OperaSoftware.OperaGXWebBrowser.1734787025", "Vivaldi.X1", BROWSER] {
            assert_eq!(player(s), BROWSER, "{s}");
        }
        assert_eq!(player("Zenith"), "zenith");
        assert!(browser(r"C:\P\Brave\brave.exe") && browser(r"C:\P\Opera GX\opera.exe") && !browser(r"C:\Brave\ytm-rs.exe") && !browser(""));
    }
    #[test]
    fn films_and_streams_are_no_songs() {
        assert!(likely("Brave", 233.0) && likely("Spotify.exe", 900.0));
        assert!(
            !likely("Brave", 0.0)
                && !likely("Brave", 3600.0)
                && !likely("Spotify.exe", 3600.0)
                && likely("Spotify.exe", 0.0)
                && !likely("Spotify.exe", f64::NAN)
                && !likely("Brave", f64::NAN)
                && !likely("Brave", f64::INFINITY)
        );
        assert!(likely("ytm-rs.exe", 0.0) && likely("ytm-rs.exe", 1400.0));
    }

    #[test]
    fn apple_music_puts_the_album_behind_the_artist() {
        let id = "AppleInc.AppleMusicWin_nzyj5cx40ttqa!App";
        assert_eq!(player(id), APPLE);
        let v = guesses_from(id, "Группа крови", "Кино — Группа крови", 285.0);
        assert_eq!((v[0].title.as_str(), v[0].artist.as_str(), v[0].seconds), ("Группа крови", "Кино", 285));
    }
}
