//! What a dollar, a euro and a gram of gold cost in lira.
use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Ordering;
use std::time::Duration;

/// Asked without a key; one answer has all three prices, and a new one is there every few minutes.
/// The same prices are at both; the newer address does not answer at times, so the older one is asked right after it.
pub const SOURCES: [&str; 2] = ["https://finans.truncgil.com/v4/today.json", "https://finans.truncgil.com/v3/today.json"];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Price {
    /// What one pays for it, in lira.
    pub sells: f64,
    /// How far it has moved today, in percent, as the source works it out; 0 if it does not say.
    pub today: f64,
}
impl Price {
    /// Which way the price has gone today. Known from the first reading on, and also while the markets are closed.
    pub fn moved(&self) -> Ordering {
        self.today.partial_cmp(&0.0).unwrap_or(Ordering::Equal)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rates {
    pub dollar: Price,
    pub euro: Price,
    /// A gram of gold (gram altın) as it is sold, a little more than the value of its metal, which the source has as `HAS`.
    pub gram: Price,
    /// When the source worked these out, in its own words: `2026-12-27 23:26:01`.
    pub stamp: String,
}

/// How long to wait after so many tries in vain while there are no prices from this run: right after the start there may be no network yet.
/// Then no more than usual, since there is a button to ask.
pub fn wait(tries: usize) -> Option<Duration> {
    [20, 90].get(tries).map(|s| Duration::from_secs(*s))
}

/// A number, which the older address writes the Turkish way: `5.974,56` and `%-1,02`.
fn number(v: &Value) -> Option<f64> {
    let n = match v.as_str() {
        Some(s) => s.trim().trim_start_matches('%').replace('.', "").replace(',', ".").parse().ok()?,
        None => v.as_f64()?,
    };
    n.is_finite().then_some(n)
}
/// All three prices or nothing.
pub fn read(json: &str) -> Option<Rates> {
    let v: Value = serde_json::from_str(json).ok()?;
    let price = |k: &str| {
        let p = v.get(k)?;
        let sells = number(p.get("Selling")?).filter(|p| *p > 0.0)?;
        Some(Price { sells, today: p.get("Change").and_then(number).unwrap_or(0.0) })
    };
    Some(Rates { dollar: price("USD")?, euro: price("EUR")?, gram: price("GRA").or_else(|| price("gram-altin"))?, stamp: v.get("Update_Date")?.as_str()?.into() })
}

impl Rates {
    /// All three in a line.
    pub fn said(&self) -> String {
        format!("Dolar {}, euro {}, gram altın {} TL", lira(self.dollar.sells), lira(self.euro.sells), lira(self.gram.sells))
    }
    /// Are these the prices of that day? Those kept on the disk may be older.
    pub fn of(&self, day: Date) -> bool {
        self.stamp.starts_with(&format!("{:04}-{:02}-{:02}", day.y, day.m, day.d))
    }
    /// Hour and minute of the stamp, and the day if it is another than today: `27.12 23:26`.
    pub fn time(&self, today: Date) -> String {
        let part = |r| self.stamp.get(r).unwrap_or("");
        if self.of(today) {
            part(11..16).into()
        } else {
            format!("{}.{} {}", part(8..10), part(5..7), part(11..16))
        }
    }
    /// Could these have been read? What is kept on the disk may have been changed there.
    pub fn sound(&self) -> bool {
        [self.dollar, self.euro, self.gram].iter().all(|p| p.sells.is_finite() && p.sells > 0.0 && p.today.is_finite())
    }
}

/// The way prices are written in Turkish: `51,62`, and `6.018` from a thousand on.
pub fn lira(v: f64) -> String {
    if v < 999.995 {
        return format!("{v:.2}").replace('.', ",");
    }
    let digits = format!("{v:.0}");
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(d);
    }
    out
}

/// A change in percent, the Turkish way: `%0,40`. The arrow next to it says which way.
pub fn percent(v: f64) -> String {
    format!("%{:.2}", v.abs()).replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(at: &str, usd: f64, eur: f64, gram: f64) -> String {
        format!(
            r#"{{"Update_Date":"2026-12-27 {at}","USD":{{"Buying":51.6108,"Type":"Currency","Selling":{usd},"Change":0.01}},"EUR":{{"Buying":55.2617,"Type":"Currency","Selling":{eur},"Change":-0.07}},"GRA":{{"Selling":{gram},"Type":"Gold","Name":"GRAMALTIN","Change":-0.4,"Buying":6017.25}}}}"#
        )
    }
    #[test]
    fn reads_the_three_prices() {
        let r = read(&answer("23:26:01", 51.6242, 55.2974, 6018.3)).unwrap();
        assert_eq!((r.dollar.sells, r.euro.sells, r.gram.sells, r.time(Date::new(2026, 12, 27)).as_str()), (51.6242, 55.2974, 6018.3, "23:26"));
        assert_eq!(r.time(Date::new(2026, 12, 28)), "27.12 23:26");
    }
    #[test]
    fn reads_the_older_address_too() {
        let old = r#"{"Update_Date":"2026-12-28 14:30:02","USD":{"Buying":"51,6454","Type":"Currency","Selling":"51,6593","Change":"%0,07"},"EUR":{"Selling":"55,1961","Change":"%-0,17"},"gram-altin":{"Selling":"5.974,56","Type":"Gold","Change":"%-1,02"}}"#;
        let r = read(old).unwrap();
        assert_eq!((r.dollar.sells, r.euro.sells, r.gram.sells), (51.6593, 55.1961, 5974.56));
        assert_eq!((r.dollar.today, r.euro.today, r.gram.today), (0.07, -0.17, -1.02));
        for bad in ["", "-", "NaN", "inf", "-3,2", "0,00"] {
            assert!(read(&old.replace("51,6593", bad)).is_none(), "{bad}");
        }
    }
    #[test]
    fn the_last_prices_outlive_the_program() {
        let r = read(&answer("23:26:01", 51.6242, 55.2974, 6018.3)).unwrap();
        let back: Option<Rates> = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert!(back.as_ref() == Some(&r) && r.sound());
        assert!(!Rates { gram: Price { sells: 0.0, today: 0.0 }, ..r }.sound());
    }
    #[test]
    fn comes_back_twice_and_no_more() {
        assert_eq!([0, 1, 2, 99].map(|n| wait(n).map(|w| w.as_secs())), [Some(20), Some(90), None, None]);
    }
    #[test]
    fn half_an_answer_is_none() {
        assert!(read("").is_none() && read("{}").is_none() && read("[1]").is_none());
        assert!(read(&answer("23:26:01", 0.0, 55.0, 6018.3)).is_none(), "nothing is free");
        assert!(read(&answer("23:26:01", 51.0, 55.0, 6018.3).replace("GRA", "GUMUS")).is_none());
    }
    #[test]
    fn arrows_are_there_from_the_first_reading() {
        let text = answer("23:26:01", 51.0, 55.0, 6018.3);
        let r = read(&text).unwrap();
        assert_eq!((r.dollar.moved(), r.euro.moved(), r.gram.moved()), (Ordering::Greater, Ordering::Less, Ordering::Less));
        assert_eq!(read(&text.replace("0.01", "0")).unwrap().dollar.moved(), Ordering::Equal);
        assert_eq!(read(&text.replace("\"Change\":0.01", "\"x\":1")).unwrap().dollar.moved(), Ordering::Equal, "a price without a change is still a price");
    }
    #[test]
    fn writes_prices_the_turkish_way() {
        assert_eq!([51.6242, 0.5, 999.99, 999.996, 6018.3, 12345678.4].map(lira), ["51,62", "0,50", "999,99", "1.000", "6.018", "12.345.678"]);
        assert_eq!([0.01, -0.4, 12.5].map(percent), ["%0,01", "%0,40", "%12,50"]);
    }
}
