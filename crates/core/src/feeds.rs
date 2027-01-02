//! Parsers for the few things that come from the network, and for Steam's own files.
use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Town {
    pub name: String,
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}

/// Open-Meteo's geocoding answer: every town of that name, so the user can pick.
pub fn towns(json: &str) -> Vec<Town> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let region = [s(t, "admin1"), s(t, "country")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
            Some(Town { name: s(t, "name"), region, lat: t["latitude"].as_f64()?, lon: t["longitude"].as_f64()? })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

pub fn sky(code: i64) -> Sky {
    match code {
        0 | 1 => Sky::Clear,
        2 => Sky::Partly,
        45 | 48 => Sky::Fog,
        51..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95.. => Sky::Storm,
        _ => Sky::Cloudy,
    }
}
/// How much of it comes down, out of the same codes: a little, as usual, or a lot.
fn force(code: i64) -> u8 {
    match code {
        51 | 53 | 56 | 61 | 66 | 71 | 77 | 80 | 85 => 0,
        65 | 67 | 75 | 82 | 86 | 97 | 99 => 2,
        _ => 1,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub temp: f32,
    pub feels: f32,
    pub wind: f32,
    pub humidity: f32,
    pub sky: Sky,
    /// 0 a little, 1 as usual, 2 a lot.
    pub force: u8,
    /// Whether the sun was up when it was asked for; `lit` knows it at any time.
    pub day: bool,
    /// When the sun comes up and goes down, in seconds since 1970.
    pub suns: Vec<(i64, i64)>,
    /// Local hour, temperature, sky, chance of rain, whether the sun is up.
    pub hours: Vec<(u8, f32, Sky, f32, bool)>,
    /// Date, low, high, sky.
    pub days: Vec<(Date, f32, f32, Sky)>,
}

impl Weather {
    /// Is the sun up? The weather is asked for now and then only, and may be from before it went down.
    pub fn lit(&self, utc: i64) -> bool {
        match (self.suns.first(), self.suns.last()) {
            (Some(a), Some(b)) if (a.0..b.1).contains(&utc) => self.suns.iter().any(|s| (s.0..s.1).contains(&utc)),
            _ => self.day,
        }
    }
    pub fn scene(&self, utc: i64) -> crate::air::Scene {
        crate::air::Scene { sky: self.sky, day: self.lit(utc), force: self.force, wind: (self.wind.clamp(0.0, 60.0) / 10.0).round() as u8 }
    }
}
/// `2026-12-24T07:30` in minutes.
fn minutes(t: &str) -> Option<i64> {
    let (h, m) = (t.get(11..13)?.parse::<i64>().ok()?, t.get(14..16)?.parse::<i64>().ok()?);
    Some(Date::parse(t)?.at(h * 60 + m))
}

pub fn weather(json: &str) -> Option<Weather> {
    let v: Value = serde_json::from_str(json).ok()?;
    let c = v.get("current")?;
    let f = |x: &Value| x.as_f64().unwrap_or(0.0) as f32;
    let now = c["time"].as_str()?;
    let h = &v["hourly"];
    let d = &v["daily"];
    // In the time of the town. Where the sun does not come up or go down there is nothing sensible in them.
    let list = |k: &str| d[k].as_array().into_iter().flatten().take(16).map(|t| t.as_str().and_then(minutes)).collect::<Vec<_>>();
    let suns: Vec<(i64, i64)> = list("sunrise").into_iter().zip(list("sunset")).filter_map(|(a, b)| a.zip(b)).filter(|s| s.0 < s.1 && s.1 - s.0 < 86_000).collect();
    let up = |t: &str| {
        let at = minutes(t)?;
        suns.iter().find(|s| s.0.div_euclid(86_400) == at.div_euclid(86_400)).map(|s| (s.0..s.1).contains(&(at + 1800)))
    };
    let hours = h["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter(|(_, t)| t.as_str().is_some_and(|t| t >= now.get(..13).unwrap_or(now)))
        .take(24)
        .filter_map(|(i, t)| {
            let hour: u8 = t.as_str()?.get(11..13)?.parse().ok()?;
            Some((hour, f(&h["temperature_2m"][i]), sky(h["weather_code"][i].as_i64()?), f(&h["precipitation_probability"][i]), up(t.as_str()?).unwrap_or_else(|| (6..21).contains(&hour))))
        })
        .collect();
    let days = d["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(i, t)| Some((Date::parse(t.as_str()?)?, f(&d["temperature_2m_min"][i]), f(&d["temperature_2m_max"][i]), sky(d["weather_code"][i].as_i64()?))))
        .collect();
    Some(Weather {
        temp: f(&c["temperature_2m"]),
        feels: f(&c["apparent_temperature"]),
        wind: f(&c["wind_speed_10m"]),
        humidity: f(&c["relative_humidity_2m"]),
        sky: sky(c["weather_code"].as_i64()?),
        force: force(c["weather_code"].as_i64()?),
        day: c["is_day"].as_i64() != Some(0),
        suns: v["utc_offset_seconds"].as_i64().filter(|o| o.abs() <= 86_400).map_or(vec![], |o| suns.iter().map(|s| (s.0 - o, s.1 - o)).collect()),
        hours,
        days,
    })
}

/// The public contributions calendar of a GitHub profile: `(date, level 0-4, count)`, oldest first.
pub fn contributions(html: &str) -> Vec<(Date, u8, u32)> {
    let attr = |tag: &str, k: &str| -> Option<String> {
        let s = tag.find(&format!("{k}=\""))? + k.len() + 2;
        Some(tag[s..].split('"').next()?.to_string())
    };
    let mut counts = std::collections::HashMap::new();
    for t in html.split("<tool-tip").skip(1) {
        let (Some(id), Some(text)) = (attr(t.split('>').next().unwrap_or(""), "for"), t.split('>').nth(1)) else { continue };
        let n = text.trim_start().split(' ').next().unwrap_or("").replace(',', "").parse::<u32>().unwrap_or(0);
        counts.insert(id, n);
    }
    let mut out: Vec<_> = html
        .split("<td")
        .skip(1)
        .filter_map(|t| {
            let tag = t.split('>').next()?;
            let date = Date::parse(&attr(tag, "data-date")?)?;
            let n = attr(tag, "id").and_then(|id| counts.get(&id).copied()).unwrap_or(0);
            Some((date, attr(tag, "data-level")?.parse().ok()?, n))
        })
        .collect();
    out.sort();
    out
}

/// `"key" "value"` pairs anywhere in a Valve KeyValues file.
pub fn vdf<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    text.lines()
        .filter_map(|l| {
            let mut q = l.split('"');
            q.next()?;
            let k = q.next()?;
            q.next()?;
            let v = q.next()?;
            k.eq_ignore_ascii_case(key).then_some(v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_a_london() {
        let t = towns(
            r#"{"results":[{"name":"London","admin1":"England","country":"United Kingdom","latitude":51.5,"longitude":-0.1},{"name":"London","admin1":"Ontario","country":"Canada","latitude":42.9,"longitude":-81.2}]}"#,
        );
        assert_eq!(t[1].region, "Ontario, Canada");
        assert!(towns("{}").is_empty() && towns("x").is_empty());
    }
    #[test]
    fn reads_weather() {
        let w = weather(
            r#"{"current":{"time":"2026-12-24T11:15","temperature_2m":5.1,"apparent_temperature":2.0,"wind_speed_10m":9,"relative_humidity_2m":80,"weather_code":61,"is_day":1},
          "hourly":{"time":["2026-12-24T10:00","2026-12-24T11:00","2026-12-24T12:00"],"temperature_2m":[4,5,6],"weather_code":[3,61,0],"precipitation_probability":[1,2,3]},
          "daily":{"time":["2026-12-24"],"temperature_2m_min":[1],"temperature_2m_max":[7],"weather_code":[95]}}"#,
        )
        .unwrap();
        assert_eq!((w.sky, w.hours.len(), w.hours[0].0, w.days[0].3), (Sky::Rain, 2, 11, Sky::Storm));
        assert!(weather("{}").is_none());
        // Without the times of the sun it is as it was said.
        assert!(w.suns.is_empty() && w.lit(0) && w.hours[0].4);
        assert_eq!((w.force, w.scene(0).wind), (0, 1));
    }
    #[test]
    fn the_sun_goes_down_while_the_weather_is_old() {
        let w = weather(
            r#"{"utc_offset_seconds":10800,"current":{"time":"2027-01-02T16:15","temperature_2m":5,"weather_code":65,"is_day":1},
          "hourly":{"time":["2027-01-02T16:00","2027-01-02T18:00","2027-01-03T07:00","2027-01-03T12:00"],"temperature_2m":[4,5,6,7],"weather_code":[0,0,0,0],"precipitation_probability":[1,2,3,4]},
          "daily":{"time":["2027-01-02","2027-01-03"],"temperature_2m_min":[1,1],"temperature_2m_max":[7,7],"weather_code":[0,0],
            "sunrise":["2027-01-02T08:25","2027-01-03T08:25"],"sunset":["2027-01-02T17:45","2027-01-03T17:46"]}}"#,
        )
        .unwrap();
        assert_eq!(w.hours.iter().map(|h| h.4).collect::<Vec<_>>(), [true, false, false, true]);
        let local = |day: u8, m: i64| Date::new(2027, 1, day as _).at(m) - 10_800;
        assert_eq!([(2, 17 * 60), (2, 18 * 60), (3, 3 * 60), (3, 9 * 60)].map(|(d, m)| w.lit(local(d, m))), [true, false, false, true]);
        assert!(w.lit(local(9, 0)), "too old to know: as it was said");
        assert_eq!((w.scene(local(2, 18 * 60)).day, w.force), (false, 2));
    }
    #[test]
    fn reads_contributions() {
        let h = r#"<td data-date="2026-12-24" id="d-0-1" data-level="3" role="x"></td><td data-date="2026-12-23" id="d-0-0" data-level="0"></td>
          <tool-tip id="t1" for="d-0-1" x>13 contributions on December 24th.</tool-tip><tool-tip for="d-0-0">No contributions on December 23rd.</tool-tip>"#;
        assert_eq!(contributions(h), [(Date::new(2026, 12, 23), 0, 0), (Date::new(2026, 12, 24), 3, 13)]);
    }
    #[test]
    fn reads_steam() {
        assert_eq!(vdf("\"AppState\"\n{\n\t\"appid\"\t\t\"322170\"\n\t\"name\"\t\t\"Geometry Dash\"\n}", "name"), ["Geometry Dash"]);
    }
}
