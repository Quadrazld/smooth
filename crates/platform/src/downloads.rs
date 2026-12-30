//! Tells when a download starts and is complete, from what happens to the names in the folder for them.
use crate::Post;
use smooth_core::downloads::{complete, running};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::core::*;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::UI::Shell::FOLDERID_Downloads;

#[derive(Clone, Debug, PartialEq)]
pub enum Download {
    /// There is a file that is still on its way.
    Running(String),
    /// A file of this name is no longer there: it was given another name, moved or deleted.
    Gone(String),
    Done {
        path: String,
        bytes: u64,
    },
}

/// Names that changed: what happened, and to which.
fn changes(b: &[u8]) -> Vec<(FILE_ACTION, String)> {
    let word = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
    let (mut at, mut out) = (0, vec![]);
    while let (Some(next), Some(action), Some(len)) = (word(at), word(at + 4), word(at + 8)) {
        let Some(name) = b.get(at + 12..at + 12 + len as usize) else { break };
        out.push((FILE_ACTION(action), String::from_utf16_lossy(&name.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())));
        if next == 0 {
            break;
        }
        at += next as usize;
    }
    out
}

/// Whether anybody wants to hear of it.
static WANTED: AtomicBool = AtomicBool::new(false);
/// Nothing wakes the thread but a change in the folder, so it stays, and there is never a second one.
static THERE: AtomicBool = AtomicBool::new(false);
pub fn stop() {
    WANTED.store(false, SeqCst);
}
/// Sleeps until a name in the folder changes.
pub fn watch(post: Post<Download>) {
    WANTED.store(true, SeqCst);

    let tell = post.clone();
    crate::util::thread("downloads", move || there_already().into_iter().for_each(|p| tell(Download::Running(p))));
    if THERE.swap(true, SeqCst) {
        return;
    }
    crate::util::thread("downloads", move || {
        listen(&*post);
        THERE.store(false, SeqCst);
    });
}
/// Those that began before anybody looked: stopped in the browser, or still running. Not what was left behind long ago.
fn there_already() -> Vec<String> {
    const MOST: usize = 20;
    const OLD: u64 = 7 * 24 * 3600;
    let Some(dir) = crate::apps::known_dir(&FOLDERID_Downloads) else { return vec![] };
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| running(&e.file_name().to_string_lossy()))
        .filter_map(|e| Some((e.metadata().ok().filter(|m| m.is_file())?.modified().ok()?, e.path().to_string_lossy().into_owned())))
        .filter(|(at, _)| at.elapsed().map_or(true, |t| t.as_secs() < OLD))
        .collect();
    all.sort();
    all.drain(..all.len().saturating_sub(MOST));
    all.into_iter().map(|(_, p)| p).collect()
}
fn listen(post: &dyn Fn(Download)) {
    let Some(dir): Option<PathBuf> = crate::apps::known_dir(&FOLDERID_Downloads) else { return };
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    let Ok(folder) = (unsafe { CreateFileW(&HSTRING::from(dir.as_os_str()), FILE_LIST_DIRECTORY.0, share, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None) }) else { return };
    // Windows wants it aligned like this.
    let mut buffer = vec![0u32; 4096];
    let mut from = String::new();
    loop {
        let mut n = 0;
        let r = unsafe { ReadDirectoryChangesW(folder, buffer.as_mut_ptr().cast(), size_of_val(&buffer[..]) as u32, false, FILE_NOTIFY_CHANGE_FILE_NAME, Some(&mut n), None, None) };
        if r.is_err() {
            break;
        }
        if !WANTED.load(SeqCst) {
            continue;
        }
        let bytes: Vec<u8> = buffer.iter().flat_map(|w| w.to_le_bytes()).take(n as usize).collect();
        for (action, name) in changes(&bytes) {
            let path = dir.join(&name).to_string_lossy().into_owned();
            match action {
                FILE_ACTION_RENAMED_OLD_NAME => {
                    post(Download::Gone(path));
                    from = name;
                }
                FILE_ACTION_REMOVED => post(Download::Gone(path)),
                FILE_ACTION_ADDED if running(&name) => post(Download::Running(path)),
                FILE_ACTION_RENAMED_NEW_NAME => {
                    let done = complete(&std::mem::take(&mut from), &name);
                    if running(&name) {
                        post(Download::Running(path));
                    } else if done {
                        if let Ok(m) = std::fs::metadata(&path) {
                            post(Download::Done { path, bytes: m.len() });
                        }
                    }
                }
                _ => {}
            }
        }
    }
    unsafe {
        let _ = CloseHandle(folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_windows_writes_down() {
        let entry = |next: u32, action: u32, name: &str| {
            let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            [&next.to_le_bytes()[..], &action.to_le_bytes(), &(name.len() as u32).to_le_bytes(), &name].concat()
        };
        let two = [entry(16, 4, "ab"), entry(0, 5, "ż.pdf")].concat();
        assert_eq!(changes(&two), [(FILE_ACTION_RENAMED_OLD_NAME, "ab".into()), (FILE_ACTION_RENAMED_NEW_NAME, "ż.pdf".into())]);
        assert!(changes(&[]).is_empty() && changes(&two[..9]).is_empty());
        assert_eq!(changes(&two[..20]).len(), 1, "cut off in the middle");
    }
}
