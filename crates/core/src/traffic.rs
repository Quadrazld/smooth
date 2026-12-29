//! What of Smooth goes online, where to and how often: the same for everybody to see in the settings. Every request says what it is for
//! (`Why`), so none can be added without appearing there.
use crate::config::Config;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    Weather,
    Rates,
    Lyrics,
    Covers,
    Lists,
    Songs,
    Calendars,
    Github,
    Limits,
    Discord,
    Update,
}
impl Why {
    pub const ALL: [Why; 11] = [Why::Weather, Why::Rates, Why::Lyrics, Why::Covers, Why::Lists, Why::Songs, Why::Calendars, Why::Github, Why::Limits, Why::Discord, Why::Update];
}

/// The requests for one thing since the start of the program. Only the hosts, since an address can have a key in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// When the last one was sent, in UTC.
    pub at: i64,
    pub times: u32,
    /// Whether that one was answered at all.
    pub answered: bool,
    pub hosts: Vec<String>,
}
impl Seen {
    const MOST: usize = 8;
    pub fn sent(&mut self, host: &str, at: i64) {
        (self.at, self.times, self.answered) = (at, self.times.saturating_add(1), false);
        self.met(host);
    }
    /// `host` is another one if the first sent us on.
    pub fn heard(&mut self, host: &str) {
        self.answered = true;
        self.met(host);
    }
    fn met(&mut self, host: &str) {
        if !host.is_empty() && self.hosts.len() < Self::MOST && !self.hosts.iter().any(|h| h == host) {
            self.hosts.push(host.to_owned());
        }
    }
}
pub type Log = BTreeMap<Why, Seen>;

/// The host of an address. Nothing of a name and password in front of it, nor of what follows.
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or("", |x| x.1);
    let rest = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let rest = rest.rsplit('@').next().unwrap_or_default();
    rest.split(':').next().unwrap_or_default()
}

/// Which islands are on a bar, as far as that decides whether something is asked for.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shown {
    pub rates: bool,
    pub limits: bool,
    pub battery: bool,
    pub lights: bool,
    pub discord: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: &'static str,
    /// Where to, or what it would be without anything typed.
    pub to: String,
    pub often: &'static str,
    pub on: bool,
    pub last: Option<Seen>,
}

/// What leaves the house.
pub fn online(c: &Config, shown: Shown, log: &Log) -> Vec<Row> {
    Why::ALL.iter().map(|w| one(*w, c, shown, log.get(w).cloned())).collect()
}
fn one(w: Why, c: &Config, shown: Shown, last: Option<Seen>) -> Row {
    use crate::rates::Source;
    let of = |v: &[String]| v.iter().filter(|u| u.starts_with("https://")).map(|u| host(u).to_owned()).collect::<Vec<_>>();
    let fixed = |v: &[&str]| v.iter().map(|h| h.to_string()).collect::<Vec<_>>();
    let (name, to, often, on) = match w {
        Why::Weather => ("Hava durumu", fixed(&["api.open-meteo.com"]), "yarım saatte bir", c.weather.town.is_some()),
        Why::Rates => {
            let often = if c.rates.source == Source::Tcmb { "iş günlerinde bir kez" } else { "15 dakikada bir" };
            ("Kurlar", fixed(&[c.rates.source.host()]), often, shown.rates)
        }
        Why::Lyrics => ("Şarkı sözleri", fixed(&["lrclib.net", "unison.betterlyrics.org"]), "yeni şarkıda", c.lyrics.on && !c.lyrics.apps.is_empty()),
        Why::Covers => ("Sıradakilerin kapakları", fixed(&["yt3.googleusercontent.com"]), "listede ilk görünüşte", c.home.aeri && c.home.covers),
        Why::Lists => ("Çalma listelerinin adı ve kapağı", fixed(&["www.youtube.com"]), "telefonda Listeler açılınca", c.remote.on && c.home.aeri),
        Why::Songs => ("Şarkı arama", fixed(&[crate::find::HOST]), "sen arayınca", c.home.aeri),
        Why::Calendars => ("Takvimler", of(&c.feeds.calendars), "yarım saatte bir", !c.feeds.calendars.is_empty()),
        Why::Github => ("GitHub katkıları", fixed(&["github.com"]), "saatte bir", !c.feeds.github.is_empty()),
        Why::Limits => {
            let to = of(&c.ai.sources);
            let on = !to.is_empty();
            ("Yapay zeka limitleri", to, if shown.limits { "5 dakikada bir" } else { "10 dakikada bir" }, on)
        }
        Why::Discord => ("Discord izni", fixed(&["discord.com"]), "haftada bir", shown.discord && !c.discord.client_id.is_empty()),
        Why::Update => ("Yeni sürüm", fixed(&["api.github.com"]), if c.general.updates { "6 saatte bir" } else { "yalnızca düğmeye basınca" }, c.general.updates),
    };
    let mut hosts: Vec<String> = vec![];
    // Where it really went, too: a server may send us on to another.
    for h in to.into_iter().chain(last.iter().flat_map(|l| l.hosts.clone())) {
        if !hosts.contains(&h) {
            hosts.push(h);
        }
    }
    let to = if hosts.is_empty() { "eklediğin adresler".into() } else { hosts.join(", ") };
    Row { name, to, often, on, last }
}

/// What stays in the house, or on this computer.
pub fn home(c: &Config, shown: Shown) -> Vec<Row> {
    let row = |name, to: &str, often, on| Row { name, to: to.into(), often, on, last: None };
    let hue = c.hue.address.trim();
    vec![
        row("Philips Hue", if hue.is_empty() { "köprün" } else { hue }, "ışıklar ayarlanırken", shown.lights && !hue.is_empty()),
        row("Govee", "ev ağındaki ışıklar", "ışıklar ayarlanırken", shown.lights && c.govee.on),
        row("Telefondan kumanda", "ev ağındaki telefonun buraya bağlanır", "sen kullandıkça", c.door.on || c.remote.on),
        row("Discord uygulaması", "bu bilgisayar", "ada açıkken", shown.discord && !c.discord.client_id.is_empty()),
        row("Aeri", "bu bilgisayar", "müzik çalarken", c.home.aeri),
        row("Logitech G HUB", "bu bilgisayar", "5 dakikada bir", shown.battery),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_host_of_an_address_is_kept() {
        for (url, h) in [
            ("https://api.example.com/a?key=1", "api.example.com"),
            ("https://me:secret@cal.example.com:8443/x.ics", "cal.example.com"),
            ("https://example.com?token=a@b", "example.com"),
            ("https://example.com", "example.com"),
            ("nonsense", ""),
            ("", ""),
        ] {
            assert_eq!(host(url), h);
        }
    }
    #[test]
    fn requests_are_counted_with_where_they_went() {
        let mut s = Seen::default();
        s.sent("github.com", 100);
        assert_eq!((s.times, s.answered), (1, false));
        s.heard("files.example.com");
        s.sent("github.com", 200);
        assert_eq!((s.at, s.times, s.answered, s.hosts.len()), (200, 2, false, 2), "the last one is still on its way");
        (0..50).for_each(|n| s.heard(&format!("{n}.example.com")));
        assert_eq!(s.hosts.len(), Seen::MOST);
    }
    #[test]
    fn nothing_is_on_until_somebody_wants_it() {
        let c = Config::default();
        let all = online(&c, Shown::default(), &Log::new());
        assert_eq!(all.len(), Why::ALL.len());
        assert!(all.iter().all(|r| !r.on && r.last.is_none() && !r.to.is_empty()), "{all:?}");
    }
    #[test]
    fn rows_say_what_is_set() {
        let mut c = Config::default();
        c.feeds.calendars = vec!["https://me:pw@cal.example.com/private-abc/basic.ics".into()];
        c.rates.source = crate::rates::Source::Tcmb;
        c.ai.sources = vec!["C:\\limits.json".into()];
        let mut log = Log::new();
        log.entry(Why::Update).or_default().sent("api.github.com", 5);
        log.entry(Why::Update).or_default().heard("elsewhere.example.com");
        let rows = online(&c, Shown { rates: true, ..Shown::default() }, &log);
        let of = |w: Why| &rows[Why::ALL.iter().position(|x| *x == w).unwrap()];
        assert_eq!((of(Why::Calendars).to.as_str(), of(Why::Calendars).on), ("cal.example.com", true), "never the address, it is a key");
        assert_eq!((of(Why::Rates).to.as_str(), of(Why::Rates).often, of(Why::Rates).on), ("www.tcmb.gov.tr", "iş günlerinde bir kez", true));
        assert!(!of(Why::Limits).on, "a file is not online");
        assert_eq!(of(Why::Update).to, "api.github.com, elsewhere.example.com");
        assert!(home(&c, Shown::default()).iter().filter(|r| r.name != "Aeri").all(|r| !r.on));
    }
}
