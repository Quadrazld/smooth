//! Switching the computer off after a while, or sending it to sleep. It goes by the clock and not by a count: a computer that slept through the moment must not go off the minute somebody opens it.

/// How long before it says so, in seconds.
const WARNINGS: [i64; 2] = [60, 5 * 60];
/// So much later the moment has passed.
const LATE: i64 = 2 * 60;
/// Less is a slip, and nobody could call it off.
const LEAST: i64 = 60;
const MOST: i64 = 24 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// Seconds since 1970.
    pub at: i64,
    /// It only goes to sleep.
    pub sleep: bool,
    /// The last warning there was, or that is not needed.
    told: i64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now {
    Wait,
    /// Say that it is so many minutes away.
    Warn(i64),
    Off,
    /// It was asleep then. Nothing is switched off any more.
    Missed,
}
impl Plan {
    pub fn new(now: i64, secs: i64, sleep: bool) -> Plan {
        Plan::at(now + secs.clamp(LEAST, MOST), now, sleep)
    }
    /// One that another copy of the program made. Whoever has just chosen a short time knows it.
    pub fn at(at: i64, now: i64, sleep: bool) -> Plan {
        Plan { at, sleep, told: WARNINGS.into_iter().find(|w| at - now <= *w).unwrap_or(i64::MAX) }
    }
    pub fn look(&mut self, now: i64) -> Now {
        let left = self.at - now;
        if left <= -LATE {
            return Now::Missed;
        }
        if left <= 0 {
            return Now::Off;
        }
        match WARNINGS.into_iter().find(|w| left <= *w) {
            Some(w) if w < self.told => {
                self.told = w;
                Now::Warn((left + 59) / 60)
            }
            _ => Now::Wait,
        }
    }
    /// Seconds until there is something to do.
    pub fn next(&self, now: i64) -> u64 {
        let warnings = WARNINGS.into_iter().filter(|w| *w < self.told).map(|w| self.at - w);
        warnings.chain([self.at]).map(|t| t - now).filter(|t| *t > 0).min().unwrap_or(0) as u64
    }
    /// What is said so many minutes before.
    pub fn warning(&self, minutes: i64) -> String {
        let after = if minutes < 60 { format!("{minutes} dakika") } else { span(minutes) };
        format!("Bilgisayar {after} sonra {}", if self.sleep { "uyuyacak" } else { "kapanacak" })
    }
    /// What is said when the moment has passed. One that was to sleep has slept.
    pub fn missed(&self) -> Option<[&'static str; 2]> {
        (!self.sleep).then_some(["Bilgisayar kapatılmadı", "Kapanma saati uykudayken geçti"])
    }
    /// Minutes left, the one that has begun included.
    pub fn minutes(&self, now: i64) -> i64 {
        ((self.at - now).max(0) + 59) / 60
    }
}
/// What a copy that is only tried out says instead of doing it.
pub fn instead(sleep: bool) -> &'static str {
    if sleep {
        "Bilgisayar şimdi uyurdu"
    } else {
        "Bilgisayar şimdi kapanırdı"
    }
}
/// `3 sa 59 dk`
pub fn span(minutes: i64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} dk"),
        (h, 0) => format!("{h} sa"),
        (h, m) => format!("{h} sa {m} dk"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_twice_and_goes_off() {
        let mut p = Plan::new(1000, 3600, false);
        assert_eq!((p.look(1000), p.next(1000), p.minutes(1000)), (Now::Wait, 3300, 60));
        assert_eq!((p.look(4299), p.look(4300), p.look(4301)), (Now::Wait, Now::Warn(5), Now::Wait));
        assert_eq!((p.next(4301), p.look(4540), p.look(4541)), (239, Now::Warn(1), Now::Wait));
        assert_eq!((p.next(4541), p.look(4599), p.look(4600), p.next(4600)), (59, Now::Wait, Now::Off, 0));
    }
    #[test]
    fn a_short_time_needs_no_word_at_once() {
        assert_eq!(Plan::new(0, 60, true).warning(1), "Bilgisayar 1 dakika sonra uyuyacak");
        assert_eq!(Plan::new(0, 5400, false).warning(90), "Bilgisayar 1 sa 30 dk sonra kapanacak");
        let mut p = Plan::new(0, 300, false);
        assert_eq!((p.look(0), p.next(0), p.look(240)), (Now::Wait, 240, Now::Warn(1)));
        let mut p = Plan::new(0, 5, false);
        assert_eq!((p.at, p.look(0), p.next(0)), (60, Now::Wait, 60));
        assert_eq!(Plan::new(0, i64::MAX / 2, false).at, MOST);
    }
    #[test]
    fn what_was_slept_through_does_not_happen() {
        let mut p = Plan::new(0, 3600, false);
        assert_eq!(p.look(3600 + LATE), Now::Missed);
        assert!(p.missed().is_some() && Plan { sleep: true, ..p }.missed().is_none(), "it slept, as was asked for");
        // Awake shortly before: one word, about what is left.
        assert_eq!((p.look(3420), p.look(3421)), (Now::Warn(3), Now::Wait));
    }
    #[test]
    fn it_says_what_it_will_do() {
        let [off, sleep] = [false, true].map(|s| Plan::new(0, 3600, s));
        assert_eq!((off.warning(5), sleep.warning(1)), ("Bilgisayar 5 dakika sonra kapanacak".into(), "Bilgisayar 1 dakika sonra uyuyacak".into()));
        assert_eq!((off.at, off.next(0)), (sleep.at, sleep.next(0)));
    }
    #[test]
    fn spans() {
        assert_eq!([1, 60, 239, 240].map(span), ["1 dk", "1 sa", "3 sa 59 dk", "4 sa"]);
    }
}
