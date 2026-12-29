//! How words in Greek, Cyrillic or Korean letters sound, written the way Turkish is. In these alphabets the letters say it; where they do
//! not, as in Japanese, Chinese or Arabic, the words stay as they are, unless whoever had them knows it.
use crate::lyrics::{letters, Beat, Lyrics, Said};

/// Finds out how the lines sound that are written in other letters. The times of the words go along.
pub fn read(l: &mut Lyrics) {
    let speech = Speech::of(l.lines.iter().map(|l| l.text.as_str()));
    for line in &mut l.lines {
        let given = line.said.take();
        line.said = if line.text.chars().any(known) {
            let heard = sounds(&line.text, speech);
            Some(Said { beats: carry(&line.text, &heard, &line.beats), text: heard.concat() })
        } else {
            // Nobody says which part of it belongs to which word.
            given.filter(|s| line.text.chars().any(foreign) && !s.text.chars().any(foreign)).map(|s| Said { beats: spread(&line.text, &s.text, &line.beats), ..s })
        };
    }
}
/// Leaves only what is written.
pub fn forget(l: &mut Lyrics) {
    l.lines.iter_mut().for_each(|l| l.said = None);
}
fn greek(c: char) -> bool {
    matches!(c, '\u{370}'..='\u{3ff}' | '\u{1f00}'..='\u{1fff}')
}
fn cyrillic(c: char) -> bool {
    matches!(c, '\u{400}'..='\u{4ff}')
}
fn hangul(c: char) -> bool {
    matches!(c, '\u{ac00}'..='\u{d7a3}')
}
fn known(c: char) -> bool {
    greek(c) || cyrillic(c) || hangul(c)
}
/// A letter that is not a Latin one.
fn foreign(c: char) -> bool {
    c.is_alphabetic() && c > '\u{36f}' && !matches!(c, '\u{1e00}'..='\u{1eff}')
}

/// Which language the Cyrillic letters are read in; some sound different from one to the other.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Speech {
    Russian,
    Ukrainian,
    Bulgarian,
    Serbian,
}
impl Speech {
    fn of<'a>(lines: impl Iterator<Item = &'a str> + Clone) -> Speech {
        let has = |some: &str| lines.clone().flat_map(str::chars).any(|c| some.contains(c.to_lowercase().next().unwrap_or(c)));
        if has("іїєґ") {
            Speech::Ukrainian
        } else if has("јљњћђџ") {
            Speech::Serbian
        } else if has("ъ") && !has("ыэё") {
            Speech::Bulgarian
        } else {
            Speech::Russian
        }
    }
}

/// What each character of a line gives; nothing for one that only changes its neighbour.
fn sounds(text: &str, speech: Speech) -> Vec<String> {
    let all: Vec<char> = text.chars().collect();
    let low: Vec<char> = all.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let mut out: Vec<String> = Vec::with_capacity(all.len());
    let mut i = 0;
    while i < all.len() {
        let kind = [greek, cyrillic, hangul].into_iter().find(|k| k(all[i]));
        let Some(kind) = kind else {
            out.push(all[i].into());
            i += 1;
            continue;
        };
        // Ukrainian has a mark within its words that parts two sounds.
        let mark = |n: usize| matches!(all[n], '\'' | '’' | 'ʼ') && n > i && cyrillic(all[n - 1]) && all.get(n + 1).is_some_and(|c| cyrillic(*c));
        let end = (i..all.len()).find(|n| !kind(all[*n]) && !mark(*n)).unwrap_or(all.len());
        let word = &low[i..end];
        let heard = if greek(all[i]) {
            greek_word(word)
        } else if cyrillic(all[i]) {
            cyrillic_word(word, speech)
        } else {
            korean_word(word)
        };
        out.extend(heard.into_iter().zip(&all[i..end]).map(|(h, c)| if c.is_uppercase() { large(&h) } else { h }));
        i = end;
    }
    out
}
/// The first letter as a capital one, as in Turkish.
fn large(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some('i') => format!("İ{}", c.as_str()),
        Some('ı') => format!("I{}", c.as_str()),
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The letter without its accent, whether it had one, and whether it stands apart from the one before (ϊ, ϋ).
fn bare(c: char) -> (char, bool, bool) {
    match c {
        'ά' => ('α', true, false),
        'έ' => ('ε', true, false),
        'ή' => ('η', true, false),
        'ί' => ('ι', true, false),
        'ό' => ('ο', true, false),
        'ύ' => ('υ', true, false),
        'ώ' => ('ω', true, false),
        'ϊ' => ('ι', false, true),
        'ϋ' => ('υ', false, true),
        'ΐ' => ('ι', true, true),
        'ΰ' => ('υ', true, true),
        'ς' => ('σ', false, false),
        c => (c, false, false),
    }
}
fn greek_word(w: &[char]) -> Vec<String> {
    let l: Vec<_> = w.iter().map(|c| bare(*c)).collect();
    let at = |i: usize| l.get(i).map_or(' ', |l| l.0);
    let mut out = vec![String::new(); w.len()];
    let mut i = 0;
    while i < w.len() {
        // Two letters for one sound, unless an accent parts them.
        let pair = i + 1 < w.len() && !l[i].1 && !l[i + 1].2;
        // Before e and i the back of the tongue comes forward.
        let soft = |i: usize| matches!(at(i), 'ε' | 'η' | 'ι' | 'υ') || at(i) == 'α' && at(i + 1) == 'ι' || at(i) == 'ο' && at(i + 1) == 'ι';
        let (n, s) = match (at(i), at(i + 1)) {
            ('α', 'ι') if pair => (2, "e"),
            ('ε' | 'ο' | 'υ', 'ι') if pair => (2, "i"),
            ('ο', 'υ') if pair => (2, "u"),
            (v @ ('α' | 'ε' | 'η'), 'υ') if pair => {
                let voiced = matches!(at(i + 2), 'α' | 'ε' | 'η' | 'ι' | 'ο' | 'υ' | 'ω' | 'β' | 'γ' | 'δ' | 'ζ' | 'λ' | 'μ' | 'ν' | 'ρ');
                (
                    2,
                    match (v, voiced) {
                        ('α', true) => "av",
                        ('α', false) => "af",
                        ('ε', true) => "ev",
                        ('ε', false) => "ef",
                        (_, true) => "iv",
                        (_, false) => "if",
                    },
                )
            }
            ('μ', 'π') => (2, if i == 0 { "b" } else { "mb" }),
            ('ν', 'τ') => (2, if i == 0 { "d" } else { "nd" }),
            ('γ', 'κ') if i == 0 => (2, "g"),
            ('γ', 'κ' | 'γ') => (2, "ng"),
            ('τ', 'ζ') => (2, "dz"),
            ('γ', 'ι') if !l[i + 1].1 && matches!(at(i + 2), 'α' | 'ε' | 'ο' | 'ω') => (2, "y"),
            ('γ', 'ε' | 'ο') if at(i + 2) == 'ι' && !l[i + 1].1 && !l[i + 2].1 && matches!(at(i + 3), 'α' | 'ε' | 'ο' | 'ω') => (3, "y"),
            ('γ', _) => (1, if soft(i + 1) { "y" } else { "ğ" }),
            ('α', _) => (1, "a"),
            ('β', _) => (1, "v"),
            ('δ', _) => (1, "d"),
            ('ε', _) => (1, "e"),
            ('ζ', _) => (1, "z"),
            ('η' | 'ι' | 'υ', _) => (1, "i"),
            ('θ', _) => (1, "th"),
            ('κ', _) => (1, "k"),
            ('λ', _) => (1, "l"),
            ('μ', _) => (1, "m"),
            ('ν', _) => (1, "n"),
            ('ξ', _) => (1, "ks"),
            ('ο' | 'ω', _) => (1, "o"),
            ('π', _) => (1, "p"),
            ('ρ', _) => (1, "r"),
            ('σ', _) => (1, "s"),
            ('τ', _) => (1, "t"),
            ('φ', _) => (1, "f"),
            ('χ', _) => (1, "h"),
            ('ψ', _) => (1, "ps"),
            _ => (1, ""),
        };
        // No word begins with a soft g.
        out[i] = if i == 0 && s == "ğ" { "g".into() } else { s.into() };
        i += n;
    }
    // Ancient accents and marks are not known here; better the letter than a hole.
    for (o, c) in out.iter_mut().zip(w).filter(|(_, c)| matches!(**c, '\u{1f00}'..='\u{1fff}')) {
        *o = (*c).into();
    }
    out
}

/// Russian words that are sung often, with a mark after the vowel that is stressed: only there is an o an o, elsewhere it is an a.
const STRESSED: &str = "она' они' оно' одна' одно' оди'н одни' моя' мои' мое' мою' мое'й мои'х моего' твоя' твои' твою' твое'й твои'х твоего' своя' свои' свою' свое'й свои'х своего' \
    того' кого' чего' его' ничего' никого' одного' самого' тобо'й тобо'ю собо'й собо'ю мно'ю хорошо' легко' далеко' высоко' глубоко' темно' тепло' светло' давно' равно' смешно' \
    любо'вь любви' любо'вью когда' тогда' всегда' никогда' иногда' пото'м опя'ть почему' потому' поэ'тому зато' отку'да ско'лько сто'лько ну'жно мо'жно до'лго мно'го \
    немно'го ма'ло бо'льно бо'льше то'лько про'сто сно'ва хо'лодно гру'стно стра'шно ти'хо пло'хо ря'дом э'то э'тот э'того мо'жет мо'жешь могу' мо'гут хочу' хо'чешь хо'чет хоти'м хотя'т \
    по'мню по'мнишь по'мни забы'ть говорю' говори' говори'т говори'шь говоря'т говори'ть пойду' посто'й позови' позвони' прости' прости'ть проща'й оста'ться оста'лся оста'лась \
    оста'нься останови'сь откро'й закро'й люблю' не'бо со'лнце со'лнца окно' окна' о'кна огня' ого'нь огни' огоньки' друзья' слова' сло'во го'род города' доро'га доро'ги доро'гу доро'гой \
    домо'й дорога'я дорого'й го'лос голова' го'лову голово'й глаза' облака' о'блако ко'мната но'чью но'чи ноча'ми мо'ре моря' мо'рем волна' во'лны вода' воды' водо'й гора' го'ры конца' коне'ц \
    по'езд поезда' молодо'й мо'лодость весно'й зимо'й золото'й зо'лото одино'кий одино'кая о'сень о'сенью кора'бль корабли' око'шко солда'т солда'ты родна'я родно'й ро'дина москва' москве' \
    кото'рый кото'рая кото'рые вокру'г вое'нный война' войны' войну' бою'сь поко'й поко'я сторона' стороны' восто'к доро'же тро'гай кро'ви хоро'ший хоро'шая до'брый до'брое у'тро \
    ме'сто сто'ит стои'т стою' молча' молчи' молчи'т о'чень о'ба по'сле по'здно потеря'л потеря'ла пове'рь пойми' поня'ть по'нял поняла' по'лночь";
/// Where that word is stressed, if that is known: `ё` always is, and so is an only vowel.
fn stress(word: &str) -> Option<usize> {
    thread_local!(static KNOWN: std::collections::HashMap<String, usize> = STRESSED.split_whitespace().filter_map(|w| {
        let (a, b) = w.split_once('\'')?;
        Some((format!("{a}{b}"), a.chars().count() - 1))
    }).collect());
    let mut vowels = word.chars().enumerate().filter(|c| "аеёиоуыэюя".contains(c.1)).map(|c| c.0);
    let only = vowels.next().filter(|_| vowels.next().is_none());
    word.chars().position(|c| c == 'ё').or(only).or_else(|| KNOWN.with(|k| k.get(word).copied()))
}
/// Russian as it is spoken: what is not heard is a blank, and a sound takes after the one that follows it.
fn spoken(w: &[char]) -> Vec<char> {
    let word: String = w.iter().collect();
    let mut out = w.to_vec();
    let mut put = |find: &str, with: &str| {
        for (b, _) in word.match_indices(find) {
            let at = word[..b].chars().count();
            with.chars().enumerate().for_each(|(i, c)| out[at + i] = c);
        }
    };
    for (find, with) in [
        ("солнц", "со нц"),
        ("сердц", "сер ц"),
        ("чувств", "чу ств"),
        ("здравств", "здра ств"),
        ("стн", "с н"),
        ("здн", "з н"),
        ("гк", "хк"),
        ("гч", "хч"),
        ("сч", " щ"),
        ("зч", " щ"),
        ("жч", " щ"),
        ("конечн", "конешн"),
        ("скучн", "скушн"),
        ("сегодня", "севодня"),
    ] {
        put(find, with);
    }
    if word.starts_with("что") {
        out[0] = 'ш';
    } else if word == "ничто" {
        out[2] = 'ш';
    }
    let n = w.len();
    if (n > 3 && (word.ends_with("ого") || word.ends_with("его")) || word == "его") && !["много", "немного", "строго", "дорого", "убого"].contains(&word.as_str())
    {
        out[n - 2] = 'в';
    }
    if n > 3 && word.ends_with("ться") {
        (out[n - 3], out[n - 2], out[n - 1]) = (' ', 'с', 'а');
    } else if n > 3 && word.ends_with("тся") {
        out[n - 1] = 'а';
    }
    // These lean on the next word, so their end is not one.
    let mut next = if ["в", "из", "без", "под", "над", "перед", "об"].contains(&word.as_str()) { Some('а') } else { None };
    for c in out.iter_mut().rev().filter(|c| !matches!(**c, 'ь' | 'ъ' | ' ')) {
        const LOUD: [char; 6] = ['б', 'в', 'г', 'д', 'ж', 'з'];
        const QUIET: [char; 6] = ['п', 'ф', 'к', 'т', 'ш', 'с'];
        let turn = |from: [char; 6], to: [char; 6]| from.iter().position(|x| x == c).map(|i| to[i]);
        if next.is_none_or(|n| "пфктшсхцчщ".contains(n)) {
            *c = turn(LOUD, QUIET).unwrap_or(*c);
        } else if next.is_some_and(|n| "бгджз".contains(n)) {
            *c = turn(QUIET, LOUD).unwrap_or(*c);
        }
        next = Some(*c);
    }
    if let Some(at) = stress(&word) {
        out.iter_mut().enumerate().filter(|(i, c)| *i != at && **c == 'о').for_each(|(_, c)| *c = 'а');
    }
    out
}
fn cyrillic_word(word: &[char], speech: Speech) -> Vec<String> {
    use Speech::*;
    let w = if speech == Russian { spoken(word) } else { word.to_vec() };
    let vowel = |c: char| "аеёиоуыэюяіїє".contains(c);
    let before = |i: usize| i.checked_sub(1).map(|i| w[i]);
    (0..w.len())
        .map(|i| {
            // At the beginning, and after a vowel or a sign that parts them, these begin with a y.
            let open = before(i).is_none_or(|c| vowel(c) || matches!(c, 'ь' | 'ъ'));
            let hushed = before(i).is_some_and(|c| matches!(c, 'ж' | 'ш' | 'щ' | 'ч'));
            match w[i] {
                'а' => "a",
                'б' => "b",
                'в' => "v",
                'г' if speech == Ukrainian => "h",
                'г' | 'ґ' => "g",
                // Ukrainian writes our c with two letters.
                'д' if speech == Ukrainian && w.get(i + 1) == Some(&'ж') => "c",
                'д' => "d",
                'е' if speech == Russian && open => "ye",
                'е' | 'э' => "e",
                'ё' if hushed => "o",
                'ё' => "yo",
                'є' => "ye",
                'ж' if speech == Ukrainian && before(i) == Some('д') => "",
                'ж' => "j",
                'з' => "z",
                'и' if speech == Ukrainian => "ı",
                'и' if speech == Russian && before(i).is_some_and(|c| matches!(c, 'ж' | 'ш' | 'ц')) => "ı",
                'и' | 'і' => "i",
                'ї' => "yi",
                'й' | 'ј' => "y",
                'к' => "k",
                'л' => "l",
                'м' => "m",
                'н' => "n",
                'о' => "o",
                'п' => "p",
                'р' => "r",
                'с' => "s",
                'т' => "t",
                'у' => "u",
                'ў' => "v",
                'ф' => "f",
                'х' => "h",
                'ц' => "ts",
                'ч' => "ç",
                'ш' if speech == Ukrainian && w[i + 1..] == ['с', 'я'] => "s",
                'ш' => "ş",
                'щ' => match speech {
                    Bulgarian => "şt",
                    Ukrainian => "şç",
                    _ => "ş",
                },
                'ъ' if speech == Bulgarian => "ı",
                'ы' => "ı",
                // It softens; heard only before another vowel.
                'ь' if w.get(i + 1) == Some(&'о') => "y",
                'ю' => "yu",
                'я' => "ya",
                'љ' => "ly",
                'њ' => "ny",
                'ћ' => "ç",
                'ђ' | 'џ' => "c",
                'ѓ' => "g",
                'ќ' => "k",
                'ѕ' => "dz",
                _ => "",
            }
            .to_string()
        })
        .collect()
}

/// Korean sounds change where syllables meet, so each is read with the ones beside it.
fn korean_word(w: &[char]) -> Vec<String> {
    const FIRST: [&str; 19] = ["g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "c", "ç", "ç", "k", "t", "p", "h"];
    const VOWEL: [&str; 21] = ["a", "e", "ya", "ye", "o", "e", "yo", "ye", "o", "va", "ve", "ve", "yo", "u", "vo", "ve", "vi", "yu", "ı", "ıy", "i"];
    // Of what stands at the end: what stays there, and what goes over to a vowel that follows, by the numbers of `FIRST`.
    const OVER: [(usize, usize); 28] = [
        (0, 11),
        (0, 0),
        (0, 1),
        (1, 9),
        (0, 2),
        (4, 12),
        (0, 2),
        (0, 3),
        (0, 5),
        (8, 0),
        (8, 6),
        (8, 7),
        (8, 9),
        (8, 16),
        (8, 17),
        (0, 5),
        (0, 6),
        (0, 7),
        (17, 9),
        (0, 9),
        (0, 10),
        (21, 11),
        (0, 12),
        (0, 14),
        (0, 15),
        (0, 16),
        (0, 17),
        (0, 11),
    ];
    let mut s: Vec<(usize, usize, usize)> = w.iter().map(|c| *c as usize - 0xac00).map(|n| (n / 588, n / 28 % 21, n % 28)).collect();
    // How an end sounds that is closed.
    let closed = |t: usize| match t {
        1 | 2 | 3 | 9 | 24 => "k",
        4..=6 => "n",
        8 | 11 | 12 | 13 | 15 => "l",
        10 | 16 => "m",
        14 | 17 | 18 | 26 => "p",
        21 => "ng",
        0 => "",
        _ => "t",
    };
    let mut first: Vec<String> = s.iter().map(|x| FIRST[x.0].into()).collect();
    let mut last: Vec<String> = vec![String::new(); s.len()];
    for i in 0..s.len() {
        let t = s[i].2;
        let Some(&(l, v, _)) = s.get(i + 1) else {
            last[i] = closed(t).into();
            continue;
        };
        if t == 0 {
            continue;
        }
        if l == 11 {
            let (stays, goes) = OVER[t];
            last[i] = closed(stays).into();
            s[i + 1].0 = goes;
            // A t before an i becomes a ch.
            first[i + 1] = match (t, v) {
                (7, 20) => "c",
                (25 | 13, 20) => "ç",
                _ => FIRST[goes],
            }
            .into();
            continue;
        }
        let breath = matches!(t, 6 | 15 | 27);
        let hard = match l {
            0 => Some("k"),
            3 => Some("t"),
            7 => Some("p"),
            12 => Some("ç"),
            _ => None,
        };
        let end = closed(t);
        let (a, b) = match (end, l) {
            _ if breath && hard.is_some() => (
                if t == 6 {
                    "n"
                } else if t == 15 {
                    "l"
                } else {
                    ""
                },
                hard.unwrap_or_default(),
            ),
            _ if t == 27 && l == 9 => ("", "ss"),
            ("k", 2 | 6) => ("ng", FIRST[l]),
            ("t", 2 | 6) => ("n", FIRST[l]),
            ("p", 2 | 6) => ("m", FIRST[l]),
            ("k", 5) => ("ng", "n"),
            ("t", 5) => ("n", "n"),
            ("p", 5) => ("m", "n"),
            ("m" | "ng", 5) => (end, "n"),
            ("n", 5) | ("l", 2 | 5) => ("l", "l"),
            ("k", 18) => ("", "k"),
            ("t", 18) => ("", if matches!(t, 22 | 23) { "ç" } else { "t" }),
            ("p", 18) => ("", "p"),
            ("k" | "t" | "p", _) => (end, hard.unwrap_or(FIRST[l])),
            _ => (end, FIRST[l]),
        };
        (last[i], first[i + 1]) = (a.into(), b.into());
    }
    (0..s.len())
        .map(|i| {
            let v = VOWEL[s[i].1];
            let mut f = first[i].as_str();
            let mut v = v;
            // Before an i, or a y, it is a sh; and after a ch no y is heard.
            if matches!(f, "s" | "ss") && matches!(s[i].1, 2 | 3 | 6 | 7 | 12 | 16 | 17 | 20) {
                f = "ş";
                v = v.strip_prefix('y').unwrap_or(v);
            } else if matches!(f, "c" | "ç") {
                v = v.strip_prefix('y').unwrap_or(v);
            }
            if i == 0 && f.len() == 2 && f.is_ascii() {
                f = &f[1..];
            }
            format!("{f}{v}{}", last[i])
        })
        .collect()
}

/// The times of the words for the same line in other letters: word by word if there are as many, or all of it by its length. Both are over at the same time.
fn spread(text: &str, said: &str, beats: &[Beat]) -> Vec<Beat> {
    let sizes = |s: &str| s.split_whitespace().map(letters).collect::<Vec<_>>();
    let (mut from, mut to) = (sizes(text), sizes(said));
    if from.len() != to.len() {
        (from, to) = (vec![from.iter().sum()], vec![to.iter().sum()]);
    }
    let place = |n: usize| {
        let (mut left, mut there) = (n, 0);
        for (a, b) in from.iter().zip(&to) {
            if left < *a {
                return there + (left * b + a / 2) / a;
            }
            (left, there) = (left - a, there + b);
        }
        there
    };
    let mut out: Vec<Beat> = vec![];
    let mut read = 0;
    for b in beats {
        let now = place(read + b.letters) - place(read);
        read += b.letters;
        match out.last_mut() {
            Some(last) if now == 0 => last.time = (b.at + b.time).saturating_sub(last.at),
            _ if now == 0 => {}
            _ => out.push(Beat { letters: now, ..*b }),
        }
    }
    out
}

/// The times of the words for what is written now. One whose letters are not heard leaves its time to the one before.
fn carry(text: &str, heard: &[String], beats: &[Beat]) -> Vec<Beat> {
    let mut n = text.chars().zip(heard).filter(|x| !x.0.is_whitespace()).map(|x| letters(x.1));
    let mut out: Vec<Beat> = vec![];
    for b in beats {
        let now: usize = n.by_ref().take(b.letters).sum();
        match out.last_mut() {
            Some(last) if now == 0 => last.time = (b.at + b.time).saturating_sub(last.at),
            _ if now == 0 => {}
            _ => out.push(Beat { letters: now, ..*b }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::Line;
    fn say(text: &str) -> String {
        sounds(text, Speech::of([text].into_iter())).concat()
    }

    #[test]
    fn greek_is_read_as_it_is_spoken() {
        for (a, b) in [
            ("Στην αγκαλιά σου μπορώ να ζω", "Stin angalia su boro na zo"),
            ("Σ' αγαπώ, γιατί είσαι ωραία", "S' ağapo, yati ise orea"),
            ("αυτός ευχαριστώ αύριο ντύνομαι", "aftos efharisto avrio dinome"),
            ("μαϊμού γάτα Γειά πάντα τζάμι", "maimu gata Ya panda dzami"),
            ("ψυχή θάλασσα ξέρω", "psihi thalassa ksero"),
        ] {
            assert_eq!(say(a), b);
        }
    }
    #[test]
    fn cyrillic_is_read_in_its_language() {
        for (a, b) in [
            ("За мною гори, яке там горе, і", "Za mnoyu horı, yake tam hore, i"),
            ("Закриті штори, її щастя", "Zakrıti ştorı, yiyi şçastya"),
            ("П'ять джерел, сміється, його любов, дивишся", "Pyat cerel, smiyetsya, yoho lyubov, dıvıssya"),
            ("Обичам те, къща", "Obiçam te, kışta"),
            ("Љубав је њена, ђаво", "Lyubav ye nyena, cavo"),
        ] {
            assert_eq!(say(a), b);
        }
    }
    #[test]
    fn russian_is_read_as_it_is_spoken() {
        for (a, b) in [
            ("Я тебя люблю, что ещё нужно", "Ya tebya lyublyu, şto yeşo nujna"),
            ("Его любимого много", "Yevo lyubimovo mnoga"),
            ("Мне нравится улыбаться", "Mne nravitsa ulıbatsa"),
            ("Она хорошо говорит", "Ana haraşo gavarit"),
            ("Любовь и друг, город", "Lyubof i druk, gorat"),
            ("Всё в тебе, из дома, вокзал", "Fsyo v tebe, iz doma, vogzal"),
            ("Солнце, сердце, счастье, легко", "Sontse, sertse, şastye, lehko"),
            ("Жить, машина, сегодня, грустно", "Jıt, maşına, sevodnya, grusna"),
            ("И снова", "İ snova"),
        ] {
            assert_eq!(say(a), b);
        }
        // No mark is missing, and no word is there twice.
        let words: Vec<_> = STRESSED.split_whitespace().collect();
        assert!(words.iter().all(|w| w.split_once('\'').is_some_and(|(a, b)| a.ends_with(|c| "аеиоуыэюя".contains(c)) && !b.contains('\''))));
    }
    #[test]
    fn korean_syllables_meet() {
        for (a, b) in [
            ("사랑해요 너를 좋아해", "sarangheyo norıl coahe"),
            ("안녕하세요 감사합니다", "annyonghaseyo gamsahamnida"),
            ("같이 있어줘 오빠", "gaçi issocvo oppa"),
            ("좋다 신라 독립 학교", "cota şilla dongnip hakkyo"),
            ("꿈 빛 시간", "kum bit şigan"),
        ] {
            assert_eq!(say(a), b);
        }
    }
    #[test]
    fn everything_else_stays() {
        for s in ["Bir bakışa aldandım", "Where have you been?", "君の名は", "حبيبي", "ฉันรักเธอ", "", "Déjà vu ♪"] {
            let mut l = Lyrics { lines: vec![Line { at: 0, text: s.into(), beats: vec![], said: None }], timed: true, ..Default::default() };
            let was = l.clone();
            read(&mut l);
            assert_eq!(l, was);
        }
    }
    #[test]
    fn who_had_the_words_may_know_it() {
        let line = |text: &str, said: &str| Line { at: 0, text: text.into(), beats: vec![Beat { at: 0, time: 9, letters: 4 }], said: Some(Said { text: said.into(), beats: vec![] }) };
        let mut l = Lyrics { lines: vec![line("君の名は", "Kimi no na wa"), line("Hello", "Helo"), line("君の", "君")], ..Default::default() };
        read(&mut l);
        assert_eq!(l.lines.iter().map(|l| (l.sung().0, l.sung().1.len())).collect::<Vec<_>>(), [("Kimi no na wa", 1), ("Hello", 1), ("君の", 1)]);
        forget(&mut l);
        assert_eq!(l.lines[0].sung().0, "君の名は");
    }
    #[test]
    fn both_are_over_at_the_same_time() {
        let b = |at, letters| Beat { at, time: 100, letters };
        // As many words: each keeps its time.
        assert_eq!(spread("ab cdef", "abcd ef", &[b(0, 2), b(100, 4)]), [b(0, 4), b(100, 2)]);
        // Three to twelve, by their length.
        assert_eq!(spread("君の名", "Kimi no na wo x", &[b(0, 1), b(100, 1), b(200, 1)]), [b(0, 4), b(100, 3), b(200, 4)]);
        assert_eq!(spread("abcd", "xy z", &[b(0, 1), b(100, 1), b(200, 2)]), [b(0, 1), b(100, 1), b(200, 1)]);
        assert_eq!(spread("abcd", "x", &[]), []);
        // Without the times of the words too.
        let mut l =
            Lyrics { lines: vec![Line { at: 0, text: "君の名は".into(), beats: vec![], said: Some(Said { text: "Kimi no na wa".into(), beats: vec![] }) }], timed: true, ..Default::default() };
        read(&mut l);
        let (a, b) = (l.whole(1.0).unwrap(), l.along(1.0).unwrap());
        assert!((a.pace * 4.0 - b.pace * 10.0).abs() < 1e-3 && a.pace > 0.0);
    }
    #[test]
    fn the_times_go_with_the_words() {
        let b = |at, letters| Beat { at, time: 100, letters };
        let mut l = Lyrics { lines: vec![Line { at: 0, text: "Я люблю ь".into(), beats: vec![b(0, 1), b(100, 2), b(200, 3), b(300, 1)], said: None }], timed: true, ..Default::default() };
        read(&mut l);
        let line = &l.lines[0];
        assert_eq!((line.text.as_str(), line.beats.len()), ("Я люблю ь", 4), "what is written stays");
        let (text, beats) = line.sung();
        assert_eq!(text, "Ya lyublyu ");
        assert_eq!(beats, [b(0, 2), b(100, 3), Beat { at: 200, time: 200, letters: 4 }]);
        // The pill lights up the one, the panel the other.
        let count = |p: Option<crate::lyrics::Part>| p.unwrap().letters.len();
        assert_eq!((count(l.shown(0.1, |t| vec![letters(t)])), count(l.whole(0.1))), (9, 7));
    }
}
