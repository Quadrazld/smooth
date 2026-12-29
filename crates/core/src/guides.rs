//! How to set things up, step by step. Each is a text file of its own, kept beside the settings to be opened in any editor.
use std::path::{Path, PathBuf};

/// The folder they are in.
pub const FOLDER: &str = "talimatlar";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guide {
    Start,
    Phone,
    Discord,
    Lights,
    Music,
    Feeds,
}
impl Guide {
    pub const ALL: [Guide; 6] = [Guide::Start, Guide::Phone, Guide::Discord, Guide::Lights, Guide::Music, Guide::Feeds];

    pub fn file(self) -> &'static str {
        match self {
            Guide::Start => "ilk-adimlar.txt",
            Guide::Phone => "telefon.txt",
            Guide::Discord => "discord.txt",
            Guide::Lights => "isiklar.txt",
            Guide::Music => "muzik.txt",
            Guide::Feeds => "takvim-ve-odemeler.txt",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Guide::Start => "İlk adımlar",
            Guide::Phone => "Telefondan kumanda",
            Guide::Discord => "Discord ses adası",
            Guide::Lights => "Işıklar",
            Guide::Music => "Müzik ve şarkı sözleri",
            Guide::Feeds => "Hava, takvim ve ödemeler",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Guide::Start => "Ne nerede, adalar nasıl eklenir, nasıl kaldırılır",
            Guide::Phone => "Kumanda sayfası 5, düğmeler 15 dakika",
            Guide::Discord => "Discord'da bir kerelik izin, 10 dakika",
            Guide::Lights => "Philips Hue ve Govee",
            Guide::Music => "Sözler, Türkçe okunuş, Aeri",
            Guide::Feeds => "Takvim adresi, ödeme tablosu",
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Guide::Start => include_str!("guides/ilk-adimlar.txt"),
            Guide::Phone => include_str!("guides/telefon.txt"),
            Guide::Discord => include_str!("guides/discord.txt"),
            Guide::Lights => include_str!("guides/isiklar.txt"),
            Guide::Music => include_str!("guides/muzik.txt"),
            Guide::Feeds => include_str!("guides/takvim-ve-odemeler.txt"),
        }
    }
    /// As any editor of Windows reads it.
    fn bytes(self) -> Vec<u8> {
        format!("\u{feff}{}", self.text().replace("\r\n", "\n").replace('\n', "\r\n")).into_bytes()
    }
    /// Puts it into the data folder, unless it is there as it should be, and says where.
    pub fn put(self, data: &Path) -> std::io::Result<PathBuf> {
        let dir = data.join(FOLDER);
        let to = dir.join(self.file());
        let new = self.bytes();
        if std::fs::read(&to).ok().as_ref() != Some(&new) {
            std::fs::create_dir_all(&dir)?;
            crate::store::write_atomic(&to, &new)?;
        }
        Ok(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_guide_can_be_read_in_a_narrow_window() {
        for g in Guide::ALL {
            assert!(g.text().starts_with("SMOOTH - "), "{g:?}");
            for l in g.text().lines() {
                assert!(l.chars().count() <= 82 && !l.contains('\t') && !l.ends_with(' '), "{g:?}: {l}");
            }
        }
    }
    #[test]
    fn a_guide_is_put_down_once_and_mended() {
        let dir = std::env::temp_dir().join(format!("smooth-guides-{}", std::process::id()));
        let p = Guide::Phone.put(&dir).unwrap();
        let first = std::fs::read(&p).unwrap();
        assert!(first.starts_with(b"\xef\xbb\xbfSMOOTH") && first.windows(2).any(|w| w == b"\r\n"));
        assert!(!String::from_utf8(first.clone()).unwrap().replace("\r\n", "").contains('\n'));
        let at = std::fs::metadata(&p).unwrap().modified().unwrap();
        Guide::Phone.put(&dir).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), at, "nothing is written twice");
        std::fs::write(&p, "old").unwrap();
        Guide::Phone.put(&dir).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), first);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
