//! The two values behind the night light of Windows.
use crate::{
    util::{now, reg_bytes, reg_set_bytes},
    Post,
};
use smooth_core::night::{ends, on, turned, Sky};
use windows::core::HSTRING;
use windows::Win32::Foundation::WAIT_OBJECT_0;
use windows::Win32::System::Registry::{RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};

const HOME: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current";
/// A script plays Windows, and the real night light is left alone.
const TEST: &str = r"Software\SmoothTestNight";

fn path(what: &str) -> String {
    let home = if std::env::var_os("SMOOTH_TEST").is_some() { TEST } else { HOME };
    format!(r"{home}\default$windows.data.bluelightreduction.{what}\windows.data.bluelightreduction.{what}")
}
/// How it is now; `None` if this Windows writes it down in a way we do not know.
pub fn look() -> Option<Sky> {
    let read = |what| reg_bytes(HKEY_CURRENT_USER, &path(what), "Data");
    Some(Sky::new(on(&read("bluelightreductionstate")?)?, read("settings").and_then(|b| ends(&b))))
}
/// Whether that could be written.
pub fn turn(to: bool) -> bool {
    let path = path("bluelightreductionstate");
    let new = reg_bytes(HKEY_CURRENT_USER, &path, "Data").and_then(|b| turned(&b, to, now().max(0) as u64));
    new.is_some_and(|b| reg_set_bytes(HKEY_CURRENT_USER, &path, "Data", &b).is_ok())
}
/// Says how it is now and whenever that changes, and sleeps in between. Windows switches it as well.
pub fn watch(post: Post<Sky>) {
    crate::util::thread("night", move || unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(path("bluelightreductionstate")), None, KEY_NOTIFY, &mut k).is_err() {
            return;
        }
        let Ok(e) = CreateEventW(None, false, false, None) else { return };
        let mut last = None;
        // Listening before looking, so that nothing is missed in between.
        while RegNotifyChangeKeyValue(k, false, REG_NOTIFY_CHANGE_LAST_SET, Some(e), true).is_ok() {
            let now = look();
            if let Some(sky) = now.filter(|_| now != last) {
                post(sky);
            }
            last = now;
            if WaitForSingleObject(e, INFINITE) != WAIT_OBJECT_0 {
                return;
            }
        }
    });
}
