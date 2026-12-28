//! What has to be paid and when, from a table of Excel the user keeps. It is only read, and only on this computer.
use crate::date::Date;
use std::collections::HashMap;

/// Larger files are no such table.
pub const LARGEST: u64 = 4 << 20;
const UNPACKED: usize = 24 << 20;
const MOST: usize = 2000;
/// So many days before one is due it is spoken of.
pub const SOON: i64 = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct Payment {
    pub name: String,
    pub day: Date,
    pub paid: bool,
    pub note: String,
    /// When the user means to pay it instead. The table knows nothing of that.
    pub later: Option<Date>,
}
impl Payment {
    /// When it is spoken of.
    pub fn due(&self) -> Date {
        self.later.unwrap_or(self.day)
    }
    /// The days of the calendar it is on: its own, and the one it was put off to.
    pub fn is_on(&self, day: Date) -> bool {
        self.day == day || !self.paid && self.later == Some(day)
    }
    /// How it stands, for one of those days.
    pub fn said(&self, on: Date, today: Date) -> String {
        match self.due().days() - today.days() {
            _ if self.paid => "ödendi",
            _ if on != self.due() => return format!("ertelendi: {}", crate::i18n::short_date(self.due())),
            ..0 => "gecikti",
            0 => "bugün",
            _ => "ödenecek",
        }
        .to_string()
    }
}
/// One that was put off. The name and the day are those of the table, so that next month's is another one.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Later {
    pub name: String,
    pub day: Date,
    pub to: Date,
}
/// Puts off what was put off, and returns what still matters of the list: what is not paid.
pub fn put_off(all: &mut [Payment], list: &[Later]) -> Vec<Later> {
    for p in all.iter_mut() {
        p.later = list.iter().rev().find(|l| !p.paid && l.name == p.name && l.day == p.day).map(|l| l.to);
    }
    all.iter().filter_map(|p| Some(Later { name: p.name.clone(), day: p.day, to: p.later? })).collect()
}

/// One file out of an archive.
fn unpack(zip: &[u8], name: &str) -> Option<Vec<u8>> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(zip.get(i..i + 2)?.try_into().ok()?) as usize);
    let u32_at = |i: usize| Some(u32::from_le_bytes(zip.get(i..i + 4)?.try_into().ok()?) as usize);
    // The list of files is at the end, where only a comment may follow it.
    let end = (zip.len().saturating_sub(22 + 0xffff)..=zip.len().checked_sub(22)?).rev().find(|i| zip[*i..].starts_with(b"PK\x05\x06"))?;
    let mut at = u32_at(end + 16)?;
    for _ in 0..u16_at(end + 10)? {
        if !zip.get(at..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (kind, packed, size) = (u16_at(at + 10)?, u32_at(at + 20)?, u32_at(at + 24)?);
        let (n, extra, comment, from) = (u16_at(at + 28)?, u16_at(at + 30)?, u16_at(at + 32)?, u32_at(at + 42)?);
        if zip.get(at + 46..at + 46 + n)? == name.as_bytes() {
            let start = from + 30 + u16_at(from + 26)? + u16_at(from + 28)?;
            let data = zip.get(start..start.checked_add(packed)?)?;
            let out = match kind {
                0 => data.to_vec(),
                8 => crate::gzip::inflate(data, UNPACKED)?,
                _ => return None,
            };
            return Some(out).filter(|o| o.len() == size);
        }
        at += 46 + n + extra + comment;
    }
    None
}

fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out += &rest[..i];
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|e| *e < 12) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let number = name.strip_prefix("#x").map(|h| u32::from_str_radix(h, 16)).or_else(|| name.strip_prefix('#').map(str::parse));
        match name {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => out.extend(number.and_then(Result::ok).and_then(char::from_u32)),
        }
        rest = &rest[end + 1..];
    }
    out += rest;
    out
}
/// What stands between the tags of that name.
fn inner<'a>(s: &'a str, tag: &'a str) -> impl Iterator<Item = &'a str> {
    let mut rest = s;
    std::iter::from_fn(move || loop {
        let i = rest.find('<')?;
        rest = &rest[i + 1..];
        let Some(after) = rest.strip_prefix(tag).filter(|r| r.starts_with([' ', '>', '/'])) else { continue };
        let head = after.find('>')?;
        rest = &after[head + 1..];
        if after[..head].ends_with('/') {
            return Some("");
        }
        let mut from = 0;
        loop {
            let e = from + rest[from..].find("</")?;
            if rest[e + 2..].strip_prefix(tag).is_some_and(|r| r.starts_with('>')) {
                let text = &rest[..e];
                rest = &rest[e + 2..];
                return Some(text);
            }
            from = e + 2;
        }
    })
}
fn words(s: &str) -> String {
    let all: String = inner(s, "t").map(plain).collect();
    all.chars().map(|c| if c.is_control() { ' ' } else { c }).take(120).collect::<String>().trim().to_owned()
}
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    tag.split_ascii_whitespace().find_map(|a| a.strip_prefix(name)?.strip_prefix("=\"")?.split('"').next())
}

/// The table on the first page: a row with the words Ödeme, Tarih and Durum, and below it what they say. Such a row may come again.
pub fn read(file: &[u8]) -> Option<Vec<Payment>> {
    let text = |name| unpack(file, name).and_then(|b| String::from_utf8(b).ok());
    let page = text("xl/worksheets/sheet1.xml")?;
    let shared: Vec<String> = text("xl/sharedStrings.xml").map(|t| inner(&t, "si").map(words).collect()).unwrap_or_default();
    let mut heads: Option<HashMap<String, &'static str>> = None;
    let mut out = vec![];
    for row in inner(&page, "row") {
        let mut cells: HashMap<String, String> = HashMap::new();
        for cell in row.split("<c ").skip(1) {
            let Some((tag, rest)) = cell.split_once('>') else { continue };
            let Some(column) = attribute(tag, "r").map(|r| r.trim_end_matches(|c: char| c.is_ascii_digit())) else { continue };
            let value = if tag.ends_with('/') { "" } else { inner(rest, "v").next().unwrap_or("") };
            let said = match attribute(tag, "t") {
                Some("s") => value.parse().ok().and_then(|i: usize| shared.get(i).cloned()).unwrap_or_default(),
                Some("inlineStr") => words(rest),
                _ => plain(value).trim().to_owned(),
            };
            if !said.is_empty() {
                cells.insert(column.to_owned(), said);
            }
        }
        let known: HashMap<String, &'static str> = cells.iter().filter_map(|(c, s)| Some((c.clone(), ["Ödeme", "Tarih", "Durum", "Not"].into_iter().find(|h| h == s)?))).collect();
        if ["Ödeme", "Tarih", "Durum"].iter().all(|h| known.values().any(|k| k == h)) {
            heads = Some(known);
            continue;
        }
        let Some(heads) = &heads else { continue };
        let get = |h: &str| cells.iter().find(|(c, _)| heads.get(*c) == Some(&h)).map(|c| c.1.as_str());
        let (Some(name), Some(day)) = (get("Ödeme"), get("Tarih").and_then(day)) else { continue };
        if out.len() < MOST {
            out.push(Payment { name: name.to_owned(), day, paid: get("Durum") == Some("Ödendi"), note: get("Not").unwrap_or("").to_owned(), later: None });
        }
    }
    heads?;
    out.sort_by_key(|p| p.day.days());
    Some(out)
}
/// Excel counts days.
fn day(s: &str) -> Option<Date> {
    let n = s.parse::<f64>().ok().filter(|n| (36_526.0..73_051.0).contains(n))?;
    Some(Date::from_days(Date::new(1899, 12, 30).days() + n as i64))
}

/// Said at nine, noon, three, six and nine: the first time that day all of it, then only what cannot wait until tomorrow. `None` at night.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round(i64);
impl Round {
    pub const FIRST: Round = Round(0);
    pub fn at(minutes: i64) -> Option<Round> {
        (minutes >= 540).then(|| Round(((minutes - 540) / 180).min(4)))
    }
    /// What to remember of having said it.
    pub fn key(self, day: Date) -> String {
        format!("{} {}", day.key(), self.0)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub title: String,
    pub body: String,
    pub count: usize,
    /// Late, or due today.
    pub urgent: bool,
    /// Of the first one.
    pub day: Date,
}
impl Notice {
    /// To see what one looks like when there is nothing to pay.
    pub fn example(today: Date) -> Notice {
        Notice { title: "Ödemeler: 1 bugün, 1 yarın".into(), body: "Örnek ödeme, Örnek kira (yarın)".into(), count: 2, urgent: true, day: today }
    }
}
/// What was said of them last, and what of that the user has looked at. Both are keys of rounds.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Told {
    pub said: String,
    pub seen: String,
    pub later: Vec<Later>,
}
/// `last`: the key of what was said last, or seen last.
pub fn notice(all: &[Payment], today: Date, round: Round, last: &str) -> Option<Notice> {
    // Whoever comes home in the afternoon has not heard of the rest yet.
    let first = !last.starts_with(&today.key());
    if last == round.key(today) {
        return None;
    }
    let left = |p: &&Payment| !p.paid;
    let days = |p: &Payment| p.due().days() - today.days();
    let group = |from: i64, to: i64| {
        let mut v: Vec<_> = all.iter().filter(left).filter(|p| (from..=to).contains(&days(p))).collect();
        v.sort_by_key(|p| p.due());
        v
    };
    let (late, now, soon) = (group(i64::MIN, -1), group(0, 0), if first { group(1, SOON) } else { vec![] });
    // Whoever chose a day wants to hear of it on that day.
    let soon: Vec<_> = soon.into_iter().filter(|p| p.later.is_none()).collect();
    let mut title = vec![];
    let mut body = vec![];
    for (some, what) in [(&late, "gecikti"), (&now, "bugün"), (&soon, "yarın")] {
        if !some.is_empty() {
            title.push(format!("{} {what}", some.len()));
            let named = |p: &&Payment| match days(p) {
                1 => format!("{} (yarın)", p.name),
                _ => p.name.clone(),
            };
            body.extend(some.iter().map(named));
        }
    }
    let day = late.iter().chain(&now).chain(&soon).next()?.due();
    Some(Notice { title: format!("Ödemeler: {}", title.join(", ")), body: body.join(", "), count: body.len(), urgent: !late.is_empty() || !now.is_empty(), day })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stored, not packed. `gzip` has tests of its own.
    fn zip(files: &[(&str, &str)]) -> Vec<u8> {
        let (mut out, mut list) = (vec![], vec![]);
        for (name, text) in files {
            let at = out.len() as u32;
            let n = (text.len() as u32).to_le_bytes();
            let mut middle = vec![0; 4];
            middle.extend([n, n].concat());
            middle.extend((name.len() as u16).to_le_bytes());
            middle.extend([0, 0]);
            out.extend(b"PK\x03\x04\x14\0\0\0\0\0\0\0\0\0");
            out.extend(&middle);
            out.extend(name.as_bytes());
            out.extend(text.as_bytes());
            list.extend(b"PK\x01\x02\x14\0\x14\0\0\0\0\0\0\0\0\0");
            list.extend(&middle);
            list.extend([0; 10]);
            list.extend(at.to_le_bytes());
            list.extend(name.as_bytes());
        }
        let at = out.len() as u32;
        out.extend(&list);
        out.extend(b"PK\x05\x06\0\0\0\0");
        out.extend([(files.len() as u16).to_le_bytes(); 2].concat());
        out.extend((list.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        out.extend([0, 0]);
        out
    }
    fn table() -> Vec<u8> {
        let strings = ["Ödeme", "Tarih", "Durum", "Not", "Ev &amp; Bahçe", "Ödendi", "Ödenmedi", "Kart"].map(|s| format!("<si><t xml:space=\"preserve\">{s}</t></si>")).concat();
        let head = "<row r=\"5\"><c r=\"A5\" t=\"s\"><v>0</v></c><c r=\"B5\" t=\"s\"><v>1</v></c><c r=\"C5\" t=\"s\"><v>2</v></c><c r=\"D5\" t=\"s\"><v>3</v></c></row>";
        let line = |r: u32, name: u32, day: u32, paid: u32| {
            format!("<row r=\"{r}\"><c r=\"A{r}\" s=\"2\" t=\"s\"><v>{name}</v></c><c r=\"B{r}\"><v>{day}</v></c><c r=\"C{r}\" t=\"s\"><v>{paid}</v></c><c r=\"D{r}\" s=\"2\"/><c r=\"E{r}\" t=\"str\"><f>IF(1&lt;2,1)</f><v/></c></row>")
        };
        let page = format!(
            "<worksheet><cols><col min=\"1\"/></cols><sheetData><row r=\"1\"/>{head}{}{}{}</sheetData></worksheet>",
            line(6, 7, 46296, 6),
            line(7, 4, 46266, 5),
            "<row r=\"8\"><c r=\"A8\" t=\"s\"><v>4</v></c></row>"
        );
        zip(&[("a.xml", "x"), ("xl/sharedStrings.xml", &format!("<sst>{strings}</sst>")), ("xl/worksheets/sheet1.xml", &page)])
    }
    #[test]
    fn reads_the_table() {
        let all = read(&table()).unwrap();
        let of = |name: &str, day, paid| Payment { name: name.into(), day, paid, note: String::new(), later: None };
        assert_eq!(all, [of("Ev & Bahçe", Date::new(2026, 9, 1), true), of("Kart", Date::new(2026, 10, 1), false)]);
    }
    #[test]
    fn what_is_broken_is_no_table() {
        let good = table();
        for n in 0..good.len() {
            let _ = read(&good[..n]);
            let mut bad = good.clone();
            bad[n] ^= 0x5a;
            let _ = read(&bad);
        }
        assert_eq!(read(b""), None);
        assert_eq!(read(&zip(&[("xl/worksheets/sheet1.xml", "<row r=\"1\"><c r=\"A1\"><v>3</v></c></row>")])), None);
    }
    #[test]
    fn speaks_of_what_is_due() {
        let today = Date::new(2026, 12, 28);
        let p = |name: &str, in_days, paid| Payment { name: name.into(), day: today.add(in_days), paid, note: String::new(), later: None };
        let all = [p("Eski", -9, true), p("Su", -2, false), p("Kira", 0, false), p("Kart", 1, false), p("Sigorta", 3, false), p("Kredi", 4, false)];
        let say = |round, last: &str| notice(&all, today, round, last);
        let morning = say(Round::FIRST, "2026-12-27 1").unwrap();
        let body = "Su, Kira, Kart (yarın)".to_string();
        assert_eq!(morning, Notice { title: "Ödemeler: 1 gecikti, 1 bugün, 1 yarın".into(), body, count: 3, urgent: true, day: today.add(-2) });
        let said = Round::FIRST.key(today);
        assert_eq!(say(Round::FIRST, &said), None);
        assert_eq!(say(Round(1), &said).unwrap().title, "Ödemeler: 1 gecikti, 1 bugün");
        assert_eq!(say(Round(1), "").unwrap(), morning, "not heard this morning");
        assert_eq!(notice(&all[..1], today, Round::FIRST, ""), None);
        // Until it is paid it is said again, and not in the night.
        assert_eq!([0, 539, 540, 719, 720, 1080, 1259, 1260, 1439].map(|m| Round::at(m).map(|r| r.0)), [None, None, Some(0), Some(0), Some(1), Some(3), Some(3), Some(4), Some(4)]);
        assert_eq!((1..5).filter(|n| notice(&all, today, Round(*n), &Round(n - 1).key(today)).is_some_and(|n| n.count == 2)).count(), 4);
        assert_eq!(all.each_ref().map(|p| p.said(p.day, today))[..4], ["ödendi", "gecikti", "bugün", "ödenecek"]);
    }
    #[test]
    fn waits_until_the_day_it_was_put_off_to() {
        let (day, to) = (Date::new(2026, 12, 30), Date::new(2027, 1, 5));
        let p = |name: &str, day, paid| Payment { name: name.into(), day, paid, note: String::new(), later: None };
        let mut all = [p("Sigorta", day, false), p("Sigorta", day.add(31), false), p("Kira", day, true)];
        let list = [Later { name: "Sigorta".into(), day, to: day.add(1) }, Later { name: "Sigorta".into(), day, to }, Later { name: "Kira".into(), day, to }];
        assert_eq!(put_off(&mut all, &list), list[1..2], "the last word counts, and what is paid is done");
        assert_eq!(all.each_ref().map(|p| p.later), [Some(to), None, None]);
        for quiet in [day, day.add(1), to.add(-1)] {
            assert_eq!(notice(&all, quiet, Round::FIRST, ""), None, "{quiet:?}");
        }
        let n = notice(&all, to, Round::FIRST, "").unwrap();
        assert!(n.urgent && n.day == to);
        assert_eq!(notice(&all, to.add(1), Round::FIRST, "").unwrap().title, "Ödemeler: 1 gecikti");
        assert!(all[0].is_on(day) && all[0].is_on(to) && !all[0].is_on(day.add(1)));
        assert!(all[0].said(day, day).starts_with("ertelendi: ") && all[0].said(to, to) == "bugün");
        assert!(put_off(&mut all, &[]).is_empty() && all[0].later.is_none());
    }
}
