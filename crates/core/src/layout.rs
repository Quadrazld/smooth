//! Where the islands go: side by side, the whole row in the middle of the screen.

use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// A row of islands, centred as a whole.
pub fn row<K: Copy>(items: &[Item<K>], width: f32, gap: f32) -> Vec<Placed<K>> {
    let total = items.iter().map(|i| i.w + gap).sum::<f32>() - gap;
    let mut x = ((width - total) / 2.0).round();
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// Islands at the two edges of the screen: `left` from the margin on, `right` up to the margin, with the middle left free.
pub fn pinned<K: Copy>(left: &[Item<K>], right: &[Item<K>], width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let mut out = Vec::with_capacity(left.len() + right.len());
    let mut x = margin;
    for i in left {
        out.push(Placed { kind: i.kind, x: x.round(), w: i.w });
        x += i.w + gap;
    }
    let total = right.iter().map(|i| i.w).sum::<f32>() + gap * right.len().saturating_sub(1) as f32;
    let mut x = width - margin - total;
    for i in right {
        out.push(Placed { kind: i.kind, x: x.round(), w: i.w });
        x += i.w + gap;
    }
    out
}

/// Islands at both edges and a row between them. That is in the middle of the screen, unless one of the edges needs the place.
/// `taken`: what something else needs at the right edge.
pub fn seated<K: Copy>([left, middle, right]: [&[Item<K>]; 3], width: f32, taken: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let mut out = pinned(left, &[], width, gap, margin);
    let from = out.last().map_or(margin, |p| p.x + p.w + gap);
    let end = pinned(&[], right, width - taken, gap, margin);
    let to = end.first().map_or(width - margin, |p| p.x - gap);
    let mut row = row(middle, width, gap);
    if let (Some(a), Some(z)) = (row.first().map(|p| p.x), row.last().map(|p| p.x + p.w)) {
        // With too little for all, it is the right edge that is covered.
        let by = 0f32.min(to - z).max(from - a);
        row.iter_mut().for_each(|p| p.x = (p.x + by).floor());
    }
    out.extend(row);
    out.extend(end);
    out
}

/// One island of a row takes a different width. The others stay where they are, unless it needs their place: then they step aside
/// just as far. `hold` says which point of it stays where it was: 0 is the left edge, 1 the right one. Who no longer fits is left out.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    let mut x = new.x;
    for p in row[..at].iter().rev() {
        x = p.x.min(x - gap - p.w);
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    let mut x = new.x + new.w + gap;
    for p in &row[at + 1..] {
        x = x.max(p.x);
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
        x += p.w + gap;
    }
    out
}

/// One island of a row is taken to `x`, past the others if need be. They stay where they are, unless it needs their place: then they step
/// aside just as far, or into the place it has left. Between the edges and it there is always room for those on that side.
pub fn tow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, x: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(own) = row.iter().find(|p| p.kind == who).copied() else { return row.to_vec() };
    let mut rest: Vec<_> = row.iter().filter(|p| p.kind != who).copied().collect();
    rest.sort_by(|a, b| a.x.total_cmp(&b.x));
    let need = |some: &[Placed<K>]| some.iter().map(|p| p.w + gap).sum::<f32>();
    let end = width - margin;
    let x = x.clamp(margin, (end - own.w).max(margin));
    let mut left = rest.iter().filter(|p| p.x + p.w / 2.0 < x + own.w / 2.0).count();
    while left > 0 && need(&rest[..left]) > x - margin {
        left -= 1;
    }
    while left < rest.len() && need(&rest[left..]) > end - x - own.w && need(&rest[..=left]) <= x - margin {
        left += 1;
    }
    let x = x.min(end - own.w - need(&rest[left..])).max(margin + need(&rest[..left])).round();
    let mut next = x;
    for p in rest[..left].iter_mut().rev() {
        p.x = p.x.min(next - gap - p.w);
        next = p.x;
    }
    let mut from = margin;
    for p in &mut rest[..left] {
        p.x = p.x.max(from);
        from = p.x + p.w + gap;
    }
    let mut from = x + own.w + gap;
    for p in &mut rest[left..] {
        p.x = p.x.max(from);
        from = p.x + p.w + gap;
    }
    let mut next = end + gap;
    for p in rest[left..].iter_mut().rev() {
        p.x = p.x.min(next - gap - p.w);
        next = p.x;
    }
    rest.insert(left, Placed { x, ..own });
    rest
}
/// Where an island of width `w` goes that belongs to a panel from `x` on, `wide` across: under its middle, but at the edge of the
/// screen with it.
pub fn under(x: f32, wide: f32, w: f32, width: f32, margin: f32) -> f32 {
    let half = (wide - w) / 2.0;
    let (left, right) = (x - margin, width - margin - wide - x);
    let at = if half <= 0.0 {
        x + half
    } else if left < half {
        margin + 2.0 * left
    } else if right < half {
        width - margin - w - 2.0 * right
    } else {
        x + half
    };
    at.clamp(margin, (width - margin - w).max(margin))
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way only once the pointer passes its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

/// Where a panel goes that belongs in `middle` and was dragged `by` so much: all of it inside `room`. If it is larger than that,
/// its top left stays, since that is where it is held and closed.
pub fn settle(middle: Rect, by: (f32, f32), room: Rect) -> Rect {
    let within = |v: f32, a: f32, b: f32| if v.is_finite() { v.min(b).max(a).round() } else { a };
    rect(within(middle.x + by.0, room.x, room.right() - middle.w), within(middle.y + by.1, room.y, room.bottom() - middle.h), middle.w, middle.h)
}

/// Tight bounding box `(x, y, w, h)` covering `boxes`, clamped to `0..w` and `0..h`.
/// Empty input yields `(0, 0, 1, 1)` so an input window stays tiny and never spans the screen.
pub fn input_bounds(boxes: &[(i32, i32, i32, i32, i32)], w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (mw, mh) = (w.max(0), h.max(0));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for &(l, t, r, b, _) in boxes {
        let (l, t, r, b) = (l.clamp(0, mw), t.clamp(0, mh), r.clamp(0, mw), b.clamp(0, mh));
        if r > l && b > t {
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        }
    }
    if min_x < max_x && min_y < max_y {
        (min_x, min_y, max_x - min_x, max_y - min_y)
    } else {
        (0, 0, 1, 1)
    }
}

/// What an island that is dragged lies between: the numbers of its neighbours on the left and on the right in `row`, and where it is in the
/// gap between them, from 0 to 1. `row` has the left and the right end of all of them in their order, `n` is the one that is dragged and
/// `at` where it is held now. Another one is passed as soon as the end that goes ahead is over its middle; so the last place at an edge can
/// be reached, however wide the island is.
pub fn between(row: &[(f32, f32)], n: usize, at: (f32, f32), width: f32) -> (Option<usize>, Option<usize>, f32) {
    let mid = |r: &(f32, f32)| (r.0 + r.1) / 2.0;
    let is_right = |(i, r): &(usize, &(f32, f32))| if *i > n { at.1 <= mid(r) } else { at.0 < mid(r) };
    let others = || row.iter().enumerate().filter(|o| o.0 != n);
    let right = others().filter(is_right).min_by(|a, b| mid(a.1).total_cmp(&mid(b.1)));
    let left = others().filter(|o| !is_right(o)).max_by(|a, b| mid(a.1).total_cmp(&mid(b.1)));
    let (from, to) = (left.map_or(0.0, |l| l.1 .1), right.map_or(width, |r| r.1 .0));
    // Without much room to move in the gap there is nothing to be nearer to.
    let room = to - from - (at.1 - at.0);
    let lean = if room < 40.0 { 0.5 } else { ((at.0 - from) / room).clamp(0.0, 1.0) };
    (left.map(|l| l.0), right.map(|r| r.0), lean)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_island_passes_a_small_one_at_the_edge() {
        // The pill in the middle, something small beside it, and the button in the corner.
        let row = [(700.0, 1100.0), (1108.0, 1148.0), (1872.0, 1912.0)];
        let at = |by: f32| between(&row, 0, (700.0 + by, 1100.0 + by), 1920.0);
        assert_eq!((at(0.0).0, at(0.0).1), (None, Some(1)));
        assert_eq!((at(40.0).0, at(40.0).1), (Some(1), Some(2)));
        let (left, right, lean) = at(700.0);
        assert!(left == Some(1) && right == Some(2) && lean > 0.7);
        // Its middle is still far from the corner then.
        assert_eq!((at(795.0).0, at(795.0).1), (Some(2), None));
        // Once they have changed places it does not go to and fro.
        let after = [(1108.0, 1148.0), (1464.0, 1504.0), (1512.0, 1912.0)];
        assert_eq!(between(&after, 2, (1495.0, 1895.0), 1920.0).0, Some(1));
        assert_eq!(between(&after, 2, (1480.0, 1880.0), 1920.0).1, Some(1));
        // The same on the left, and alone.
        assert_eq!(between(&[(8.0, 48.0), (700.0, 1100.0)], 1, (20.0, 420.0), 1920.0).1, Some(0));
        assert_eq!(between(&[(700.0, 1100.0)], 0, (0.0, 400.0), 1920.0), (None, None, 0.0));
    }
    #[test]
    fn an_island_is_towed_past_the_others() {
        let row = |v: &[(char, f32, f32)]| v.iter().map(|&(kind, x, w)| Placed { kind, x, w }).collect::<Vec<_>>();
        let all = row(&[('r', 8.0, 60.0), ('d', 76.0, 80.0), ('p', 300.0, 200.0), ('a', 508.0, 150.0), ('s', 666.0, 80.0)]);
        let to = |x: f32| tow(&all, 'p', x, 1000.0, 8.0, 8.0);
        let short = |v: Vec<Placed<char>>| v.iter().map(|p| (p.kind, p.x)).collect::<Vec<_>>();
        assert_eq!(short(to(300.0)), [('r', 8.0), ('d', 76.0), ('p', 300.0), ('a', 508.0), ('s', 666.0)]);
        // At the left edge the two that were there go into the place it has left; the others do not have to move.
        assert_eq!(short(to(0.0)), [('p', 8.0), ('r', 216.0), ('d', 284.0), ('a', 508.0), ('s', 666.0)]);
        assert_eq!(
            short(to(5000.0)),
            [('r', 8.0), ('d', 76.0), ('a', 546.0), ('s', 704.0), ('p', 792.0)].map(|(k, x)| (
                k,
                if k == 'a' {
                    508.0
                } else if k == 's' {
                    666.0
                } else {
                    x
                }
            ))
        );
        for x in 0..1000 {
            let v = to(x as f32);
            assert!(v.len() == 5 && v[0].x >= 8.0 && v[4].x + v[4].w <= 992.0, "{x} {v:?}");
            assert!(v.windows(2).all(|w| w[0].x + w[0].w + 8.0 <= w[1].x + 0.01), "{x} {v:?}");
        }
    }
    #[test]
    fn an_island_goes_to_the_edge_with_its_panel() {
        let at = |x| under(x, 400.0, 300.0, 1000.0, 8.0);
        assert_eq!([at(8.0), at(300.0), at(592.0), at(58.0)], [8.0, 350.0, 692.0, 108.0]);
        assert_eq!(under(8.0, 400.0, 500.0, 1000.0, 8.0), 8.0);
    }
    #[test]
    fn a_dragged_panel_stays_in_reach() {
        let (room, middle) = (rect(8.0, 8.0, 1904.0, 1004.0), rect(520.0, 218.0, 880.0, 620.0));
        assert_eq!(settle(middle, (0.0, 0.0), room), middle);
        assert_eq!(settle(middle, (-100.4, 50.0), room), rect(420.0, 268.0, 880.0, 620.0));
        for (by, x, y) in [((-9e9, -9e9), 8.0, 8.0), ((9e9, 9e9), 1912.0 - 880.0, 1012.0 - 620.0), ((f32::NAN, f32::INFINITY), 8.0, 8.0)] {
            let r = settle(middle, by, room);
            assert_eq!((r.x, r.y, r.w, r.h), (x, y, 880.0, 620.0), "{by:?}");
        }
        // Remembered from a large screen, shown on one that is smaller than the panel: the top can still be held.
        let small = settle(rect(-120.0, -40.0, 880.0, 620.0), (300.0, 300.0), rect(8.0, 8.0, 640.0, 400.0));
        assert_eq!((small.x, small.y), (8.0, 8.0));
    }
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    #[test]
    fn islands_pinned_to_the_edges_leave_the_middle_free() {
        let out = pinned(&[it('a', 100.0), it('b', 50.0)], &[it('c', 60.0), it('d', 40.0)], 1000.0, 8.0, 8.0);
        let at = |k| out.iter().find(|p| p.kind == k).map(|p| (p.x, p.w)).unwrap();
        assert_eq!((at('a'), at('b')), ((8.0, 100.0), (116.0, 50.0)));
        assert_eq!((at('c'), at('d')), ((884.0, 60.0), (952.0, 40.0)));
        assert!(pinned::<char>(&[], &[], 1000.0, 8.0, 8.0).is_empty());
    }
    #[test]
    fn the_row_in_the_middle_steps_aside_for_the_edges() {
        let at = |v: &[Placed<char>], k| v.iter().find(|p| p.kind == k).unwrap().x;
        let row = [it('a', 200.0), it('p', 200.0)];
        let lay = |l: f32, r: f32| seated([&[it('l', l)], &row, &[it('r', r)]], 1000.0, 0.0, 8.0, 8.0);
        assert_eq!(at(&lay(50.0, 50.0), 'a'), 296.0, "with room for all it is in the middle");
        let v = lay(50.0, 400.0);
        assert_eq!((at(&v, 'p') + 200.0 + 8.0, at(&v, 'r')), (592.0, 592.0));
        assert_eq!(at(&lay(400.0, 50.0), 'a'), 416.0);
        assert_eq!(at(&lay(400.0, 400.0), 'a'), 416.0, "too much for the screen");
        assert_eq!(at(&seated([&[], &row, &[]], 1000.0, 50.0, 8.0, 8.0), 'a'), 296.0, "the corner does not move the middle");
        assert_eq!(seated::<char>([&[], &[], &[it('r', 50.0)]], 1000.0, 0.0, 8.0, 8.0).len(), 1);
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn the_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            let p = row(&items, 1920.0, 8.0);
            let last = p.last().unwrap();
            assert!(even(&p) && p.len() == items.len(), "{p:?}");
            assert!((p[0].x - (1920.0 - last.x - last.w)).abs() <= 1.0, "{p:?}");
        }
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0, 8.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, 8.0, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn those_out_of_the_way_do_not_move() {
        let r = seated([&[it('a', 300.0)], &[it('p', 500.0)], &[it('c', 80.0), it('s', 200.0)]], 1920.0, 0.0, 8.0, 8.0);
        for w in [456.0, 500.0, 700.0] {
            let p = grow(&r, 'p', w, 0.5, 1920.0, 8.0, 8.0);
            assert_eq!((p[0], p[2], p[3]), (r[0], r[2], r[3]), "{w}");
        }
        // Only the one that is in the way steps aside, and no further than it has to.
        let p = grow(&r, 'c', 400.0, 1.0, 1920.0, 8.0, 8.0);
        assert_eq!((p[0], p[1], p[2].x + p[2].w, p[3]), (r[0], r[1], r[2].x + r[2].w, r[3]));
        let p = grow(&r, 'a', 800.0, 0.0, 1920.0, 8.0, 8.0);
        assert_eq!((p[1].x, p[2]), (816.0, r[2]));
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "spa", "the outermost gives way");
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
    #[test]
    fn input_bounds_tightly_wraps_active_regions() {
        assert_eq!(input_bounds(&[], 1920, 1080), (0, 0, 1, 1));
        assert_eq!(input_bounds(&[(500, 500, 500, 520, 0), (-50, -50, -10, -10, 0)], 1920, 1080), (0, 0, 1, 1));
        let bar_and_panel = [(400, 1020, 1520, 1080, 20), (760, 420, 1160, 1020, 24)];
        let b = input_bounds(&bar_and_panel, 1920, 1080);
        assert_eq!(b, (400, 420, 1120, 660));
        assert!(b.2 < 1920 && b.3 < 1080);
        assert_eq!(input_bounds(&[(-40, 1030, 2000, 1120, 18)], 1920, 1080), (0, 1030, 1920, 50));
    }
}
