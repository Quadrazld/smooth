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
    /// When its words are sung, if that is known.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<Beat>,
    /// How it sounds, in Latin letters. Not kept.
    #[serde(skip)]
    pub said: Option<Said>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub text: String,
    pub beats: Vec<Beat>,
}
/// So many letters, spaces not counted, that are sung in one go. In milliseconds of the song.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Beat {
    pub at: u32,
    pub time: u32,
    pub letters: usize,
}
impl Line {
    fn new(at: u32, text: String) -> Line {
        Line { at, text, beats: vec![], said: None }
    }
    /// The words to sing along with: as they sound, if they are written in other letters.
    pub fn sung(&self) -> (&str, &[Beat]) {
        self.said.as_ref().map_or((&self.text, &self.beats), |s| (&s.text, &s.beats))
    }
}
pub fn letters(text: &str) -> usize {
    text.chars().filter(|c| !c.is_whitespace()).count()
}

/// What a letter does when it is sung, in seconds from the beginning of its line: it lights up, rises and comes down again.
/// The same as in Aeri, which has it from the browser extension Better Lyrics.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Letter {
    pub lit: f32,
    pub lights: f32,
    pub up: f32,
    pub floats: f32,
}
/// How long a letter is in the air at least, and which part of that it rises.
const FLOAT: f32 = 0.9;
pub const CREST: f32 = 0.4;
/// Without the times of the words, so long for a letter, or less if the line is over sooner: about as most people sing. A guess.
const PACE: f64 = 0.13;

/// The letters of a word that is sung from `at` on, for `time` seconds.
fn wave(at: f32, time: f32, n: usize) -> impl Iterator<Item = Letter> {
    (0..n).map(move |i| {
        if time <= 0.0 {
            return Letter { lit: at, lights: 0.33, up: at, floats: FLOAT };
        }
        let (lit, lights) = (at + time * i as f32 / n as f32, time * (1.0 / n as f32 + 0.1));
        // It is at the top when it is fully lit.
        let slow = lights > FLOAT * CREST;
        let (up, floats) = if slow { (lit, lights / CREST) } else { (lit + lights - FLOAT * CREST, FLOAT) };
        Letter { lit, lights, up, floats }
    })
}

/// What the pill shows of a line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub line: usize,
    pub part: usize,
    /// When this began to be sung, in seconds of the song.
    pub began: f64,
    pub letters: Vec<Letter>,
    /// Seconds for a letter, for when nobody knows more than that.
    pub pace: f32,
    /// How long until it shows something else.
    pub left: Option<f64>,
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

impl Lyrics {
    /// Words are still to come when a song of that length is over: they are of a longer recording, whatever length was given with them.
    pub fn outlasts(&self, seconds: u32) -> bool {
        self.timed && seconds > 0 && self.lines.iter().any(|l| !l.text.trim().is_empty() && l.at / 1000 > seconds + NEAR)
    }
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
    sorted(found.into_iter().map(|(t, text)| Line::new((t - offset).max(0) as u32, text)).collect())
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

/// Reads TTML, the subtitles Unison keeps, with the times of the words where it has them.
pub fn ttml(text: &str) -> Vec<Line> {
    /// A silence longer than this is a break.
    const BREAK: u32 = 5000;
    /// The line being read. The choir behind the singer has words of its own at the same time, which count only if there is nothing else.
    #[derive(Default)]
    struct Open {
        at: u32,
        end: Option<u32>,
        words: String,
        choir: String,
        beats: Vec<Beat>,
    }
    #[derive(Clone, Copy, PartialEq)]
    enum In {
        Song,
        Choir,
        /// Something that is not sung.
        Aside,
    }
    // The head has translations, in tags of the same names.
    let mut rest = text.find("<body").map_or("", |i| &text[i..]);
    let mut out: Vec<Line> = vec![];
    let mut ended = None::<u32>;
    let mut line = None::<Open>;
    // The spans around what is read, with their times.
    let mut spans: Vec<(In, Option<(u32, u32)>)> = vec![];
    while let Some(i) = rest.find('<') {
        let (place, time) = spans.last().copied().unwrap_or((In::Song, None));
        if let Some(l) = line.as_mut().filter(|_| place != In::Aside) {
            let said = plain(&rest[..i]);
            l.choir.push_str(&said);
            if place == In::Song {
                l.words.push_str(&said);
                if let Some((at, end)) = time.filter(|_| letters(&said) > 0) {
                    l.beats.push(Beat { at, time: end.saturating_sub(at).min(60_000), letters: letters(&said) });
                }
            }
        }
        let Some(e) = rest[i..].find('>') else { break };
        let tag = &rest[i + 1..i + e];
        rest = &rest[i + e + 1..];
        let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
        match name {
            "p" if !tag.ends_with('/') => {
                line = attr(tag, "begin").and_then(clock).map(|at| Open { at, end: attr(tag, "end").and_then(clock), ..Default::default() });
                spans.clear();
            }
            "span" if tag.ends_with('/') => {}
            "span" => {
                let role = match attr(tag, "ttm:role") {
                    _ if place == In::Aside => In::Aside,
                    Some("x-translation" | "x-roman") => In::Aside,
                    Some("x-bg") => In::Choir,
                    _ => place,
                };
                let time = attr(tag, "begin").and_then(clock).zip(attr(tag, "end").and_then(clock));
                // No subtitles are nested so deep.
                if spans.len() < 64 {
                    spans.push((role, time));
                }
            }
            _ if tag.starts_with("/span") => drop(spans.pop()),
            _ if tag == "/p" => {
                if let Some(mut l) = line.take().filter(|_| out.len() < MOST) {
                    if let Some(e) = ended.filter(|e| l.at.saturating_sub(*e) > BREAK) {
                        out.push(Line::new(e, String::new()));
                    }
                    let mut words = clean(&l.words);
                    if words.is_empty() {
                        words = clean(&l.choir);
                    }
                    // Times of only some of the words are of no use, nor are those that jump about.
                    let ordered = l.beats.windows(2).all(|w| w[0].at <= w[1].at) && l.beats.first().is_none_or(|b| b.at >= l.at);
                    if !ordered || l.beats.iter().map(|b| b.letters).sum::<usize>() != letters(&words) {
                        l.beats.clear();
                    }
                    out.push(Line { at: l.at, text: words, beats: l.beats, said: None });
                    ended = l.end.filter(|e| *e > l.at);
                }
            }
            "br" => {
                if let Some(l) = &mut line {
                    l.words.push(' ');
                    l.choir.push(' ');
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
        let lines: Vec<Line> = text.lines().map(clean).filter(|l| !l.is_empty()).take(MOST).map(|text| Line::new(0, text)).collect();
        (!lines.is_empty()).then(|| Lyrics { lines, source: source.into(), ..Default::default() })
    }
    /// Are the times of single words known?
    pub fn by_word(&self) -> bool {
        self.lines.iter().any(|l| !l.beats.is_empty())
    }
    pub fn wordless(&self) -> bool {
        self.lines.is_empty()
    }
    /// Where the song has to be for a line to begin, with words that come `late` tenths of a second later.
    pub fn begins(&self, line: usize, late: i32) -> Option<f64> {
        // A hair later, or rounding could leave it in the line before.
        self.lines.get(line).filter(|_| self.timed).map(|l| (l.at as f64 / 1000.0 + late as f64 / 10.0 + 0.005).max(0.0))
    }
    /// When the pill turns to a line, in seconds. A little before it is sung, so that it can be read; but not before the one before is over.
    fn turns(&self, i: usize) -> f64 {
        let at = self.lines[i].at as f64 / 1000.0;
        let over = i.checked_sub(1).and_then(|p| self.lines[p].beats.last()).map(|b| (b.at + b.time) as f64 / 1000.0);
        // Nothing to read in a break.
        let most = if self.lines[i].text.is_empty() { 0.0 } else { 0.35 };
        at - over.map_or(0.15, |o| at - o).clamp(0.1, 0.35).min(most)
    }
    /// How long until the pill turns to the first line.
    pub fn first_in(&self, seconds: f64) -> Option<f64> {
        (self.timed && !self.lines.is_empty()).then(|| (self.turns(0) - seconds).max(0.0))
    }
    /// The line that is sung at that moment, all of it, as it is written.
    pub fn whole(&self, seconds: f64) -> Option<Part> {
        self.part(seconds, |l| (&l.text, &l.beats), |t| vec![letters(t)])
    }
    /// The same as it sounds.
    pub fn along(&self, seconds: f64) -> Option<Part> {
        self.part(seconds, Line::sung, |t| vec![letters(t)])
    }
    /// What the pill shows at that moment, if a line is shown in parts. `parts` tells how many letters each has, spaces not counted.
    pub fn shown(&self, seconds: f64, parts: impl Fn(&str) -> Vec<usize>) -> Option<Part> {
        self.part(seconds, Line::sung, parts)
    }
    /// How many letters a line counts as, and in how many seconds it is sung, when nobody says so.
    fn takes(&self, i: usize, all: usize) -> (f64, f64) {
        let l = &self.lines[i];
        // Before a break the line is over long before the next one begins.
        // As it is written and as it sounds it takes the same time.
        let count = l.said.as_ref().map_or(all, |s| letters(&s.text).max(letters(&l.text))).max(1) as f64;
        let sung = count * SLOWEST;
        (count, self.lines.get(i + 1).map_or(sung, |n| (n.at as f64 / 1000.0 - l.at as f64 / 1000.0).min(sung)))
    }
    /// The words of a line for somebody who draws them elsewhere: when each begins, in milliseconds of the line, how long it takes and
    /// how many letters it has. As it is written, or as it sounds.
    pub fn beats(&self, i: usize, sounds: bool) -> Vec<[i64; 3]> {
        let Some(l) = self.lines.get(i).filter(|_| self.timed) else { return vec![] };
        let (text, beats) = if sounds { l.sung() } else { (l.text.as_str(), l.beats.as_slice()) };
        let all = letters(text);
        if all > 0 && beats.iter().map(|b| b.letters).sum::<usize>() == all {
            return beats.iter().map(|b| [b.at as i64 - l.at as i64, b.time as i64, b.letters as i64]).collect();
        }
        let (count, whole) = self.takes(i, all);
        let ms = pace(count, whole, all) as f64 * 1000.0;
        let mut before = 0;
        let word = |w: &str| {
            let n = letters(w);
            before += n;
            [((before - n) as f64 * ms).round() as i64, (n as f64 * ms).round() as i64, n as i64]
        };
        text.split_whitespace().map(word).collect()
    }
    fn part(&self, seconds: f64, of: impl Fn(&Line) -> (&str, &[Beat]), parts: impl Fn(&str) -> Vec<usize>) -> Option<Part> {
        if !self.timed {
            return None;
        }
        let i = (0..self.lines.partition_point(|l| l.at as f64 / 1000.0 <= seconds + 0.35)).rev().find(|i| self.turns(*i) <= seconds)?;
        let l = &self.lines[i];
        let at = l.at as f64 / 1000.0;
        let next = self.lines.get(i + 1).map(|_| self.turns(i + 1));
        let (text, beats) = of(l);
        let parts = parts(text);
        let all = parts.iter().sum::<usize>();
        let (mut k, mut first, mut began, mut until) = (0, 0, at, next);
        let known: Vec<Letter> = beats.iter().flat_map(|b| wave((b.at as f32 - l.at as f32) / 1000.0, b.time as f32 / 1000.0, b.letters)).collect();
        let known = Some(known).filter(|v| v.len() == all && all > 0);
        let (count, whole) = self.takes(i, all);
        while k + 1 < parts.len() {
            let second = first + parts[k];
            // Nobody may say when that is: then each gets time by its length.
            let turn = match &known {
                Some(v) => at + v[second.min(all - 1)].lit as f64 - 0.1,
                None => at + whole * second as f64 / all.max(1) as f64,
            };
            if turn > seconds {
                until = Some(next.map_or(turn, |n| n.min(turn)));
                break;
            }
            (k, first) = (k + 1, second);
            if known.is_none() {
                began = turn;
            }
        }
        let n = parts.get(k).copied().unwrap_or(0);
        let letters = match known {
            Some(v) => v[first..first + n].to_vec(),
            None => vec![],
        };
        Some(Part { line: i, part: k, began, letters, pace: pace(count, whole, all), left: until.map(|u| (u - seconds).max(0.0)) })
    }
}

/// Seconds for a letter, where there is time enough.
const SLOWEST: f64 = 0.18;

fn pace(count: f64, whole: f64, all: usize) -> f32 {
    (PACE.min(whole * 0.92 / count) * count / all.max(1) as f64) as f32
}

/// The letters of these rows when nobody knows the times of the words: each word gets time by its length.
pub fn guessed(rows: &[String], pace: f32) -> Vec<Letter> {
    let mut before = 0;
    let word = |w| {
        let n = letters(w);
        before += n;
        wave((before - n) as f32 * pace, n as f32 * pace, n)
    };
    rows.iter().flat_map(|r| r.split_whitespace()).flat_map(word).collect()
}

/// Reads the words Aeri keeps of a song, unpacked. They come from up to nine places; the best of them come first, and those with the times
/// of the words are better than any without.
pub fn read_aeri(json: &[u8]) -> Option<Lyrics> {
    let v: Value = serde_json::from_slice(json).ok()?;
    let all = v.get("set")?.get("sources")?.as_array()?;
    let mut read = all.iter().filter_map(aeri_source).collect::<Vec<_>>();
    let best = read.iter().position(|l| l.lines.iter().any(|l| !l.beats.is_empty())).unwrap_or(0);
    (best < read.len()).then(|| read.swap_remove(best))
}
fn aeri_source(s: &Value) -> Option<Lyrics> {
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let ms = |v: &Value, k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0).clamp(0, 36_000_000) as u32;
    if !matches!(text(s, "sync").as_str(), "Word" | "Line") {
        return None;
    }
    let mut lines = vec![];
    let mut ended = 0;
    for l in s.get("lines")?.as_array()?.iter().take(MOST) {
        let at = ms(l, "start");
        if l.get("instrumental").and_then(Value::as_bool) == Some(true) {
            lines.push(Line::new(at, String::new()));
            continue;
        }
        // The choir behind the singer has words of its own at the same time.
        let parts: Vec<&Value> = l.get("parts").and_then(Value::as_array).into_iter().flatten().filter(|p| p.get("bg").and_then(Value::as_bool) != Some(true)).take(500).collect();
        let sung: String = parts.iter().map(|p| text(p, "text")).collect();
        let mut words = clean(&text(l, "text"));
        let mut beats: Vec<Beat> = parts.iter().map(|p| Beat { at: ms(p, "start"), time: ms(p, "dur").min(60_000), letters: letters(&text(p, "text")) }).filter(|b| b.letters > 0).collect();
        if !beats.is_empty() && !words.chars().filter(|c| !c.is_whitespace()).eq(sung.chars().filter(|c| !c.is_whitespace())) {
            words = clean(&sung);
        }
        if words.is_empty() {
            beats.clear();
        }
        ended = ended.max(at.saturating_add(ms(l, "dur")));
        let said = Some(clean(&text(l, "romanization"))).filter(|s| !s.is_empty()).map(|text| Said { text, beats: vec![] });
        lines.push(Line { at, text: words, beats, said });
    }
    // Nobody sings to the end.
    if lines.last().is_some_and(|l| ended > l.at) {
        lines.push(Line::new(ended + 2000, String::new()));
    }
    let provider = text(s, "provider");
    let unison = provider.starts_with("Unison");
    let mut l = Lyrics::synced(sorted(lines), if unison { UNISON } else { "Aeri" })?;
    if let Some(u) = s.get("unison").filter(|_| unison) {
        l.by = u.get("submitter").and_then(|s| s.get(0)).and_then(Value::as_str).unwrap_or_default().into();
        let id = text(u, "video_id");
        l.link = if crate::aeri::is_id(&id) { format!("https://unison.betterlyrics.org/song/{id}") } else { "https://unison.betterlyrics.org".into() };
    }
    Some(l)
}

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
        let timed = Lyrics::synced(lrc(text("syncedLyrics")), LRCLIB).filter(|l| off <= FAR as f64 && !l.outlasts(s.seconds)).map(|l| (0, l));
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
    if l.outlasts(s.seconds) {
        return None;
    }
    l.by = d.get("submitter").map_or(String::new(), |s| text(s, "displayName"));
    let id = text(d, "videoId");
    let safe = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    l.link = if safe { format!("https://unison.betterlyrics.org/song/{id}") } else { "https://unison.betterlyrics.org".into() };
    Some(l)
}

// What is kept.

/// The words of so many songs stay on the disk, and so many bytes of them.
pub const KEPT: usize = 40_000;
pub const KEPT_BYTES: u64 = 200 << 20;
/// Which of the files have to go, as `store::oldest`. A delay that was set by hand (`by_hand`) is work of the user's: those stay.
pub fn to_drop<T: Ord>(files: Vec<(String, u64, T)>, by_hand: impl Fn(&str) -> bool) -> Vec<String> {
    let mut names = crate::store::oldest(files, KEPT, KEPT_BYTES);
    names.retain(|n| !by_hand(n));
    names
}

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
    pub const WAY: u8 = 2;
    /// How long “nobody has them” is believed.
    pub const PATIENCE: i64 = 3 * 86400;
    /// Another try may help.
    pub fn stale(&self, now: i64) -> bool {
        // A clock that was put back must not keep it for years.
        match &self.lyrics {
            None => self.way < Self::WAY || !(0..Self::PATIENCE).contains(&(now - self.at)),
            Some(l) => l.outlasts(self.seconds) || self.way < Self::WAY && !l.by_word() && !l.wordless(),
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

/// Asks until somebody has the words with times. Unison is first, as it often has those of single words. `get` fetches an address: `Ok(None)` if there is no such thing.
/// `Err` if the search was cut short and found nothing. The flag tells whether everybody could be asked.
pub fn find<E>(guesses: &[Song], mut get: impl FnMut(&str) -> Result<Option<String>, E>) -> Result<(Option<Lyrics>, bool), E> {
    let mut spare = None::<Lyrics>;
    let mut failed = None;
    for s in guesses {
        type Read = fn(&str, &Song) -> Option<Lyrics>;
        let asks: [(String, Read); 3] = [(unison(s), read_unison), (lrclib_get(s), read_lrclib), (lrclib_search(s), read_lrclib)];
        for (url, read) in asks {
            match get(&url) {
                Ok(t) => match t.and_then(|t| read(&t, s)) {
                    Some(l) if l.timed => return Ok((Some(l), failed.is_none())),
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
    fn the_words_we_keep_never_take_much_room() {
        let some = |n: usize, size: u64| (0..n).map(|i| (i.to_string(), size, i)).collect::<Vec<_>>();
        assert!(to_drop(some(20_000, 7000), |_| false).is_empty());
        assert_eq!(to_drop(some(super::KEPT + 3, 10), |_| false), ["2", "1", "0"], "the oldest go");
        assert_eq!(to_drop(some(203, 1 << 20), |_| false), ["2", "1", "0"], "200 MB");
        assert_eq!(to_drop(some(203, 1 << 20), |n| n == "1"), ["2", "0"], "what was set by hand stays");
    }
    #[test]
    fn reads_lines_with_times() {
        let l = lrc("[00:26.03] Bak\n[00:29.05] Kırıldı kolum kanadım\n[01:02.5]Vur\n[1:03]Son\n[00:01.234] İlk\n");
        assert_eq!(show(&l), [(1234, "İlk"), (26030, "Bak"), (29050, "Kırıldı kolum kanadım"), (62500, "Vur"), (63000, "Son")]);
        assert_eq!(show(&lrc("[00:12:50]a\r\n[100:00.00]b\r\n")), [(12500, "a"), (6_000_000, "b")]);
        assert_eq!(show(&lrc("\u{feff}[00:01.00]a")), [(1000, "a")]);
    }
    #[test]
    fn words_of_a_longer_recording_are_left_out() {
        let one = |last: &str| format!(r#"{{"trackName":"Yol","artistName":"Ada","duration":247,"plainLyrics":"a","syncedLyrics":"[00:14.00] a\n[{last}] b\n[09:00.00]"}}"#);
        let s = song("Yol", "Ada", 247);
        let both = format!("[{},{}]", one("04:38.16"), one("03:51.01"));
        assert_eq!(read_lrclib(&both, &s).unwrap().lines[1].at, 231_010);
        // Alone, only the text of it is of use.
        assert!(!read_lrclib(&one("04:38.16"), &s).unwrap().timed);
        let l = Lyrics::synced(lrc("[00:28.14] a\n[04:38.16] b"), LRCLIB);
        let kept = |seconds| Kept { seconds, way: Kept::WAY, lyrics: l.clone(), ..Default::default() };
        assert!(kept(247).stale(0) && !kept(291).stale(0) && !kept(0).stale(0));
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
        let at = |s| l.whole(s).map(|p| p.line);
        assert_eq!([at(-5.0), at(0.0), at(9.8)], [None; 3]);
        assert_eq!([at(10.0), at(19.8), at(20.0), at(29.0), at(30.0), at(1e9)], [Some(0), Some(0), Some(2), Some(2), Some(3), Some(3)]);
        // It turns to a line a little before that is sung.
        let left = |s| l.whole(s).unwrap().left.map(|x| (x * 100.0).round());
        assert_eq!([left(10.0), left(25.0), left(30.0)], [Some(985.0), Some(485.0), None]);
        assert_eq!(l.whole(12.0).unwrap().began, 10.0);
        for late in [-20, 0, 7, 15] {
            assert_eq!(at(l.begins(3, late).unwrap() - late as f64 / 10.0), Some(3));
        }
        assert_eq!((l.begins(0, -200), l.begins(4, 0)), (Some(0.0), None));
        // With a delay the song may not have begun yet.
        assert_eq!(l.first_in(-2.0).map(f64::round), Some(12.0));
        let p = Lyrics::plain("a\n\n b  c \n♪\n", "x").unwrap();
        assert_eq!((show(&p.lines), p.whole(50.0), p.first_in(0.0)), (vec![(0, "a"), (0, "b c")], None, None));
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
    /// Which line and part, and how long until something else is shown.
    fn shows(l: &Lyrics, s: f64, parts: &[usize]) -> Option<(usize, usize, Option<f64>)> {
        l.shown(s, |_| parts.to_vec()).map(|p| (p.line, p.part, p.left.map(|x| (x * 100.0).round() / 100.0)))
    }
    #[test]
    fn parts_of_a_line_share_its_time() {
        let l = Lyrics::synced(lrc("[00:10.00]a\n[00:14.00]b\n[01:00.00]c"), "x").unwrap();
        // A line is there a little before it is sung.
        assert_eq!((shows(&l, 9.8, &[1]), l.first_in(9.0).map(|x| x > 0.8 && x < 0.9)), (None, Some(true)));
        assert_eq!([shows(&l, 9.9, &[30, 10]), shows(&l, 12.0, &[30, 10]), shows(&l, 13.5, &[30, 10])], [Some((0, 0, Some(3.1))), Some((0, 0, Some(1.0))), Some((0, 1, Some(0.35)))]);
        // A break follows: 40 letters do not take 46 seconds.
        assert_eq!([shows(&l, 14.0, &[20, 20]), shows(&l, 18.0, &[20, 20])], [Some((1, 0, Some(3.6))), Some((1, 1, Some(41.85)))]);
        assert_eq!(l.shown(18.0, |_| vec![20, 20]).unwrap().began, 17.6, "the second part begins anew");
        // The last line has no next one.
        assert_eq!([shows(&l, 60.0, &[20, 20]), shows(&l, 99.0, &[20, 20])], [Some((2, 0, Some(3.6))), Some((2, 1, None))]);
        assert_eq!([shows(&l, 12.0, &[40]), shows(&l, 12.0, &[]), shows(&l, 0.0, &[1, 1])], [Some((0, 0, Some(1.85))), Some((0, 0, Some(1.85))), None]);
        assert_eq!((Lyrics::plain("a", "x").unwrap().shown(5.0, |_| vec![1]), Lyrics::default().first_in(1.0)), (None, None));
    }
    #[test]
    fn letters_light_up_one_after_the_other_and_are_at_the_top_then() {
        let v: Vec<Letter> = wave(1.0, 0.4, 4).collect();
        assert!(v.windows(2).all(|w| (w[1].lit - w[0].lit - 0.1).abs() < 1e-5));
        assert!(v.iter().all(|l| (l.up + l.floats * CREST - l.lit - l.lights).abs() < 1e-5 && l.floats == FLOAT));
        // One that is held rises as slowly.
        let l = wave(0.0, 10.0, 2).next().unwrap();
        assert!(l.up == 0.0 && l.floats > 10.0);
        let q = guessed(&["ab c".into(), "d".into()], 0.1);
        assert_eq!(q.iter().map(|l| (l.lit * 100.0).round()).collect::<Vec<_>>(), [0.0, 10.0, 20.0, 30.0]);
        // Nobody takes longer than the line, nor half a minute for it.
        let l = Lyrics::synced(lrc("[00:10.00]a\n[00:12.00]b\n[01:00.00]c"), "x").unwrap();
        assert!((l.shown(10.5, |_| vec![40]).unwrap().pace - 0.046).abs() < 1e-3 && l.shown(13.0, |_| vec![40]).unwrap().pace == PACE as f32);
        assert_eq!(wave(0.0, 1.0, 0).count(), 0);
        // For the phone: the same times, whether they are known or not.
        let l = Lyrics::synced(lrc("[00:10.00]ab c\n[00:20.00]"), "x").unwrap();
        assert_eq!((l.beats(0, false), l.beats(1, false).len(), l.beats(9, true).len()), (vec![[0, 260, 2], [260, 130, 1]], 0, 0));
        assert_eq!(read_aeri(KEPT.as_bytes()).unwrap().beats(1, false), [[0, 500, 4], [500, 1500, 3]]);
    }

    // The shape of a file of Aeri's; made up otherwise.
    const KEPT: &str = r#"{"version":2,"video_id":"abc","set":{"sources":[
        {"sync":"Line","provider":"BLyricsSynced","lines":[{"start":1000,"dur":2000,"text":"No","parts":[]}]},
        {"sync":"None","provider":"LrclibPlain","lines":[{"start":0,"dur":0,"text":"No","parts":[]}]},
        {"sync":"Word","provider":"UnisonRich","unison":{"video_id":"abc-1","submitter":["Omnyx","k"]},"lines":[
            {"start":0,"dur":9000,"text":"","parts":[],"instrumental":true},
            {"start":10000,"dur":2000,"text":"Uzun yol (oh)","parts":[{"start":10000,"dur":500,"text":"Uzun ","bg":false},{"start":10500,"dur":1500,"text":"yol","bg":false},{"start":11000,"dur":500,"text":"(oh)","bg":true}]},
            {"start":13000,"dur":1000,"text":"Son","parts":[{"start":-5,"dur":99999999,"text":"Son","bg":false}]}]}]}}"#;
    #[test]
    fn reads_what_aeri_keeps() {
        let l = read_aeri(KEPT.as_bytes()).unwrap();
        assert_eq!(show(&l.lines), [(0, ""), (10000, "Uzun yol"), (13000, "Son"), (16000, "")]);
        assert_eq!((l.source.as_str(), l.by.as_str(), l.link.as_str(), l.timed), (UNISON, "Omnyx", "https://unison.betterlyrics.org/song/abc-1", true));
        assert_eq!(l.lines[1].beats, [Beat { at: 10000, time: 500, letters: 4 }, Beat { at: 10500, time: 1500, letters: 3 }]);
        // With the times of the words the second part comes when its first letter does.
        let p = l.shown(10.0, |_| vec![4, 3]).unwrap();
        assert_eq!((p.line, p.part, p.letters.len(), p.left.map(|x| (x * 10.0).round())), (1, 0, 4, Some(4.0)));
        let p = l.shown(10.6, |_| vec![4, 3]).unwrap();
        assert_eq!((p.part, p.began, p.letters[0].lit), (1, 10.0, 0.5));
        for bad in ["", "{}", "[]", r#"{"set":{"sources":[{}]}}"#, r#"{"set":{"sources":[{"sync":"Line","lines":[{"text":7}]}]}}"#] {
            assert_eq!(read_aeri(bad.as_bytes()), None);
        }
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
        assert_eq!(show(&ttml(TTML)), [(9777, "Rock & roll"), (12500, "So yes"), (14109, ""), (3_680_500, "Late one")]);
        assert!(ttml(TTML).iter().all(|l| l.beats.is_empty()), "only some words have times");
        let timed = |inside: &str| ttml(&format!("<body><p begin=\"1.0\" end=\"3.0\">{inside}</p>")).remove(0);
        let l = timed(
            r#"<span begin="1.0" end="1.5">Rock</span> <span begin="1.5" end="2.0">&amp; ro</span><span ttm:role="x-bg"><span begin="1.2" end="1.4">(oh)</span></span><span begin="2.0" end="3.0">ll</span>"#,
        );
        let beat = |at, time, letters| Beat { at, time, letters };
        assert_eq!((l.text.as_str(), l.beats), ("Rock & roll", vec![beat(1000, 500, 4), beat(1500, 500, 3), beat(2000, 1000, 2)]));
        assert_eq!(timed(r#"<span ttm:role="x-bg"><span begin="1.2" end="1.4">(oh)</span></span>"#).text, "(oh)", "only the choir");
        assert!(timed(r#"<span begin="2.0" end="2.5">a</span> <span begin="1.0" end="1.5">b</span>"#).beats.is_empty());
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
        assert!(r.unwrap().0.unwrap().timed && asked == ["lyrics", "get"]);
        // Words without times: perhaps somebody else has them.
        let (r, asked) = ask(&s, &[("api/get", Ok(plain.clone())), ("api/search", Ok(format!("[{timed}]")))]);
        assert!(r.unwrap().0.unwrap().timed && asked == ["lyrics", "get", "search"]);
        let (r, asked) = ask(&s, &[("api/get", Ok(plain.clone()))]);
        let (l, all) = r.unwrap();
        assert!(!l.unwrap().timed && all && asked == ["lyrics", "get", "search"]);
        let (r, _) = ask(&s, &[]);
        assert_eq!(r, Ok((None, true)));
        // Whoever has the times of the words is enough.
        let (r, asked) = ask(&[song("Shape of You", "Ed Sheeran", 3700)], &[("unison", Ok(unison_says("ttml", TTML)))]);
        assert!(r.unwrap().0.unwrap().timed && asked == ["lyrics"]);
        // Somebody who did not answer may have had them.
        assert_eq!(ask(&s, &[("unison", Err(()))]).0, Err(()));
        let (l, all) = ask(&s, &[("api/get", Ok(plain)), ("unison", Err(()))]).0.unwrap();
        assert!(l.is_some() && !all);
        // The second guess is for when the first leads nowhere.
        let two = [song("Bershy - Radio", "Some label", 202), s[0].clone()];
        let (r, asked) = ask(&two, &[("track_name=Radio&duration", Ok(timed))]);
        assert!(r.unwrap().0.is_some() && asked == ["lyrics", "get", "search", "lyrics", "get"]);
        assert_eq!(ask(&[], &[]).0, Ok((None, true)));
    }
    #[test]
    fn what_was_not_found_is_looked_for_again_some_day() {
        let none = Kept { at: 1000, way: Kept::WAY, ..Default::default() };
        // There are better ways now, for whatever could be better.
        let old = |lyrics| Kept { at: 1000, lyrics, ..Default::default() }.stale(1000);
        assert!(old(None) && old(Lyrics::plain("a", "")) && !old(Some(Lyrics::default())) && old(Lyrics::synced(lrc("[00:01.00]a"), "")));
        let words = ttml(r#"<body><p begin="1.0"><span begin="1.0" end="2.0">a</span></p>"#);
        assert!(!old(Lyrics::synced(words.clone(), "")));
        let kept = Kept { lyrics: Lyrics::synced(words, ""), ..Default::default() };
        assert_eq!(serde_json::from_str::<Kept>(&serde_json::to_string(&kept).unwrap()).unwrap(), kept);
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
