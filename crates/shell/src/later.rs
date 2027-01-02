//! What still has to happen after Smooth was closed: switching the computer off, and the end of a timer. A tiny process waits for it, only while
//! there is something to wait for, and gives it back to the next copy.
use crate::guard;
use smooth_core::shutdown::{Now, Plan};
use smooth_core::store::{self, KeptOff, KeptTimer};
use smooth_platform::util;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long after it was written down a plan still counts. Later the computer may have been off in between.
const FRESH: i64 = 120;
/// Sleep does not count as waiting, so it looks at the clock now and then.
const LOOK: i64 = 30;

fn off_file() -> PathBuf {
    util::data_dir().join("off.json")
}
fn timer_file() -> PathBuf {
    util::data_dir().join("timer.json")
}
/// Write down what is left to do. `false`: there is nothing that goes on by itself.
pub fn keep(off: Option<&Plan>, timer: Option<KeptTimer>) -> bool {
    let saved = |r: std::io::Result<()>| r.is_ok();
    let off = off.is_some_and(|p| saved(store::save(&off_file(), &KeptOff { at: p.at, written: util::now(), sleep: p.sleep })));
    // A stopwatch goes by the clock, so nobody has to wait for it.
    let runs = timer.as_ref().is_some_and(|t| !t.paused && t.total > 0);
    timer.is_some_and(|t| saved(store::save(&timer_file(), &t))) && runs || off
}
/// Take it back: when it goes off, and whether it only goes to sleep.
pub fn take() -> (Option<(i64, bool)>, Option<KeptTimer>) {
    let now = util::now();
    let (off, timer) = (off_file(), timer_file());
    let kept: Option<KeptOff> = off.exists().then(|| store::load(&off));
    let run = timer.exists().then(|| store::load(&timer));
    for f in [off, timer] {
        let _ = std::fs::remove_file(f);
    }
    (kept.filter(|k| (0..FRESH).contains(&(now - k.written)) && k.at > now).map(|k| (k.at, k.sleep)), run)
}

fn event() -> HSTRING {
    guard::named("SmoothLater")
}
/// Start waiting. Called by a copy that is about to end.
pub fn start() {
    guard::spawn("--later", std::process::id());
}
/// Whoever waits writes down what is left, and ends. This comes back when that has happened.
pub fn stop() {
    unsafe {
        let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, &event()) else { return };
        let _ = SetEvent(e);
        let _ = CloseHandle(e);
        if let Ok(m) = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &guard::named("SmoothLaterHere")) {
            WaitForSingleObject(m, 2000);
            let _ = CloseHandle(m);
        }
    }
}

/// The process that waits. `trial`: it only says that it would switch the computer off.
pub fn wait(pid: u32, trial: bool) {
    let (here, wake) = unsafe {
        // Released when this process ends, however that happens.
        let Ok(here) = CreateMutexW(None, true, &guard::named("SmoothLaterHere")) else { return };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let Ok(wake) = CreateEventW(None, false, false, &event()) else { return };
        (here, wake)
    };
    guard::ended(pid, std::time::Duration::from_secs(10));
    // The next copy may be there already and has taken everything back. If it comes later, it asks us to stop.
    if guard::running() {
        return;
    }
    let (at, timer) = take();
    let mut off = at.map(|(at, sleep)| Plan::at(at, util::now(), sleep));
    // One that is paused stays where it is.
    let (paused, mut timer) = timer.map_or((None, None), |t| if t.paused || t.total == 0 { (Some(t), None) } else { (None, Some(t)) });
    keep(None, paused);
    let called_off = Arc::new(AtomicBool::new(false));
    // `Plan::at` leaves out a warning whose time has come. Nobody has said it here yet, though.
    let mut first = true;
    while off.is_some() || timer.is_some() {
        let now = util::now();
        if called_off.swap(false, Ordering::Relaxed) {
            off = None;
        }
        if let Some(p) = &mut off {
            let soon = first && p.minutes(now) <= 5;
            match p.look(now) {
                Now::Wait if soon => warn(p, p.minutes(now), &called_off, wake),
                Now::Wait => {}
                Now::Warn(m) => warn(p, m, &called_off, wake),
                Now::Missed => {
                    if let Some([title, body]) = p.missed() {
                        say(&format!("{title}. {body}."), wake);
                    }
                    off = None;
                }
                Now::Off if trial => {
                    say(&format!("Deneme. {}.", smooth_core::shutdown::instead(p.sleep)), wake);
                    off = None;
                }
                // A timer goes on when it is awake again.
                Now::Off if p.sleep => {
                    off = None;
                    util::session::sleep_here();
                }
                // Not by force, as in the program itself.
                Now::Off => return util::session::shut_down(),
            }
        }
        first = false;
        let left = timer.as_ref().map(|t| t.now(now));
        if left == Some(None) {
            let t = timer.take().unwrap_or_default();
            unsafe {
                let _ = MessageBeep(MB_ICONASTERISK);
            }
            say(&format!("{}: {}", if t.focus { "Odaklanma bitti" } else { "Süre doldu" }, smooth_core::i18n::exact(t.total)), wake);
        }
        if off.is_none() && timer.is_none() {
            break;
        }
        let next = [off.as_ref().map(|p| p.next(now) as i64 * 1000), left.flatten()].into_iter().flatten().min().unwrap_or(1000);
        if unsafe { WaitForSingleObject(wake, next.clamp(50, LOOK * 1000) as u32) } == WAIT_OBJECT_0 && asked_to_stop() {
            keep(off.as_ref(), timer);
            return;
        }
    }
    // Somebody may still have to read what was said; the next copy ends this as well.
    while BOXES.load(Ordering::Relaxed) > 0 {
        unsafe { WaitForSingleObject(wake, INFINITE) };
        if asked_to_stop() {
            break;
        }
    }
    unsafe {
        let _ = CloseHandle(here);
    }
}

/// How many messages are open.
static BOXES: AtomicUsize = AtomicUsize::new(0);
/// The event was set by one of our own messages.
static OURS: AtomicBool = AtomicBool::new(false);

fn asked_to_stop() -> bool {
    !OURS.swap(false, Ordering::Relaxed) || guard::running()
}

/// Beside the waiting, not in its way.
fn show(text: String, kind: MESSAGEBOX_STYLE, wake: HANDLE, then: impl FnOnce(bool) + Send + 'static) {
    BOXES.fetch_add(1, Ordering::Relaxed);
    let wake = wake.0 as isize;
    std::thread::spawn(move || {
        let no = unsafe { MessageBoxW(None, &HSTRING::from(text), windows::core::w!("Smooth"), kind | MB_TOPMOST) } == IDCANCEL;
        then(no);
        BOXES.fetch_sub(1, Ordering::Relaxed);
        OURS.store(true, Ordering::Relaxed);
        let _ = unsafe { SetEvent(HANDLE(wake as _)) };
    });
}
fn say(text: &str, wake: HANDLE) {
    show(text.into(), MB_OK | MB_ICONINFORMATION, wake, |_| {});
}
fn warn(p: &Plan, minutes: i64, called_off: &Arc<AtomicBool>, wake: HANDLE) {
    let flag = called_off.clone();
    show(format!("{}.\n\nİstemiyorsan İptal'e bas.", p.warning(minutes)), MB_OKCANCEL | MB_ICONWARNING, wake, move |no| {
        if no {
            flag.store(true, Ordering::Relaxed);
        }
    });
}
