//! What is written on the badges that programs paint themselves. Most are a red spot with a white number, small and never quite in
//! the middle. The number is taken off it, so that it can be painted like the others.

/// A number or a sign without the spot around it: how much of each pixel it covers. `w` is 0 for a spot without anything on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    pub w: u32,
    pub h: u32,
    pub mask: Vec<u8>,
}

/// `bgra` is premultiplied. Nothing if it is any other kind of picture, which then stays as it is.
pub fn sign(bgra: &[u8], w: u32, h: u32) -> Option<Sign> {
    if w == 0 || h == 0 || w > 256 || h > 256 || bgra.len() != (w * h * 4) as usize {
        return None;
    }
    // The corners of what `pick` finds: left, top, and one past right and bottom.
    let around = |pick: &dyn Fn(usize) -> bool| {
        let mut b = (w, h, 0, 0);
        for i in (0..(w * h) as usize).filter(|i| pick(*i)) {
            let (x, y) = (i as u32 % w, i as u32 / w);
            b = (b.0.min(x), b.1.min(y), b.2.max(x + 1), b.3.max(y + 1));
        }
        (b.0 < b.2).then_some(b)
    };
    let px = bgra.as_chunks::<4>().0;
    let solid = |i: usize| px[i][3] > 200;
    let spot = around(&solid)?;
    let (mut full, mut red, mut sum) = (0u32, 0u32, [0u32; 3]);
    for p in px.iter().filter(|p| p[3] > 200) {
        full += 1;
        if p[0].min(p[1]) < 128 {
            red += 1;
            (0..3).for_each(|n| sum[n] += p[n] as u32);
        }
    }
    let area = (spot.2 - spot.0) * (spot.3 - spot.1);
    // A round spot fills three quarters of its box.
    if full * 10 < area * 6 || red * 3 < full {
        return None;
    }
    let [b, g, r] = sum.map(|s| s / red);
    if r < 140 || r * 10 < g * 16 || r * 10 < b * 16 {
        return None;
    }
    let ground = g.min(b).min(200);
    let white = |i: usize| {
        if !solid(i) {
            return 0;
        }
        let low = px[i][0].min(px[i][1]).min(px[i][2]) as u32;
        (low.saturating_sub(ground) * 255 / (255 - ground)).min(255) as u8
    };
    let Some(ink) = around(&|i| white(i) > 90) else { return Some(Sign { w: 0, h: 0, mask: vec![] }) };
    let (iw, ih) = (ink.2 - ink.0, ink.3 - ink.1);
    // As large as the spot: that is its rim.
    if iw * 10 > (spot.2 - spot.0) * 9 || ih * 10 > (spot.3 - spot.1) * 9 {
        return None;
    }
    let mask = (ink.1..ink.3).flat_map(|y| (ink.0..ink.2).map(move |x| (y * w + x) as usize)).map(white).collect();
    Some(Sign { w: iw, h: ih, mask })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A round spot of that colour with a bar on it, not in the middle.
    fn spot(col: [u8; 3], bar: bool) -> Vec<u8> {
        let mut out = vec![];
        for (y, x) in (0..16).flat_map(|y| (0..16).map(move |x| (y, x))) {
            let far = (x as f32 - 7.5).hypot(y as f32 - 7.5);
            out.extend(match () {
                _ if bar && (6..8).contains(&x) && (4..11).contains(&y) => [255; 4],
                _ if far < 8.0 => [col[2], col[1], col[0], 255],
                _ => [0; 4],
            });
        }
        out
    }
    #[test]
    fn a_white_number_comes_off_its_red_spot() {
        let s = sign(&spot([237, 66, 69], true), 16, 16).unwrap();
        assert_eq!((s.w, s.h), (2, 7));
        assert!(s.mask.iter().all(|m| *m == 255));
        assert_eq!(sign(&spot([237, 66, 69], false), 16, 16).unwrap().w, 0);
    }
    #[test]
    fn other_pictures_stay_as_they_are() {
        assert_eq!(sign(&spot([40, 160, 90], true), 16, 16), None);
        assert_eq!(sign(&[0; 16 * 16 * 4], 16, 16), None);
        assert_eq!(sign(&[1, 2, 3], 16, 16), None);
        assert_eq!(sign(&[], 0, 0), None);
    }
}
