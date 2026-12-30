//! Every parser gets damaged versions of what it expects. None may panic or run for long: what
//! they read comes from the network, from other programs and from people.
use smooth_core::date::Date;
use smooth_core::*;

/// Small and repeatable (xorshift).
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

fn damage(seed: &str, d: &mut Dice) -> String {
    const BITS: &[&str] = &["€", "ż", "😀", "\u{0}", "\u{301}", "-", "9999999999999999999", "\"", ":", ";", "=", ",", "\n", "", " ", "0", "{", "[", "(", "^", "e", "."];
    let mut c: Vec<char> = seed.chars().collect();
    for _ in 0..1 + d.roll(4) {
        let at = d.roll(c.len() + 1);
        match d.roll(4) {
            0 => c.truncate(at),
            1 if at < c.len() => drop(c.remove(at)),
            2 if at < c.len() => {
                let to = (at + d.roll(12)).min(c.len());
                let piece: Vec<char> = c[at..to].to_vec();
                c.splice(at..at, piece);
            }
            _ => drop(c.splice(at..at, BITS[d.roll(BITS.len())].chars())),
        }
    }
    c.into_iter().collect()
}

fn feed(seeds: &[&str], mut f: impl FnMut(&str)) {
    let mut d = Dice(0x9E37_79B9_7F4A_7C15);
    for s in seeds {
        f(s);
        for _ in 0..4000 {
            f(&damage(s, &mut d));
        }
    }
}

#[test]
fn calendars() {
    let (from, to) = (Date::new(2026, 12, 1), Date::new(2027, 2, 1));
    feed(
        &[
            "BEGIN:VEVENT\nUID:a\nSUMMARY:Stand\\, up\nDTSTART;TZID=Europe/Warsaw:20261130T093000\nDTEND:20261130T100000Z\nRRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,-1FR;UNTIL=20270101\nEXDATE:20261225T093000\nEND:VEVENT",
            "BEGIN:VEVENT\nSUMMARY:x\nDTSTART;VALUE=DATE:19900315\nDURATION:P1DT2H\nRRULE:FREQ=MONTHLY;COUNT=400;BYDAY=2TU\nRECURRENCE-ID:20261223T093000\nEND:VEVENT",
            "BEGIN:VEVENT\nDTSTART:20260101\nRRULE:FREQ=DAILY\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART:20240229\nRRULE:FREQ=YEARLY\nEND:VEVENT",
            "BEGIN:VCALENDAR\nBEGIN:VTIMEZONE\nTZID:A\nBEGIN:STANDARD\nDTSTART:16010101T020000\nTZOFFSETFROM:-0400\nTZOFFSETTO:-0500\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\nEND:STANDARD\nBEGIN:DAYLIGHT\nDTSTART:19700308T020000\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0400\nRDATE:20260308T020000\nEND:DAYLIGHT\nEND:VTIMEZONE\nBEGIN:VEVENT\nDTSTART;TZID=\"A\":20261130T093000\nRRULE:FREQ=WEEKLY;UNTIL=20270101T000000Z\nEND:VEVENT",
        ],
        |t| drop(ics::events(t, from, to, &|x| x + 3600)),
    );
}

#[test]
fn network_answers() {
    feed(&[r#"{"results":[{"name":"London","latitude":51.5,"longitude":-0.1,"country":"UK","admin1":"England"}]}"#], |t| drop(feeds::towns(t)));
    feed(
        &[
            r#"{"current":{"temperature_2m":1.5,"apparent_temperature":-2,"relative_humidity_2m":80,"wind_speed_10m":12,"weather_code":3,"is_day":1},"hourly":{"time":["2026-12-24T00:00"],"temperature_2m":[1],"weather_code":[61],"precipitation_probability":[40]},"daily":{"time":["2026-12-24"],"temperature_2m_min":[0],"temperature_2m_max":[4],"weather_code":[0]}}"#,
        ],
        |t| drop(feeds::weather(t)),
    );
    feed(&[r#"<td data-date="2026-12-24" id="c-1" data-level="2"></td><tool-tip for="c-1">13 contributions on December 24th.</tool-tip>"#], |t| drop(feeds::contributions(t)));
    use rates::Source;
    let read = |from: Source, t: &str| {
        if let Some(r) = from.ask_since(|_| Some(t.into()), None) {
            let _ = (r.time(smooth_core::date::Date::new(2026, 12, 28)).len(), r.sound());
            for k in from.kinds() {
                let _ = r.said(*k);
                r.all(*k).iter().for_each(|x| drop(rates::percent(x.moved)));
            }
            let _ = r.since(smooth_core::date::Date::new(2026, 12, 28));
        }
    };
    let market =
        r#"{"Update_Date":"2026-12-27 23:26:01","USD":{"Buying":51.6108,"Selling":51.6242},"EUR":{"Buying":55.2617,"Selling":55.2974},"GRA":{"Selling":6018.3,"Change":-0.4,"Buying":6017.2}}"#;
    feed(&[market], |t| read(Source::Market, t));
    let bank = r#"<Tarih_Date Tarih="28.12.2026"><Currency CurrencyCode="USD"><ForexBuying>51.5</ForexBuying><ForexSelling>51.6</ForexSelling></Currency><Currency CurrencyCode="EUR"><ForexSelling>55.1</ForexSelling></Currency></Tarih_Date>"#;
    feed(&[bank], |t| read(Source::Tcmb, t));
    let shop = r#"[{"Alis":"51,3","Satis":"51,6","Kod":"USD","GuncellenmeZamani":"28.12.2026 16:08:08"},{"Satis":"55,0","Kod":"EUR"},{"Satis":"6.052","Kod":"GA"}]"#;
    feed(&[shop], |t| read(Source::Altinkaynak, t));
    feed(&["\"libraryfolders\"\n{\n \"0\"\n {\n  \"path\"\t\t\"C:\\\\Games\"\n }\n}"], |t| assert!(feeds::vdf(t, "path").len() < 100));
}

#[test]
fn words_of_songs() {
    let look = |l: &lyrics::Lyrics| {
        for s in [-1.0, 0.0, 12.0, 1e12, f64::NAN] {
            assert!(l.whole(s).is_none_or(|p| p.line < l.lines.len() && p.left.is_none_or(|n| n >= 0.0)));
            assert!(l.shown(s, |_| vec![3, 0, 9]).is_none_or(|p| p.part < 3 && p.line < l.lines.len() && p.left.is_none_or(|n| n >= 0.0)));
        }
    };
    let s = song::Song { title: "Radio".into(), artist: "Bershy".into(), seconds: 202 };
    feed(&["[ar:Tarkan]\n[offset:+500]\n[00:26.03] Bak\n[00:29.05][01:02.5] <00:29.05> Kırıldı <00:30.00> kolum\n[1:03:12]\n"], |t| {
        assert!(lyrics::lrc(t).is_sorted_by_key(|l| l.at));
        let _ = lyrics::rows(t, 9.0, |s| s.len() as f32);
    });
    feed(
        &[
            r#"<tt><body dur="3:53.7"><div><p begin="0:09.777" end="0:12.151"><span begin="0:09.7">Rock &amp;</span> <span ttm:role="x-translation">x</span></p><p begin="12.5s">So<br/></p></div></body></tt>"#,
        ],
        |t| {
            assert!(lyrics::ttml(t).is_sorted_by_key(|l| l.at));
        },
    );
    let one = r#"{"trackName":"Radio","artistName":"Bershy","duration":201.0,"instrumental":false,"plainLyrics":"a\nb","syncedLyrics":"[00:09.77] a\n[00:13.30] b"}"#;
    feed(&[one, &format!("[{one},{one}]")], |t| lyrics::read_lrclib(t, &s).iter().for_each(look));
    feed(&[r#"{"success":true,"data":{"videoId":"x_1","song":"Radio","artist":"Bershy","lyrics":"[00:01.00]a","format":"lrc","submitter":{"displayName":"o"}}}"#], |t| {
        lyrics::read_unison(t, &s).iter().for_each(look)
    });
    feed(&["Duman ft. X - Senden (Official [Live] Video) | HD【MV】", "Song feat. A & B (Remastered 2011)", "RickAstleyVEVO"], |t| {
        let _ = (song::title(t), song::artist(t), song::guesses(t, t, 1.0), song::player(t), song::first(t).len());
        let _ = smooth_core::tasks::media_session(t, [(t, t, t)].into_iter(), &[(t, t)], &[t, "", t]);
    });
}

#[test]
fn releases() {
    feed(
        &[
            r##"{"tag_name":"v0.3.0","html_url":"https://github.com/Quadrazld/smooth/releases/tag/v0.3.0","body":"Hi\n## New\n- **a** [b](c) `d`\n  e","assets":[{"name":"smooth.exe","size":3000000,"digest":"sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad","url":"https://api.github.com/repos/Quadrazld/smooth/releases/assets/1","browser_download_url":"https://github.com/Quadrazld/smooth/releases/download/v0.3.0/smooth.exe"}]}"##,
        ],
        |t| drop(release::read(t)),
    );
}

#[test]
fn plan_limits() {
    let look = |p: usage::Plan| {
        for w in &p.windows {
            let _ = (w.current(1_782_290_000), w.runs_out(1_782_290_000), w.gone(1_782_290_000));
        }
        let _ = p.main(Default::default(), 1_782_290_000);
    };
    feed(&[r#"{"rate_limits":{"five_hour":{"used_percentage":58.2,"resets_at":1782300000},"seven_day":{"used_percentage":34,"resets_at":1782900000}},"model":{"display_name":"x"}}"#], |t| {
        usage::claude(t, 1_782_290_000).into_iter().for_each(look)
    });
    feed(&[r#"{"version":2,"samples":[{"t":1782280000000,"org":"x","u":{"fh":9,"sd":28}},{"t":1782289000000,"org":"x","u":{"fh":12,"sd":28}}]}"#], |t| {
        usage::claude_app(t, 1_782_290_000).into_iter().for_each(look)
    });
    feed(
        &[
            r#"{"displayName":"Work","driver":"cursor","instanceId":"cursor_work","enabled":true,"usageLimits":{"checkedAt":"2026-12-24T21:05:33.309Z","windows":[{"label":"Overall","usedPercent":66.6,"resetsAt":"2027-01-16T12:10:54.000Z","windowDurationMins":44640}],"resetCredits":{"availableCount":1}}}"#,
            r#"[{"name":"Budget","windows":[{"label":"Tokens","used":40,"of":200,"resets_at":"2027-02-01T00:00:00+02:00","minutes":43200}]}]"#,
        ],
        |t| usage::own(t, "file", 0).into_iter().for_each(look),
    );
    feed(&[r#"<toast><visual><image placement="appLogoOverride" hint-crop="circle" src="file:///C%3A/a%C4%85.png"/></visual></toast>"#], |t| drop(smooth_core::toast::face(t)));
    feed(&[r#"<toast activationType="protocol" launch="ms-settings:a&amp;b"><visual/></toast>"#], |t| drop(smooth_core::toast::click(t)));
    feed(
        &[
            r#"{"timestamp":"2026-12-24T10:00:00Z","type":"event_msg","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":81.0,"window_minutes":300,"resets_at":1782300000},"secondary":{"used_percent":61.0,"window_minutes":10080,"resets_in_seconds":4000},"plan_type":"plus"}}}"#,
        ],
        |t| drop(usage::codex(t, 0)),
    );
}

#[test]
fn typed_text() {
    let today = Date::new(2026, 12, 24);
    feed(&["Dentist at 3 pm tomorrow", "Dentysta jutro o 15:30", "Obiad w czwartek 12.00", "1h 30m"], |t| {
        let _ = (quickadd::parse(t, today, today), quickadd::duration(t));
    });
    feed(&["2*(3+4)^2/sqrt(2)", "15% of 80", "-2^-3^2", "1,234.5+1,00,000"], |t| drop((calc::eval(t, false).map(calc::show), calc::eval(t, true))));
    feed(&["Your code is 482 913", "Kod: 4829-13, ważny 5 minut", "G-482913 is your verification code"], |t| drop(codes::find(t)));
    feed(&["yt lo fi", "github.com/x?a=b", "wiki Łódź"], |t| {
        let _ = (search::score(t, "Visual Studio Code"), search::score("code", t), search::shortcut(t), search::as_url(t), search::encode(t));
    });
    let text = toml_of(&config::Config::default());
    feed(&[&text], |t| {
        let c = config::Config::parse(t);
        assert!(c.bar.order.contains(&config::Island::Apps) && (0.3..=0.95).contains(&c.look.tint));
    });
}

fn toml_of(c: &config::Config) -> String {
    let p = std::env::temp_dir().join(format!("smooth-garbage-{}.toml", std::process::id()));
    c.save(&p).unwrap();
    let t = std::fs::read_to_string(&p).unwrap();
    let _ = std::fs::remove_file(p);
    t
}

#[test]
fn text_fields() {
    use edit::{Move, TextBox};
    let mut d = Dice(7);
    let mut t = TextBox::new("zażółć 😀 gęślą\u{301} jaźń");
    for _ in 0..20_000 {
        let m = [Move::Left, Move::Right, Move::WordLeft, Move::WordRight, Move::Start, Move::End][d.roll(6)];
        match d.roll(6) {
            0 => t.insert(["a", "", "😀\u{301}", "x y\nz", "ż"][d.roll(5)]),
            1 => t.delete(m),
            2 => t.place(d.roll(60), d.roll(2) == 0),
            3 => t.select_all(),
            _ => t.go(m, d.roll(2) == 0),
        }
        let (a, b) = t.selection();
        assert!(a <= b && b <= t.len());
        let _ = (t.selected(), t.before(b));
    }
}
