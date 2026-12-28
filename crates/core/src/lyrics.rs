//! The words of a song, line by line, and which one is being sung.
use crate::search::encode;
use crate::song::{first, same_artist, same_title, Song, FAR, NEAR};
use crate::toast::plain;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Milliseconds from the start of the song.
    pub at: u32,
    /// Empty where nobody sings.
    pub text: String,
}

/// Found words.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lyrics {
    /// In order. None at all: a piece without words.
    pub lines: Vec<Line>,
    /// Whether the lines have times of their own.
    pub timed: bool,
    /// Who knew them, and who wrote them down there, if it says.
    pub source: String,
    pub by: String,
    pub link: String,
}

/// More lines than any song has.
const MOST: usize = 4000;

/// `mm:ss`, `mm:ss.x`, `mm:ss.xx`, `mm:ss.xxx`; some write a colon in place of the dot.
fn stamp(s: &str) -> Option<i64> {
    let (m, rest) = s.trim().split_once(':')?;
    let (s, part) = rest.split_once(['.', ':']).unwrap_or((rest, ""));
    let digits = |s: &str, most| !s.is_empty() && s.len() <= most && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(m, 3) || !digits(s, 2) || !part.is_empty() && !digits(part, 3) || rest.ends_with(['.', ':']) {
        return None;
    }
    let (m, s) = (m.parse::<i64>().ok()?, s.parse::<i64>().ok().filter(|s| *s < 60)?);
    let part = format!("{part:0<3}").parse::<i64>().ok()?;
    Some((m * 60 + s) * 1000 + part)
}
/// Without the times some files give single words: `<00:12.30>`.
fn words(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        rest = match rest[i..].find('>') {
            Some(e) if stamp(&rest[i + 1..i + e]).is_some() => &rest[i + e + 1..],
            _ => {
                out.push('<');
                &rest[i + 1..]
            }
        };
    }
    out.push_str(rest);
    clean(&out)
}
/// One line of words. A note standing alone means that nobody sings.
fn clean(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().any(char::is_alphanumeric) {
        s
    } else {
        String::new()
    }
}
/// In order, with a break standing for all that follow each other.
fn sorted(mut v: Vec<Line>) -> Vec<Line> {
    v.sort_by_key(|l| l.at);
    v.dedup_by(|b, a| a.text.is_empty() && b.text.is_empty());
    v
}

/// Reads LRC: `[mm:ss.xx] words`, several times in front of words that come back, `[offset:ms]`. What
/// makes no sense is left out.
pub fn lrc(text: &str) -> Vec<Line> {
    let mut offset = 0;
    let mut found: Vec<(i64, String)> = vec![];
    for l in text.trim_start_matches('\u{feff}').lines() {
        let mut rest = l.trim();
        let mut times = vec![];
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            match stamp(tag) {
                Some(t) => times.push(t),
                None => {
                    if let Some((_, v)) = tag.split_once(':').filter(|(k, _)| times.is_empty() && k.trim().eq_ignore_ascii_case("offset")) {
                        // Hours of it would be a slip.
                        offset = v.trim().parse::<i64>().ok().filter(|o| o.abs() < 600_000).unwrap_or(offset);
                    }
                    break;
                }
            }
            rest = after.trim_start();
        }
        if times.is_empty() {
            continue;
        }
        let said = words(rest);
        for t in times {
            if found.len() < MOST {
                found.push((t, said.clone()));
            }
        }
    }
    // A positive one lets the words come earlier.
    sorted(found.into_iter().map(|(t, text)| Line { at: (t - offset).max(0) as u32, text }).collect())
}

/// The value of an attribute.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    while let Some(i) = rest.find(name) {
        let before = rest[..i].chars().next_back();
        rest = &rest[i + name.len()..];
        if let Some(v) = rest.strip_prefix("=\"").filter(|_| before.is_some_and(char::is_whitespace)) {
            return v.split('"').next();
        }
    }
    None
}
/// `h:mm:ss.fff`, `m:ss.fff` or `12.3s`, in milliseconds.
fn clock(s: &str) -> Option<u32> {
    let mut all = 0.0;
    for part in s.trim().trim_end_matches('s').split(':') {
        let v = part.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)?;
        all = all * 60.0 + v;
    }
    (all < 36_000.0).then_some((all * 1000.0).round() as u32)
}

/// Reads the lines of TTML, the subtitles Unison keeps. The times of single words are left out.
pub fn ttml(text: &str) -> Vec<Line> {
    /// A silence longer than this is a break.
    const BREAK: u32 = 5000;
    // The head has translations, in tags of the same names.
    let mut rest = text.find("<body").map_or("", |i| &text[i..]);
    let mut out: Vec<Line> = vec![];
    let mut ended = None::<u32>;
    // The line being read: when it begins and ends, its words, and how deep in something that is not sung.
    let mut line = None::<(u32, Option<u32>, String)>;
    let mut aside = 0u32;
    while let Some(i) = rest.find('<') {
        if let Some((_, _, words)) = line.as_mut().filter(|_| aside == 0) {
            words.push_str(&plain(&rest[..i]));
        }
        let Some(e) = rest[i..].find('>') else { break };
        let tag = &rest[i + 1..i + e];
        rest = &rest[i + e + 1..];
        let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
        match name {
            "p" if !tag.ends_with('/') => {
                line = attr(tag, "begin").and_then(clock).map(|b| (b, attr(tag, "end").and_then(clock), String::new()));
                aside = 0;
            }
            "span" if tag.ends_with('/') => {}
            "span" if aside > 0 => aside += 1,
            "span" if attr(tag, "ttm:role").is_some_and(|r| r == "x-translation" || r == "x-roman") => aside = 1,
            _ if tag.starts_with("/span") => aside = aside.saturating_sub(1),
            _ if tag == "/p" => {
                if let Some((at, end, words)) = line.take().filter(|_| out.len() < MOST) {
                    if let Some(e) = ended.filter(|e| at.saturating_sub(*e) > BREAK) {
                        out.push(Line { at: e, text: String::new() });
                    }
                    out.push(Line { at, text: clean(&words) });
                    ended = end.filter(|e| *e > at);
                }
            }
            "br" => {
                if let Some((_, _, words)) = &mut line {
                    words.push(' ');
                }
            }
            _ => {}
        }
    }
    out.retain(|l| l.at < 36_000_000);
    sorted(out)
}

impl Lyrics {
    pub fn synced(lines: Vec<Line>, source: &str) -> Option<Lyrics> {
        lines.iter().any(|l| !l.text.is_empty()).then(|| Lyrics { lines, timed: true, source: source.into(), ..Default::default() })
    }
    /// Words without times.
    pub fn plain(text: &str, source: &str) -> Option<Lyrics> {
        let lines: Vec<Line> = text.lines().map(clean).filter(|l| !l.is_empty()).take(MOST).map(|text| Line { at: 0, text }).collect();
        (!lines.is_empty()).then(|| Lyrics { lines, source: source.into(), ..Default::default() })
    }
    pub fn wordless(&self) -> bool {
        self.lines.is_empty()
    }
    /// The line that is being sung; `None` before the first one, and always without times.
    pub fn line_at(&self, seconds: f64) -> Option<usize> {
        if !self.timed {
            return None;
        }
        let ms = (seconds.max(0.0) * 1000.0) as u32;
        self.lines.partition_point(|l| l.at <= ms).checked_sub(1)
    }
    /// How long until another line begins, in seconds of the song.
    pub fn next_in(&self, seconds: f64) -> Option<f64> {
        let next = self.line_at(seconds).map_or(0, |i| i + 1);
        self.lines.get(next).filter(|_| self.timed).map(|l| (l.at as f64 / 1000.0 - seconds).max(0.0))
    }
    /// Which part of the line it is, if it is shown in parts of so many letters, and how long until the next
    /// part. Nobody says when that is: each gets time by its length.
    pub fn part_at(&self, seconds: f64, parts: &[usize]) -> (usize, Option<f64>) {
        let Some(i) = self.line_at(seconds).filter(|_| parts.len() > 1) else { return (0, None) };
        let (at, letters) = (self.lines[i].at as f64 / 1000.0, parts.iter().sum::<usize>().max(1) as f64);
        // Before a break the line is over long before the next one begins.
        let sung = letters * SLOWEST;
        let whole = self.lines.get(i + 1).map_or(sung, |n| (n.at as f64 / 1000.0 - at).min(sung));
        let mut before = 0;
        for (k, n) in parts[..parts.len() - 1].iter().enumerate() {
            before += n;
            let left = at + whole * before as f64 / letters - seconds;
            if left > 0.0 {
                return (k, Some(left));
            }
        }
        (parts.len() - 1, None)
    }
    /// Without times: how many pages of `n` lines.
    pub fn pages(&self, n: usize) -> usize {
        self.lines.len().div_ceil(n.max(1)).max(1)
    }
}

/// Seconds for a letter, where there is time enough.
const SLOWEST: f64 = 0.15;

/// Breaks a line into rows no wider than `most`, all of about the same width: one word alone in the last looks forgotten.
pub fn rows(text: &str, most: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut best = broken(text, most, &width);
    if best.len() > 1 {
        for k in 1..12 {
            let v = broken(text, most * (1.0 - k as f32 * 0.04), &width);
            if v.len() != best.len() {
                break;
            }
            best = v;
        }
    }
    best
}
fn broken(text: &str, most: f32, width: &impl Fn(&str) -> f32) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut row = String::new();
    for word in text.split_whitespace() {
        let longer = if row.is_empty() { word.to_string() } else { format!("{row} {word}") };
        if width(&longer) <= most {
            row = longer;
            continue;
        }
        if !row.is_empty() {
            out.push(std::mem::take(&mut row));
        }
        if width(word) <= most {
            row = word.into();
            continue;
        }
        // Some languages have no spaces.
        for c in word.chars() {
            row.push(c);
            if row.chars().nth(1).is_some() && width(&row) > most {
                row.pop();
                out.push(std::mem::replace(&mut row, c.into()));
            }
        }
    }
    if !row.is_empty() {
        out.push(row);
    }
    out
}

// Who is asked.

pub const LRCLIB: &str = "LRCLIB";
pub const UNISON: &str = "Unison";

fn length(s: &Song) -> String {
    if s.seconds > 0 {
        format!("&duration={}", s.seconds)
    } else {
        String::new()
    }
}
/// Answers with one song, or that there is none.
pub fn lrclib_get(s: &Song) -> String {
    format!("https://lrclib.net/api/get?artist_name={}&track_name={}{}", encode(&s.artist), encode(&s.title), length(s))
}
/// Answers with a list, which may be of other recordings.
pub fn lrclib_search(s: &Song) -> String {
    format!("https://lrclib.net/api/search?track_name={}&artist_name={}", encode(&s.title), encode(first(&s.artist)))
}
pub fn unison(s: &Song) -> String {
    format!("https://unison.betterlyrics.org/lyrics?song={}&artist={}{}", encode(&s.title), encode(&s.artist), length(s))
}

/// Reads either answer of LRCLIB and takes what fits the song best: the same names, rather words with times than without,
/// and a length as close as can be. Without times the length says nothing: the words are the same.
pub fn read_lrclib(json: &str, s: &Song) -> Option<Lyrics> {
    let v: Value = serde_json::from_str(json).ok()?;
    let all = v.as_array().map_or(std::slice::from_ref(&v), |a| a);
    let mut best: Option<((u8, f64), Lyrics)> = None;
    for x in all {
        let text = |k: &str| x.get(k).and_then(Value::as_str).unwrap_or("");
        let off = x.get("duration").and_then(Value::as_f64).map_or(0.0, |d| if s.seconds > 0 { (d - s.seconds as f64).abs() } else { 0.0 });
        if !same_title(text("trackName"), &s.title) || !same_artist(text("artistName"), &s.artist) {
            continue;
        }
        let timed = Lyrics::synced(lrc(text("syncedLyrics")), LRCLIB).filter(|_| off <= FAR as f64).map(|l| (0, l));
        let found = timed.or_else(|| Lyrics::plain(text("plainLyrics"), LRCLIB).map(|l| (1, l)));
        let none = || x.get("instrumental").and_then(Value::as_bool).filter(|i| *i && off <= NEAR as f64).map(|_| (2, Lyrics { source: LRCLIB.into(), ..Default::default() }));
        let Some((rank, l)) = found.or_else(none) else { continue };
        if best.as_ref().is_none_or(|b| (rank, off) < b.0) {
            best = Some(((rank, off), l));
        }
    }
    best.map(|b| b.1)
}

/// Reads an answer of Unison, which asks to be named together with whoever wrote the words down.
pub fn read_unison(json: &str, s: &Song) -> Option<Lyrics> {
    let v: Value = serde_json::from_str(json).ok()?;
    let d = v.get("data")?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    if !same_title(&text(d, "song"), &s.title) || !same_artist(&text(d, "artist"), &s.artist) {
        return None;
    }
    let words = text(d, "lyrics");
    let mut l = match text(d, "format").as_str() {
        "ttml" => Lyrics::synced(ttml(&words), UNISON),
        "lrc" => Lyrics::synced(lrc(&words), UNISON),
        "plain" => Lyrics::plain(&words, UNISON),
        _ => None,
    }?;
    // It goes by the length itself, but does not tell it: words that outlast the song are of another one.
    if s.seconds > 0 && l.lines.last().is_some_and(|x| x.at / 1000 > s.seconds + NEAR) {
        return None;
    }
    l.by = d.get("submitter").map_or(String::new(), |s| text(s, "displayName"));
    let id = text(d, "videoId");
    let safe = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    l.link = if safe { format!("https://unison.betterlyrics.org/song/{id}") } else { "https://unison.betterlyrics.org".into() };
    Some(l)
}

// What is kept.

/// What is known about one song, found or not.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub title: String,
    pub artist: String,
    pub seconds: u32,
    /// When it was asked for, in seconds since 1970.
    pub at: i64,
    /// By how much its words come later, in tenths of a second.
    pub late: i32,
    pub lyrics: Option<Lyrics>,
    /// How it was looked for, as `Kept::WAY`.
    pub way: u8,
}
impl Kept {
    /// Goes up whenever more is found than before.
    pub const WAY: u8 = 1;
    /// How long “nobody has them” is believed.
    pub const PATIENCE: i64 = 3 * 86400;
    /// Another try may help.
    pub fn stale(&self, now: i64) -> bool {
        // A clock that was put back must not keep it for years.
        match &self.lyrics {
            None => self.way < Self::WAY || !(0..Self::PATIENCE).contains(&(now - self.at)),
            Some(l) => self.way < Self::WAY && !l.timed && !l.wordless(),
        }
    }
}
/// The name of the file for a song.
pub fn file_name(s: &Song) -> String {
    let key = format!("{}\n{}\n{}", s.title.to_lowercase(), s.artist.to_lowercase(), s.seconds);
    let sum = key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!("{sum:016x}.json")
}

/// One step of the delay, in tenths of a second, and how far it goes.
pub const STEP: i32 = 5;
pub const LATEST: i32 = 300;

/// `+0,5 sn`
pub fn delay(tenths: i32) -> String {
    let sign = match tenths {
        0 => "",
        t if t > 0 => "+",
        _ => "−",
    };
    format!("{sign}{},{} sn", tenths.abs() / 10, tenths.abs() % 10)
}

/// Asks until somebody has the words with times. `get` fetches an address: `Ok(None)` if there is no such thing.
/// `Err` if the search was cut short and found nothing. The flag tells whether everybody could be asked.
pub fn find<E>(guesses: &[Song], mut get: impl FnMut(&str) -> Result<Option<String>, E>) -> Result<(Option<Lyrics>, bool), E> {
    let mut spare = None::<Lyrics>;
    let mut failed = None;
    for s in guesses {
        type Read = fn(&str, &Song) -> Option<Lyrics>;
        let asks: [(String, Read); 3] = [(lrclib_get(s), read_lrclib), (lrclib_search(s), read_lrclib), (unison(s), read_unison)];
        for (url, read) in asks {
            match get(&url) {
                Ok(t) => match t.and_then(|t| read(&t, s)) {
                    Some(l) if l.timed => return Ok((Some(l), true)),
                    // Nobody needs to be asked about a piece without words.
                    Some(l) if l.wordless() && spare.is_none() => return Ok((Some(l), true)),
                    Some(l) if spare.is_none() => spare = Some(l),
                    _ => {}
                },
                Err(e) => failed = Some(e),
            }
        }
    }
    match (spare, failed) {
        (None, Some(e)) => Err(e),
        (l, f) => Ok((l, f.is_none())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(l: &[Line]) -> Vec<(u32, &str)> {
        l.iter().map(|l| (l.at, l.text.as_str())).collect()
    }
    fn song(t: &str, a: &str, seconds: u32) -> Song {
        Song { title: t.into(), artist: a.into(), seconds }
    }

    #[test]
    fn reads_lines_with_times() {
        let l = lrc("[00:26.03] Bak\n[00:29.05] Kırıldı kolum kanadım\n[01:02.5]Vur\n[1:03]Son\n[00:01.234] İlk\n");
        assert_eq!(show(&l), [(1234, "İlk"), (26030, "Bak"), (29050, "Kırıldı kolum kanadım"), (62500, "Vur"), (63000, "Son")]);
        assert_eq!(show(&lrc("[00:12:50]a\r\n[100:00.00]b\r\n")), [(12500, "a"), (6_000_000, "b")]);
        assert_eq!(show(&lrc("\u{feff}[00:01.00]a")), [(1000, "a")]);
    }
    #[test]
    fn a_refrain_has_several_times() {
        let l = lrc("[00:10.00][00:50.00] [01:30.00]Kuzu kuzu\n[00:20.00]Geldim");
        assert_eq!(show(&l), [(10000, "Kuzu kuzu"), (20000, "Geldim"), (50000, "Kuzu kuzu"), (90000, "Kuzu kuzu")]);
    }
    #[test]
    fn an_offset_moves_everything() {
        // Positive: the words come earlier. It counts wherever it stands.
        assert_eq!(show(&lrc("[offset:+500]\n[00:01.00]a")), [(500, "a")]);
        assert_eq!(show(&lrc("[00:01.00]a\n[Offset: -250]")), [(1250, "a")]);
        assert_eq!(show(&lrc("[offset:5000]\n[00:01.00]a\n[00:09.00]b")), [(0, "a"), (4000, "b")]);
        for bad in ["[offset:]", "[offset:lots]", "[offset:99999999999]", "[offset:9223372036854775807]"] {
            assert_eq!(show(&lrc(&format!("{bad}\n[00:01.00]a"))), [(1000, "a")], "{bad}");
        }
    }
    #[test]
    fn broken_lines_are_left_out() {
        let l = lrc("[ar:Tarkan]\n[ti:Kuzu Kuzu]\njust text\n[00:61.00]no\n[aa:10.00]no\n[00:10]yes\n[00:10.]no\n[:10.00]no\n[00:11.00\n[]\n[\n]\n[-1:00.00]no\n[00:12.0000]no\n[0000:12.00]no\n[00:1२.00]no\n\n[00:13.00]ok");
        assert_eq!(show(&l), [(10000, "yes"), (13000, "ok")]);
        assert!(lrc("").is_empty() && lrc("[").is_empty() && lrc("only words").is_empty());
        // A bracket that is no time belongs to the words.
        assert_eq!(show(&lrc("[00:01.00][Chorus] la")), [(1000, "[Chorus] la")]);
    }
    #[test]
    fn breaks_and_single_words() {
        let l = lrc("[00:01.00]a\n[00:02.00]\n[00:03.00] ♪ \n[00:04.00]b");
        assert_eq!(show(&l), [(1000, "a"), (2000, ""), (4000, "b")]);
        assert_eq!(show(&lrc("[00:01.00] <00:01.00> Bak <00:01.50>  şimdi <3")), [(1000, "Bak şimdi <3")]);
    }
    #[test]
    fn finds_the_line_that_is_sung() {
        let l = Lyrics::synced(lrc("[00:10.00]a\n[00:20.00]b\n[00:20.00]c\n[00:30.00]d"), "x").unwrap();
        let at = |s| l.line_at(s);
        assert_eq!([at(-5.0), at(0.0), at(9.999)], [None; 3]);
        assert_eq!([at(10.0), at(19.9), at(20.0), at(29.0), at(30.0), at(1e9)], [Some(0), Some(0), Some(2), Some(2), Some(3), Some(3)]);
        assert_eq!([l.next_in(4.0), l.next_in(10.0), l.next_in(25.0), l.next_in(30.0)], [Some(6.0), Some(10.0), Some(5.0), None]);
        // With a delay the song may not have begun yet.
        assert_eq!(l.next_in(-2.0), Some(12.0));
        let p = Lyrics::plain("a\n\n b  c \n♪\n", "x").unwrap();
        assert_eq!((show(&p.lines), p.line_at(50.0), p.next_in(0.0)), (vec![(0, "a"), (0, "b c")], None, None));
        assert_eq!((p.pages(1), p.pages(5), p.pages(0)), (2, 1, 2));
        assert!(Lyrics::synced(lrc("[00:01.00]\n[00:02.00]♪"), "x").is_none() && Lyrics::plain(" \n", "x").is_none());
    }

    #[test]
    fn long_lines_are_broken_into_even_rows() {
        let w = |s: &str| s.chars().count() as f32;
        assert_eq!(rows("Bak", 10.0, w), ["Bak"]);
        assert_eq!(rows("on harfli.", 10.0, w), ["on harfli."]);
        assert!(rows("", 10.0, w).is_empty());
        // Not “aaa bbb ccc ddd” and “eee”.
        assert_eq!(rows("aaa bbb ccc ddd eee", 15.0, w), ["aaa bbb ccc", "ddd eee"]);
        assert_eq!(rows("アイドルアイドル", 3.0, w).concat(), "アイドルアイドル");
        assert!(rows("アイドルアイドル", 3.0, w).iter().all(|r| w(r) <= 3.0));
        assert_eq!(rows("ab", 0.0, w), ["a", "b"]);
    }
    #[test]
    fn parts_of_a_line_share_its_time() {
        let l = Lyrics::synced(lrc("[00:10.00]a\n[00:14.00]b\n[01:00.00]c"), "x").unwrap();
        assert_eq!([l.part_at(10.0, &[30, 10]), l.part_at(12.0, &[30, 10]), l.part_at(13.5, &[30, 10])], [(0, Some(3.0)), (0, Some(1.0)), (1, None)]);
        // A break follows: 40 letters take 6 seconds, not 46.
        assert_eq!([l.part_at(14.0, &[20, 20]), l.part_at(17.5, &[20, 20])], [(0, Some(3.0)), (1, None)]);
        // The last line has no next one.
        assert_eq!([l.part_at(60.0, &[20, 20]), l.part_at(99.0, &[20, 20])], [(0, Some(3.0)), (1, None)]);
        assert_eq!([l.part_at(12.0, &[40]), l.part_at(12.0, &[]), l.part_at(0.0, &[1, 1])], [(0, None); 3]);
    }

    const TTML: &str = r#"<tt><head><text for="L1">No</text><p begin="0:01.000">No</p></head><body dur="3:53.721">
    <div>
      <p begin="0:09.777" end="0:12.151" ttm:agent="v1"><span begin="0:09.777" end="0:09.973">Rock</span> <span begin="0:09.973">&amp;</span>
        <span>ro</span><span>ll</span></p>
      <p begin="12.5s" end="0:14.109">So <span ttm:role="x-bg"><span>(oh)</span></span><span ttm:role="x-translation" xml:lang="es"><span>nada</span> más</span> yes</p>
      <p begin="1:01:20.5">Late<br/>one</p>
      <p begin="soon">Never</p>
      <p>Never</p>
    </div></body></tt>"#;
    #[test]
    fn reads_subtitles() {
        assert_eq!(show(&ttml(TTML)), [(9777, "Rock & roll"), (12500, "So (oh) yes"), (14109, ""), (3_680_500, "Late one")]);
        assert!(ttml("").is_empty() && ttml("<body").is_empty() && ttml("<body><p begin=\"0:01\">x").is_empty());
    }

    fn row(title: &str, artist: &str, seconds: f64, synced: &str, plain: &str) -> String {
        serde_json::json!({"id": 1, "trackName": title, "artistName": artist, "duration": seconds, "instrumental": false, "plainLyrics": plain, "syncedLyrics": (!synced.is_empty()).then_some(synced)})
            .to_string()
    }
    #[test]
    fn takes_the_recording_that_is_playing() {
        let s = song("Radio", "Bershy", 202);
        let first = |json: &str| read_lrclib(json, &s).map(|l| (l.timed, l.lines[0].text.clone()));
        let a = |sec, w: &str| row("Radio", "Bershy", sec, &format!("[00:01.00]{w}"), "p");
        assert_eq!(first(&a(204.0, "x")), Some((true, "x".into())));
        assert_eq!((first(&a(194.0, "x")), first(&a(210.1, "x"))), (Some((true, "x".into())), Some((false, "p".into()))), "further off only the words count");
        assert_eq!(first(&format!("[{},{},{}]", a(200.0, "far"), a(177.0, "other"), a(202.0, "near"))), Some((true, "near".into())));
        // Times beat a closer length; words without them are better than nothing.
        assert_eq!(first(&format!("[{},{}]", row("Radio", "Bershy", 202.0, "", "plain"), a(203.0, "timed"))), Some((true, "timed".into())));
        assert_eq!(first(&row("Radio", "Bershy", 202.0, "", "plain")), Some((false, "plain".into())));
        assert_eq!(first(&row("Radio", "Bershy", 202.0, "nonsense", "plain")), Some((false, "plain".into())));
        assert_eq!((first(&row("Radio Ga Ga", "Bershy", 202.0, "[00:01.00]x", "")), first(&row("Radio", "Queen", 202.0, "[00:01.00]x", ""))), (None, None));
        assert!(first("[]").is_none() && first("{}").is_none() && first("").is_none() && first(r#"{"message":"Failed to find specified track","statusCode":404}"#).is_none());
        // Without a length the names have to do.
        assert!(read_lrclib(&a(500.0, "x"), &song("Radio", "Bershy", 0)).is_some());
        let none = r#"{"trackName":"Clair De Lune","artistName":"Debussy","duration":310.0,"instrumental":true,"plainLyrics":null,"syncedLyrics":null}"#;
        assert!(read_lrclib(none, &song("Clair de Lune", "Debussy", 310)).unwrap().wordless());
    }
    fn unison_says(format: &str, lyrics: &str) -> String {
        serde_json::json!({"success": true, "data": {"videoId": "xTvyyoF_LZY", "song": "Shape of You", "artist": "Ed Sheeran", "lyrics": lyrics, "format": format, "submitter": {"displayName": "omnyx"}}}).to_string()
    }
    #[test]
    fn unison_speaks_three_formats() {
        let s = song("Shape of You", "Ed Sheeran", 3700);
        let l = read_unison(&unison_says("ttml", TTML), &s).unwrap();
        assert_eq!((l.timed, l.lines.len(), l.by.as_str(), l.link.as_str()), (true, 4, "omnyx", "https://unison.betterlyrics.org/song/xTvyyoF_LZY"));
        assert!(read_unison(&unison_says("lrc", "[00:01.00]a"), &s).unwrap().timed);
        assert!(!read_unison(&unison_says("plain", "a\nb"), &s).unwrap().timed);
        assert!(read_unison(&unison_says("else", "a"), &s).is_none());
        assert!(read_unison(&unison_says("ttml", TTML), &song("Shape of You", "Ed Sheeran", 234)).is_none(), "words after the end are of another recording");
        assert!(read_unison(&unison_says("plain", "a"), &song("Perfect", "Ed Sheeran", 234)).is_none());
        assert!(read_unison(r#"{"success":false,"error":"Lyrics not found","code":"NOT_FOUND"}"#, &s).is_none());
        let odd = unison_says("plain", "a").replace("xTvyyoF_LZY", "../x?y");
        assert_eq!(read_unison(&odd, &s).unwrap().link, "https://unison.betterlyrics.org");
    }
    #[test]
    fn addresses() {
        let s = song("Kuzu Kuzu", "Tarkan & Ş", 233);
        assert_eq!(lrclib_get(&s), "https://lrclib.net/api/get?artist_name=Tarkan%20%26%20%C5%9E&track_name=Kuzu%20Kuzu&duration=233");
        assert_eq!(lrclib_search(&s), "https://lrclib.net/api/search?track_name=Kuzu%20Kuzu&artist_name=Tarkan");
        assert_eq!(unison(&song("a", "b", 0)), "https://unison.betterlyrics.org/lyrics?song=a&artist=b");
    }

    type Found = Result<(Option<Lyrics>, bool), ()>;
    /// Who is asked for a song, and what comes of it, when these answers wait.
    fn ask(guesses: &[Song], answers: &[(&str, Result<String, ()>)]) -> (Found, Vec<String>) {
        let mut asked = vec![];
        let r = find(guesses, |u| {
            asked.push(u.split(['?']).next().unwrap().rsplit('/').next().unwrap().to_string());
            answers.iter().find(|a| u.contains(a.0)).map_or(Ok(None), |a| a.1.clone().map(Some))
        });
        (r, asked)
    }
    #[test]
    fn asks_one_after_the_other() {
        let s = [song("Radio", "Bershy", 202)];
        let timed = row("Radio", "Bershy", 202.0, "[00:01.00]x", "");
        let plain = row("Radio", "Bershy", 202.0, "", "x");
        let (r, asked) = ask(&s, &[("api/get", Ok(timed.clone()))]);
        assert!(r.unwrap().0.unwrap().timed && asked == ["get"]);
        // Words without times: perhaps somebody else has them.
        let (r, asked) = ask(&s, &[("api/get", Ok(plain.clone())), ("api/search", Ok(format!("[{timed}]")))]);
        assert!(r.unwrap().0.unwrap().timed && asked == ["get", "search"]);
        let (r, asked) = ask(&s, &[("api/get", Ok(plain.clone()))]);
        let (l, all) = r.unwrap();
        assert!(!l.unwrap().timed && all && asked == ["get", "search", "lyrics"]);
        let (r, _) = ask(&s, &[]);
        assert_eq!(r, Ok((None, true)));
        // Somebody who did not answer may have had them.
        assert_eq!(ask(&s, &[("unison", Err(()))]).0, Err(()));
        let (l, all) = ask(&s, &[("api/get", Ok(plain)), ("unison", Err(()))]).0.unwrap();
        assert!(l.is_some() && !all);
        // The second guess is for when the first leads nowhere.
        let two = [song("Bershy - Radio", "Some label", 202), s[0].clone()];
        let (r, asked) = ask(&two, &[("track_name=Radio&duration", Ok(timed))]);
        assert!(r.unwrap().0.is_some() && asked == ["get", "search", "lyrics", "get"]);
        assert_eq!(ask(&[], &[]).0, Ok((None, true)));
    }
    #[test]
    fn what_was_not_found_is_looked_for_again_some_day() {
        let none = Kept { at: 1000, way: Kept::WAY, ..Default::default() };
        // There are better ways now, for whatever could be better.
        let old = |lyrics| Kept { at: 1000, lyrics, ..Default::default() }.stale(1000);
        assert!(old(None) && old(Lyrics::plain("a", "")) && !old(Some(Lyrics::default())) && !old(Lyrics::synced(lrc("[00:01.00]a"), "")));
        assert!(!none.stale(1000) && !none.stale(1000 + Kept::PATIENCE - 1) && none.stale(1000 + Kept::PATIENCE) && none.stale(0));
        let found = Kept { lyrics: Some(Lyrics::default()), ..none };
        assert!(!found.stale(i64::MAX / 2));
        let text = serde_json::to_string(&found).unwrap();
        assert_eq!(serde_json::from_str::<Kept>(&text).unwrap(), found);
        assert_eq!(serde_json::from_str::<Kept>("{}").unwrap(), Kept::default());
    }
    #[test]
    fn every_song_has_a_file() {
        let n = file_name(&song("Radio", "Bershy", 202));
        assert_eq!(n, file_name(&song("RADIO", "bershy", 202)));
        assert!(n != file_name(&song("Radio", "Bershy", 203)) && n.len() == 21);
    }
    #[test]
    fn writes_delays_the_turkish_way() {
        assert_eq!([0, 5, -5, 10, -125].map(delay), ["0,0 sn", "+0,5 sn", "−0,5 sn", "+1,0 sn", "−12,5 sn"]);
    }
}
