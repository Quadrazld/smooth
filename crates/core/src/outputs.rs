//! What the sound comes out of: which one is next, and what to call it.

/// Which of them it is, so many further on from `now`. They go round. If `now` is not among them, a pull leads to the first or the last.
pub fn turned(all: &[&str], now: &str, by: i32) -> Option<usize> {
    let n = i32::try_from(all.len()).ok().filter(|n| *n > 0)?;
    let at = match (all.iter().position(|a| *a == now), by) {
        (Some(at), _) => at as i32 + by % n,
        (None, 0) => return None,
        (None, by) if by > 0 => (by - 1) % n,
        (None, by) => by % n,
    };
    Some(at.rem_euclid(n) as usize)
}
/// Windows says "Speakers (Name of the thing)". The word before it says nothing where there are several, unless it is a name itself.
pub fn name(whole: &str) -> &str {
    const WORDS: [&str; 10] = ["hoparl", "speaker", "kulakl", "headphone", "headset", "earphone", "dijital ses", "digital audio", "nvidia output", "line"];
    let Some((first, rest)) = whole.split_once(" (") else { return whole.trim() };
    let thing = rest.strip_suffix(')').unwrap_or(rest).trim();
    let said = first.trim().to_lowercase();
    if thing.is_empty() || !said.is_empty() && !WORDS.iter().any(|w| said.starts_with(w)) {
        first.trim()
    } else {
        thing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pull_goes_round_and_back() {
        let all = ["a", "b", "c"];
        assert_eq!([0, 1, -1, 2, -4].map(|by| turned(&all, "a", by)), [Some(0), Some(1), Some(2), Some(2), Some(2)]);
        // One that is passed over plays now.
        assert_eq!([0, 1, -1].map(|by| turned(&all, "x", by)), [None, Some(0), Some(2)]);
        assert_eq!((turned(&[], "a", 1), turned(&["a"], "a", 1)), (None, Some(0)));
    }
    #[test]
    fn the_name_is_that_of_the_thing() {
        assert_eq!(name("Kulaklıklar (Arctis Nova 7)"), "Arctis Nova 7");
        assert_eq!(name("G27Q2 (NVIDIA High Definition Audio)"), "G27Q2");
        assert_eq!(name("Hoparlör (Realtek(R) Audio)"), "Realtek(R) Audio");
        assert_eq!((name("Speakers"), name("Hoparlör ()"), name("")), ("Speakers", "Hoparlör", ""));
    }
}
