//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island, Pin};
use smooth_core::layout::{fit_apps, grow, seated, tow, under, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// Where the pinned panel of the music begins on this screen, if it was taken aside.
fn aside(st: &State, ctx: Ctx) -> Option<f32> {
    st.away.filter(|a| a.0 == ctx.monitor).map(|a| a.1 - crate::views::home::W / 2.0)
}
/// Whether the button for the diaries stands in its own corner. With the bar at the top that is a place of the bar.
pub fn cornered(st: &State) -> bool {
    st.cfg.diary.corner && st.cfg.bar.edge == Edge::Bottom
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let screen = st.screen_of(ctx.monitor);
    let mut order = st.cfg.bar.order_for(screen).to_vec();
    if st.cfg.bar.batteries_beside(screen) {
        order.retain(|i| *i != Island::Battery);
    }
    // Downloads that share the place of the clock have none of their own.
    let shared = st.fetch_host(ctx.monitor).is_some();
    order.retain(|i| !shared || *i != Island::Downloads);
    order.retain(|i| st.guest_host(ctx.monitor, *i).is_none());
    // It is there only while it runs, so nobody has to choose it before. Its place is beside the pill.
    // Downloads are like that too.
    let guests: Vec<Island> = [Island::Timer, Island::Downloads].into_iter().filter(|g| st.cfg.bar.visits(screen, *g) && !(shared && *g == Island::Downloads)).collect();
    if let Some(n) = order.iter().position(|i| *i == Island::Pill) {
        for (at, g) in guests.iter().enumerate() {
            order.insert(n + 1 + at, *g);
        }
    }
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| !matches!(i.kind, Island::Tray | Island::Battery | Island::Discord | Island::Timer | Island::Downloads) || i.w > 0.0);
    // Alone in its corner it takes nothing from the bar.
    let mut alone = None;
    if cornered(st) {
        if let Some(n) = items.iter().position(|i| i.kind == Island::Diary) {
            let it = items.remove(n);
            alone = (!st.corner_taken.contains(&ctx.monitor)).then_some(it);
        }
    }
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    let arrow = if smooth_core::tasks::any_shut(&st.all_tasks_on(ctx.monitor)) { bar::ARROW } else { 0.0 };
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (10.0 + bar::SLOT + arrow, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own. The rest stays in the middle.
    // Islands at the edges are not part of the row.
    let pin = |i: Island| st.cfg.bar.pin_for(screen, if guests.contains(&i) { Island::Pill } else { i });
    // One that comes and goes by itself does not count, or the button would leave its corner and return with every download.
    let last = items.iter().rposition(|i| i.kind == Island::ShowDesktop || pin(i.kind).is_none() && !i.kind.visits());
    let corner = last.filter(|n| items[*n].kind == Island::ShowDesktop && pin(Island::ShowDesktop) != Some(Pin::Left) && !st.cfg.bar.free(screen)).map(|n| items.remove(n));
    let corner = corner.map(|i| Placed { kind: i.kind, x: (ctx.w - MARGIN - i.w).floor(), w: i.w });
    // Islands can sit at the edges, leaving the middle free; the rest stay in a row in the middle.
    let width = ctx.w;
    // `taken`: what the corner needs at the right edge.
    let lay = |items: &[Item<Island>], taken: f32| {
        let on = |p: Option<Pin>| -> Vec<Item<Island>> { items.iter().filter(|i| pin(i.kind) == p).copied().collect() };
        let mut out = seated([&on(Some(Pin::Left)), &on(None), &on(Some(Pin::Right))], width, taken, GAP, MARGIN);
        out.sort_by(|a, b| a.x.total_cmp(&b.x));
        out
    };
    let mut placed = lay(&items, corner.map_or(0.0, |c| c.w + GAP));
    let corner = corner.filter(|c| {
        let room = placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x);
        if !room {
            items.push(Item { kind: c.kind, w: c.w });
            placed = lay(&items, 0.0);
        }
        room
    });
    // The pill goes along with the pinned panel of the music.
    if let (Some(x), Some(p)) = (aside(st, *ctx), placed.iter().find(|p| p.kind == Island::Pill)) {
        let x = under(x, crate::views::home::W, p.w, ctx.w, MARGIN);
        placed = tow(&placed, Island::Pill, x, corner.map_or(ctx.w, |c| c.x - GAP + MARGIN), GAP, MARGIN);
    }
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    // Like everything next to a panel, it leaves when there is no room for both.
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x)));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = bar::at_rest(p.kind);
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ => bar::height(st, sh, ctx.monitor, p.kind),
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).chain(alone.map(|i| (i.kind, rect(MARGIN, MARGIN, i.w, i.w)))).collect()
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let told = if st.beside_music() && st.told() == Some(crate::state::Pill::Toast) { bar::TALL } else { 0.0 };
    let inset = MARGIN + bar::pill_height(st).max(told) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + bar::PILL_H - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// The settings: in the middle, or where they were dragged to, clear of the bar.
pub fn sheet(st: &State, ctx: Ctx, s: (f32, f32)) -> Rect {
    if st.sheet_by == (0.0, 0.0) {
        return middle(ctx, s);
    }
    let bar = STRIP + 4.0;
    let y = if st.cfg.bar.edge == Edge::Top { bar } else { MARGIN };
    smooth_core::layout::settle(middle(ctx, s), st.sheet_by, rect(MARGIN, y, ctx.w - 2.0 * MARGIN, ctx.h - bar - MARGIN))
}
/// Out of the way of the settings, and of the bar.
pub fn corner(st: &State, s: (f32, f32)) -> Rect {
    rect(24.0, if st.cfg.bar.edge == Edge::Top { STRIP + 24.0 } else { 24.0 }, s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let (original, main) = (islands(&st, &sh, &mut ctx, None), st.main_screen());
        st.cfg.bar.toggle_tray_pin("app:chat:1", main);
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key, main);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn the_button_for_the_desktop_can_be_pulled_out_of_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let s = st.screen_of(ctx.monitor);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let last = *st.cfg.bar.order.iter().rfind(|i| **i != Island::ShowDesktop).unwrap();
        let at = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).into_iter().find(|i| i.0 == Island::ShowDesktop).unwrap().1;
        st.cfg.bar.carry(s, Island::ShowDesktop, Some(last), None, 0.1);
        let v = islands(&st, &sh, &mut ctx, None);
        let n = v.iter().position(|i| i.0 == Island::ShowDesktop).unwrap();
        assert_eq!(v[n - 1].1.right() + GAP, v[n].1.x, "it is one of the row");
        st.cfg.bar.carry(s, Island::ShowDesktop, Some(last), None, 0.9);
        assert!(at(&st, &mut ctx).right() >= ctx.w - MARGIN - 1.0);
    }
    #[test]
    fn a_message_takes_the_place_of_the_clock() {
        use crate::state::{Pill, To, Toast};
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let host = crate::overlay::clock_on(&st, ctx.monitor);
        st.displays = vec![(ctx.monitor, st.screen_of(ctx.monitor))];
        let of = |st: &State, ctx: &mut Ctx, i| islands(st, &sh, ctx, None).into_iter().find(|x| x.0 == i).unwrap().1;
        let (clock, music) = (of(&st, &mut ctx, host), st.pill());
        let soon = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let note = smooth_platform::notify::Note { id: 5, app: "Mail".into(), aumid: "m".into(), title: "A".into(), body: "word ".repeat(40), at: 0, face: None, click: None, source: None };
        st.toast = Some(Toast { note, until: soon, to: To::Sender });
        let told = of(&st, &mut ctx, host);
        assert!(st.tells(ctx.monitor, host) && told.w > clock.w.min(350.0) && told.h == bar::TALL && told.bottom() == clock.bottom());
        assert_eq!(st.pill(), music, "the music goes on");
        // All are as wide, so that they can pass by.
        st.toast.as_mut().unwrap().note.body = "ok".into();
        assert_eq!(of(&st, &mut ctx, host).w, told.w);
        assert!(of(&st, &mut ctx, host).h < bar::TALL);
        // Nor does it change its height among those that come together.
        st.toast_past = "word ".repeat(40);
        assert_eq!(of(&st, &mut ctx, host), told);
        st.toast_past.clear();
        // Switched off, or with a screen that has no clock, they are in the pill as before.
        st.cfg.alerts.with_clock = false;
        assert!(st.pill() == Pill::Toast && !st.tells(ctx.monitor, host));
        assert_eq!(of(&st, &mut ctx, host).w, clock.w);
    }
    #[test]
    fn a_timer_comes_beside_the_pill_by_itself() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let there = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).iter().map(|i| i.0).collect::<Vec<_>>();
        assert!(!there(&st, &mut ctx).contains(&Island::Timer));
        st.timer = Some(crate::state::Timer::up(std::time::Duration::ZERO));
        let v = there(&st, &mut ctx);
        let at = |i| v.iter().position(|x| *x == i).unwrap();
        assert_eq!(at(Island::Timer), at(Island::Pill) + 1);
    }
    #[test]
    fn a_download_does_not_call_the_button_out_of_its_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.order.extend([Island::ShowDesktop, Island::Downloads]);
        st.cfg.alerts.downloads_with_clock = false;
        let button = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).into_iter().find(|i| i.0 == Island::ShowDesktop).unwrap().1;
        let before = button(&st, &mut ctx);
        let source = smooth_core::clients::Source::Folder;
        let at = std::time::Instant::now();
        st.fetches.push(crate::state::Fetch {
            source,
            id: "a".into(),
            title: "a".into(),
            path: "a".into(),
            bytes: 1,
            total: 2,
            speed: 0,
            paused: false,
            waits: false,
            done: false,
            placed: 0,
            to_place: 0,
            stops: false,
            still: 0,
            from: None,
            at,
        });
        let all = islands(&st, &sh, &mut ctx, None);
        assert!(all.iter().any(|i| i.0 == Island::Downloads));
        // In the place of the clock they need none of their own, and nothing changes its size.
        st.cfg.alerts.downloads_with_clock = true;
        let host = st.fetch_host(ctx.monitor).unwrap();
        let wide = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).into_iter().map(|i| (i.0, i.1.w)).collect::<Vec<_>>();
        let clock = wide(&st, &mut ctx);
        assert!(!clock.iter().any(|i| i.0 == Island::Downloads) && clock.iter().any(|i| i.0 == host));
        st.turn_face(1);
        assert_eq!((st.face(ctx.monitor, host), wide(&st, &mut ctx)), (Island::Downloads, clock));
        // Their panel grows out of that island: over it, no wider unless it could not be read, and standing on the same edge.
        let what = crate::state::What::Widget(Island::Downloads);
        assert_eq!(crate::overlay::grows_from(&st, &what), Some(host));
        let find = |all: Vec<(Island, Rect)>| all.into_iter().find(|i| i.0 == host).unwrap().1;
        let shut = find(islands(&st, &sh, &mut ctx, None));
        let size = crate::views::size(&st, &sh, ctx, &what);
        let open = find(islands(&st, &sh, &mut ctx, Some((host, size))));
        assert_eq!(size.0, shut.w.max(crate::views::widgets::least(&what)));
        assert!(open.x <= shut.x && open.right() >= shut.right() && open.bottom() == shut.bottom() && open.h > shut.h);
        // Taken off this screen, they are not behind the clock either.
        let s = st.screen_of(ctx.monitor);
        let mut bar = st.cfg.bar.clone();
        bar.put(s, Island::Downloads, smooth_core::config::Seated::Off);
        st.cfg.bar = bar;
        assert_eq!((st.fetch_host(ctx.monitor), st.face(ctx.monitor, host)), (None, host));
        st.cfg.alerts.downloads_with_clock = false;
        assert_eq!(button(&st, &mut ctx), before);
    }
    #[test]
    fn questions_share_the_place_of_the_clock() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let m = ctx.monitor;
        st.displays = vec![(m, st.screen_of(m))];
        st.cfg.alerts.downloads_with_clock = true;
        st.cfg.bar.order.retain(|i| *i != Island::Downloads);
        let wide = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).into_iter().map(|i| (i.0, i.1.w)).collect::<Vec<_>>();
        let before = wide(&st, &mut ctx);
        assert_eq!(st.guest_host(m, Island::Ask), None);
        st.cfg.bar.order.push(Island::Ask);
        let host = st.guest_host(m, Island::Ask).unwrap();
        // Turning to them changes no size, and there are only the two sides until downloads join.
        assert_eq!(wide(&st, &mut ctx), before);
        let sides = st.sides(m, host);
        st.turn_side(m, host, -1);
        assert_eq!((st.face(m, host), wide(&st, &mut ctx)), (Island::Ask, before.clone()));
        assert_eq!(sides.last(), Some(&Island::Ask));
        // They go round, either way.
        st.face_to(host);
        for s in sides.iter().skip(1).chain([&host]) {
            st.turn_side(m, host, 1);
            assert_eq!(st.face(m, host), *s);
        }
        // A download that looks in leaves the place to what was there.
        st.face_to(Island::Ask);
        st.cfg.bar.order.push(Island::Downloads);
        assert_eq!(st.sides(m, host), [host, Island::Downloads, Island::Ask]);
        st.turn_face(-1);
        assert_eq!(st.face(m, host), Island::Downloads);
        st.fetch_leaves();
        assert_eq!(st.face(m, host), Island::Ask);
        // The lists of the home are one more side, with a place of their own if that is wanted.
        st.cfg.bar.order.push(Island::Lists);
        assert_eq!(st.sides(m, host), [host, Island::Downloads, Island::Ask, Island::Lists]);
        st.face_to(Island::Lists);
        assert_eq!((st.face(m, host), crate::overlay::panel_owner(&st, &crate::state::What::Widget(Island::Lists))), (Island::Lists, Some(host)));
        assert!(!wide(&st, &mut ctx).iter().any(|i| i.0 == Island::Lists));
        st.cfg.share.with_clock = false;
        assert_eq!(st.face(m, host), host);
        assert!(wide(&st, &mut ctx).iter().any(|i| i.0 == Island::Lists));
        st.face_to(Island::Ask);
        // The panel grows out of the clock, and out of its own island if it has one.
        let what = crate::state::What::Widget(Island::Ask);
        st.monitor = m;
        assert_eq!(crate::overlay::panel_owner(&st, &what), Some(host));
        st.cfg.ask.with_clock = false;
        assert_eq!((st.face(m, host), crate::overlay::panel_owner(&st, &what)), (host, Some(Island::Ask)));
        assert!(wide(&st, &mut ctx).iter().any(|i| i.0 == Island::Ask));
    }
    #[test]
    fn a_new_download_looks_in_and_leaves_unless_it_was_turned_to() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.order.push(Island::Downloads);
        (st.cfg.alerts.downloads_with_clock, st.cfg.bar.all_screens) = (true, true);
        st.displays = vec![(ctx.monitor, st.screen_of(ctx.monitor))];
        let source = smooth_core::clients::Source::Folder;
        let at = std::time::Instant::now();
        let one = |id: &str| crate::state::Fetch {
            source,
            id: id.into(),
            title: id.into(),
            path: id.into(),
            bytes: 1,
            total: 2,
            speed: 0,
            paused: false,
            waits: false,
            done: false,
            placed: 0,
            to_place: 0,
            stops: false,
            still: 0,
            from: None,
            at,
        };
        let shown = |st: &State| st.fetch().map(|f| f.id.clone()).unwrap();
        st.fetches.push(one("a"));
        // Behind the clock: it comes for a moment, once.
        assert!(st.fetches_come() && st.fetch_face && st.fetch_brief.as_ref().unwrap().1);
        assert!(!st.fetches_come());
        st.fetch_leaves();
        assert!(!st.fetch_face && st.fetch_chosen.is_none() && !st.fetches_come() && !st.fetch_face);
        // In front of it already: the new one falls in from above, and they stay.
        st.turn_face(1);
        let by = st.fetch_turn.by;
        st.fetches.push(one("b"));
        assert!(st.fetches_come() && st.fetch_face && !st.fetch_brief.as_ref().unwrap().1);
        assert_eq!((shown(&st).as_str(), st.fetch_turn.by), ("b", by - 1));
        // Once it has arrived, what still runs is shown again.
        st.fetches[1].done = true;
        assert!(!st.fetches_come() && st.fetch_face);
        assert_eq!(shown(&st), "a");
        // With an island of their own there is no clock to turn to.
        (st.fetch_face, st.cfg.alerts.downloads_with_clock) = (false, false);
        st.fetches.push(one("c"));
        assert!(st.fetches_come() && !st.fetch_face && !st.fetch_brief.as_ref().unwrap().1);
        assert_eq!(shown(&st), "c");
    }
    #[test]
    fn every_island_can_sit_anywhere_on_every_screen() {
        use smooth_core::config::{Screen, Seated};
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        // The second one is the main one.
        st.displays = vec![(7, Screen { key: "a", number: 2, main: true }), (8, Screen { key: "b", number: 1, main: false })];
        (st.main, st.cfg.bar.tray_pins) = (7, vec!["a".into()]);
        for (monitor, s) in st.displays.clone() {
            ctx.monitor = monitor;
            st.cfg.diary.corner = false;
            for i in Island::ALL.iter().copied() {
                // One in the middle keeps it company.
                let other = if i == Island::Cpu { Island::Memory } else { Island::Cpu };
                st.cfg.bar.screens.clear();
                st.cfg.bar.arrange(s, vec![other]);
                let there = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).into_iter().find(|x| x.0 == i).map(|x| x.1);
                assert_eq!(there(&st, &mut ctx), None);
                st.cfg.bar.put(s, i, Seated::Left);
                // Those with nothing to show are not there at all.
                let Some(r) = there(&st, &mut ctx) else {
                    assert!(matches!(i, Island::Tray | Island::Battery | Island::Discord | Island::Timer | Island::Downloads), "{i:?}");
                    continue;
                };
                assert_eq!(r.x, MARGIN, "{i:?}");
                st.cfg.bar.put(s, i, Seated::Right);
                assert!((there(&st, &mut ctx).unwrap().right() - (ctx.w - MARGIN)).abs() <= 1.0, "{i:?}");
                if i != Island::ShowDesktop {
                    // The corner stays with the button for the desktop.
                    st.cfg.bar.arrange(s, vec![other, Island::ShowDesktop, i]);
                    let button = islands(&st, &sh, &mut ctx, None).into_iter().find(|x| x.0 == Island::ShowDesktop).unwrap().1;
                    let r = there(&st, &mut ctx).unwrap();
                    assert!(button.right() >= ctx.w - MARGIN - 1.0 && (r.right() + GAP - button.x).abs() <= 1.0, "{i:?}");
                }
                st.cfg.bar.put(s, i, Seated::Off);
                assert_eq!(there(&st, &mut ctx), None);
            }
        }
    }
    #[test]
    fn islands_at_an_edge_never_lie_under_those_in_the_middle() {
        use smooth_core::config::Seated;
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        let main = st.main_screen();
        let many = [Island::Status, Island::Cpu, Island::Memory, Island::Network, Island::Rates, Island::Disk];
        for side in [Seated::Right, Seated::Left] {
            for corner in [false, true] {
                st.cfg.bar.screens.clear();
                let row = [Island::Apps, Island::Pill].into_iter().chain(many).chain(corner.then_some(Island::ShowDesktop));
                st.cfg.bar.arrange(main, row.collect());
                many.iter().for_each(|i| st.cfg.bar.put(main, *i, side));
                for w in [2560.0, 1920.0, 1536.0, 1366.0, 1100.0] {
                    let v = islands(&st, &sh, &mut screen(w, 900.0).0, None);
                    for two in v.windows(2) {
                        assert!(two[1].1.x - two[0].1.right() >= GAP - 1.0, "{two:?} on {w}, {side:?}");
                    }
                    assert!(v[0].1.x >= MARGIN - 1.0 && v[v.len() - 1].1.right() <= w - MARGIN + 1.0, "{w}");
                }
            }
        }
    }
    #[test]
    fn the_diary_has_a_corner_of_its_own() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::Diary);
        let all = islands(&st, &sh, &mut ctx, None);
        assert_eq!((&all[..before.len()], all.last().unwrap()), (&before[..], &(Island::Diary, rect(MARGIN, MARGIN, 40.0, 40.0))));
        // A window there needs that corner more.
        st.corner_taken = vec![ctx.monitor];
        assert_eq!(islands(&st, &sh, &mut ctx, None), before);
        // On the bar it is one of the others.
        (st.cfg.diary.corner, st.corner_taken) = (false, vec![]);
        let r = islands(&st, &sh, &mut ctx, None).into_iter().find(|i| i.0 == Island::Diary).unwrap().1;
        assert!(r.y > 900.0);
    }
    #[test]
    fn a_bar_has_one_clock() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let mut wide = |st: &State, i| islands(st, &sh, &mut ctx, None).into_iter().find(|x| x.0 == i).map(|x| x.1.w);
        let (before, none) = (wide(&st, Island::Status).unwrap(), wide(&st, Island::Clock));
        assert_eq!(none, None, "it is off until somebody wants it");
        st.cfg.bar.order.push(Island::Clock);
        let (after, clock) = (wide(&st, Island::Status).unwrap(), wide(&st, Island::Clock).unwrap());
        assert!(after < before && clock < 120.0, "{before} {after} {clock}");
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop && *i != Island::Diary).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
