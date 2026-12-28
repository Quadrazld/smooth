//! What a dollar, a euro and a gram of gold cost in lira.
use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Ordering;
use std::time::Duration;

/// Asked without a key; one answer has all three prices, and a new one is there every few minutes.
/// The same prices are at both; the newer address does not answer at times, so the older one is asked right after it.
const MARKET: [&str; 2] = ["https://finans.truncgil.com/v4/today.json", "https://finans.truncgil.com/v3/today.json"];

/// The central bank's list of the day: small, and new once each working day, at half past three.
const TCMB: &str = "https://www.tcmb.gov.tr/kurlar/today.xml";
/// The minute of the day from which its list is there, with a little time to appear.
const TCMB_AT: i64 = 15 * 60 + 35;
const TCMB_AGAIN: u64 = 30 * 60;
/// What the page of Altınkaynak itself reads: the prices of its shops.
const ALTINKAYNAK: [&str; 2] = ["https://static.altinkaynak.com/public/Currency", "https://static.altinkaynak.com/public/Gold"];

/// Whose prices they are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    #[default]
    Market,
    Tcmb,
    Altinkaynak,
}
/// Which of its prices is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Buys,
    #[default]
    Sells,
    /// Banknotes, which only the central bank tells apart.
    CashBuys,
    CashSells,
}
impl Source {
    pub const ALL: [Source; 3] = [Source::Market, Source::Tcmb, Source::Altinkaynak];
    pub fn name(self) -> &'static str {
        match self {
            Source::Market => "Serbest piyasa",
            Source::Tcmb => "TCMB",
            Source::Altinkaynak => "Altınkaynak",
        }
    }
    pub fn site(self) -> &'static str {
        match self {
            Source::Market => "finans.truncgil.com",
            Source::Tcmb => "tcmb.gov.tr",
            Source::Altinkaynak => "altinkaynak.com",
        }
    }
    /// Where they are asked for.
    pub fn host(self) -> &'static str {
        crate::traffic::host(match self {
            Source::Market => MARKET[0],
            Source::Tcmb => TCMB,
            Source::Altinkaynak => ALTINKAYNAK[0],
        })
    }
    /// Where its last prices are kept.
    pub fn file(self) -> &'static str {
        match self {
            Source::Market => "rates.json",
            Source::Tcmb => "rates-tcmb.json",
            Source::Altinkaynak => "rates-altinkaynak.json",
        }
    }
    /// When to ask again if nothing came.
    pub fn every(self) -> Duration {
        Duration::from_secs(if self == Source::Tcmb { TCMB_AGAIN } else { 15 * 60 })
    }
    /// How long those we have are the newest there are; `None` where new ones come all day. The central bank settles its prices at half past three on
    /// working days, so there is no use in asking before the next time. `asked`: it has just been asked, and these came.
    pub fn rests(self, have: &Rates, utc: i64, asked: bool) -> Option<Duration> {
        if self != Source::Tcmb {
            return None;
        }
        // Turkey is three hours ahead all year.
        let now = utc + 3 * 60 * 60;
        let today = Date::of(now);
        let lists = |days: i64| Some(today.add(days)).filter(|d| d.weekday() < 5).map(|d| (d, d.at(TCMB_AT)));
        let (day, last) = (0..4).filter_map(|n| lists(-n)).find(|d| d.1 <= now)?;
        let next = (0..4).filter_map(lists).find(|d| d.1 > now)?.1 - now;
        let wait = match () {
            _ if have.stamp.get(..10).and_then(Date::parse).is_some_and(|d| d >= day) => next,
            _ if !asked => 0,
            // Late, or a holiday.
            _ if now - last < 3 * 60 * 60 => TCMB_AGAIN as i64,
            _ => next,
        };
        Some(Duration::from_secs(wait as u64))
    }
    pub fn has_gold(self) -> bool {
        self != Source::Tcmb
    }
    pub fn kinds(self) -> &'static [Kind] {
        match self {
            Source::Tcmb => &[Kind::Buys, Kind::Sells, Kind::CashBuys, Kind::CashSells],
            _ => &[Kind::Buys, Kind::Sells],
        }
    }
    /// What it has of the wanted: without a price of its own for banknotes the other one is meant.
    pub fn kind(self, wanted: Kind) -> Kind {
        match wanted {
            k if self.kinds().contains(&k) => k,
            Kind::CashBuys => Kind::Buys,
            _ => Kind::Sells,
        }
    }
    pub fn kind_name(self, k: Kind) -> &'static str {
        match (self, k) {
            (Source::Tcmb, Kind::Buys) => "Döviz alış",
            (Source::Tcmb, Kind::Sells) => "Döviz satış",
            (_, Kind::Buys) => "Alış",
            (_, Kind::Sells) => "Satış",
            (_, Kind::CashBuys) => "Efektif alış",
            (_, Kind::CashSells) => "Efektif satış",
        }
    }
    /// All of its prices, or nothing. `get` reads an address.
    pub fn ask(self, get: impl Fn(&str) -> Option<String>) -> Option<Rates> {
        match self {
            Source::Market => MARKET.iter().find_map(|s| read(&get(s)?)),
            Source::Tcmb => read_tcmb(&get(TCMB)?),
            Source::Altinkaynak => read_altinkaynak(&get(ALTINKAYNAK[0])?, &get(ALTINKAYNAK[1])?),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Price {
    /// What one gets for it, in lira.
    pub buys: Option<f64>,
    /// What one pays for it.
    pub sells: f64,
    pub cash_buys: Option<f64>,
    pub cash_sells: Option<f64>,
    /// How far it has moved today, in percent, as the source works it out; 0 if it does not say.
    pub today: f64,
}
impl Price {
    pub fn of(&self, k: Kind) -> Option<f64> {
        match k {
            Kind::Buys => self.buys,
            Kind::Sells => Some(self.sells),
            Kind::CashBuys => self.cash_buys,
            Kind::CashSells => self.cash_sells,
        }
    }
    fn sound(&self) -> bool {
        self.today.is_finite() && [Some(self.sells), self.buys, self.cash_buys, self.cash_sells].into_iter().flatten().all(|p| p.is_finite() && p > 0.0)
    }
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
    /// The central bank has none.
    pub gram: Option<Price>,
    /// When the source worked these out: `2026-12-27 23:26:01`, or only the day.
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
        let of = |k: &str| p.get(k).and_then(number).filter(|p| *p > 0.0);
        Some(Price { buys: of("Buying"), sells: of("Selling")?, today: p.get("Change").and_then(number).unwrap_or(0.0), ..Default::default() })
    };
    Some(Rates { dollar: price("USD")?, euro: price("EUR")?, gram: Some(price("GRA").or_else(|| price("gram-altin"))?), stamp: v.get("Update_Date")?.as_str()?.into() })
}

/// `28.12.2026` → `2026-12-28`
fn day(s: &str) -> Option<String> {
    let [d, m, y] = s.split('.').collect::<Vec<_>>().try_into().ok()?;
    let fits = |s: &str, n| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    (fits(d, 2) && fits(m, 2) && fits(y, 4)).then(|| format!("{y}-{m}-{d}"))
}
/// The list of the central bank. Numbers there have a point, and what does not exist is an empty element.
fn read_tcmb(xml: &str) -> Option<Rates> {
    let between = |s: &str, a: &str, b: &str| {
        let s = &s[s.find(a)? + a.len()..];
        Some(s[..s.find(b)?].to_string())
    };
    let price = |code: &str| {
        let part = between(xml, &format!("CurrencyCode=\"{code}\""), "</Currency>")?;
        let of = |k: &str| between(&part, &format!("<{k}>"), &format!("</{k}>"))?.trim().parse::<f64>().ok().filter(|p| p.is_finite() && *p > 0.0);
        Some(Price { buys: of("ForexBuying"), sells: of("ForexSelling")?, cash_buys: of("BanknoteBuying"), cash_sells: of("BanknoteSelling"), today: 0.0 })
    };
    Some(Rates { dollar: price("USD")?, euro: price("EUR")?, gram: None, stamp: day(&between(xml, "Tarih=\"", "\"")?)? })
}
fn read_altinkaynak(money: &str, gold: &str) -> Option<Rates> {
    let list = |s: &str| serde_json::from_str::<Vec<Value>>(s.trim_start_matches('\u{feff}')).ok();
    let (money, gold) = (list(money)?, list(gold)?);
    let find = |all: &[Value], code: &str| all.iter().find(|v| v.get("Kod").and_then(Value::as_str) == Some(code)).cloned();
    let price = |v: &Value| {
        let of = |k: &str| v.get(k).and_then(number).filter(|p| *p > 0.0);
        Some(Price { buys: of("Alis"), sells: of("Satis")?, ..Default::default() })
    };
    let dollar = find(&money, "USD")?;
    let (date, time) = dollar.get("GuncellenmeZamani")?.as_str()?.split_once(' ')?;
    let time = time.get(..5).filter(|t| t.bytes().enumerate().all(|(i, b)| if i == 2 { b == b':' } else { b.is_ascii_digit() }))?;
    // GA is a gram as it is sold over the counter.
    Some(Rates { dollar: price(&dollar)?, euro: price(&find(&money, "EUR")?)?, gram: Some(price(&find(&gold, "GA")?)?), stamp: format!("{} {time}", day(date)?) })
}

impl Rates {
    /// What is shown, in its order: sign, name, price. Gold has a coin for a sign.
    pub fn all(&self) -> Vec<(&'static str, &'static str, &Price)> {
        let gram = self.gram.iter().map(|p| ("", "Gram altın", p));
        [("$", "Dolar", &self.dollar), ("€", "Euro", &self.euro)].into_iter().chain(gram).collect()
    }
    /// All of them in a line.
    pub fn said(&self, k: Kind) -> String {
        self.all().iter().map(|(_, name, p)| format!("{name} {}", p.of(k).map_or("–".into(), lira))).collect::<Vec<_>>().join(", ") + " TL"
    }
    /// Are these the prices of that day? Those kept on the disk may be older.
    pub fn of(&self, day: Date) -> bool {
        self.stamp.starts_with(&format!("{:04}-{:02}-{:02}", day.y, day.m, day.d))
    }
    /// Hour and minute of the stamp, and the day if it is another than today: `27.12 23:26`.
    pub fn time(&self, today: Date) -> String {
        let part = |r| self.stamp.get(r).unwrap_or("");
        if self.stamp.len() < 16 {
            format!("{}.{}.{}", part(8..10), part(5..7), part(0..4))
        } else if self.of(today) {
            part(11..16).into()
        } else {
            format!("{}.{} {}", part(8..10), part(5..7), part(11..16))
        }
    }
    /// Could these have been read? What is kept on the disk may have been changed there.
    pub fn sound(&self) -> bool {
        self.all().iter().all(|x| x.2.sound())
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
        assert_eq!((r.dollar.sells, r.euro.sells, r.gram.unwrap().sells, r.time(Date::new(2026, 12, 27)).as_str()), (51.6242, 55.2974, 6018.3, "23:26"));
        assert_eq!(r.time(Date::new(2026, 12, 28)), "27.12 23:26");
    }
    #[test]
    fn reads_the_older_address_too() {
        let old = r#"{"Update_Date":"2026-12-28 14:30:02","USD":{"Buying":"51,6454","Type":"Currency","Selling":"51,6593","Change":"%0,07"},"EUR":{"Selling":"55,1961","Change":"%-0,17"},"gram-altin":{"Selling":"5.974,56","Type":"Gold","Change":"%-1,02"}}"#;
        let r = read(old).unwrap();
        assert_eq!((r.dollar.sells, r.euro.sells, r.gram.unwrap().sells), (51.6593, 55.1961, 5974.56));
        assert_eq!((r.dollar.today, r.euro.today, r.gram.unwrap().today), (0.07, -0.17, -1.02));
        for bad in ["", "-", "NaN", "inf", "-3,2", "0,00"] {
            assert!(read(&old.replace("51,6593", bad)).is_none(), "{bad}");
        }
    }
    #[test]
    fn the_last_prices_outlive_the_program() {
        let r = read(&answer("23:26:01", 51.6242, 55.2974, 6018.3)).unwrap();
        let back: Option<Rates> = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert!(back.as_ref() == Some(&r) && r.sound());
        assert!(!Rates { gram: Some(Price::default()), ..r.clone() }.sound());
        // As it was written before there was anything but the price one pays.
        let old = r#"{"dollar":{"sells":51.6,"today":0.1},"euro":{"sells":55.2,"today":0.0},"gram":{"sells":6018.0,"today":0.0},"stamp":"2026-12-27 23:26:01"}"#;
        let old: Option<Rates> = serde_json::from_str(old).unwrap();
        assert!(old.is_some_and(|o| o.sound() && o.dollar.of(Kind::Buys).is_none() && o.gram.is_some()));
    }
    #[test]
    fn reads_the_central_bank() {
        let list = r#"<?xml version="1.0" encoding="UTF-8"?>
<Tarih_Date Tarih="28.12.2026" Date="12/28/2026"  Bulten_No="2026/245" >
	<Currency CrossOrder="0" Kod="USD" CurrencyCode="USD"><Unit>1</Unit><ForexBuying>51.5575</ForexBuying><ForexSelling>51.6504</ForexSelling>
		<BanknoteBuying>51.5214</BanknoteBuying><BanknoteSelling>51.7279</BanknoteSelling><CrossRateUSD/></Currency>
	<Currency CrossOrder="9" Kod="EUR" CurrencyCode="EUR"><ForexBuying>55.0729</ForexBuying><ForexSelling>55.1721</ForexSelling>
		<BanknoteBuying></BanknoteBuying><BanknoteSelling/></Currency></Tarih_Date>"#;
        let r = read_tcmb(list).unwrap();
        assert_eq!(Source::Tcmb.kinds().iter().map(|k| r.dollar.of(*k).unwrap()).collect::<Vec<_>>(), [51.5575, 51.6504, 51.5214, 51.7279]);
        assert_eq!((r.euro.of(Kind::Sells), r.euro.of(Kind::CashBuys), r.euro.of(Kind::CashSells)), (Some(55.1721), None, None));
        assert_eq!((r.gram, r.time(Date::new(2026, 12, 28)).as_str(), r.of(Date::new(2026, 12, 28)), r.sound()), (None, "28.12.2026", true, true));
        assert_eq!(r.said(Kind::CashSells), "Dolar 51,73, Euro – TL");
        for bad in ["", "<html>", &list.replace("51.6504", ""), &list.replace("28.12.2026", "bugün"), &list[..400]] {
            assert!(read_tcmb(bad).is_none());
        }
    }
    #[test]
    fn the_central_bank_is_asked_once_a_working_day() {
        // Monday the 28th; the clock is that of Turkey.
        let at = |d: u8, h: i64, m: i64| Date::new(2026, 12, d).at(h * 60 + m) - 3 * 3600;
        let have = |d: u8| Rates { stamp: format!("2026-12-{d}"), ..read(&answer("23:26:01", 51.0, 55.0, 6018.3)).unwrap() };
        let rests = |d: u8, now, asked| Source::Tcmb.rests(&have(d), now, asked).unwrap().as_secs() / 60;
        // It has that of today: until tomorrow, however often it starts.
        assert_eq!([rests(28, at(28, 16, 35), true), rests(28, at(28, 16, 35), false), rests(28, at(29, 9, 35), false)], [23 * 60, 23 * 60, 6 * 60]);
        // From Friday over the weekend to Monday.
        assert_eq!([rests(25, at(25, 15, 35), true), rests(25, at(27, 15, 35), false), rests(25, at(28, 15, 34), false)], [3 * 24 * 60, 24 * 60, 1]);
        // The time has come. If the old one is still there it looks a few times more, then the next working day.
        assert_eq!([rests(25, at(28, 15, 35), false), rests(25, at(28, 15, 35), true), rests(25, at(28, 18, 34), true), rests(25, at(28, 18, 35), true)], [0, 30, 30, 21 * 60]);
        assert_eq!(rests(21, at(27, 12, 0), false), 0, "from long ago");
        assert_eq!(Source::Market.rests(&have(28), at(28, 16, 0), true), None);
    }
    #[test]
    fn reads_altinkaynak() {
        let row = |code: &str, a: &str, b: &str| format!(r#"{{"Alis":"{a}","Satis":"{b}","Kod":"{code}","GuncellenmeZamani":"28.12.2026 16:08:08"}}"#);
        let money = format!("[{},{}]", row("USD", "51,340", "51,600"), row("EUR", "54,677", "55,065"));
        let gold = format!("[{},{}]", row("GA50", "296.894", "305.912"), row("GA", "5.939", "6.052"));
        let r = read_altinkaynak(&money, &gold).unwrap();
        assert_eq!((r.dollar.buys, r.dollar.sells, r.euro.buys, r.gram.unwrap().buys, r.gram.unwrap().sells), (Some(51.34), 51.6, Some(54.677), Some(5939.0), 6052.0));
        assert_eq!((r.stamp.as_str(), r.time(Date::new(2026, 12, 28)).as_str(), r.time(Date::new(2026, 12, 29)).as_str()), ("2026-12-28 16:08", "16:08", "28.12 16:08"));
        assert!(read_altinkaynak(&money, "[]").is_none() && read_altinkaynak("{}", &gold).is_none() && read_altinkaynak(&money.replace("16:08:08", "ğ"), &gold).is_none());
    }
    #[test]
    fn each_source_has_its_own_prices() {
        assert_eq!([Kind::CashBuys, Kind::CashSells, Kind::Buys].map(|k| Source::Market.kind(k)), [Kind::Buys, Kind::Sells, Kind::Buys]);
        assert_eq!(Source::Tcmb.kind(Kind::CashBuys), Kind::CashBuys);
        // Where one of the addresses says nothing, the next is asked.
        let asked = std::cell::RefCell::new(vec![]);
        assert!(Source::Market
            .ask(|u| {
                asked.borrow_mut().push(u.to_string());
                None
            })
            .is_none());
        assert_eq!(asked.borrow().len(), 1 + 1);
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
        assert_eq!((r.dollar.moved(), r.euro.moved(), r.gram.unwrap().moved()), (Ordering::Greater, Ordering::Less, Ordering::Less));
        assert_eq!(read(&text.replace("0.01", "0")).unwrap().dollar.moved(), Ordering::Equal);
        assert_eq!(read(&text.replace("\"Change\":0.01", "\"x\":1")).unwrap().dollar.moved(), Ordering::Equal, "a price without a change is still a price");
    }
    #[test]
    fn writes_prices_the_turkish_way() {
        assert_eq!([51.6242, 0.5, 999.99, 999.996, 6018.3, 12345678.4].map(lira), ["51,62", "0,50", "999,99", "1.000", "6.018", "12.345.678"]);
        assert_eq!([0.01, -0.4, 12.5].map(percent), ["%0,01", "%0,40", "%12,50"]);
    }
}
