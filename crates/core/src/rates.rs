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
            // Its arrows need the list before it, which older versions did not keep.
            _ if !asked && have.base.is_none() => 0,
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
    /// The same with prices of an earlier day to compare them to. `kept`: the last ones we had.
    pub fn ask_since(self, get: impl Fn(&str) -> Option<String>, kept: Option<Rates>) -> Option<Rates> {
        let mut new = self.ask(&get)?;
        new.base = match self {
            Source::Market => None,
            Source::Tcmb => new.before_in(kept).or_else(|| {
                let day = new.day()?;
                // The longest holidays have nine days.
                let days = (1..=11).map(|n| day.add(-n)).filter(|d| d.weekday() < 5);
                days.filter_map(|d| read_tcmb(&get(&tcmb_of(d))?).filter(|r| r.day() == Some(d))).next().map(Box::new)
            }),
            Source::Altinkaynak => new.earlier(kept),
        };
        Some(new)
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
    /// How far it has moved today, in percent, as the source works it out; 0 if it does not say. Known from the first reading on, and also
    /// while the markets are closed.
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
    /// Those of an earlier day, to tell how far each has moved since. The market says that itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<Box<Rates>>,
}
/// One of the prices as it is shown.
pub struct Shown {
    /// Gold has a coin for a sign.
    pub sign: &'static str,
    pub name: &'static str,
    pub value: Option<f64>,
    /// In percent, since what [`Rates::since`] says; 0 if that is not known.
    pub moved: f64,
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
    Some(Rates { dollar: price("USD")?, euro: price("EUR")?, gram: Some(price("GRA").or_else(|| price("gram-altin"))?), stamp: v.get("Update_Date")?.as_str()?.into(), base: None })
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
    Some(Rates { dollar: price("USD")?, euro: price("EUR")?, gram: None, stamp: day(&between(xml, "Tarih=\"", "\"")?)?, base: None })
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
    Some(Rates { dollar: price(&dollar)?, euro: price(&find(&money, "EUR")?)?, gram: Some(price(&find(&gold, "GA")?)?), stamp: format!("{} {time}", day(date)?), base: None })
}
/// Which way a price has gone.
pub fn way(moved: f64) -> Ordering {
    // Less than what is shown of it is nothing.
    if moved.abs() < 0.005 {
        Ordering::Equal
    } else {
        moved.total_cmp(&0.0)
    }
}
/// Where the central bank keeps its list of that day. There is none of a holiday.
fn tcmb_of(d: Date) -> String {
    format!("https://www.tcmb.gov.tr/kurlar/{:04}{:02}/{:02}{:02}{:04}.xml", d.y, d.m, d.d, d.m, d.y)
}

impl Rates {
    fn day(&self) -> Option<Date> {
        Date::parse(self.stamp.get(..10)?)
    }
    /// What the same list was compared to when it was read before.
    fn before_in(&self, kept: Option<Rates>) -> Option<Box<Rates>> {
        kept.filter(|k| k.stamp == self.stamp)?.base
    }
    /// The last prices we had from an earlier day, or, if there are none, the first ones of this day.
    fn earlier(&self, kept: Option<Rates>) -> Option<Box<Rates>> {
        let mut k = kept.filter(Rates::sound)?;
        match k.base.take() {
            Some(b) if k.day() == self.day() => Some(b),
            _ if k.stamp < self.stamp => Some(Box::new(k)),
            b => b,
        }
    }
    /// What is shown, in its order.
    pub fn all(&self, k: Kind) -> Vec<Shown> {
        let shown = |sign, name, p: &Price, before: Option<&Price>| {
            let value = p.of(k);
            let since = value.zip(before.and_then(|b| b.of(k))).map(|(now, was)| (now - was) / was * 100.0);
            Shown { sign, name, value, moved: since.unwrap_or(p.today) }
        };
        let b = self.base.as_deref();
        let gram = self.gram.iter().map(|p| shown("", "Gram altın", p, b.and_then(|b| b.gram.as_ref())));
        [shown("$", "Dolar", &self.dollar, b.map(|b| &b.dollar)), shown("€", "Euro", &self.euro, b.map(|b| &b.euro))].into_iter().chain(gram).collect()
    }
    /// Since when the prices have moved as far as it says: `29.12 17:58`. The market does not tell.
    pub fn since(&self, today: Date) -> Option<String> {
        let b = self.base.as_ref()?;
        // The list of a day has no time, but it is always the same.
        Some(if b.stamp.len() < 16 { format!("{}.{} 15:30", b.stamp.get(8..10)?, b.stamp.get(5..7)?) } else { b.time(today) })
    }
    /// All of them in a line.
    pub fn said(&self, k: Kind) -> String {
        self.all(k).iter().map(|s| format!("{} {}", s.name, s.value.map_or("–".into(), lira))).collect::<Vec<_>>().join(", ") + " TL"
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
        // What it is compared to has nothing of its own to be compared to.
        [Some(&self.dollar), Some(&self.euro), self.gram.as_ref()].into_iter().flatten().all(Price::sound) && self.base.as_ref().is_none_or(|b| b.base.is_none() && b.sound())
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
    fn the_list_of_the_bank_is_compared_to_the_one_before() {
        let list = |d: &str, usd: f64| {
            let one = |c: &str| format!(r#"<Currency Kod="{c}" CurrencyCode="{c}"><ForexBuying>{usd}</ForexBuying><ForexSelling>{usd}</ForexSelling><BanknoteBuying></BanknoteBuying></Currency>"#);
            format!(r#"<Tarih_Date Tarih="{d}">{}{}</Tarih_Date>"#, one("USD"), one("EUR"))
        };
        // A Monday; the Friday before was a holiday.
        let asked = std::cell::Cell::new(0);
        let get = |u: &str| {
            asked.set(asked.get() + 1);
            match u {
                TCMB => Some(list("28.12.2026", 51.0)),
                "https://www.tcmb.gov.tr/kurlar/202612/24122026.xml" => Some(list("24.12.2026", 50.0)),
                _ => None,
            }
        };
        let today = Date::new(2026, 12, 28);
        let r = Source::Tcmb.ask_since(get, None).unwrap();
        assert_eq!((r.since(today).as_deref(), asked.get()), (Some("24.12 15:30"), 3));
        let all = r.all(Kind::Sells);
        assert!((all[0].moved - 2.0).abs() < 1e-9 && way(all[0].moved) == Ordering::Greater);
        assert_eq!(way(r.all(Kind::CashBuys)[0].moved), Ordering::Equal, "there is no price of that");
        assert!(r.sound());
        // The same list again: the one before is known by now.
        assert!(Source::Tcmb.ask_since(get, Some(r.clone())) == Some(r) && asked.get() == 4);
        // Without any the prices are there all the same.
        let none = Source::Tcmb.ask_since(|u| (u == TCMB).then(|| list("28.12.2026", 51.0)), None).unwrap();
        assert!(none.base.is_none() && none.since(today).is_none());
    }
    #[test]
    fn a_shop_is_compared_to_what_it_said_the_day_before() {
        let at = |stamp: &str, usd: f64| Rates { stamp: stamp.into(), ..read(&answer("23:26:01", usd, 55.0, 6018.3)).unwrap() };
        let then = |new: Rates, kept: Option<Rates>| Rates { base: new.earlier(kept), ..new };
        let today = Date::new(2026, 12, 30);
        let first = then(at("2026-12-29 09:00", 50.0), None);
        assert!(first.base.is_none());
        // The first day there is only what it said first.
        let noon = then(at("2026-12-29 12:00", 51.0), Some(first));
        let evening = then(at("2026-12-29 18:00", 52.0), Some(noon));
        assert_eq!(evening.since(today).as_deref(), Some("29.12 09:00"));
        // From then on the last word of the day before.
        let next = then(at("2026-12-30 09:00", 52.0), Some(evening));
        let later = then(at("2026-12-30 10:00", 51.48), Some(next));
        assert_eq!(later.since(today).as_deref(), Some("29.12 18:00"));
        assert!((later.all(Kind::Sells)[0].moved + 1.0).abs() < 1e-9);
        assert!(later.sound() && later.base.as_ref().is_some_and(|b| b.base.is_none()));
        // Asked again without anything new.
        assert_eq!(then(at("2026-12-30 10:00", 51.48), Some(later.clone())), later);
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
        let list = || read(&answer("23:26:01", 51.0, 55.0, 6018.3)).unwrap();
        let have = |d: u8| Rates { stamp: format!("2026-12-{d}"), base: Some(Box::new(list())), ..read(&answer("23:26:01", 51.0, 55.0, 6018.3)).unwrap() };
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
        let ways = |text: &str| read(text).unwrap().all(Kind::Sells).iter().map(|s| way(s.moved)).collect::<Vec<_>>();
        assert_eq!(ways(&text), [Ordering::Greater, Ordering::Less, Ordering::Less]);
        assert_eq!(ways(&text.replace("0.01", "0"))[0], Ordering::Equal);
        assert_eq!(ways(&text.replace("\"Change\":0.01", "\"x\":1"))[0], Ordering::Equal, "a price without a change is still a price");
    }
    #[test]
    fn writes_prices_the_turkish_way() {
        assert_eq!([51.6242, 0.5, 999.99, 999.996, 6018.3, 12345678.4].map(lira), ["51,62", "0,50", "999,99", "1.000", "6.018", "12.345.678"]);
        assert_eq!([0.01, -0.4, 12.5].map(percent), ["%0,01", "%0,40", "%12,50"]);
    }
}
