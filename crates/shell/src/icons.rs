//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image, vault, wins};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// The picture of a line in the menu of an app: its number and the file it is in.
pub const LINE: &str = "line:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// The picture of a song that waits at Aeri, by its address: read from what Aeri keeps on this computer, or from what `jobs::covers` got.
pub const SONG: &str = "song:";

/// As many pictures as are kept at most, and their bytes. More than any panel shows at once, or it would never be done loading.
pub const MOST: usize = 400;
pub const BYTES: usize = 24 << 20;
/// What stays of the large ones once the panels are closed.
pub const RESTING: usize = 1 << 20;

/// The same, at most so large; a phone shows them larger than we do. Slow.
pub fn song(url: &str, most: u32) -> Option<Pixels> {
    let dir = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("ytm-rs").join("data").join("thumbs");
    let small = |f: &std::path::PathBuf| std::fs::metadata(f).is_ok_and(|m| m.len() < 1 << 20);
    let mut names = smooth_core::aeri::kept_covers(url);
    if most > 120 {
        // The largest comes last.
        names.reverse();
    }
    names.iter().map(|n| dir.join(n)).filter(small).find_map(|f| image::load(&f.to_string_lossy(), most).ok()).or_else(|| {
        let f = crate::jobs::covers_dir().join(smooth_core::aeri::small_cover(url)?.1);
        let p = image::load(&f.to_string_lossy(), most).ok()?;
        // Those that are looked at stay the longest.
        let _ = std::fs::File::options().write(true).open(&f).and_then(|f| f.set_modified(std::time::SystemTime::now()));
        Some(p)
    })
}
/// Slow; runs on a worker thread. `window` is one of the app's, if it has any.
pub fn load(key: &str, window: Option<isize>) -> Option<Pixels> {
    // Windows cannot look into the pictures that were copied.
    let ours = |p, max| vault::ours(p).then(|| image::decode(&vault::read(p).ok()?, max).ok()).flatten();
    if let Some(p) = key.strip_prefix("preview:") {
        return ours(p, 256).or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return ours(p, crate::jobs::BIG).or_else(|| image::load(p, crate::jobs::BIG).ok()).or_else(|| apps::preview(p, 256));
    }
    if let Some((i, p)) = key.strip_prefix(LINE).and_then(|k| k.split_once('|')) {
        return smooth_platform::jumplist::icon(p, i.parse().ok()?, 32);
    }
    if let Some(url) = key.strip_prefix(SONG) {
        return song(url, 96);
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    // Without an icon in the program Windows would only give a blank one.
    let own = window.filter(|_| ext == "exe" && !apps::has_icon(key)).and_then(wins::icon);
    own.or_else(|| apps::icon(key, SIZE.load(Relaxed))).or_else(|| apps::sender_icon(key))
}
