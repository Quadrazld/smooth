//! Hands a question to the assistant on this computer, through the pipe it listens on (`program/kapi.py` there). Nothing goes online, and
//! the question is never part of a command line, where other programs could read it.
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::UI::Shell::FOLDERID_Desktop;

/// Whoever listens there may know who asks, but not act as them: `SECURITY_IDENTIFICATION`.
const KNOWN_ONLY: u32 = 1 << 16;
/// It takes this long to start at most.
const PATIENCE: Duration = Duration::from_secs(25);

fn pipe() -> &'static str {
    if std::env::var_os("SMOOTH_TEST").is_some() {
        r"\\.\pipe\YerelAsistanDeneme"
    } else {
        r"\\.\pipe\YerelAsistan"
    }
}
/// Nothing but a space only brings it to the front.
fn say(pipe: &str, text: &str) -> io::Result<()> {
    let text = if text.is_empty() { " " } else { text };
    OpenOptions::new().read(true).write(true).security_qos_flags(KNOWN_ONLY).open(pipe)?.write_all(text.as_bytes())
}
/// What starts it: the file that was chosen, or else its shortcut on the desktop.
fn program(chosen: &str) -> Option<PathBuf> {
    let p = if chosen.is_empty() { crate::apps::known_dir(&FOLDERID_Desktop)?.join("Yerel Asistan.lnk") } else { PathBuf::from(chosen) };
    (p.is_absolute() && Path::is_file(&p)).then_some(p)
}

/// Waits until it has the question, and starts it first if it does not run. For a thread of its own.
pub fn hand(text: &str, chosen: &str) -> Result<(), &'static str> {
    const GONE: &str = "Soru gönderilemedi, yeniden dene";
    let begun = Instant::now();
    let mut started = false;
    loop {
        match say(pipe(), text) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound && !started => {
                if std::env::var_os("SMOOTH_TEST").is_some() {
                    return Err(GONE);
                }
                let Some(p) = program(chosen) else { return Err("Program bulunamadı, ayarlardan yerini seç") };
                if !crate::util::open(&p.to_string_lossy()) {
                    return Err("Program açılamadı");
                }
                started = true;
            }
            // Not there yet, or busy with the one before.
            Err(_) if begun.elapsed() < PATIENCE => std::thread::sleep(Duration::from_millis(250)),
            Err(_) => return Err(if started { "Program açıldı ama soruyu almadı" } else { GONE }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "needs somebody who listens at the pipe for tests"]
    fn every_question_arrives() {
        for n in 0..20 {
            let begun = Instant::now();
            while say(r"\\.\pipe\YerelAsistanDeneme", &format!("soru {n} çğış")).is_err() {
                assert!(begun.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
    #[test]
    fn only_a_file_with_its_whole_path_is_started() {
        assert_eq!(program("notepad.exe"), None);
        assert_eq!(program("https://example.com"), None);
        assert_eq!(program(r"C:\no such folder\a.exe"), None);
        let me = std::env::current_exe().unwrap();
        assert_eq!(program(&me.to_string_lossy()), Some(me));
    }
}
