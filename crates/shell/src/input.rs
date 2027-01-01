//! The mouse and the keyboard.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::overlay::{in_the_middle, stays, Cargo, Panel, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke};
use crate::ui::Role;
use crate::uia::Ask;
use crate::views::topic;
use crate::win::{self, Button, Ev};
use smooth_core::config::{Bar, Island};
use smooth_core::drum::Drum;
use smooth_core::edit::{Move, TextBox};
use smooth_core::i18n::tr;
use smooth_core::layout::{drop_index, move_item};
use smooth_core::queue::Peek;
use smooth_core::song::Tug;
use smooth_core::{rect, Rect};
use smooth_platform::{audio, clipboard, keys, taskbar, util, wins};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// What the held mouse button is doing. Screens are given by their input window.
pub enum Grab {
    None,
    /// Pressed on a place; it counts when released on the same one.
    Press {
        win: isize,
        slot: Slot,
        place: Place,
        label: String,
        button: Button,
        x: f32,
        y: f32,
        drag: Option<String>,
        take: Option<u64>,
        since: Instant,
    },
    /// The player is pulled sideways to turn to another song, and whether the song was wound instead.
    Swipe(Tug, bool),
    /// The island of downloads is pulled up or down; where it last turned.
    /// Whether it is pulled aside, and whether that turns to the clock behind it instead of the next one.
    Fetches(i32, i32, bool, Option<(isize, Island)>),
    /// The button of the lights is pulled up or down. The pointer stays where it was pressed, as there is no room below it.
    Dial(i32, i32),
    /// So is the one that shows the desktop, for the night light.
    Sky(i32, i32),
    /// The same with the island of Discord, which brings it or puts it away.
    Logo(i32, i32),
    /// And the player, for a look at the songs around the one that plays, the sign of the volume, for another output, and the downloads: a drum
    /// takes the place of the island.
    Reel(i32, i32),
    /// The slider and its box, and whether it is one of the thick ones.
    Slide(Slide, Rect, bool),
    Text(Field, Slot),
    /// The drum of the minutes or of the hours: where the pointer is, since when, and whether it has moved.
    Drum {
        minutes: bool,
        y: f32,
        since: Instant,
        moved: bool,
    },
    /// A sticker of the diary: where it was pressed, and whether it has moved.
    Sticker(f32, f32, bool),
    /// The bar beside a list, and how far below the upper end of its handle.
    Bar(Slot, f32),
    /// A song of the queue by its handle.
    Song,
    /// The panel of the music by its end: where it was pressed, how high the list was, and whether it has moved.
    Stretch((f32, f32), f32, bool),
    /// The same panel, pinned, sideways: how far the pointer is from its middle.
    Tow(f32),
    /// An app being moved along the bar.
    App(String, isize),
    Island(Island),
    /// A window hanging on the pointer by its picture.
    Window,
    /// The settings by their top: where they were pressed, how far they were from the middle then, and whether they have moved.
    Sheet {
        x: f32,
        y: f32,
        by: (f32, f32),
        moved: bool,
    },
}

/// Pointer travel that turns a click into a drag.
const APP_DRAG: f32 = 5.0;
const ISLAND_DRAG: f32 = 9.0;
/// The player turns to another song if it is pulled at once, and is moved along the bar if it was held for so long before.
const HOLD: Duration = Duration::from_millis(350);
/// Held aside for so long it winds the song instead.
const WIND: u64 = 500;
/// So often while it does.
const WIND_STEP: u64 = 50;
const TAKE_DRAG: f32 = 6.0;
const SHEET_DRAG: f32 = 5.0;
/// The part at the top of the settings they are dragged by.
const SHEET_TOP: f32 = 58.0;
/// A click on a preview may be a hurried one.
const WINDOW_DRAG: f32 = 14.0;
/// So much of a turn of the wheel is the next download: a notch.
const DRUM_WHEEL: i32 = 120;
/// How far one notch of the wheel scrolls.
const NOTCH: f32 = 92.0;
/// So much of a turn of the wheel is one hundredth of the volume: a notch, 120, is five.
const WHEEL_STEP: i32 = 24;

impl App {
    fn index(&self, win: isize) -> Option<usize> {
        self.screens.iter().position(|s| s.input == win)
    }

    pub fn input(&mut self, e: Ev) {
        match e {
            Ev::Move(h, x, y) => self.moved(h, x, y),
            Ev::Leave(h) => {
                // Automatic checks only pretend to have a pointer, so Windows says it is not here.
                if matches!(self.grab, Grab::None) && !self.run.hands_off {
                    if let Some(n) = self.index(h) {
                        self.point(n, None);
                    }
                }
            }
            Ev::Press(h, b, x, y) => self.press(h, b, x, y),
            Ev::Release(h, b, x, y) => self.release(h, b, x, y),
            // Letting go ourselves also reports this, perhaps after the next press.
            Ev::Lost if !win::captured() => self.let_go(),
            Ev::Wheel(h, d, x, y, ctrl) => self.wheel(h, d, x, y, ctrl),
            Ev::Key(k) => self.key_down(k),
            Ev::Char(c) => self.typed(c),
            Ev::Ime(ime) => self.ime(ime),
            _ => {}
        }
    }

    // The mouse.

    /// The pointer moved on screen `n`; if the bar is away, see whether it is being called.
    fn at_the_edge(&mut self, n: usize) {
        // What is full screen has the edge to itself: a video has buttons there, and in a game the
        // pointer goes anywhere without being seen.
        if self.screens[n].side == Side::Here || self.waiting(Tick::Reveal) || self.covered.contains(&self.screens[n].m.id) {
            return;
        }
        // While the bar is away, a panel in the middle of the screen hears the pointer too.
        if !self.at_edge(&self.screens[n]) {
            return;
        }
        let x = self.screens[n].point(self.last.0 - self.screens[n].m.x, 0).0;
        self.screens[n].touched(&self.st, self.motion, x);
        self.after(Tick::Reveal, 30);
    }
    fn moved(&mut self, h: isize, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        let pos = (sx, sy);
        self.last = pos;
        if self.switch_cursor.is_some() && pointer_moved(&mut self.switch_cursor, pos) && matches!(self.hover, Some((_, Slot::Sheet, _))) {
            // Re-evaluate hover if a synthetic move already cached the spot under the still cursor.
            self.hover = None;
        }
        if matches!(self.grab, Grab::Window) {
            return self.haul();
        }
        self.at_the_edge(n);
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        match &self.grab {
            Grab::None => {
                self.point(n, Some((x, y)));
                self.point_clip();
            }
            Grab::Drum { minutes, y: was, since, moved } => {
                let (minutes, by, dt) = (*minutes, was - y, since.elapsed().as_secs_f32());
                // A hand that trembles has not turned it yet.
                if !moved && by.abs() < 3.0 || by == 0.0 {
                    return;
                }
                if let Some(d) = self.st.drum(minutes) {
                    d.pull(by / crate::views::home::DRUM_ROW, dt);
                }
                self.grab = Grab::Drum { minutes, y, since: Instant::now(), moved: true };
                self.dirty |= topic::TIMER;
            }
            // On the island of downloads a pull turns to another one. Aside it takes the file along where there is no other, or once it was
            // held for a moment.
            Grab::Press { slot, place, x: px, y: py, take: Some(id), button: Button::Left, since, .. } if !self.turns_fetch(n, *slot, (y - py).abs() <= (x - px).abs(), since.elapsed()) => {
                if (x - px).hypot(y - py) > TAKE_DRAG {
                    let (id, slot, place, scale) = (*id, *slot, *place, self.screens[n].scale);
                    self.grab = Grab::None;
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                    self.point(n, None);
                    self.take_out(id, scale);
                }
            }
            Grab::Press { slot, place, x: px, y: py, drag, button, since, .. } => {
                let far = (x - px).hypot(y - py);
                if *button != Button::Left {
                    return;
                }
                match (slot, drag.clone()) {
                    (Slot::Bar(Island::Apps), Some(key)) if far > APP_DRAG => {
                        let place = *place;
                        self.hide_tip();
                        self.feel(n, Slot::Bar(Island::Apps), place, None);
                        self.grab = Grab::App(key, h);
                        self.drag_app(n, x);
                    }
                    (slot @ Slot::Bar(Island::Status), None) if far > ISLAND_DRAG && (y - py).abs() > (x - px).abs() && since.elapsed() < HOLD && self.on_sound(n, *slot, *place) => {
                        let (slot, place, up) = (*slot, *place, *py - y);
                        self.hide_tip();
                        self.squeeze(n, slot, false);
                        self.feel(n, slot, place, None);
                        win::pointer(win::Pointer::Gone);
                        self.cancel(Tick::Outlet);
                        self.grab = Grab::Reel(sx, sy);
                        let all: Vec<_> = self.st.outlets().map(|d| d.id.clone()).collect();
                        let now = all.iter().position(|d| *d == self.st.sound.device);
                        // One that is passed over stands before the others while it is on.
                        let all: Vec<_> = now.is_none().then(|| self.st.sound.device.clone()).into_iter().chain(all).collect();
                        let drum = Drum::line(0, all.len() as i32 - 1, now.unwrap_or(0) as i32);
                        self.take_reel(Reels::Outlets(all), drum, up);
                    }
                    // Held for a moment first, it is the island itself that is taken along.
                    (slot, _) if far > ISLAND_DRAG && self.turns_fetch(n, *slot, (y - py).abs() <= (x - px).abs(), since.elapsed()) => {
                        let aside = (y - py).abs() <= (x - px).abs();
                        let face = self.fetch_way(n, *slot, aside).flatten();
                        let (slot, place, up) = (*slot, *place, if aside { *px - x } else { *py - y });
                        self.hide_tip();
                        self.squeeze(n, slot, false);
                        self.feel(n, slot, place, None);
                        win::pointer(win::Pointer::Gone);
                        // With more than the two sides of the clock there is something to choose.
                        if let Some((m, i)) = face {
                            let all = self.st.sides(m, i);
                            if all.len() > 2 {
                                self.grab = Grab::Reel(sx, sy);
                                let now = self.st.face(m, i);
                                let drum = Drum::line(0, all.len() as i32 - 1, all.iter().position(|s| *s == now).unwrap_or(0) as i32);
                                return self.take_reel(Reels::Sides(all), drum, up);
                            }
                        }
                        if !aside && face.is_none() {
                            self.grab = Grab::Reel(sx, sy);
                            let all: Vec<_> = self.st.fetch_groups().into_iter().flat_map(|g| g.2).map(|f| f.key()).collect();
                            let now = self.st.fetch().map(|f| f.key());
                            let drum = Drum::line(0, all.len() as i32 - 1, all.iter().position(|k| Some(k) == now.as_ref()).unwrap_or(0) as i32);
                            return self.take_reel(Reels::Fetches(all), drum, up);
                        }
                        self.grab = Grab::Fetches(sx, sy, aside, face);
                        self.st.fetch_aside = aside;
                        self.st.fetch_turn.begin(if aside { Peek::ASIDE } else { Peek::END }, self.motion.reduced);
                        self.pull_fetch(up, face);
                    }
                    (Slot::Bar(Island::Lights), None) if far > APP_DRAG && self.is_island(n, *slot) && (y - py).abs() > (x - px).abs() && self.st.lamps.dial.is_some() => {
                        let place = *place;
                        self.hide_tip();
                        self.squeeze(n, Slot::Bar(Island::Lights), false);
                        self.feel(n, Slot::Bar(Island::Lights), place, None);
                        win::pointer(win::Pointer::Gone);
                        self.cancel(Tick::Dial);
                        self.grab = Grab::Dial(sx, sy);
                    }
                    (Slot::Bar(Island::ShowDesktop), None) if far > APP_DRAG && (y - py).abs() > (x - px).abs() => {
                        let place = *place;
                        self.hide_tip();
                        self.squeeze(n, Slot::Bar(Island::ShowDesktop), false);
                        self.feel(n, Slot::Bar(Island::ShowDesktop), place, None);
                        // Where Windows keeps it differently its own switch is all there is.
                        let Some(sky) = smooth_platform::night::look() else {
                            self.grab = Grab::None;
                            let at = At { monitor: self.screens[n].m.id, slot: Slot::Bar(Island::ShowDesktop), from: rect(x, y, 0.0, 0.0), x, y };
                            return self.act(Act::Url("ms-settings:nightlight".into()), at);
                        };
                        win::pointer(win::Pointer::Gone);
                        self.cancel(Tick::Sky);
                        let mut sky = sky.after(self.st.sky);
                        sky.tell = true;
                        self.st.sky = Some(sky);
                        self.sky_goes();
                        self.grab = Grab::Sky(sx, sy);
                    }
                    (Slot::Bar(Island::Discord), None) if far > APP_DRAG && (y - py).abs() > (x - px).abs() => {
                        let (place, up) = (*place, y < *py);
                        self.hide_tip();
                        self.squeeze(n, Slot::Bar(Island::Discord), false);
                        self.feel(n, Slot::Bar(Island::Discord), place, None);
                        win::pointer(win::Pointer::Gone);
                        self.cancel(Tick::Sink);
                        self.take_logo(up, false);
                        self.grab = Grab::Logo(sx, sy);
                    }
                    (Slot::Bar(Island::Pill), None)
                        if far > ISLAND_DRAG && (y - py).abs() > (x - px).abs() && since.elapsed() < HOLD && self.shown.panel.is_none() && self.st.pill() == Pill::Media =>
                    {
                        let (place, up) = (*place, *py - y);
                        self.hide_tip();
                        self.squeeze(n, Slot::Bar(Island::Pill), false);
                        self.feel(n, Slot::Bar(Island::Pill), place, None);
                        win::pointer(win::Pointer::Gone);
                        // Nobody knows what a browser plays next, so it comes to the front or goes, as Discord does.
                        if self.st.track.as_ref().is_some_and(|t| smooth_core::song::browser(&t.app)) {
                            self.cancel(Tick::Sink);
                            self.take_logo(up > 0.0, true);
                            self.grab = Grab::Logo(sx, sy);
                            return;
                        }
                        self.cancel(Tick::Peek);
                        self.grab = Grab::Reel(sx, sy);
                        let (back, on) = self.st.around();
                        // One further than is known says that there is none.
                        let drum = Drum::line(-(back.max(1) as i32), on.max(1) as i32, self.st.peek.map_or(0, |p| p.by));
                        self.take_reel(Reels::Songs, drum, up);
                    }
                    (slot, None) if far > ISLAND_DRAG && (x - px).abs() > (y - py).abs() && self.swipes(n, *slot, *px, *py, since.elapsed()) => {
                        let (slot, place, px) = (*slot, *place, *px);
                        self.hide_tip();
                        self.squeeze(n, slot, false);
                        self.feel(n, slot, place, None);
                        let mut tug = Tug::new(px);
                        let dx = tug.to(x, false);
                        self.grab = Grab::Swipe(tug, false);
                        self.swipe(n, dx);
                    }
                    (Slot::Bar(i), None) if far > ISLAND_DRAG && self.at_rest(n, *i) && self.shown.panel.is_none() && self.st.away.is_none() => {
                        let i = *i;
                        let place = *place;
                        self.hide_tip();
                        self.squeeze(n, Slot::Bar(i), false);
                        self.feel(n, Slot::Bar(i), place, None);
                        // In its own corner there is nothing to put it between.
                        if i == Island::Diary && crate::layout::cornered(&self.st) {
                            self.grab = Grab::None;
                            return;
                        }
                        self.grab = Grab::Island(i);
                        self.drag_island(n, i, x);
                    }
                    (Slot::Pop, None) if far > WINDOW_DRAG && matches!(self.panel(), Some(What::Windows(_))) => {
                        let (place, px, py) = (*place, *px, *py);
                        let Some((Act::Window(win), r)) = self.screens[n].spot(Slot::Pop, place).map(|(s, r)| (s.act.clone(), r)) else { return };
                        let home = self.screens[n].nest(&self.st).unwrap_or_default();
                        self.feel(n, Slot::Pop, place, None);
                        self.close(false);
                        self.point(n, None);
                        // An earlier press does not count.
                        util::pressed(VK_ESCAPE);
                        self.grab = Grab::Window;
                        self.shown.cargo = Some(Cargo { win, at: self.last, grip: (px - r.x, py - r.y), home, to: None });
                        self.haul();
                    }
                    _ => {}
                }
            }
            Grab::Slide(s, r, thick) => {
                let (s, r, thick) = (s.clone(), *r, *thick);
                self.slide(&s, r, thick, x);
            }
            Grab::Text(f, slot) => {
                let (f, slot) = (*f, *slot);
                self.place_caret(n, slot, f, x, y, true);
            }
            Grab::Sticker(px, py, moved) => {
                if !*moved && (x - *px).hypot(y - *py) <= TAKE_DRAG {
                    return;
                }
                self.grab = Grab::Sticker(*px, *py, true);
                if let Some(r) = self.screens[n].surface(Slot::Sheet).map(|s| s.rect) {
                    self.drag_sticker((r.w, r.h), (x - r.x, y - r.y));
                }
            }
            Grab::Bar(slot, grip) => {
                let (slot, grip) = (*slot, *grip);
                self.pull(n, slot, grip, y);
            }
            Grab::Song => {
                if let Some(at) = &mut self.lift_at {
                    at.2 = y;
                }
                // Many of these come at once; the next step takes the last.
                if !self.waiting(Tick::Carry) {
                    self.after(Tick::Carry, 1);
                }
            }
            Grab::Tow(grip) => {
                let to = x - *grip;
                self.tow(n, to);
            }
            Grab::Stretch(py, was, moved) => {
                let ((px, py), was, moved) = (*py, *was, *moved);
                if !moved && (x - px).abs().max((y - py).abs()) <= APP_DRAG {
                    return;
                }
                if !moved && self.st.pinned && (x - px).abs() > (y - py).abs() {
                    if let Some(r) = self.screens[n].surface(Slot::Pinned).map(|s| s.rect) {
                        self.hide_tip();
                        self.grab = Grab::Tow(px - r.cx());
                        self.st.towing = true;
                        return self.tow(n, x - (px - r.cx()));
                    }
                }
                if !self.st.pinned && !crate::views::home::stretches(&self.st) {
                    return;
                }
                self.grab = Grab::Stretch((px, py), was, true);
                self.st.stretching = true;
                let up = if self.st.cfg.bar.edge == smooth_core::config::Edge::Top { y - py } else { py - y };
                if self.st.pinned {
                    use smooth_core::config::Home;
                    self.st.pinned_high = (was + up).clamp(Home::WORDS_MIN, Home::WORDS_MAX);
                } else {
                    self.set(|c| c.home.words = was + up);
                }
                self.dirty |= topic::VIEW;
            }
            &(Grab::Dial(px, py) | Grab::Sky(px, py) | Grab::Logo(px, py) | Grab::Reel(px, py) | Grab::Fetches(px, py, ..)) => {
                // Where it is now, not where it was: some of what is still to come is from before it was put back.
                let now = if self.run.hands_off { (sx, sy) } else { util::cursor() };
                if self.run.hands_off {
                    if let Grab::Dial(x, y) | Grab::Sky(x, y) | Grab::Logo(x, y) | Grab::Reel(x, y) | Grab::Fetches(x, y, ..) = &mut self.grab {
                        (*x, *y) = (sx, sy);
                    }
                } else if now != (px, py) {
                    win::put_pointer(px, py);
                }
                let up = (py - now.1) as f32 / self.screens[n].scale;
                match self.grab {
                    Grab::Sky(..) => self.pull_sky(up),
                    Grab::Logo(..) => self.pull_logo(up),
                    Grab::Reel(..) => self.pull_reel(up),
                    Grab::Fetches(_, _, true, _) => self.pull_fetch((px - now.0) as f32 / self.screens[n].scale, None),
                    Grab::Fetches(_, _, _, face) => self.pull_fetch(up, face),
                    _ if up != 0.0 && self.st.lamps.dial.as_mut().is_some_and(|d| d.pull(up)) => self.dial_says(),
                    _ => {}
                }
            }
            &Grab::Swipe(mut tug, wound) => {
                let dx = tug.to(x, wound);
                self.grab = Grab::Swipe(tug, wound);
                self.swipe(n, dx);
            }
            Grab::App(..) => self.drag_app(n, x),
            Grab::Island(i) => {
                let i = *i;
                self.drag_island(n, i, x);
            }
            Grab::Window => {}
            Grab::Sheet { x: px, y: py, by, moved } => {
                let (dx, dy) = (x - px, y - py);
                if !moved && dx.hypot(dy) <= SHEET_DRAG {
                    return;
                }
                self.st.sheet_by = (by.0 + dx, by.1 + dy);
                if let Grab::Sheet { moved, .. } = &mut self.grab {
                    *moved = true;
                }
                self.screens[n].drag_sheet(&self.st);
            }
        }
    }
    /// The settings were let go: what counts is where they are, not how far the pointer went past the edge.
    fn drop_sheet(&mut self, n: usize, moved: bool) {
        if moved {
            self.sheet_click = None;
            self.st.sheet_by = self.screens[n].sheet_by().unwrap_or_default();
        } else if self.sheet_click.take().is_some_and(|t| t.elapsed() < util::double_click()) {
            self.st.sheet_by = (0.0, 0.0);
        } else {
            self.sheet_click = Some(Instant::now());
            return;
        }
        // Clicks count where it is now.
        self.dirty |= topic::VIEW;
    }

    /// The window on the pointer follows it, and where it would go is marked.
    pub fn haul(&mut self) {
        let Some(mut c) = self.shown.cargo else { return };
        // The keyboard belongs to another program, so nobody tells us about its keys.
        self.later(Tick::Haul, 60);
        if util::pressed(VK_ESCAPE) || !wins::exists(c.win) {
            win::capture(None);
            return self.let_go();
        }
        c.at = self.last;
        let (x, y) = c.at;
        let glass = |s: &crate::overlay::Overlay| {
            let (x, y) = s.point(x - s.m.x, y - s.m.y);
            s.hit(&self.st, x, y).is_some()
        };
        let back = c.home.contains(x as f32, y as f32) || self.screens.iter().any(glass);
        c.to = if back { None } else { wins::landing(c.win, x, y) };
        self.shown.cargo = Some(c);
        if self.dirty == 0 {
            // Nothing else has changed, so there is no need to look at everything.
            self.aside();
            for s in &mut self.screens {
                if s.haul(&self.st, self.motion, Some(&c), 0).is_err() {
                    self.dirty |= topic::VIEW;
                }
            }
        }
    }
    fn drop_window(&mut self) {
        self.dirty |= topic::VIEW;
        let Some((win, to)) = self.shown.cargo.take().and_then(|c| Some((c.win, c.to?))) else { return };
        if wins::move_to(win, &to) {
            if !self.run.hands_off {
                wins::front(win);
            }
            self.after(Tick::Windows, 200);
        } else {
            self.say(tr("This window stays where it is"), tr("It runs as administrator, so Windows does not let others move it."));
        }
    }

    /// The pointer is at a point of screen `n`, or has left it.
    /// The pill gets as wide as it likes again once the pointer has left it and the volume is not shown any more.
    pub fn loosen_pill(&mut self, pointed: bool) {
        if !pointed && !self.st.kept_wide.is_empty() && self.st.volume_until.is_none_or(|t| t <= Instant::now()) {
            self.st.kept_wide.clear();
            self.dirty |= topic::VIEW | topic::PILL;
        }
    }
    pub fn point(&mut self, n: usize, at: Option<(f32, f32)>) {
        let win = self.screens[n].input;
        let hit = at.and_then(|(x, y)| self.screens[n].hit(&self.st, x, y)).filter(|(s, _)| self.shown.menu.is_none() || *s == Slot::Menu).map(|(s, p)| (win, s, p));
        self.pointer = at.map(|(x, y)| (win, x, y));
        self.loosen_pill(matches!(hit, Some((_, Slot::Bar(Island::Pill | Island::Status), _))));
        let over_apps = matches!(hit, Some((_, Slot::Bar(Island::Apps), _)));
        if hit == self.hover {
            if let (true, Some((x, _))) = (over_apps, at) {
                self.screens[n].lens_to(x);
            }
            return;
        }
        let was = std::mem::replace(&mut self.hover, hit);
        // Another surface than before: that one loses its highlight.
        if let Some((w, slot, _)) = was.filter(|w| hit.is_none_or(|h| (h.0, h.1) != (w.0, w.1))) {
            if let Some(k) = self.index(w) {
                let _ = self.screens[k].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, None));
                if let Slot::Bar(i) = slot {
                    self.screens[k].lift(&self.st, i, false, self.motion);
                }
                if slot == Slot::Bar(Island::Apps) {
                    self.screens[k].magnify(None, self.motion);
                }
            }
        }
        if let Some((_, slot, place)) = hit {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, place));
            if let (Slot::Bar(i), true) = (slot, was.is_none_or(|w| (w.0, w.1) != (win, slot))) {
                self.screens[n].lift(&self.st, i, true, self.motion);
            }
            if over_apps && !matches!(was, Some((w, Slot::Bar(Island::Apps), _)) if w == win) {
                self.screens[n].magnify(at.map(|a| a.0), self.motion);
            }
        }
        let spot = hit.and_then(|(_, s, p)| self.screens[n].spot(s, p?)).map(|(s, _)| s.clone());
        win::pointer(match &spot {
            Some(s) if s.role == Role::Field => win::Pointer::Text,
            Some(s) if matches!(s.act, Act::Player) => win::Pointer::Hand,
            Some(s) if matches!(s.act, Act::Stretch | Act::Carry(..) | Act::Drum(_)) => win::Pointer::UpDown,
            _ => win::Pointer::Arrow,
        });
        // Pointing chooses in the switcher only after the cursor has moved.
        if let (Some(What::Switcher), Some(Act::Window(w))) = (self.panel(), spot.as_ref().map(|s| &s.act)) {
            if self.switch_cursor.is_none() {
                if let Some(i) = self.st.switch.iter().position(|x| x == w).filter(|i| *i != self.st.selected) {
                    self.st.selected = i;
                    self.dirty |= topic::VIEW;
                }
            }
        }
        self.previews(hit, spot.map(|s| (s.act, s.tip)));
    }

    /// Tooltips, and pictures of an app's windows when pointing at it.
    fn previews(&mut self, hit: Option<(isize, Slot, Option<Place>)>, spot: Option<(Act, Option<String>)>) {
        self.hide_tip();
        // Whoever has just called the bar is still looking for something, not pointing at it.
        let calling = self.revealed.is_some() && self.screens.iter().any(|s| self.at_edge(s));
        let rest = if calling { 1000 } else { 450 };
        let windows = match &spot {
            Some((Act::App(id), _)) if matches!(hit, Some((_, Slot::Bar(_), _))) => self.st.tasks.iter().find(|t| t.id == *id).filter(|t| !t.windows.is_empty()).map(|t| t.id.clone()),
            _ => None,
        };
        if self.soft {
            let over_it = matches!(hit, Some((_, s, _)) if s == Slot::Pop || matches!(s, Slot::Bar(i) if self.panel().and_then(|p| crate::overlay::panel_owner(&self.st, p)) == Some(i)));
            match (&windows, self.panel()) {
                (Some(a), Some(What::Windows(b))) if a == b => self.cancel(Tick::Unhover),
                // From one app to the next without waiting.
                (Some(_), Some(What::Windows(_))) => {
                    self.cancel(Tick::Unhover);
                    self.after(Tick::Tip, 60);
                }
                _ if over_it => self.cancel(Tick::Unhover),
                _ => self.after(Tick::Unhover, 260),
            }
            if windows.is_none() && spot.as_ref().is_some_and(|s| s.1.is_some()) {
                self.after(Tick::Tip, rest);
            }
        } else if self.shown.panel.is_none() && matches!(spot, Some((Act::Open(What::Shot), _))) {
            // Long enough for a pointer that only passes by.
            self.after(Tick::Tip, 140);
        } else if windows.is_some() && self.shown.panel.is_none() || windows.is_none() && spot.is_some_and(|s| s.1.is_some()) {
            self.after(Tick::Tip, rest);
        }
    }
    fn hide_tip(&mut self) {
        self.cancel(Tick::Tip);
        if self.shown.tip.take().is_some() {
            self.dirty |= topic::VIEW;
        }
    }
    /// The pointer has rested on something long enough.
    pub fn show_tip(&mut self) {
        let Some((win, slot, Some(place))) = self.hover else { return };
        let Some(n) = self.index(win) else { return };
        if !matches!(self.grab, Grab::None) || self.shown.menu.is_some() {
            return;
        }
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        let mon = self.screens[n].m.id;
        if let (Act::App(id), Slot::Bar(_)) = (&s.act, slot) {
            if self.st.tasks.iter().any(|t| t.id == *id && !t.windows.is_empty()) {
                if self.soft || self.shown.panel.is_none() {
                    self.open_soft(What::Windows(id.clone()), mon, r);
                }
                return;
            }
        }
        if matches!(s.act, Act::Open(What::Shot)) && self.shown.panel.is_none() {
            return self.open_soft(What::Shot, mon, r);
        }
        if let Some(t) = s.tip.filter(|t| !t.is_empty()) {
            if self.soft {
                self.close(false);
            }
            self.shown.tip = Some(Panel { what: What::Tip(t), monitor: mon, from: r });
            self.dirty |= topic::VIEW;
        }
    }

    fn press(&mut self, h: isize, button: Button, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        if matches!(self.grab, Grab::Window) {
            // Any other button means "never mind".
            win::capture(None);
            return self.let_go();
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        self.point(n, Some((x, y)));
        self.hide_tip();
        self.show_focus(None);
        let hit = self.screens[n].hit(&self.st, x, y);
        if self.shown.menu.is_some() && !matches!(hit, Some((Slot::Menu, _))) {
            self.close_menu();
            // The menu was in the way of whatever is under it: this click only closed it.
            return;
        }
        let Some((slot, place)) = hit else { return };
        self.uncover(slot);
        if button == Button::Left {
            let grip = self.screens[n].surface(slot).and_then(|s| s.page.grip(x - s.rect.x, y - s.rect.y));
            if let Some(grip) = grip {
                win::capture(Some(h));
                self.grab = Grab::Bar(slot, grip);
                return self.pull(n, slot, grip, y);
            }
        }
        let Some((spot, r)) = place.and_then(|p| self.screens[n].spot(slot, p)).map(|(s, r)| (s.clone(), r)) else {
            // On an empty part of the bar the right button still means the bar's menu.
            if self.is_island(n, slot) && button == Button::Right {
                self.open_menu(What::Menu(own_menu(slot)), self.screens[n].m.id, x, y);
            } else if button == Button::Right && self.on_player(n, slot, x, y) && self.st.aeri_says().is_some_and(|a| a.id.is_some()) {
                self.open_menu(What::Menu(Menu::Playing), self.screens[n].m.id, x, y);
            } else {
                self.set_field(self.home_field());
            }
            if button == Button::Left && self.swipes(n, slot, x, y, Duration::ZERO) {
                win::capture(Some(h));
                self.grab = Grab::Swipe(Tug::new(x), false);
            } else if button == Button::Left && self.is_island(n, slot) {
                win::capture(Some(h));
                self.squeeze(n, slot, true);
                self.grab = Grab::Press { win: h, slot, place: Place::BARE, label: String::new(), button, x, y, drag: None, take: None, since: Instant::now() };
            }
            let top = self.screens[n].surface(slot).and_then(|s| s.local(x, y)).is_some_and(|p| p.1 < SHEET_TOP);
            if slot == Slot::Sheet && button == Button::Left && self.panel().is_some_and(stays) {
                if wins::foreground() != h {
                    self.keep_open(h);
                }
                if let (true, Some(by)) = (top, self.screens[n].sheet_by()) {
                    win::capture(Some(h));
                    self.grab = Grab::Sheet { x, y, by, moved: false };
                }
            }
            return;
        };
        let place = place.unwrap();
        // A tray right-click hands focus over on release, after the click is confirmed.
        if button != Button::Right || !matches!(spot.alt, Act::TrayMenu(_)) {
            self.resume_tray_input(h);
        }
        // Using a panel that opened by itself makes it stay, and gives it the keyboard.
        if self.soft && button == Button::Left && matches!(spot.act, Act::Field(_)) {
            self.keep_open(h);
        }
        // Back from another window to one of ours that stayed open.
        if slot == Slot::Sheet && self.panel().is_some_and(stays) && wins::foreground() != h {
            self.keep_open(h);
        }
        win::capture(Some(h));
        self.grab = match (&spot.act, button) {
            (Act::Slide(s), Button::Left) => {
                let thick = spot.r.h > 26.0;
                self.slide(s, r, thick, x);
                Grab::Slide(s.clone(), r, thick)
            }
            (Act::Field(f), Button::Left) => {
                self.set_field(Some(*f));
                self.place_caret(n, slot, *f, x, y, win::held(VK_SHIFT));
                Grab::Text(*f, slot)
            }
            (Act::Drum(minutes), Button::Left) => {
                self.set_field(None);
                if let Some(d) = self.st.drum(*minutes) {
                    d.grab();
                }
                Grab::Drum { minutes: *minutes, y, since: Instant::now(), moved: false }
            }
            (Act::Diary(d @ crate::diary::Dia::Sticker(..)), Button::Left) => {
                self.diary(*d);
                Grab::Sticker(x, y, false)
            }
            (Act::Carry(index, id), Button::Left) if self.st.lifted.is_none() => {
                if self.lift_song(n, slot, *index, id, y) {
                    Grab::Song
                } else {
                    Grab::None
                }
            }
            (Act::Stretch, Button::Left) => Grab::Stretch((x, y), crate::views::home::words_height(&self.st, self.screens[n].ctx), false),
            _ => {
                if button == Button::Left && matches!(slot, Slot::Bar(_)) {
                    self.squeeze(n, slot, true);
                }
                self.feel(n, slot, place, Some((x, y)));
                if button == Button::Left && slot == Slot::Bar(Island::Lights) && self.is_island(n, slot) {
                    self.dial_starts();
                    // If it is only a click.
                    self.after(Tick::Dial, 5000);
                }
                Grab::Press { win: h, slot, place, label: spot.label.clone(), button, x, y, drag: spot.drag.clone(), take: spot.take, since: Instant::now() }
            }
        };
    }
    /// The settings are used while something is open next to them: that closes.
    fn uncover(&mut self, slot: Slot) {
        if slot == Slot::Sheet && self.shown.under.is_some() && !self.panel().is_some_and(in_the_middle) {
            self.close(false);
        }
    }
    /// What was pressed gives way and lights up at that point; `None` when it is let go.
    fn feel(&mut self, n: usize, slot: Slot, place: Place, at: Option<(f32, f32)>) {
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            s.page.press(cx, place, at.map(|(x, y)| (x - s.rect.x, y - s.rect.y)))?;
            match s.page.spot(place).and_then(|p| p.pic.as_ref()) {
                Some(key) => s.page.poke(cx, key, if at.is_some() { Poke::Down } else { Poke::Up }),
                None => Ok(()),
            }
        });
    }
    /// A panel that has grown out of an island takes its place, but is not the bar.
    fn is_island(&self, n: usize, slot: Slot) -> bool {
        matches!(slot, Slot::Bar(_)) && matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(_)))
    }
    /// The glass gives way a little under the finger.
    pub fn squeeze(&mut self, n: usize, slot: Slot, down: bool) {
        let on = if down { self.motion.feedback() } else { self.motion.bounce() };
        let island = matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(i)) if *i != Island::Apps);
        // Letting go always counts, whatever the island has become since.
        if !down || island && !self.motion.reduced {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |_, s| s.glass.press(down, on));
        }
    }

    fn release(&mut self, h: isize, button: Button, sx: i32, sy: i32) {
        let Some(n) = self.index(h) else { return };
        if matches!(self.grab, Grab::Window) {
            self.moved(h, sx, sy);
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let monitor = self.screens[n].m.id;
        let grab = std::mem::replace(&mut self.grab, Grab::None);
        win::capture(None);
        match grab {
            Grab::Drum { minutes, moved: false, .. } => {
                // A click on a number above or below leads there.
                let spot = self.screens[n].hit(&self.st, x, y).and_then(|(slot, place)| self.screens[n].spot(slot, place?));
                let by = spot.filter(|s| matches!(s.0.act, Act::Drum(m) if m == minutes)).map_or(0, |(_, r)| ((y - r.cy()) / crate::views::home::DRUM_ROW).round() as i32);
                if let Some(d) = self.st.drum(minutes) {
                    d.end(1.0);
                }
                self.turn_drum(minutes, by);
            }
            Grab::Drum { minutes, since, .. } => self.drum_ends(minutes, since),
            Grab::Press { win, slot, place, label, button: b, .. } if win == h && b == button => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
                let hit = self.screens[n].hit(&self.st, x, y);
                let Some((spot, from)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
                // The page may have changed in the meantime; then this is a different button.
                if hit != Some((slot, Some(place))) || spot.label != label {
                    return;
                }
                let at = At { monitor, slot, from, x, y };
                match button {
                    Button::Left => self.act(spot.act, at),
                    Button::Right => {
                        // The menu is about this one, so the card next to the results should be too.
                        if let Act::Result(i) = spot.act {
                            self.st.selected = i;
                            self.dirty |= topic::SEARCH;
                        }
                        let act = match (&spot.alt, slot) {
                            (Act::None, _) if self.is_island(n, slot) => Act::Open(What::Menu(own_menu(slot))),
                            (Act::TrayMenu(i), _) if win::held(VK_SHIFT) => {
                                let Some(icon) = self.st.tray.get(*i) else { return };
                                let pid = smooth_platform::tray::owner_pid(icon);
                                let end = (pid != 0 && !wins::is_shell(pid)).then_some(pid);
                                Act::Open(What::Menu(Menu::Tray(end, icon.pin_key.clone())))
                            }
                            _ => spot.alt,
                        };
                        self.act(act, at);
                    }
                    Button::Middle => match spot.act {
                        Act::App(id) if slot == Slot::Bar(Island::Apps) && self.st.cfg.bar.middle_click_closes => self.act(Act::CloseApp(id), at),
                        Act::App(id) => self.act(Act::NewWindow(id), at),
                        Act::Window(w) => self.act(Act::CloseWindow(w), at),
                        _ => {}
                    },
                }
            }
            Grab::Press { slot, place, .. } => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
            }
            Grab::Slide(s, ..) => self.slide_end(&s),
            Grab::App(id, _) => self.drop_app(n, &id),
            Grab::Island(..) => {
                self.shown.held = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Window => self.drop_window(),
            Grab::Song => self.land_song(true),
            Grab::Tow(..) => self.towed(),
            Grab::Sheet { moved, .. } => self.drop_sheet(n, moved),
            Grab::Sticker(_, _, true) => self.drop_sticker(),
            Grab::Stretch(_, _, false) => self.act(Act::Stretch, At { monitor, slot: Slot::Bar(Island::Pill), from: rect(x, y, 0.0, 0.0), x, y }),
            Grab::Stretch(..) => self.st.stretching = false,
            Grab::Dial(..) => self.dial_ends(),
            Grab::Sky(..) => self.sky_ends(),
            Grab::Logo(..) => self.logo_ends(),
            Grab::Reel(..) => self.reel_ends(),
            Grab::Fetches(_, _, _, face) => self.fetch_ends(face),
            Grab::Swipe(mut tug, wound) => {
                if let Some((.., w)) = self.st.wind.take() {
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at) = (w.at, Instant::now());
                    }
                    let _ = self.to.media.send(smooth_platform::media::Cmd::Seek(w.at));
                    self.goes_on();
                }
                self.swiped();
                let cmd = self.turn(tug.to(x, wound)).filter(|_| !wound);
                if let Some(cmd) = cmd {
                    self.sides(cmd);
                    let _ = self.to.media.send(cmd);
                    self.goes_on();
                }
            }
            _ => {}
        }
        // What was pressed may have taken the bar off this screen.
        if let Some(n) = self.screens.iter().position(|s| s.m.id == monitor) {
            self.point(n, Some((x, y)));
        }
    }
    /// The button was released where we could not see it.
    pub fn let_go(&mut self) {
        match std::mem::replace(&mut self.grab, Grab::None) {
            Grab::None => {}
            Grab::Drum { minutes, since, .. } => self.drum_ends(minutes, since),
            Grab::Press { win, slot, place, .. } => {
                if let Some(n) = self.index(win) {
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                }
            }
            Grab::Slide(s, ..) => self.slide_end(&s),
            Grab::App(id, win) => {
                if let Some(n) = self.index(win) {
                    self.drop_app(n, &id);
                }
            }
            Grab::Island(..) => {
                self.shown.held = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Window => {
                self.shown.cargo = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Sheet { moved: true, .. } => {
                if let Some(by) = self.screens.iter().find_map(|s| s.sheet_by()) {
                    self.st.sheet_by = by;
                }
                self.dirty |= topic::VIEW;
            }
            Grab::Sticker(_, _, true) => self.drop_sticker(),
            Grab::Song => self.land_song(false),
            Grab::Tow(..) => self.towed(),
            Grab::Stretch(..) => self.st.stretching = false,
            Grab::Swipe(..) => self.swiped(),
            Grab::Fetches(_, _, _, face) => self.fetch_ends(face),
            Grab::Dial(..) => self.dial_ends(),
            Grab::Sky(..) => self.sky_ends(),
            Grab::Logo(..) => self.logo_ends(),
            Grab::Reel(..) => self.reel_ends(),
            Grab::Text(..) | Grab::Bar(..) | Grab::Sheet { .. } | Grab::Sticker(..) => {}
        }
    }

    fn slide(&mut self, s: &Slide, r: Rect, thick: bool, x: f32) {
        let v = if thick { (x - r.x - r.h / 2.0) / (r.w - r.h) } else { (x - r.x) / r.w };
        self.slide_to(s, v.clamp(0.0, 1.0));
    }
    pub fn slide_to(&mut self, s: &Slide, v: f32) {
        match s {
            Slide::Volume => {
                if self.st.sound.muted && v > 0.0 {
                    let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                }
                (self.st.sound.volume, self.st.sound.muted) = (v, false);
                let _ = self.to.audio.send(audio::Cmd::Volume(v));
                self.dirty |= topic::SOUND;
            }
            Slide::App(exe) => {
                for x in self.st.sound.sessions.iter_mut().filter(|x| x.exe == *exe) {
                    (x.volume, x.muted) = (v, false);
                }
                let _ = self.to.audio.send(audio::Cmd::Session(exe.clone(), v));
                self.dirty |= topic::SOUND;
            }
            Slide::Aeri => {
                let v = smooth_core::aeri::step(v);
                if self.st.aeri_volume().is_some_and(|now| now != v) {
                    self.st.aeri.iter_mut().for_each(|a| a.volume = Some(v));
                    self.aeri_turned = Some(Instant::now());
                    self.tell_aeri(smooth_core::aeri::set_volume(v));
                    self.dirty |= topic::SOUND | topic::PILL;
                }
            }
            Slide::Person(w) => self.switch_discord(smooth_core::discord::Switch::Volume(w.clone(), smooth_core::discord::loudness(v))),
            Slide::Light(t) => {
                let Some((on, _)) = self.st.lamp_state(t) else { return };
                self.light(t.clone(), crate::views::lights::level(on, v));
            }
            Slide::Brightness(m) => {
                let which: Vec<_> = self.st.lit_from(*m).iter().map(|s| s.monitor).collect();
                for x in self.st.screens.iter_mut().filter(|x| which.contains(&x.monitor)) {
                    x.level = v;
                    let _ = self.to.light.send(smooth_platform::power::Cmd::Set(x.monitor, v));
                }
                self.dirty |= topic::SOUND;
            }
            Slide::Seek => {
                if let Some(t) = &mut self.st.track {
                    (t.position, t.at) = (t.duration * v as f64, Instant::now());
                    self.dirty |= topic::MEDIA;
                }
            }
            Slide::Chime => {
                self.set(|c| c.alerts.sound_level = v);
                audio::chime(v);
            }
            Slide::Tint => self.set(|c| c.look.tint = 0.3 + 0.65 * v),
            Slide::IconSize => self.set(|c| c.bar.icon_size = (Bar::ICON_SIZE_MIN + (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN) * v).round()),
        }
    }
    fn pull(&mut self, n: usize, slot: Slot, grip: f32, y: f32) {
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let what = s.what.clone();
            s.page.pull(cx, &what, y - s.rect.y, grip)
        });
    }
    fn slide_end(&mut self, s: &Slide) {
        // A song is moved once, when the finger lifts.
        if let (Slide::Seek, Some(t)) = (s, &self.st.track) {
            let _ = self.to.media.send(smooth_platform::media::Cmd::Seek(t.position));
        }
    }

    fn drag_app(&mut self, n: usize, x: f32) {
        let Grab::App(id, _) = &self.grab else { return };
        let id = id.clone();
        let scale = self.screens[n].scale;
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| {
            s.page.held = Some(id.clone());
            s.page.carry(&id, x - s.rect.x, scale)
        });
        // The others make room.
        let Some(s) = self.screens[n].surface(Slot::Bar(Island::Apps)) else { return };
        let centres: Vec<(String, f32)> = s.page.out.spots.iter().filter_map(|p| Some((p.drag.clone()?, p.r.cx() + s.rect.x))).collect();
        let Some(from) = centres.iter().position(|c| c.0 == id) else { return };
        let to = drop_index(&centres.iter().map(|c| c.1).collect::<Vec<_>>(), from, x);
        if to != from {
            let place = |st: &State, k: &str| st.order.iter().position(|o| o == k);
            if let (Some(a), Some(b)) = (place(&self.st, &id), place(&self.st, &centres[to].0)) {
                move_item(&mut self.st.order, a, b);
                self.windows();
            }
        }
    }
    fn drop_app(&mut self, n: usize, _id: &str) {
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| s.page.held = None);
        self.dirty |= topic::APPS;
        let pins: Vec<String> = self.st.order.iter().filter(|o| self.st.pins().contains(o)).cloned().collect();
        if pins != self.st.pins() {
            self.set(|c| c.bar.pins = Some(pins));
        }
    }
    /// The pill can also show what is not its own, such as a notification.
    fn at_rest(&self, n: usize, i: Island) -> bool {
        i != Island::Pill || matches!(self.screens[n].surface(Slot::Bar(i)).map(|s| &s.what), Some(What::Island(_)))
    }
    /// Whether pulling at that point turns to another song: on the pill while it shows one, unless it was held first, and on the player
    /// in its panel.
    fn swipes(&self, n: usize, slot: Slot, x: f32, y: f32, held: Duration) -> bool {
        let Some(s) = self.screens[n].surface(slot) else { return false };
        let there = match &s.what {
            What::Island(Island::Pill) => held < HOLD && self.shown.panel.is_none() && self.st.pill() == Pill::Media,
            What::Music => crate::views::home::card(&self.st).is_some_and(|c| c.contains(x - s.rect.x, y - s.rect.y)),
            _ => false,
        };
        there && self.st.track.as_ref().is_some_and(|t| t.can_next || t.can_prev || t.can_seek)
    }
    /// Whether a point is on the player in the panel of the music.
    fn on_player(&self, n: usize, slot: Slot, x: f32, y: f32) -> bool {
        let Some(s) = self.screens[n].surface(slot).filter(|s| s.what == What::Music) else { return false };
        crate::views::home::card(&self.st).is_some_and(|c| c.contains(x - s.rect.x, y - s.rect.y))
    }
    /// Take the pinned panel and its pill along the bar, with its middle at `x`.
    fn tow(&mut self, n: usize, x: f32) {
        let s = &self.screens[n];
        let edge = crate::layout::MARGIN + crate::views::home::W / 2.0;
        self.st.away = Some((s.m.id, x.clamp(edge, (s.ctx.w - edge).max(edge))));
        self.dirty |= topic::VIEW;
    }
    /// It was let go. Close to where it was it goes back there.
    fn towed(&mut self) {
        self.st.towing = false;
        if let (Some((_, x)), Some(p)) = (self.st.away, &self.shown.pinned) {
            if (x - p.from.cx()).abs() < 24.0 {
                self.st.away = None;
            }
        }
        self.dirty |= topic::VIEW;
    }
    /// How far down the list a point is.
    fn down_the_list(&self, n: usize, slot: Slot, y: f32) -> Option<f32> {
        let s = self.screens[n].surface(slot)?;
        let (area, scroll) = s.page.list()?;
        Some(y - s.rect.y - area.y + scroll)
    }
    /// Take a song of the queue by its handle.
    fn lift_song(&mut self, n: usize, slot: Slot, index: usize, id: &str, y: f32) -> bool {
        let Some((from, rows)) = self.st.aeri_says().and_then(|a| Some((a.row(index, id)?, a.next.len()))) else { return false };
        let Some(down) = self.down_the_list(n, slot, y) else { return false };
        self.st.lifted = Some(smooth_core::queue::Lift::new(from, rows, crate::views::home::SONG, down));
        self.lift_at = Some((self.screens[n].input, slot, y, Instant::now()));
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, None));
        self.after(Tick::Carry, 1);
        true
    }
    /// It is on the pointer or on its way to its place, and the others make way.
    pub fn carry_song(&mut self) {
        let held = matches!(self.grab, Grab::Song);
        let Some((win, slot, y, last)) = self.lift_at else { return };
        let there = self.index(win).and_then(|n| {
            let s = self.screens[n].surface(slot).filter(|s| s.what == What::Music)?;
            let (area, scroll) = s.page.list()?;
            Some((n, y - s.rect.y - area.y, area.h, scroll))
        });
        let Some((n, in_box, high, scroll)) = there.filter(|_| crate::views::home::queue(&self.st)) else { return self.drop_lift() };
        let dt = last.elapsed().as_secs_f32().min(0.05);
        let by = if held { smooth_core::queue::drift(in_box, high) * dt } else { 0.0 };
        let Some(l) = &mut self.st.lifted else { return };
        if held {
            l.follow(in_box + scroll + by);
        }
        let moving = l.step(dt, self.motion.reduced);
        let (from, to, landing) = (l.from, l.to(), l.landing());
        if landing && !moving {
            self.drop_lift();
            return self.move_song(from, to);
        }
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.repaint(cx, &What::Music, by));
        // At its end the list stands still.
        let scrolls = by != 0.0 && self.screens[n].surface(slot).and_then(|s| s.page.list()).is_some_and(|l| l.1 != scroll);
        self.lift_at = Some((win, slot, y, Instant::now()));
        if moving || scrolls {
            self.after(Tick::Carry, 8);
        }
    }
    /// It was let go.
    fn land_song(&mut self, keep: bool) {
        if let Some(l) = &mut self.st.lifted {
            l.land(keep);
            self.after(Tick::Carry, 1);
        }
    }
    /// Show the list as it is again.
    pub fn drop_lift(&mut self) {
        (self.st.lifted, self.lift_at) = (None, None);
        self.cancel(Tick::Carry);
        if matches!(self.grab, Grab::Song) {
            self.grab = Grab::None;
            win::capture(None);
        }
        self.dirty |= topic::MEDIA;
    }
    /// The song it would turn to, if the player has one there.
    fn turn(&self, dx: f32) -> Option<smooth_platform::media::Cmd> {
        use smooth_core::song::Turn;
        let t = self.st.track.as_ref()?;
        match Turn::of(dx)? {
            Turn::Next => t.can_next.then_some(smooth_platform::media::Cmd::Next),
            Turn::Previous => t.can_prev.then_some(smooth_platform::media::Cmd::Prev),
        }
    }
    /// The next song comes from the side it was asked for.
    pub fn sides(&mut self, cmd: smooth_platform::media::Cmd) {
        use smooth_core::song::Turn;
        let way = match cmd {
            smooth_platform::media::Cmd::Next => Turn::Next,
            smooth_platform::media::Cmd::Prev => Turn::Previous,
            _ => return,
        };
        self.st.turned = Some((way, Instant::now()));
    }
    /// Whoever looks for a place in a song or for another one wants to hear it, also if it was stopped.
    pub fn goes_on(&mut self) {
        if self.st.track.as_ref().is_some_and(|t| !t.playing) {
            let _ = self.to.media.send(smooth_platform::media::Cmd::Play);
        }
    }
    /// It is still held aside.
    pub fn wind(&mut self) {
        let Grab::Swipe(tug, wound) = &mut self.grab else { return };
        let Some(t) = self.st.track.as_mut().filter(|t| t.can_seek) else { return };
        let dx = tug.by;
        match &mut self.st.wind {
            Some((.., w)) => w.step(dx, WIND_STEP as f64 / 1000.0),
            // It has become another song meanwhile.
            None if *wound => return,
            None => {
                *wound = true;
                self.st.wind = Some((t.now(), Instant::now(), smooth_core::song::Wind::new(t.now(), t.duration, dx)));
            }
        }
        (t.position, t.at) = (self.st.wind.map_or(0.0, |w| w.2.at), Instant::now());
        self.dirty |= topic::MEDIA | topic::PILL;
        self.after(Tick::Wind, WIND_STEP);
    }
    fn swipe(&mut self, n: usize, dx: f32) {
        // The hand decides when it begins, not how often it is heard of.
        if self.st.wind.is_none() {
            match smooth_core::song::Turn::of(dx) {
                Some(_) => self.after(Tick::Wind, WIND),
                None => self.cancel(Tick::Wind),
            }
        }
        if self.motion.reduced {
            return;
        }
        let there = self.st.track.as_ref().is_some_and(|t| if dx < 0.0 { t.can_next } else { t.can_prev });
        self.shown.pulled = Some((self.screens[n].m.id, smooth_core::song::Turn::gives(dx, there)));
        self.dirty |= topic::VIEW;
    }
    /// The level can still be read for a moment, and lights that are slow to answer still hear of it.
    fn dial_ends(&mut self) {
        win::pointer(win::Pointer::Arrow);
        self.after(Tick::Dial, 1800);
        self.dirty |= topic::LAMPS;
    }
    /// A drum takes the place of the island, or it is the one that is still on its way there. Up for what comes next, down for what was before.
    fn take_reel(&mut self, of: Reels, drum: Drum, up: f32) {
        let same = |r: &Reel| std::mem::discriminant(&r.of) == std::mem::discriminant(&of);
        if !self.st.reel.as_ref().is_some_and(same) {
            self.reel_rests();
            self.st.reel = Some(Reel { of, drum });
        }
        self.st.reel.iter_mut().for_each(|r| r.drum.grab());
        self.reel_at = Instant::now();
        self.reel_shows();
        self.pull_reel(up);
    }
    /// It comes or goes: the island has another size, and everything takes its place.
    fn reel_shows(&mut self) {
        self.dirty |= match self.st.reel.as_ref().map(|r| &r.of) {
            Some(Reels::Songs) => topic::PILL | topic::VIEW,
            Some(Reels::Fetches(_) | Reels::Sides(_)) => topic::TIMER | topic::VIEW,
            Some(Reels::Outlets(_)) => topic::SOUND | topic::VIEW,
            None => 0,
        };
    }
    /// It has only turned: nothing else is painted for that.
    fn reel_turns(&mut self) {
        if self.dirty != 0 {
            return self.reel_shows();
        }
        for s in &mut self.screens {
            if s.turn(&self.st, self.motion).is_err() {
                self.dirty |= topic::VIEW;
            }
        }
    }
    fn pull_reel(&mut self, up: f32) {
        let Some(r) = self.st.reel.as_mut().filter(|_| up != 0.0) else { return };
        r.drum.pull(up / crate::views::bar::REEL_ROW, self.reel_at.elapsed().as_secs_f32());
        self.reel_at = Instant::now();
        // A mouse moves up to a thousand times a second, and no screen shows that.
        if !self.waiting(Tick::Spin) {
            self.after(Tick::Spin, 8u64.saturating_sub(self.spin_at.elapsed().as_millis() as u64));
        }
    }
    /// Let go: it runs on and comes to rest on one of them.
    fn reel_ends(&mut self) {
        win::pointer(win::Pointer::Arrow);
        let idle = self.reel_at.elapsed().as_secs_f32();
        self.st.reel.iter_mut().for_each(|r| r.drum.end(idle));
        self.spin_at = Instant::now();
        if !self.waiting(Tick::Spin) {
            self.after(Tick::Spin, 0);
        }
    }
    /// What is in the middle is what the island is about from now on, and it is as it was. Nothing is switched before.
    fn reel_rests(&mut self) {
        self.reel_shows();
        let Some(r) = self.st.reel.take() else { return };
        let place = r.drum.place();
        match r.of {
            Reels::Songs => {
                let mut peek = Peek::default();
                peek.turn(place);
                self.st.peek = (place != 0).then_some(peek);
                self.after(Tick::Peek, 5000);
            }
            Reels::Fetches(all) => self.st.fetch_chosen = all.get(place as usize).cloned().or(self.st.fetch_chosen.take()),
            Reels::Sides(all) => {
                self.st.face_to(all.get(place as usize).copied().unwrap_or(Island::Clock));
                self.st.fetch_brief = None;
                self.cancel(Tick::Tuck);
            }
            Reels::Outlets(all) => {
                let Some(to) = all.get(place as usize).filter(|to| **to != self.st.sound.device && self.st.sound.devices.iter().any(|d| d.id == **to)).cloned() else { return };
                self.st.outlet = Some(Outlet { to: to.clone() });
                self.put_out(to);
                self.later(Tick::Outlet, 1800);
            }
        }
    }
    /// The hand has moved, or let go. What else has changed is painted later, and takes the belts along by itself.
    fn belts(&mut self) {
        if self.dirty == 0 {
            for s in &mut self.screens {
                if s.follow(&self.st, self.motion).is_err() {
                    self.dirty |= topic::VIEW;
                }
            }
        }
    }
    fn pull_sky(&mut self, up: f32) {
        let Some(sky) = self.st.sky.as_mut().filter(|_| up != 0.0) else { return };
        if sky.pull_either(up) && !smooth_platform::night::turn(sky.on) {
            self.st.sky = None;
        }
        self.sky_goes();
    }
    fn sky_ends(&mut self) {
        win::pointer(win::Pointer::Arrow);
        self.st.sky.iter_mut().for_each(|s| s.rest());
        self.sky_goes();
    }
    /// Windows says how it is. While it is pulled the hand decides.
    pub fn night(&mut self, sky: smooth_core::night::Sky) {
        if !matches!(self.grab, Grab::Sky(..)) {
            self.st.sky = Some(sky.after(self.st.sky));
            self.sky_goes();
        }
    }
    /// It moves in its own time from here on.
    pub fn sky_goes(&mut self) {
        if !self.waiting(Tick::Rise) {
            self.sky_at = Instant::now();
            self.after(Tick::Rise, 0);
        }
    }
    pub fn sky_moves(&mut self) {
        let (reduced, held) = (self.motion.reduced, matches!(self.grab, Grab::Sky(..)));
        let dt = self.sky_at.elapsed().as_secs_f32();
        self.sky_at = Instant::now();
        let Some(sky) = &mut self.st.sky else { return };
        if reduced {
            sky.jump();
        } else {
            sky.step(dt);
        }
        if !sky.there() {
            self.after(Tick::Rise, 10);
        } else if sky.tell && !held {
            self.later(Tick::Sky, 2200);
        }
        self.dirty |= topic::LAMPS;
    }
    fn take_logo(&mut self, up: bool, web: bool) {
        // The other one may still be on its way out, on another island.
        let old = self.st.logo.filter(|_| self.st.logo_web == web);
        (self.st.logo, self.st.logo_web) = (Some(smooth_core::discord::Logo::new(up, old)), web);
        self.dirty |= topic::VOICE | topic::PILL;
        self.logo_goes();
    }
    fn pull_logo(&mut self, up: f32) {
        let Some(logo) = self.st.logo.as_mut().filter(|_| up != 0.0) else { return };
        let to = logo.pull(up);
        self.logo_goes();
        if let Some(up) = to {
            if self.st.logo_web {
                self.move_browser(up);
            } else {
                self.move_discord(up);
            }
        }
    }
    fn logo_ends(&mut self) {
        win::pointer(win::Pointer::Arrow);
        self.st.logo.iter_mut().for_each(|l| l.rest());
        self.logo_goes();
    }
    pub fn logo_goes(&mut self) {
        if !self.waiting(Tick::Logo) {
            self.logo_at = Instant::now();
            self.after(Tick::Logo, 0);
        }
    }
    pub fn logo_moves(&mut self) {
        let (reduced, held) = (self.motion.reduced, matches!(self.grab, Grab::Logo(..)));
        let dt = self.logo_at.elapsed().as_secs_f32();
        self.logo_at = Instant::now();
        let Some(logo) = &mut self.st.logo else { return };
        if reduced {
            logo.jump();
        } else {
            logo.step(dt);
        }
        if !logo.there() {
            self.after(Tick::Logo, 10);
        } else if logo.seen == 0.0 {
            self.st.logo = None;
        } else if !held {
            self.later(Tick::Sink, 600);
        }
        self.dirty |= if self.st.logo_web { topic::PILL } else { topic::VOICE };
    }
    fn swiped(&mut self) {
        self.cancel(Tick::Wind);
        // Given up: it goes on where it would be without that.
        if let Some((at, since, _)) = self.st.wind.take() {
            if let Some(t) = &mut self.st.track {
                (t.position, t.at) = (at + if t.playing { since.elapsed().as_secs_f64() } else { 0.0 }, Instant::now());
            }
        }
        self.shown.pulled = None;
        self.dirty |= topic::VIEW | topic::MEDIA | topic::PILL;
    }
    /// Let go: it runs on and comes to rest.
    fn drum_ends(&mut self, minutes: bool, since: Instant) {
        if let Some(d) = self.st.drum(minutes) {
            d.end(since.elapsed().as_secs_f32());
        }
        self.drum_goes();
    }
    pub fn turn_drum(&mut self, minutes: bool, by: i32) {
        if let Some(d) = self.st.drum(minutes) {
            d.turn(by);
        }
        self.drum_goes();
    }
    fn drum_goes(&mut self) {
        self.dirty |= topic::TIMER;
        if !self.waiting(Tick::Spin) {
            self.spin_at = Instant::now();
            self.after(Tick::Spin, 0);
        }
    }
    /// The drums go on towards their number, as long as they are not there.
    pub fn drums_move(&mut self) {
        let dt = self.spin_at.elapsed().as_secs_f32();
        self.spin_at = Instant::now();
        // Nobody sees it any more.
        let at_once = self.motion.reduced || self.panel() != Some(&What::Home);
        let mut on = false;
        if let Some(l) = self.st.length().filter(|l| l.turns()) {
            on = l.step(dt, at_once);
            self.dirty |= topic::TIMER;
        }
        // The one in the place of an island is there for everyone to see.
        let still = self.motion.reduced;
        if let Some((held, goes)) = self.st.reel.as_mut().map(|r| (r.drum.held(), r.drum.step(dt, still))) {
            on |= goes;
            if goes || held {
                self.reel_turns();
            } else {
                self.reel_rests();
            }
        }
        if on {
            self.after(Tick::Spin, 10);
        }
    }
    fn drag_island(&mut self, n: usize, i: Island, x: f32) {
        if self.shown.held.is_none() {
            self.held_from = x;
        }
        let began = self.held_from;
        self.shown.held = Some((i, x));
        self.dirty |= topic::VIEW;
        // The ones on either side of it.
        let bar = &self.screens[n].bar;
        let Some(own) = bar.iter().position(|b| b.0 == i) else { return };
        let half = bar[own].1.rect.w / 2.0;
        let row: Vec<_> = bar.iter().map(|b| (b.1.rect.x, b.1.rect.right())).collect();
        let (after, before, lean) = smooth_core::layout::between(&row, own, (x - half, x + half), self.screens[n].ctx.w);
        let [after, before] = [after, before].map(|o| o.map(|o| bar[o].0));
        // It goes to an edge, or away from it, only if it is pulled that way, and not by a hand that trembles.
        let lean = match x - began {
            d if d > 24.0 => lean.max(0.5),
            d if d < -24.0 => lean.min(0.5),
            _ => 0.5,
        };
        // The screen decides whose list is being arranged.
        let screen = self.st.screen_of(self.screens[n].m.id);
        let mut bar = self.st.cfg.bar.clone();
        bar.carry(screen, i, after, before, lean);
        if bar != self.st.cfg.bar {
            self.held_from = x;
            self.set(|c| c.bar = bar);
        }
    }

    fn wheel(&mut self, h: isize, delta: i32, sx: i32, sy: i32, ctrl: bool) {
        let Some(n) = self.index(h) else { return };
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let Some((slot, _)) = self.screens[n].hit(&self.st, x, y) else { return };
        let Some((what, r)) = self.screens[n].surface(slot).map(|s| (s.what.clone(), s.rect)) else { return };
        if what == What::Island(Island::Downloads) {
            if self.st.fetched().count() > 1 {
                let step = -self.notches.turn(delta, Instant::now(), self.motion.belt());
                if step != 0 {
                    self.st.fetch_aside = false;
                    self.st.fetch_turn.turn(step);
                    self.turn_fetch(step);
                }
            }
            return;
        }
        if what == What::Island(Island::Clock) && self.fetch_way(n, slot, false).is_some() {
            let step = -self.notches.turn(delta, Instant::now(), self.motion.belt());
            if step != 0 {
                self.turn_face((self.screens[n].m.id, Island::Clock), step);
            }
            return;
        }
        let drum = self.screens[n].hit(&self.st, x, y).and_then(|(slot, place)| self.screens[n].spot(slot, place?)).and_then(|(s, _)| if let Act::Drum(m) = s.act { Some(m) } else { None });
        if let Some(minutes) = drum {
            self.turned += delta;
            let steps = self.turned / DRUM_WHEEL;
            self.turned -= steps * DRUM_WHEEL;
            if steps != 0 && !matches!(self.grab, Grab::Drum { .. }) {
                self.turn_drum(minutes, -steps);
            }
            return;
        }
        let player = what == What::Music && crate::views::home::card(&self.st).is_some_and(|c| c.contains(x - r.x, y - r.y));
        if player || matches!(what, What::Island(Island::Pill | Island::Status)) {
            if !player && self.st.kept_wide.is_empty() {
                self.st.kept_wide = self.screens.iter().filter_map(|s| Some((s.m.id, s.island(Island::Pill)?.w))).collect();
            }
            // Fine wheels send many small steps.
            self.turned += delta;
            let steps = self.turned / WHEEL_STEP;
            if steps != 0 {
                self.turned -= steps * WHEEL_STEP;
                if ctrl && what != What::Island(Island::Status) {
                    self.player_volume(steps);
                } else {
                    self.volume(steps);
                }
            }
            return;
        }
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.scroll(cx, &what, -delta as f32 / 120.0 * NOTCH));
        self.hover = None;
        self.point(n, Some((x, y)));
        self.point_clip();
    }
    /// What a pull on an island turns to, if to anything: what else shares the place of that clock, or else the next download.
    fn fetch_way(&self, n: usize, slot: Slot, aside: bool) -> Option<Option<(isize, Island)>> {
        let Slot::Bar(i) = slot else { return None };
        let m = self.screens[n].m.id;
        if self.st.tells(m, i) || self.screens[n].surface(slot).map(|s| &s.what) != Some(&What::Island(i)) {
            return None;
        }
        if !aside && self.st.hosts(m, i) {
            return (self.st.sides(m, i).len() > 1).then_some(Some((m, i)));
        }
        (self.st.face(m, i) == Island::Downloads && self.st.fetched().count() > 1).then_some(None)
    }
    /// Whether a pull this way turns the island of downloads, held for so long before.
    fn turns_fetch(&self, n: usize, slot: Slot, aside: bool, held: Duration) -> bool {
        (!aside || held < HOLD) && self.fetch_way(n, slot, aside).is_some()
    }
    /// Is this the part of the island that shows the volume, or the output that was just turned to?
    fn on_sound(&self, n: usize, slot: Slot, place: Place) -> bool {
        self.st.cfg.bar.outputs
            && self.is_island(n, slot)
            && self.st.outlets().next().is_some()
            && self.screens[n].spot(slot, place).is_some_and(|(s, _)| matches!(s.act, Act::Outlet | Act::Toggle(What::Quick(Quick::Main | Quick::Sound))))
    }
    /// The sound comes out of this from now on.
    pub fn put_out(&mut self, id: String) {
        self.st.sound.device.clone_from(&id);
        let _ = self.to.audio.send(audio::Cmd::Device(id));
        self.dirty |= topic::SOUND;
    }
    pub fn outlet_goes(&mut self) {
        if self.st.outlet.take().is_some() {
            self.st.outlet_turn.turn(1);
            self.dirty |= topic::SOUND;
        }
    }
    fn turn_face(&mut self, (m, i): (isize, Island), by: i32) {
        self.st.fetch_aside = false;
        self.st.fetch_turn.turn(by);
        self.side_turned((m, i), by);
    }
    fn side_turned(&mut self, (m, i): (isize, Island), by: i32) {
        self.st.turn_side(m, i, by);
        self.st.fetch_brief = None;
        // Whoever turned it wants to see that.
        self.cancel(Tick::Tuck);
        self.dirty |= topic::TIMER;
    }
    /// Every pull is one step: the other side of the clock, or aside the next download. They go round.
    fn pull_fetch(&mut self, up: f32, face: Option<(isize, Island)>) {
        const ROUND: usize = i32::MAX as usize;
        let was = self.st.fetch_turn.by;
        if self.st.fetch_turn.pull(up, ROUND, ROUND) {
            self.fetch_turned(was, face);
        }
        self.belts();
    }
    fn fetch_ends(&mut self, face: Option<(isize, Island)>) {
        win::pointer(win::Pointer::Arrow);
        let was = self.st.fetch_turn.by;
        self.st.fetch_turn.end();
        self.fetch_turned(was, face);
        self.belts();
    }
    fn fetch_turned(&mut self, was: i32, face: Option<(isize, Island)>) {
        let by = self.st.fetch_turn.by.wrapping_sub(was);
        if by != 0 {
            match face {
                None => self.turn_fetch(by),
                // Back beyond where it began is two steps, and the same side again.
                Some(at) => self.side_turned(at, by),
            }
        }
    }
    /// Turn the island of downloads to the next one or the one before. It stays there.
    fn turn_fetch(&mut self, by: i32) {
        let all: Vec<_> = self.st.fetch_groups().into_iter().flat_map(|g| g.2).map(|f| f.key()).collect();
        let now = self.st.fetch().map(|f| f.key());
        let at = all.iter().position(|k| Some(k) == now.as_ref()).unwrap_or(0) as i32;
        self.st.fetch_chosen = all.get((at + by).rem_euclid(all.len().max(1) as i32) as usize).cloned();
        self.dirty |= topic::TIMER;
    }
    /// Louder or quieter, and show how much.
    pub fn volume(&mut self, steps: i32) {
        let _ = self.to.audio.send(audio::Cmd::Step(steps));
        self.st.sound.volume = (self.st.sound.volume + steps as f32 / 100.0).clamp(0.0, 1.0);
        if steps > 0 {
            self.st.sound.muted = false;
        }
        self.volume_shown();
    }
    /// The same for the program that plays. Without certainty which one that is nothing happens.
    pub fn player_volume(&mut self, steps: i32) {
        if self.st.track.is_none() {
            return;
        }
        let home = self.sees_music();
        if !home {
            // Nobody has looked at the mixer until now.
            let _ = self.to.audio.send(audio::Cmd::Watch(true));
            self.later(Tick::Mixer, 2500);
        }
        self.follow_aeri();
        if self.aeri_answers() {
            if let Some(now) = self.st.aeri_volume().filter(|_| !self.st.sound.sessions.is_empty()) {
                self.one_volume();
                let now = self.st.aeri_volume().unwrap_or(now);
                self.slide_to(&Slide::Aeri, now + steps as f32 / 100.0);
                if !home {
                    self.volume_shown();
                    self.st.volume_of = Some(smooth_core::song::AERI.into());
                }
            } else {
                // It has not said how loud it is yet, or the mixer has not.
                self.player_steps += steps;
                self.later(Tick::Mixer, 2500);
            }
            return;
        }
        let Some((exe, now)) = self.st.player_session().map(|s| (s.exe.clone(), if s.muted { 0.0 } else { s.volume })) else {
            if self.st.sound.sessions.is_empty() {
                self.player_steps += steps;
                self.later(Tick::Mixer, 2500);
            }
            return;
        };
        self.slide_to(&Slide::App(exe.clone()), (now + steps as f32 / 100.0).clamp(0.0, 1.0));
        self.player_turned = Some((exe.clone(), Instant::now()));
        if !home {
            self.volume_shown();
            self.st.volume_of = Some(exe);
        }
    }
    pub fn volume_shown(&mut self) {
        self.st.volume_of = None;
        self.st.volume_until = Some(Instant::now() + Duration::from_millis(1500));
        self.dirty |= topic::SOUND | topic::PILL;
    }

    // Text.

    /// The field that has the caret when nothing else does.
    fn home_field(&self) -> Option<Field> {
        match self.panel()? {
            What::Start => Some(Field::Search),
            What::Clips => Some(Field::Clips),
            What::Widget(Island::Ask) => Some(Field::Ask),
            What::Widget(Island::Lists) => Some(Field::Share),
            What::Music if self.st.finding => Some(Field::Find),
            What::Settings(_) => Some(Field::Settings),
            What::Diary if self.st.desk.room == crate::diary::Room::Open && !self.st.desk.flying => Some(Field::Leaf(self.st.desk.leaf)),
            _ => None,
        }
    }
    fn composing(&self) -> bool {
        self.st.field.and_then(|f| self.st.drafts.get(&f)).is_some_and(TextBox::composing)
    }
    fn cancel_ime(&mut self) {
        if let Some(f) = self.st.field {
            if let Some(t) = self.st.drafts.get_mut(&f) {
                if t.preedit.take().is_some() {
                    self.dirty |= topic::EDIT;
                }
            }
        }
        if let Some((n, _)) = self.front() {
            win::cancel_ime(self.screens[n].input);
        }
    }
    pub fn set_field(&mut self, f: Option<Field>) {
        if self.st.field == f {
            return;
        }
        self.cancel_ime();
        self.commit_field();
        self.st.field = f;
        if let Some(Field::Leaf(i)) = f {
            self.open_leaf(i);
        }
        if let Some(f) = f {
            self.st.drafts.entry(f).or_default();
        }
        self.dirty |= topic::EDIT;
    }
    fn place_caret(&mut self, n: usize, slot: Slot, f: Field, x: f32, y: f32, select: bool) {
        if self.composing() {
            self.cancel_ime();
        }
        let Some((left, top, size)) = self.screens[n].surface(slot).and_then(|s| s.page.edit(f).map(|(r, q)| (r.x + s.rect.x, r.y + s.rect.y, q))) else { return };
        let sh = self.gfx.shared.clone();
        if let Field::Leaf(i) = f {
            use crate::views::diary::{script, TEXT_W};
            let how = script(self.st.desk.book.leaf(i), 1.0);
            let Some(t) = self.st.drafts.get_mut(&f) else { return };
            // For a page `size` is by how much it is smaller than it should be.
            t.place(sh.script_at(&t.text, &how, TEXT_W, (x - left) / size, (y - top) / size), select);
            self.dirty |= topic::EDIT;
            return;
        }
        let Some(t) = self.st.drafts.get_mut(&f) else { return };
        let shown = if f == Field::WifiPassword { "•".repeat(t.len()) } else { t.text.clone() };
        t.place(sh.char_at(&shown, size, 400, x - left), select);
        self.dirty |= topic::EDIT;
    }
    /// Typing into a field; `true` when it changed the text.
    fn edit_key(&mut self, f: Field, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let host = self.link_host();
        let t = self.st.drafts.entry(f).or_default();
        let before = t.text.clone();
        match k {
            VK_LEFT => t.go(if ctrl { Move::WordLeft } else { Move::Left }, shift),
            VK_RIGHT => t.go(if ctrl { Move::WordRight } else { Move::Right }, shift),
            VK_HOME => t.go(Move::Start, shift),
            VK_END => t.go(Move::End, shift),
            VK_BACK => t.delete(if ctrl { Move::WordLeft } else { Move::Left }),
            VK_DELETE => t.delete(if ctrl { Move::WordRight } else { Move::Right }),
            VK_A if ctrl => t.select_all(),
            VK_C | VK_X | VK_INSERT if ctrl => {
                let s = t.selected();
                // A password is never copied out.
                if !s.is_empty() && f != Field::WifiPassword {
                    clipboard::write(host, &clipboard::Clip::Text(s));
                    if k == VK_X {
                        t.insert("");
                    }
                }
            }
            VK_V if ctrl => {
                if let Some(clipboard::Clip::Text(s)) = clipboard::read(host) {
                    t.insert(&s);
                }
            }
            _ => return false,
        }
        self.dirty |= topic::EDIT;
        self.st.drafts[&f].text != before
    }
    pub fn ime(&mut self, ime: win::Ime) {
        if self.shown.menu.is_some() {
            return;
        }
        if self.st.field.is_none() {
            self.set_field(self.home_field());
        }
        let Some(f) = self.st.field else { return };
        self.show_focus(None);
        match ime {
            win::Ime::Preedit(s, cursor) => {
                self.st.drafts.entry(f).or_default().set_preedit(&s, cursor);
                self.dirty |= topic::EDIT;
            }
            win::Ime::Commit(s) => {
                let changed = !s.is_empty();
                self.st.drafts.entry(f).or_default().commit_preedit(&s);
                self.dirty |= topic::EDIT;
                if changed {
                    self.edited(f);
                }
            }
            win::Ime::End => {
                if let Some(t) = self.st.drafts.get_mut(&f) {
                    if t.preedit.take().is_some() {
                        self.dirty |= topic::EDIT;
                    }
                }
            }
        }
    }
    pub fn typed(&mut self, c: char) {
        if self.key_used || c.is_control() || win::held(VK_CONTROL) && !win::held(VK_MENU) {
            return;
        }
        if self.shown.menu.is_some() || self.vault_typed(c) {
            return;
        }
        if self.st.field.is_none() {
            self.set_field(self.home_field());
        }
        let Some(f) = self.st.field else { return };
        self.show_focus(None);
        self.st.drafts.entry(f).or_default().insert(c.encode_utf8(&mut [0; 4]));
        self.dirty |= topic::EDIT;
        self.edited(f);
    }
    /// The text of a field is different now.
    pub fn edited(&mut self, f: Field) {
        match f {
            Field::Search => {
                (self.st.results, self.st.selected) = (crate::search::results(&self.st, self.st.draft(f)), 0);
                self.later(Tick::Files, 120);
                self.dirty |= topic::SEARCH;
            }
            Field::Town => self.later(Tick::Towns, 350),
            Field::Find if self.st.draft(f).trim().chars().count() < 2 => {
                self.cancel(Tick::Songs);
                (self.st.hits, self.st.seeking) = (None, None);
                self.dirty |= topic::VIEW;
            }
            Field::Find => self.later(Tick::Songs, 250),
            Field::Filter => self.filter_switcher(),
            Field::Clips => self.first_clip(),
            Field::Leaf(i) => self.leaf_edited(i),
            _ => {}
        }
    }

    // The keyboard.

    fn key_down(&mut self, k: u16) {
        let k = VIRTUAL_KEY(k);
        self.key_used = false;
        if self.composing() {
            return;
        }
        let (ctrl, shift) = (win::held(VK_CONTROL), win::held(VK_SHIFT));
        if self.shown.panel.is_none() && self.shown.menu.is_none() {
            return;
        }
        let menu = self.shown.menu.is_some();
        let searching = self.panel() == Some(&What::Start) && !self.st.draft(Field::Search).trim().is_empty();
        match k {
            VK_ESCAPE if menu => return self.close_menu(),
            VK_ESCAPE => {
                match self.st.field {
                    Some(f) if !self.st.draft(f).is_empty() && matches!(f, Field::Search | Field::Filter | Field::Clips | Field::Settings | Field::Find) => {
                        self.st.drafts.insert(f, TextBox::default());
                        self.dirty |= topic::EDIT;
                        self.edited(f);
                    }
                    Some(Field::WifiPassword) => {
                        self.set_field(None);
                        self.forget_password();
                        self.dirty |= topic::VIEW;
                    }
                    _ if self.st.lamps.merging.is_some() => self.act(Act::LightMerged(false), self.keyboard()),
                    _ => self.close(true),
                }
                return;
            }
            _ if self.clips_key(k, ctrl) || self.vault_key(k) => return,
            VK_TAB => return self.step(if shift { -1 } else { 1 }),
            _ if !menu && self.leaf_key(k, ctrl, shift) => return,
            VK_UP | VK_DOWN if menu => return self.step(if k == VK_UP { -1 } else { 1 }),
            VK_UP | VK_DOWN if searching && self.focus.is_none() => {
                let n = self.st.results.len().min(crate::views::start::ROWS);
                if n > 0 {
                    self.st.selected = (self.st.selected + if k == VK_UP { n - 1 } else { 1 }) % n;
                    self.dirty |= topic::SEARCH;
                }
                return;
            }
            VK_RETURN if self.focus.is_none() => {
                if searching {
                    let hit = self.st.results.get(self.st.selected).cloned();
                    if let Some(h) = hit {
                        let admin = h.more.iter().find(|m| ctrl && matches!(m.2, Act::Admin(_))).map(|m| m.2.clone());
                        self.act(admin.unwrap_or(h.act), self.keyboard());
                    }
                } else if let Some(f) = self.st.field {
                    self.submit(f);
                } else if let Some(What::Welcome(n)) = self.panel() {
                    let next = if *n < 2 { Act::Open(What::Welcome(n + 1)) } else { Act::Close };
                    self.act(next, self.keyboard());
                }
                return;
            }
            VK_RETURN | VK_SPACE if self.focus.is_some() => {
                self.key_used = true;
                return self.press_focus(false);
            }
            VK_APPS | VK_F10 if (k == VK_APPS || shift) && !menu => return self.press_focus(true),
            _ => {}
        }
        if let (Some(f), None) = (self.st.field, self.focus) {
            if self.edit_key(f, k, ctrl, shift) {
                self.edited(f);
            }
            if !matches!(k, VK_UP | VK_DOWN) {
                return;
            }
        }
        match k {
            VK_LEFT | VK_RIGHT if self.nudge(if k == VK_LEFT { -0.05 } else { 0.05 }) => {}
            VK_LEFT => self.go(-1.0, 0.0),
            VK_RIGHT => self.go(1.0, 0.0),
            VK_UP => self.go(0.0, -1.0),
            VK_DOWN => self.go(0.0, 1.0),
            _ => {}
        }
    }
    /// An action started from the keyboard happens on the open panel.
    pub fn keyboard(&self) -> At {
        let monitor = self.shown.panel.as_ref().map_or(self.st.monitor, |p| p.monitor);
        let r = self.screens.iter().find(|s| s.m.id == monitor).and_then(|s| s.island(Island::Pill)).unwrap_or_default();
        At { monitor, slot: Slot::Pop, from: r, x: r.cx(), y: r.y }
    }
    /// The surface that has the keyboard.
    pub fn front(&self) -> Option<(usize, Slot)> {
        let p = self.shown.menu.as_ref().or(self.shown.panel.as_ref())?;
        let n = self.screens.iter().position(|s| s.m.id == p.monitor)?;
        // The settings may still be in sight next to what is open.
        let middle = in_the_middle(&p.what);
        let slot = [Slot::Menu, Slot::Sheet, Slot::Pop].into_iter().filter(|s| *s != Slot::Sheet || middle).find(|s| self.screens[n].surface(*s).is_some());
        Some((n, slot.or_else(|| crate::overlay::grows_from(&self.st, &p.what).map(Slot::Bar))?))
    }
    /// Move the focus along the reading order.
    fn step(&mut self, by: isize) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all = s.page.order();
        if all.is_empty() {
            return;
        }
        let now = self.focus.filter(|f| f.1 == slot).and_then(|f| all.iter().position(|p| *p == f.2));
        let next = match now {
            Some(i) => (i as isize + by).rem_euclid(all.len() as isize) as usize,
            None if by < 0 => all.len() - 1,
            // From a field to what comes after it.
            None => {
                let field = self.st.field.and_then(|f| all.iter().position(|p| matches!(s.page.spot(*p).map(|s| &s.act), Some(Act::Field(g)) if *g == f)));
                field.map_or(0, |i| (i + 1) % all.len())
            }
        };
        self.focus_on(n, slot, all[next]);
    }
    /// Move the focus to the nearest place in a direction.
    fn go(&mut self, dx: f32, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all: Vec<(Place, Rect)> = s.page.order().into_iter().filter_map(|p| Some((p, s.page.place(p)?))).collect();
        let here = match self.focus.filter(|f| f.1 == slot).and_then(|f| s.page.place(f.2)) {
            Some(r) => r,
            None => match self.st.field.and_then(|f| s.page.edit(f)) {
                Some((r, _)) => r,
                None => return self.step(1),
            },
        };
        let best = all
            .into_iter()
            .filter_map(|(p, r)| {
                let (ox, oy) = (r.cx() - here.cx(), r.cy() - here.cy());
                let (along, across) = if dx != 0.0 { (ox * dx, (oy.abs() - (r.h + here.h) / 2.0).max(0.0)) } else { (oy * dy, (ox.abs() - (r.w + here.w) / 2.0).max(0.0)) };
                let edge = if dx != 0.0 { along - (r.w + here.w) / 2.0 } else { along - (r.h + here.h) / 2.0 };
                (edge > -4.0 && along > 1.0).then(|| (p, edge.max(0.0) + across * 3.0 + if dx != 0.0 { oy.abs() } else { ox.abs() } * 0.2))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((p, _)) = best {
            self.focus_on(n, slot, p);
        }
    }
    fn focus_on(&mut self, n: usize, slot: Slot, p: Place) {
        let act = self.screens[n].spot(slot, p).map(|s| s.0.act.clone());
        if let Some(Act::Field(f)) = act {
            // A field shows its own caret.
            self.show_focus(None);
            self.set_field(Some(f));
            return;
        }
        if self.st.field.is_some() && self.st.field != self.home_field() {
            self.set_field(None);
        }
        self.show_focus(Some((self.screens[n].input, slot, p)));
    }
    pub fn show_focus(&mut self, f: Option<(isize, Slot, Place)>) {
        if f.is_none() && self.focus.is_none() {
            return;
        }
        if let Some((w, slot, _)) = self.focus.filter(|o| f.is_none_or(|n| (n.0, n.1) != (o.0, o.1))) {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.focus(cx, &s.what.clone(), None));
            }
        }
        self.focus = f;
        if let Some((w, slot, p)) = f {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.focus(cx, &s.what.clone(), Some(p)));
                self.focus_name = self.screens[n].spot(slot, p).map(|s| s.0.label.clone()).unwrap_or_default();
            }
        }
        crate::uia::focused(self);
    }
    fn press_focus(&mut self, menu: bool) {
        let Some((w, slot, p)) = self.focus else { return };
        let Some(n) = self.index(w) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, p).map(|(s, r)| (s.clone(), r)) else { return };
        // Shift+F10 opens the normal menu, never the Shift+right click action (End task).
        let act = if menu { s.alt } else { s.act };
        let (x, y) = if matches!(act, Act::Tray(_) | Act::TrayMenu(_)) { r.center_point() } else { (r.x, r.bottom()) };
        self.act(act, At { monitor: self.screens[n].m.id, slot, from: r, x, y });
    }
    /// Arrow keys on a slider change it.
    fn nudge(&mut self, by: f32) -> bool {
        let Some((w, slot, p)) = self.focus else { return false };
        let Some(n) = self.index(w) else { return false };
        let Some((Act::Slide(s), v)) = self.screens[n].spot(slot, p).map(|(s, _)| (s.act.clone(), s.value)) else { return false };
        self.slide_to(&s, (v + by).clamp(0.0, 1.0));
        self.slide_end(&s);
        true
    }
    /// After repainting: places have new numbers or are gone, and pages may be new.
    pub fn check_focus(&mut self) {
        // A list changed under its chrome: a place kept by number would be another control.
        let swapped: Vec<(isize, Slot)> = self.screens.iter_mut().flat_map(|s| s.swapped().into_iter().map(move |slot| (s.input, slot))).collect();
        if let Some((w, slot, p)) = self.focus.filter(|f| swapped.contains(&(f.0, f.1))) {
            // The tab that was pressed is still there, and the keyboard goes on from it.
            let name = self.index(w).and_then(|n| self.screens[n].spot(slot, p)).map(|s| s.0.label.as_str());
            if name != Some(self.focus_name.as_str()) {
                self.show_focus(None);
            }
        }
        if self.hover.is_some_and(|h| swapped.contains(&(h.0, h.1))) {
            self.hover = None;
        }
        if std::mem::take(&mut self.focus_tray) && self.panel() == Some(&What::Quick(Quick::Main)) && self.shown.menu.is_none() {
            if let Some((n, slot)) = self.front() {
                let p = self.screens[n].surface(slot).and_then(|s| first_tray(s.page.order().into_iter().filter_map(|p| Some((p, &s.page.spot(p)?.act)))));
                if let Some(p) = p {
                    self.focus_on(n, slot, p);
                }
            }
        } else if let Some((w, slot, p)) = self.focus {
            let there = self.index(w).is_some_and(|n| self.screens[n].spot(slot, p).is_some());
            self.show_focus(there.then_some((w, slot, p)));
        }
        if let (Some((w, x, y)), Grab::None) = (self.pointer, &self.grab) {
            if let Some(n) = self.index(w) {
                let over = self.hover;
                let hit = self.screens[n].hit(&self.st, x, y).map(|(s, p)| (w, s, p));
                if hit == over {
                    if let Some((_, slot, place)) = over {
                        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, place));
                    }
                } else {
                    self.point(n, Some((x, y)));
                }
            }
        }
        if self.st.field.is_some() {
            if let Some((n, slot)) = self.front() {
                let s = &self.screens[n];
                if let Some(r) = s.surface(slot).and_then(|f| Some(f.page.caret()?.offset(f.rect.x, f.rect.y))) {
                    let r = crate::surface::px(r, s.scale);
                    win::caret(s.input, r.x as i32 - s.input_bounds.0, r.y as i32 - s.input_bounds.1, r.h as i32);
                }
            }
        }
    }

    // Keys pressed anywhere, from the hook.

    pub fn key(&mut self, k: keys::Key) {
        use keys::Key;
        let toggle = |a: &mut App, w: What, any: bool| {
            let here = a.here();
            // The settings are a window: a key opens its panel over them.
            let open = a.shown.panel.as_ref().filter(|p| !a.soft && !stays(&p.what)).map(|p| (&p.what, p.monitor));
            match answer(open, &w, here, any) {
                Answer::Close => a.close(true),
                Answer::Open => a.open(w, Some(here), None),
                Answer::Move => {
                    // The keyboard goes back to the same window as before.
                    let before = a.before;
                    a.close(false);
                    a.before = before;
                    a.open(w, Some(here), None)
                }
            }
        };
        match k {
            Key::Win => toggle(self, What::Start, true),
            Key::Search => toggle(self, What::Start, false),
            Key::Clips => toggle(self, What::Clips, false),
            Key::Sound => toggle(self, What::Quick(Quick::Sound), false),
            Key::Quick => toggle(self, What::Quick(Quick::Main), false),
            Key::Notifications => {
                if self.panel() == Some(&What::Home) && self.st.tab != Tab::Notes {
                    self.set_field(None);
                    self.st.tab = Tab::Notes;
                    self.open(What::Home, Some(self.here()), None);
                } else {
                    self.st.tab = Tab::Notes;
                    toggle(self, What::Home, false);
                }
            }
            Key::Tray => {
                self.open(What::Quick(Quick::Main), Some(self.here()), None);
                // The icons only have places once Quick settings has been painted.
                self.focus_tray = true;
            }
            Key::App(n, new) => {
                // Counted along the bar of the main screen, whatever the others show.
                let at = At { monitor: self.st.main, ..self.keyboard() };
                if let Some(id) = self.st.tasks_on(at.monitor).get(n).map(|t| t.id.clone()) {
                    self.act(if new { Act::NewWindow(id) } else { Act::App(id) }, at);
                }
            }
            Key::VolumeUp => self.volume(2),
            Key::VolumeDown => self.volume(-2),
            Key::Mute => {
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.st.sound.muted ^= true;
                self.volume_shown();
            }
            Key::Switch(back) => {
                if self.st.switch.is_empty() {
                    self.windows();
                    self.switch_all = self.st.wins.iter().map(|w| w.hwnd).collect();
                    self.st.switch = self.switch_all.clone();
                    self.st.selected = 0;
                    self.st.drafts.remove(&Field::Filter);
                    // A quick press switches at once, without showing anything.
                    self.after(Tick::Switcher, 90);
                }
                self.choose(if back { -1 } else { 1 });
            }
            Key::Native(k, shift) => self.native(VIRTUAL_KEY(k), shift),
            Key::SwitchKey(k) => self.switch_key(VIRTUAL_KEY(k)),
            Key::SwitchDone => {
                let to = self.st.switch.get(self.st.selected).copied();
                self.end_switch(to.is_none());
                if let Some(h) = to {
                    wins::activate(h);
                }
            }
        }
    }
    /// What Windows does with Win and a letter. Only asked for when Windows did not get to see the keys.
    fn native(&mut self, k: VIRTUAL_KEY, shift: bool) {
        let program = match k {
            VK_L => return util::session::lock(),
            VK_UP | VK_DOWN => return wins::resize(wins::foreground(), k == VK_UP),
            VK_S if shift => "ms-screenclip:".into(),
            VK_G => "ms-gamebar:".into(),
            VK_I => "ms-settings:".into(),
            VK_P => util::system("DisplaySwitch.exe"),
            VK_E => util::explorer(),
            VK_R => {
                self.make_way();
                return util::thread("run", || {
                    taskbar::run_dialog();
                });
            }
            VK_D | VK_M => return self.show_desktop(),
            _ => return,
        };
        self.make_way();
        util::thread("open", move || {
            util::run(&program, "", false);
        });
    }
    fn choose(&mut self, by: isize) {
        let n = self.st.switch.len();
        if n > 0 {
            self.st.selected = (self.st.selected as isize + by).rem_euclid(n as isize) as usize;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_switcher(&mut self) {
        if keys::SWITCHING.load(Relaxed) && !self.switch_all.is_empty() {
            self.open(What::Switcher, Some(self.here()), None);
        }
    }
    fn end_switch(&mut self, back: bool) {
        if self.panel() == Some(&What::Switcher) {
            self.close(back);
        } else {
            self.clear_switch();
        }
    }
    pub fn clear_switch(&mut self) {
        self.cancel(Tick::Switcher);
        keys::SWITCHING.store(false, Relaxed);
        self.st.switch.clear();
        self.switch_all.clear();
    }
    fn switch_key(&mut self, k: VIRTUAL_KEY) {
        let filter = !self.st.draft(Field::Filter).is_empty();
        match k {
            VK_ESCAPE => return self.end_switch(true),
            VK_LEFT => return self.choose(-1),
            VK_RIGHT => return self.choose(1),
            VK_UP | VK_DOWN => return self.go_switcher(if k == VK_UP { -1.0 } else { 1.0 }),
            VK_DELETE => {
                if let Some(h) = self.st.switch.get(self.st.selected).copied() {
                    wins::close(h);
                    self.st.wins.retain(|x| x.hwnd != h);
                    self.st.switch.retain(|x| *x != h);
                    self.switch_all.retain(|x| *x != h);
                    self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                    self.dirty |= topic::ALL;
                }
                return;
            }
            VK_RETURN => return self.key(keys::Key::SwitchDone),
            VIRTUAL_KEY(0x31..=0x39) if !filter => {
                let i = (k.0 - VK_1.0) as usize;
                if i < self.st.switch.len() {
                    self.st.selected = i;
                    self.key(keys::Key::SwitchDone);
                }
                return;
            }
            VK_BACK => self.st.drafts.entry(Field::Filter).or_default().delete(Move::Left),
            _ => {
                let c = unsafe { char::from_u32(MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_CHAR) & 0xffff) };
                let Some(c) = c.filter(|c| c.is_alphanumeric() || *c == ' ') else { return };
                self.st.drafts.entry(Field::Filter).or_default().insert(&c.to_lowercase().to_string());
            }
        }
        self.filter_switcher();
    }
    /// One row up or down.
    fn go_switcher(&mut self, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let Some(here) = s.page.out.spots.get(self.st.selected).map(|s| s.r) else { return };
        let best = s.page.out.spots.iter().enumerate().filter(|(_, s)| (s.r.y - here.y) * dy > 1.0).min_by(|a, b| {
            let d = |r: &Rect| (r.y - here.y).abs() * 10.0 + (r.cx() - here.cx()).abs();
            d(&a.1.r).total_cmp(&d(&b.1.r))
        });
        if let Some((i, _)) = best {
            self.st.selected = i;
            self.dirty |= topic::VIEW;
        }
    }
    fn filter_switcher(&mut self) {
        let q = self.st.draft(Field::Filter).trim().to_string();
        let st = &self.st;
        let fits = |h: &isize| {
            let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) else { return false };
            let app = st.owner.get(h).map(|o| st.app_name(o)).unwrap_or_default();
            q.is_empty() || smooth_core::search::score(&q, &app).max(smooth_core::search::score(&q, &w.title)).is_some()
        };
        let v: Vec<isize> = self.switch_all.iter().filter(|h| fits(h)).copied().collect();
        self.st.switch = v;
        self.st.selected = 0;
        self.dirty |= topic::VIEW | topic::EDIT;
        if self.waiting(Tick::Switcher) {
            self.later(Tick::Switcher, 0);
        }
    }

    /// Put a panel that opened by itself under the user's control.
    fn keep_open(&mut self, h: isize) {
        self.soft = false;
        self.cancel(Tick::Unhover);
        if !self.run.hands_off {
            let front = wins::foreground();
            if !self.screens.iter().any(|s| s.input == front) {
                self.before = front;
            }
            win::focus(h);
        }
    }

    // Dragging from other programs.

    pub fn dragged(&mut self, h: isize, at: Option<(i32, i32)>) {
        let Some(n) = self.index(h) else { return };
        match at {
            Some((sx, sy)) => {
                self.last = (sx, sy);
                self.at_the_edge(n);
                let (x, y) = self.screens[n].desktop_point(sx, sy);
                let on_pill = matches!(self.screens[n].hit(&self.st, x, y), Some((Slot::Bar(Island::Pill | Island::Clock | Island::Status), _)));
                if on_pill && self.shown.panel.is_none() && self.st.cfg.home.stash {
                    (self.st.tab, self.st.day) = (Tab::Stash, self.st.today());
                    if let (m, Some(r)) = (self.screens[n].m.id, self.screens[n].island(Island::Pill)) {
                        self.open_soft(What::Home, m, r);
                    }
                }
                self.cancel(Tick::Unhover);
            }
            None => self.after(Tick::Unhover, 350),
        }
    }
    pub fn dropped(&mut self, _h: isize, files: Vec<String>, text: Option<String>) {
        use smooth_core::stash::StashKind;
        if !files.is_empty() {
            self.keep(StashKind::Files(files));
        } else if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            self.keep(StashKind::Text(t));
        }
        self.after(Tick::Unhover, 1200);
    }
    /// Asked for by a screen reader.
    pub fn asked(&mut self, h: isize, id: usize, what: Ask) {
        let Some((slot, place)) = crate::uia::decode(id) else { return };
        let Some(n) = self.index(h) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        self.uncover(slot);
        match (what, &s.act) {
            (Ask::Focus, _) => self.focus_on(n, slot, place),
            (Ask::Value(v), Act::Slide(x)) => {
                self.slide_to(x, v);
                self.slide_end(x);
            }
            (Ask::Text(t), Act::Field(f)) => {
                self.set_field(Some(*f));
                self.st.drafts.insert(*f, if matches!(f, Field::Leaf(_)) { TextBox::page(&t) } else { TextBox::new(&t) });
                self.dirty |= topic::EDIT;
                self.edited(*f);
            }
            _ => self.act(s.act, At { monitor: self.screens[n].m.id, slot, from: r, x: r.x, y: r.bottom() }),
        }
    }

    /// Beside the pointer, far enough for its shadow not to change the colour being picked.
    pub fn cursor_tip(&mut self, text: String, x: i32, y: i32) {
        let id = util::monitor_at(x, y);
        let Some(s) = self.screens.iter().find(|s| s.m.id == id) else { return };
        let (ux, uy) = s.point(x - s.m.x, y - s.m.y);
        let side = if ux + 180.0 > s.ctx.w { -90.0 } else { 90.0 };
        self.shown.picker = Some(Panel { what: What::Tip(text), monitor: id, from: rect(ux + side - 20.0, uy + 10.0, 40.0, 20.0) });
        self.dirty |= topic::VIEW;
    }
}

fn first_tray<'a>(mut spots: impl Iterator<Item = (Place, &'a Act)>) -> Option<Place> {
    spots.find_map(|(p, a)| matches!(a, Act::Tray(_)).then_some(p))
}

/// What a key for a panel does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Open,
    Close,
    /// What is open is on another screen than the pointer.
    Move,
}
/// `open`: the panel that is open and its screen. `any`: the key closes every panel, not only its own.
fn answer(open: Option<(&What, isize)>, key: &What, here: isize, any: bool) -> Answer {
    match open {
        Some((w, _)) if !any && w != key => Answer::Open,
        Some((_, screen)) if screen == here => Answer::Close,
        Some(_) => Answer::Move,
        None => Answer::Open,
    }
}

fn pointer_moved(origin: &mut Option<(i32, i32)>, at: (i32, i32)) -> bool {
    match *origin {
        Some(start) if (at.0 - start.0).abs().max((at.1 - start.1).abs()) <= 4 => false,
        Some(_) => {
            *origin = None;
            true
        }
        None => true,
    }
}

/// That of a place on the bar with nothing else in it.
fn own_menu(slot: Slot) -> Menu {
    match slot {
        Slot::Bar(Island::Discord) => Menu::Voice,
        Slot::Bar(i) => Menu::Island(i),
        _ => Menu::Island(Island::Pill),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_b_skips_controls_and_hidden_icons() {
        let controls = [(Place::Chrome(0), &Act::Wifi(true))];
        assert_eq!(first_tray(controls.into_iter()), None);
        let icons = [(Place::Chrome(1), &Act::Tray(3)), (Place::Chrome(2), &Act::Tray(6))];
        assert_eq!(first_tray(controls.into_iter().chain(icons)), Some(Place::Chrome(1)));
    }

    #[test]
    fn a_key_opens_its_panel_where_the_pointer_is() {
        let (start, home, clips) = (What::Start, What::Home, What::Clips);
        assert_eq!(answer(None, &start, 1, true), Answer::Open);
        assert_eq!(answer(Some((&start, 1)), &start, 1, true), Answer::Close);
        assert_eq!(answer(Some((&start, 1)), &start, 2, true), Answer::Move);
        // The Windows key closes whatever is open, but only on its own screen.
        assert_eq!(answer(Some((&home, 1)), &start, 1, true), Answer::Close);
        assert_eq!(answer(Some((&home, 1)), &start, 2, true), Answer::Move);
        assert_eq!(answer(Some((&start, 1)), &clips, 1, false), Answer::Open);
        assert_eq!(answer(Some((&clips, 1)), &clips, 2, false), Answer::Move);
    }

    #[test]
    fn switcher_ignores_still_cursor_until_it_moves() {
        let mut origin = Some((500, 300));
        assert!(!pointer_moved(&mut origin, (500, 300)));
        assert!(!pointer_moved(&mut origin, (504, 297)));
        assert_eq!(origin, Some((500, 300)));
        assert!(pointer_moved(&mut origin, (505, 300)));
        assert_eq!(origin, None);
        assert!(pointer_moved(&mut origin, (500, 300)));
    }
}
