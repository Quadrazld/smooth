//! The sound of a notification: two soft notes, made here, so that there is no file and none can be loud.

const RATE: u32 = 44_100;
/// How long it takes, in seconds.
pub const LONG: f32 = 0.8;
/// The highest a wave gets at the very top of the slider, of all there is. Many sounds of Windows get to more than twice of that.
const MOST: f32 = 0.3;
const LEAST: f32 = 0.015;

/// How high the wave gets for a place of the slider. Ears hear steps by how many times louder something is.
pub fn peak(level: f32) -> f32 {
    if level.is_finite() && level > 0.005 {
        LEAST * (MOST / LEAST).powf(level.min(1.0))
    } else {
        0.0
    }
}
/// A whole `.wav`, as Windows plays it from memory.
pub fn wav(level: f32) -> Vec<u8> {
    let (n, peak) = ((RATE as f32 * LONG) as u32, peak(level));
    // A fifth, the second note a little later and softer. Each comes within 15 ms, without a click, and rings out.
    let note = |t: f32, from: f32, hz: f32, loud: f32| {
        let t = t - from;
        if t < 0.0 {
            return 0.0;
        }
        let turn = std::f32::consts::TAU * hz * t;
        let rises = (t / 0.015).min(1.0);
        rises * rises * (3.0 - 2.0 * rises) * (-t / 0.14).exp() * loud * (0.88 * turn.sin() + 0.12 * (2.0 * turn).sin())
    };
    let mut v = Vec::with_capacity(44 + 2 * n as usize);
    v.extend(b"RIFF");
    v.extend((36 + 2 * n).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend([1u16, 1].iter().flat_map(|x| x.to_le_bytes()));
    v.extend([RATE, RATE * 2].iter().flat_map(|x| x.to_le_bytes()));
    v.extend([2u16, 16].iter().flat_map(|x| x.to_le_bytes()));
    v.extend(b"data");
    v.extend((2 * n).to_le_bytes());
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let ends = ((LONG - t) / 0.05).min(1.0);
        let s = (note(t, 0.02, 587.33, 0.6) + note(t, 0.13, 880.0, 0.5)) * ends;
        v.extend((((s * peak).clamp(-peak, peak) * 32767.0).round() as i16).to_le_bytes());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn samples(level: f32) -> Vec<i32> {
        wav(level)[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as i32).collect()
    }
    #[test]
    fn it_is_a_whole_file() {
        let v = wav(0.5);
        assert_eq!((&v[..4], &v[8..16], &v[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
        assert_eq!(u32::from_le_bytes(v[4..8].try_into().unwrap()) as usize + 8, v.len());
        assert_eq!(u32::from_le_bytes(v[40..44].try_into().unwrap()) as usize + 44, v.len());
    }
    #[test]
    fn it_is_never_loud_and_never_clicks() {
        let top = |l: f32| samples(l).iter().map(|s| s.abs()).max().unwrap();
        assert!(top(1.0) <= (32767.0 * MOST) as i32 + 1 && top(9.0) == top(1.0));
        assert!(top(1.0) > 2 * top(0.7) && top(0.7) > top(0.4) && top(0.4) > top(0.1) && top(0.1) > 0);
        assert!([0.0, -1.0, f32::NAN].iter().all(|l| top(*l) == 0));
        let s = samples(1.0);
        assert!(s[0] == 0 && s.last().unwrap().abs() < 20 && s.windows(2).all(|w| (w[1] - w[0]).abs() < 1500));
    }
}
