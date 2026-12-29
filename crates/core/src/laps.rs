//! The laps of a stopwatch.

/// How a lap was, compared with the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Usual,
    Fastest,
    Slowest,
}
/// What each lap took and how it was, from the times at which they ended. All in milliseconds. With fewer than three there is nothing to compare.
pub fn laps(ends: &[i64]) -> Vec<(i64, Mark)> {
    let took: Vec<i64> = ends.iter().enumerate().map(|(i, e)| e - if i > 0 { ends[i - 1] } else { 0 }).collect();
    let (least, most) = (took.iter().min().copied(), took.iter().max().copied());
    let compare = took.len() > 2 && least != most;
    let mark = |t: i64| match Some(t) {
        t if compare && t == least => Mark::Fastest,
        t if compare && t == most => Mark::Slowest,
        _ => Mark::Usual,
    };
    took.iter().map(|t| (*t, mark(*t))).collect()
}
/// `1:02,3`
pub fn exact(ms: i64) -> String {
    format!("{},{}", crate::date::countdown(ms / 1000), ms % 1000 / 100)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn laps_are_what_lies_between() {
        assert_eq!(laps(&[]), []);
        assert_eq!(laps(&[4000, 5000]), [(4000, Mark::Usual), (1000, Mark::Usual)]);
        assert_eq!(laps(&[4000, 5000, 8000, 9000]), [(4000, Mark::Slowest), (1000, Mark::Fastest), (3000, Mark::Usual), (1000, Mark::Fastest)]);
        assert_eq!(laps(&[1000, 2000, 3000])[1].1, Mark::Usual, "all the same");
        assert_eq!((exact(13_456), exact(62_000)), ("0:13,4".into(), "1:02,0".into()));
    }
}
