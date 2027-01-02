//! The page on the phone: when it is served, what it shows, and what comes of what is asked for there.
use crate::app::{file, App, Tick};
use crate::jobs::{self, Msg};
use crate::state::*;
use crate::views::topic;
use smooth_core::playlist::{self, List};
use smooth_core::remote::{self as rules, Ask, Kept, Now, Part, Said};
use smooth_core::{aeri, door, hue, shutdown, song};
use smooth_platform::{self as os, image, media, remote};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

const FILE: &str = "remote.bin";
const LISTS: &str = "lists.json";

/// What is needed for it while it is there.
#[derive(Default)]
pub struct Page {
    line: Option<remote::Line>,
    number: u32,
    /// It could not be opened, and is not tried again by itself.
    stuck: bool,
    kept: Option<Kept>,
    looked: bool,
    /// Somebody looks at it.
    pub watched: bool,
    /// Nothing has been put up for them yet.
    bare: bool,
    /// Its bars dance, and when they were last told how.
    waves: bool,
    /// It shows what it may do with the computer itself.
    pc: bool,
    /// The highest each bar has been since the page heard of them.
    highest: [f32; os::audio::BANDS],
    danced: Option<Instant>,
    cover: (u64, Option<Arc<image::Pixels>>),
    /// The song whose moving picture was asked for, and what that is.
    clip: (String, Option<String>),
    /// The same moment by both clocks.
    clock: Option<(Instant, i64)>,
    /// Who waits for songs by these words.
    finding: Option<(String, Sender<Said>)>,
    /// What was found lately: letters are taken back as often as typed.
    known: Vec<(String, Vec<aeri::Next>)>,
    /// Who waits to hear of the playlists, and of a song that goes into one.
    lists: Option<Sender<Said>>,
    adding: Option<Sender<Said>>,
    /// Which playlists were asked about, and who waits for one that is new.
    asked: std::collections::HashSet<String>,
    /// When the music stops, in milliseconds since 1970.
    until: i64,
    minutes: u16,
    /// Aeri's sidebar had some.
    sidebar: bool,
    keeping: Option<(String, Sender<Said>)>,
}

impl App {
    /// The page is served as long as the settings say so and there is a phone for it, or one is being let in.
    pub fn follow_remote(&mut self) {
        if !self.st.cfg.remote.on {
            if self.page.line.is_some() || self.page.looked {
                self.page = Page { number: self.page.number, ..Default::default() };
                self.st.remote = Remote::default();
                self.cancel(Tick::Code);
                self.dirty |= topic::VIEW;
            }
            return;
        }
        if !self.page.looked {
            self.page.looked = true;
            self.page.kept = smooth_core::store::read_kept(&file(FILE)).and_then(|b| remote::unlock(&b));
            self.dirty |= topic::VIEW;
        }
        if self.page.line.is_none() && !self.page.stuck {
            let opened = self.open_remote(false);
            // Nobody has to be told before a phone was let in.
            self.page.stuck = opened.is_err();
            self.st.remote.said = opened.err().unwrap_or("");
            self.dirty |= topic::VIEW;
        }
        self.show_remote();
    }
    fn show_remote(&mut self) {
        let r = Remote {
            address: self.page.line.as_ref().map(|l| l.address()),
            paired: self.page.kept.as_ref().is_some_and(|k| k.phone.is_some()),
            print: self.page.kept.as_ref().map(|k| rules::fingerprint(&os::door::sha256(&k.signer))).unwrap_or_default(),
            ..self.st.remote.clone()
        };
        if self.st.remote != r {
            self.st.remote = r;
            self.dirty |= topic::VIEW;
        }
    }
    /// `anew`: make what a phone needs to trust us, if there is nothing that is still good.
    fn open_remote(&mut self, anew: bool) -> Result<(), &'static str> {
        if self.page.kept.is_none() && !anew {
            return Err("");
        }
        let at = remote::place().ok_or("Ev ağı bulunamadı")?;
        if !self.page.kept.as_ref().is_some_and(|k| remote::fits(k, at)) {
            if !anew {
                return Err("Bilgisayarın adı ya da adresi değişti, telefonu yeniden eşleştir");
            }
            let k = remote::make(at).ok_or("Sertifika yapılamadı")?;
            self.keep_phone(&k)?;
            self.page.kept = Some(k);
        }
        let k = self.page.kept.as_ref().ok_or("")?;
        self.page.number = self.page.number.wrapping_add(1);
        let (n, link) = (self.page.number, std::sync::Mutex::new(self.link.clone()));
        let post = Arc::new(move |h| link.lock().unwrap().send(Msg::Remote(n, h)));
        let small = Arc::new(|url: &str| crate::icons::song(url, 226).and_then(|p| image::jpeg(&p).ok()));
        self.page.line = Some(remote::open(k, at, small, post).ok_or("Sayfa açılamadı, başka bir program bu adresi kullanıyor olabilir")?);
        Ok(())
    }
    fn keep_phone(&self, k: &Kept) -> Result<(), &'static str> {
        const NOT: &str = "Eşleştirme saklanamadı";
        smooth_core::store::write_atomic(&file(FILE), &remote::lock(k).ok_or(NOT)?).map_err(|_| NOT)
    }
    /// The computer may be in another network now, or in one at last.
    pub fn move_remote(&mut self) {
        if self.st.cfg.remote.on && remote::place().map(|p| (p.own, p.port)) != self.page.line.as_ref().map(|l| (l.at.own, l.at.port)) {
            self.close_remote();
            self.page.stuck = false;
        }
    }
    fn close_remote(&mut self) {
        (self.page.line, self.page.watched, self.page.waves, self.page.pc, self.st.remote.code) = (None, false, false, false, None);
        self.cancel(Tick::Code);
        self.dirty |= topic::VIEW;
    }
    /// Somebody wants to let a phone in. The one before stays until the new one is here.
    pub fn pair_phone(&mut self) {
        let done = match self.page.line {
            Some(_) => Ok(()),
            None => self.open_remote(true),
        };
        let code = done.and_then(|_| self.page.line.as_mut().and_then(|l| l.let_in()).ok_or("Kurulum sayfası açılamadı"));
        match code {
            Ok((code, setup)) => {
                let long = Duration::from_millis(rules::OPEN);
                self.st.remote.code = Some((format!("{} {}", &code[..3], &code[3..]), setup));
                (self.page.stuck, self.st.remote.said) = (false, "");
                self.later(Tick::Code, long.as_millis() as u64);
            }
            Err(e) => (self.page.stuck, self.st.remote.said) = (true, e),
        }
        self.show_remote();
        self.dirty |= topic::VIEW;
    }
    /// The code is not good any more, and the page with the certificate goes.
    pub fn end_code(&mut self) {
        self.cancel(Tick::Code);
        if let Some(l) = &mut self.page.line {
            l.close_setup();
        }
        self.st.remote.code = None;
        self.dirty |= topic::VIEW;
    }
    /// The phone cannot do anything here any more, and what it trusts is worth nothing.
    pub fn forget_phone(&mut self) {
        self.close_remote();
        remote::forget();
        let gone = std::fs::remove_file(file(FILE));
        self.page.kept = None;
        self.st.remote = Remote::default();
        (self.page.stuck, self.st.remote.said) = (true, "");
        match gone {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => self.st.remote.said = "Eşleştirme dosyası silinemedi, ama artık geçersiz",
            _ => self.say("Telefon çıkarıldı", "iPhone'daki Smooth kumanda profilini de silebilirsin"),
        }
    }
    /// The computer was locked, or is free again: the page hears of it at once.
    pub fn ring_remote(&self) {
        if let Some(l) = &self.page.line {
            l.board().ring();
        }
    }
    pub fn remote_said(&mut self, n: u32, h: remote::Heard) {
        use remote::Heard;
        if n != self.page.number || self.page.line.is_none() {
            return;
        }
        match h {
            Heard::Asked(a, back) => self.page_asks(a, back),
            Heard::Watched(on) => {
                (self.page.watched, self.page.bare, self.page.waves, self.page.pc) = (on, on, self.page.waves && on, self.page.pc && on);
                // What is only known for the page is not needed without it.
                self.page.cover.1 = None;
                self.watch_mixer();
                self.dirty |= topic::MEDIA | topic::LYRICS | topic::SOUND | topic::LAMPS;
            }
            Heard::Paired(phone) => {
                let Some(mut k) = self.page.kept.take() else { return };
                k.phone = Some(phone);
                let kept = self.keep_phone(&k);
                self.page.kept = Some(k);
                self.end_code();
                match kept {
                    Ok(()) => self.say("Telefon eşleştirildi", "Kumanda artık çalışır"),
                    Err(e) => self.say(e, "Smooth yeniden açılınca telefonu bir daha eşleştirmen gerekir"),
                }
                self.show_remote();
            }
            Heard::Shut => {
                if self.st.remote.code.is_some() {
                    self.say("Kod kapandı", "Çok fazla yanlış kod yazıldı. Gerekirse yeni kod al");
                }
                self.end_code();
            }
            Heard::Closed => {
                self.close_remote();
                (self.page.stuck, self.st.remote.said) = (true, "Sayfa kapandı. Kapatıp yeniden aç");
            }
        }
    }
    pub fn clip_found(&mut self, id: String, url: Option<String>) {
        if self.page.clip.0 == id {
            self.page.clip.1 = url;
            self.dirty |= topic::MEDIA;
        }
    }
    pub fn lists_came(&mut self, all: Option<Vec<(String, String)>>) {
        // Those of its sidebar are more, and have their pictures.
        if let Some(all) = all.as_ref().filter(|_| !self.page.sidebar) {
            self.told_of(all.iter().map(|(id, title)| List { id: id.clone(), title: title.clone(), ..Default::default() }).collect());
        }
        if let Some(back) = self.page.lists.take() {
            let _ = back.send(match all {
                Some(lists) => Said { lists, ..Said::new(true, "") },
                None => Said::new(false, "Aeri listeleri alamadı"),
            });
        }
    }
    pub fn sidebar_came(&mut self, all: Vec<List>) {
        self.page.sidebar = !all.is_empty();
        if self.page.sidebar {
            self.told_of(all);
        }
    }
    fn told_of(&mut self, all: Vec<List>) {
        if let Some(known) = &self.st.lists {
            let new = playlist::told(known, all);
            self.mine_are(new);
            self.ask_lists();
        }
    }
    /// Somebody looks at the playlists, on the phone or here.
    pub fn look_lists(&mut self) {
        if self.st.lists.is_none() {
            self.st.lists = Some(std::fs::read(file(LISTS)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
            self.dirty |= topic::MEDIA | topic::VIEW;
        }
        self.ask_lists();
        if self.st.cfg.home.aeri {
            jobs::sidebar(&self.link);
            jobs::again(&self.link);
        }
        if self.st.aeri_says().is_some() {
            self.tell_aeri(aeri::lists());
        }
    }
    /// These are the playlists now.
    fn mine_are(&mut self, new: Vec<List>) {
        if self.st.lists.as_ref() == Some(&new) {
            return;
        }
        if let Ok(b) = serde_json::to_vec(&new) {
            let _ = smooth_core::store::write_atomic(&file(LISTS), &b);
        }
        self.st.lists = Some(new);
        self.dirty |= topic::MEDIA | topic::VIEW;
    }
    /// Their names and pictures may have changed, so each is asked about once as long as we run.
    fn ask_lists(&mut self) {
        let asked = &mut self.page.asked;
        let new: Vec<_> = self.st.lists.iter().flatten().map(|l| l.id.clone()).filter(|id| asked.insert(id.clone())).collect();
        if !new.is_empty() {
            jobs::playlists(&self.link, new);
        }
    }
    pub fn list_found(&mut self, id: String, found: Option<List>) {
        let waits = self.page.keeping.take_if(|k| k.0 == id);
        let mut all = self.st.lists.clone().unwrap_or_default();
        let known = all.iter().position(|l| l.id == id);
        let ok = found.is_some() && (known.is_some() || all.len() < playlist::MOST);
        match (known, found) {
            (Some(i), Some(f)) => all[i] = playlist::learnt(&all[i], f),
            (None, Some(f)) if waits.is_some() && ok => all.push(List { own: true, ..f }),
            // Without an answer what was known stays: the line may only be down.
            _ => {}
        }
        self.mine_are(all);
        if let Some((_, back)) = waits {
            let _ = back.send(if ok { Said::new(true, "Liste eklendi") } else { Said::new(false, "Liste gizli ya da bulunamadı. Gizliliğini Liste dışı yap") });
        }
    }
    /// Aeri begins it as if its link had been opened with it. No shell and no browser is in between.
    pub fn start_list(&mut self, id: &str) -> Said {
        let Some(to) = self.st.lists.iter().flatten().find(|l| l.id == id).map(playlist::link) else { return Said::new(false, "Bu liste artık yok") };
        let plays = to.is_some();
        let Some(to) = to.or_else(|| playlist::page(id)) else { return Said::new(false, "Bu liste açılamaz") };
        if !self.st.cfg.home.aeri {
            return Said::new(false, "Aeri ayarlardan kapalı");
        }
        let Some(program) = os::aeri::program() else { return Said::new(false, "Bilgisayarda Aeri bulunamadı") };
        os::util::thread("list", move || _ = os::util::run(&program, &to, false));
        if let Some(p) = self.st.players.iter().find(|p| song::player(&p.app) == song::AERI) {
            let _ = self.to.media.send(media::Cmd::Show(p.key));
        }
        Said::new(true, if plays { "Liste açılıyor" } else { "Bilgisayarda açıldı, çalmayı oradan başlat" })
    }
    pub fn look_for(&mut self, words: String, phone: bool) {
        match self.page.known.iter().find(|k| k.0 == words).map(|k| k.1.clone()) {
            Some(all) => self.songs_found(words, phone, Some(all)),
            None => jobs::songs(&self.link, words, phone),
        }
    }
    pub fn songs_found(&mut self, words: String, phone: bool, found: Option<Vec<aeri::Next>>) {
        if let Some(all) = found.as_ref().filter(|_| self.page.known.iter().all(|k| k.0 != words)) {
            self.page.known.truncate(19);
            self.page.known.insert(0, (words.clone(), all.clone()));
        }
        if !phone {
            // Something else may have been asked meanwhile.
            if self.st.seeking.take_if(|w| *w == words).is_some() {
                self.st.hits = Some((words, found.map_or(Hits::Failed, Hits::Songs)));
                self.dirty |= topic::VIEW;
            }
            return;
        }
        let Some((_, back)) = self.page.finding.take_if(|f| f.0 == words) else { return };
        let said = match (found, &self.page.line) {
            (Some(all), Some(l)) => {
                let songs = rules::songs(l.board(), all.iter());
                all.iter().filter(|n| !n.cover.is_empty()).for_each(|n| _ = self.st.icon(&format!("{}{}", crate::icons::SONG, n.cover)));
                Said { songs, ..Said::new(true, "") }
            }
            _ => Said::new(false, "Arama yapılamadı, birazdan yeniden dene"),
        };
        let _ = back.send(said);
    }
    /// The panel looks for songs, or shows what it did before. It needs the keyboard for that, which it does not have while it is
    /// pinned: so it opens in its place, and is pinned again once it closes.
    pub fn find_songs(&mut self, on: bool) {
        self.st.finding = on;
        if on && self.st.cfg.home.aeri {
            jobs::again(&self.link);
        }
        if on && self.panel() != Some(&What::Music) {
            if let Some(p) = self.shown.pinned.take() {
                let (monitor, from) = (p.monitor, p.from);
                self.repin = Some((p, self.st.away.take()));
                self.st.pinned = false;
                self.open(What::Music, Some(monitor), Some(from));
            }
        }
        self.set_field(on.then_some(Field::Find));
        self.dirty |= topic::VIEW;
    }
    pub fn list_has(&mut self, how: aeri::Added) {
        if let Some(back) = self.page.adding.take() {
            let _ = back.send(match how {
                aeri::Added::Yes => Said::new(true, "Listeye eklendi"),
                aeri::Added::Already => Said::new(true, "Bu listede zaten var"),
                aeri::Added::No => Said::new(false, "Listeye eklenemedi"),
            });
        }
    }

    /// Is it to hear how loud the music is? Only while its bars can be seen.
    pub fn page_dances(&self) -> bool {
        self.page.watched && self.page.waves && self.page_track().is_some()
    }
    /// The bars of the page. Half as often as here: the phone draws what is in between.
    pub fn show_bars(&mut self) {
        let flat = self.st.levels.iter().all(|l| *l == 0.0);
        if !self.page.waves {
            return;
        }
        // A beat that falls between two of them must not be lost.
        for (h, l) in self.page.highest.iter_mut().zip(self.st.levels) {
            *h = h.max(l);
        }
        if !flat && self.page.danced.is_some_and(|t| t.elapsed() < Duration::from_millis(55)) {
            return;
        }
        let highest = std::mem::take(&mut self.page.highest);
        self.page.danced = Some(Instant::now());
        if let Some(l) = &self.page.line {
            l.board().put(Part::Wave, rules::bars(if flat { &self.st.levels } else { &highest }));
        }
    }
    /// Which of the players the page is about: a browser only if that is wished.
    fn page_player(&self) -> Option<&media::Player> {
        let all: Vec<_> = self.st.players.iter().map(|p| (p.app.as_str(), p.playing)).collect();
        door::meant(self.st.track.as_ref().map(|t| t.app.as_str()), &all, self.st.cfg.remote.browsers).map(|i| &self.st.players[i])
    }
    /// The same, as long as it is the one on show: then more is known of it.
    fn page_track(&self) -> Option<&media::Track> {
        let p = self.page_player()?;
        self.st.track.as_ref().filter(|t| t.app == p.app)
    }
    /// Are the lights to be seen there? Not while the computer is locked, as then nothing can be.
    pub fn page_lights(&self) -> bool {
        self.page.watched && self.page.pc && self.st.cfg.remote.lights && os::door::unlocked()
    }
    /// What the phone may do with the computer itself, and how things are.
    fn page_pc(&self) -> rules::Pc {
        let smooth_core::config::RemoteCfg { lights, sleep, off, .. } = self.st.cfg.remote;
        let lamps = lights.then(|| self.st.phone_lamps());
        let why = if lamps.as_ref().is_some_and(|l| l.is_empty()) { self.st.no_lamps() } else { "" };
        rules::Pc { lights: lamps, why, sleep, off, ..Default::default() }.plans(self.st.off.as_ref())
    }
    /// Each has its own switch in the settings, and is looked at here: the page is not to be trusted with that.
    fn pc_asks(&mut self, a: Ask) -> Said {
        const NOT: &str = "Bilgisayarda ayarlardan kapalı";
        let cfg = self.st.cfg.remote.clone();
        let may = self.page_pc();
        let sleeps = matches!(a, Ask::Doze(_));
        match a {
            Ask::Pc(on) => {
                self.page.pc = on;
                self.dirty |= topic::LAMPS;
            }
            Ask::Light(..) if !cfg.lights => return Said::new(false, NOT),
            Ask::Light(id, on) => {
                // Only a card that is on show there, so what is hidden here cannot be switched.
                if !may.lights.iter().flatten().any(|l| l.id == id) {
                    return Said::new(false, "Bu ışık şu an bulunamıyor");
                }
                self.light(hue::Target::Group(id), hue::Change::On(on));
            }
            Ask::Doze(m) | Ask::Off(m) if (if sleeps { cfg.sleep } else { cfg.off }) => {
                let p = shutdown::Plan::new(os::util::now(), m as i64 * 60, sleeps);
                self.plan_off(Some(p));
                // Whoever sits here did not ask for it.
                self.warn_off(&p.warning(m as i64));
            }
            Ask::Stay if may.at != 0 => self.plan_off(None),
            Ask::Stay if self.st.off.is_none() => {}
            _ => return Said::new(false, NOT),
        }
        Said::new(true, "")
    }
    /// Put up what has changed. Nothing is done here while nobody looks.
    pub fn show_page(&mut self, dirty: u32) {
        if !self.page.watched {
            return;
        }
        if let Some(l) = self.page.line.as_ref().filter(|_| self.page.bare || dirty & (topic::LAMPS | topic::TIMER | topic::VIEW) != 0) {
            l.board().put(Part::Pc, serde_json::to_string(&self.page_pc()).unwrap_or_default());
        }
        if !self.page.bare && dirty & (topic::MEDIA | topic::LYRICS | topic::SOUND | topic::PILL | topic::VIEW) == 0 {
            return;
        }
        let bare = std::mem::take(&mut self.page.bare);
        self.show_cover();
        let now = Now { outputs: self.page_outputs(), ..self.page_now() };
        let Some(l) = &self.page.line else { return };
        let b = l.board();
        b.put(Part::Now, serde_json::to_string(&now).unwrap_or_default());
        let says = self.st.aeri_says().filter(|_| now.aeri);
        let next = says.map(|a| a.next.as_slice()).unwrap_or_default();
        b.put(Part::Queue, rules::songs(b, next.iter()).to_string());
        // Those that nobody has yet are fetched as for the panel.
        next.iter().filter(|n| !n.cover.is_empty()).for_each(|n| _ = self.st.icon(&format!("{}{}", crate::icons::SONG, n.cover)));
        let recent: Vec<_> = if now.recent { self.st.heard.again(says.and_then(|a| a.id.as_deref())) } else { vec![] };
        b.put(Part::Recent, rules::songs(b, recent.iter().copied()).to_string());
        let mine = self.st.lists.as_deref().unwrap_or_default();
        b.put(Part::Lists, playlist::rows(mine, b.small(mine.iter().map(|l| l.cover.clone()))));
        mine.iter().filter(|l| !l.cover.is_empty()).for_each(|l| _ = self.st.icon(&format!("{}{}", crate::icons::SONG, l.cover)));
        let again = if self.st.cfg.remote.again { self.st.again.as_slice() } else { &[] };
        b.put(Part::Again, rules::again(b, again));
        again.iter().flat_map(|s| &s.songs).filter(|n| !n.cover.is_empty()).for_each(|n| _ = self.st.icon(&format!("{}{}", crate::icons::SONG, n.cover)));
        if bare || dirty & topic::LYRICS != 0 {
            let words = match &self.st.words.search {
                Search::Found(l) if self.page_track().is_some() => rules::words(l, self.st.words.late),
                _ => "null".into(),
            };
            b.put(Part::Words, words);
        }
    }
    /// Stop all that plays and is ours to stop. A phone need not be there any more, and the computer may be locked.
    pub fn good_night(&mut self) {
        self.page.until = 0;
        self.dirty |= topic::MEDIA;
        let browsers = self.st.cfg.remote.browsers;
        for p in self.st.players.iter().filter(|p| browsers || !song::browser(&p.app)) {
            let _ = self.to.media.send(media::Cmd::Preview(p.key, media::Button::Pause));
        }
    }
    fn show_cover(&mut self) {
        let new = self.page_track().and_then(|t| t.cover.clone());
        let same = match (&new, &self.page.cover.1) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, _) => {
                self.page.cover.0 = 0;
                true
            }
            _ => false,
        };
        if !same {
            let n = new.as_ref().and_then(|p| image::jpeg(p).ok()).zip(self.page.line.as_ref()).map_or(0, |(b, l)| l.board().picture(b));
            self.page.cover.0 = n;
        }
        self.page.cover.1 = new;
        // Aeri may have found a picture that moves; it only has to be looked up once for a song.
        let id = self.st.aeri_says().filter(|a| self.page_track().is_some_and(|t| a.is(&t.title, &t.artist))).and_then(|a| a.id.clone()).unwrap_or_default();
        if self.page.clip.0 != id {
            self.page.clip = (id.clone(), None);
            if !id.is_empty() {
                jobs::clip(&self.link, id);
            }
        }
    }
    fn page_now(&mut self) -> Now {
        let shown = self.page_player().map(|p| p.key);
        let mut seen = std::collections::HashSet::new();
        let smooth_core::config::RemoteCfg { recent, browsers, .. } = self.st.cfg.remote;
        // Its file is called otherwise.
        let name = |app: &str| if song::player(app) == song::AERI { "Aeri".to_string() } else { self.st.app_name(app) };
        let fine = |p: &&media::Player| browsers || !song::browser(&p.app);
        let players = self.st.players.iter().filter(fine).filter(|p| Some(p.key) == shown || seen.insert(p.app.clone())).map(|p| (p.key.to_string(), name(&p.app), Some(p.key) == shown)).collect();
        let Some(p) = self.page_player() else { return Now { recent, browsers, until: self.page.until, minutes: self.page.minutes, ..Default::default() } };
        let web = song::browser(&p.app);
        let Some(t) = self.page_track().cloned() else {
            // Something else is on show, and stays there until the phone asks for something.
            return Now {
                players,
                title: name(&p.app),
                artist: if p.playing { "Çalıyor" } else { "Duruyor" }.into(),
                playing: p.playing,
                recent,
                browsers,
                web,
                until: self.page.until,
                minutes: self.page.minutes,
                ..Default::default()
            };
        };
        let at = match self.page.clock {
            Some((a, ms)) if a == t.at => ms,
            _ => {
                let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
                ms - t.at.elapsed().as_millis() as i64
            }
        };
        self.page.clock = Some((t.at, at));
        let says = self.st.aeri_says().filter(|a| a.is(&t.title, &t.artist));
        let session = self.st.player_session();
        let volume = self.st.aeri_volume().or(session.map(|s| s.volume));
        let (shuffle, repeat) = self.st.order();
        Now {
            players,
            playing: t.playing,
            position: t.position,
            at,
            duration: t.duration,
            seek: t.can_seek,
            until: self.page.until,
            minutes: self.page.minutes,
            volume: volume.map(|v| (v.clamp(0.0, 1.0) * 100.0).round() as u8),
            muted: self.st.hushed || session.is_some_and(|s| s.muted),
            liked: self.st.aeri_likes(),
            shuffle,
            repeat: repeat.map(|r| r as u8),
            cover: self.page.cover.0,
            clip: self.page.clip.1.clone(),
            colours: self.st.cover.as_ref().filter(|_| self.page.cover.0 != 0).map(|c| c.2.iter().map(|c| c.hex()).collect()).unwrap_or_default(),
            aeri: self.st.aeri_says().is_some(),
            url: door::elsewhere(&t.app, says.and_then(|a| a.id.as_deref()), &t.title, &t.artist),
            recent,
            browsers,
            web,
            title: t.title,
            artist: t.artist,
            ..Default::default()
        }
    }
    /// Only where the settings say so, and without those that are passed over.
    fn page_outputs(&self) -> Vec<(String, &'static str, bool)> {
        let s = &self.st;
        let kind = |d: &os::audio::Device| {
            if d.headphones {
                "h"
            } else if d.screen {
                "s"
            } else {
                ""
            }
        };
        s.outlets().filter(|_| s.cfg.remote.outputs).map(|d| (smooth_core::outputs::name(&d.name).to_string(), kind(d), d.id == s.sound.device)).collect()
    }

    fn page_asks(&mut self, a: Ask, back: Sender<Said>) {
        use door::Do;
        let said = match a {
            Ask::Toggle => self.page_does(Do::Toggle),
            Ask::Play(on) => self.page_does(if on { Do::Play } else { Do::Pause }),
            Ask::Next => self.page_does(Do::Next),
            Ask::Previous => self.page_does(Do::Previous),
            Ask::Volume(v) => self.page_does(Do::Volume(v)),
            Ask::Mute(on) if self.st.hushed == on && self.page_track().is_some() => Said::new(true, ""),
            Ask::Mute(_) => self.page_does(Do::Mute),
            Ask::Again(id) => self.page_does(Do::Song(door::Song::YouTube(id))),
            Ask::Player(key) => match self.st.players.iter().find(|p| p.key == key && (self.st.cfg.remote.browsers || !song::browser(&p.app))) {
                Some(p) => {
                    let _ = self.to.media.send(media::Cmd::Show(p.key));
                    Said::new(true, "")
                }
                None => Said::new(false, "Bu program artık açık değil"),
            },
            Ask::Mine => {
                self.look_lists();
                Said::new(true, "")
            }
            Ask::Keep(id) if id.is_empty() => Said::new(false, "Bu bir YouTube Music liste bağlantısı değil"),
            Ask::Keep(id) if self.st.lists.iter().flatten().any(|l| l.id == id) => Said::new(true, "Bu liste zaten var"),
            Ask::Keep(id) => {
                self.page.asked.insert(id.clone());
                self.page.keeping = Some((id.clone(), back));
                return jobs::playlists(&self.link, vec![id]);
            }
            Ask::Drop(id) => {
                let left = self.st.lists.iter().flatten().filter(|l| !(l.own && l.id == id)).cloned().collect();
                self.mine_are(left);
                Said::new(true, "")
            }
            Ask::Find(_) if !self.st.cfg.home.aeri => Said::new(false, "Aeri ayarlardan kapalı"),
            Ask::Find(words) => {
                // One at a time: whoever asked before looks for something else now.
                if let Some((_, old)) = self.page.finding.replace((words.clone(), back)) {
                    let _ = old.send(Said::new(false, ""));
                }
                return self.look_for(words, true);
            }
            Ask::Start(id) => self.start_list(&id),
            Ask::Wave(on) => {
                self.page.waves = on;
                self.dirty |= topic::MEDIA;
                Said::new(true, "")
            }
            Ask::Sleep(minutes) => {
                let ms = minutes as u64 * 60_000;
                self.cancel(Tick::Sleep);
                (self.page.until, self.page.minutes) = (0, minutes);
                if ms > 0 {
                    self.after(Tick::Sleep, ms);
                    self.page.until = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) + ms as i64;
                }
                self.dirty |= topic::MEDIA;
                Said::new(true, "")
            }
            // The list may have changed since the page was told, and then nothing is switched.
            Ask::Output(i, name) => match self.page_outputs().get(i).filter(|o| o.0 == name).and_then(|_| self.st.outlets().nth(i).map(|d| d.id.clone())) {
                Some(id) => {
                    self.put_out(id);
                    Said::new(true, "")
                }
                None => Said::new(false, "Bu ses çıkışı artık yok"),
            },
            a @ (Ask::Pc(_) | Ask::Light(..) | Ask::Doze(_) | Ask::Off(_) | Ask::Stay) => self.pc_asks(a),
            Ask::Browsers(on) => {
                self.set(|c| c.remote.browsers = on);
                self.dirty |= topic::MEDIA | topic::VIEW;
                Said::new(true, "")
            }
            Ask::Seek(s) => {
                let ours = self.page_track().is_some();
                match self.st.track.as_mut().filter(|t| ours && t.can_seek) {
                    Some(t) => {
                        (t.position, t.at) = (s.min(t.duration), Instant::now());
                        let _ = self.to.media.send(media::Cmd::Seek(t.position));
                        self.dirty |= topic::MEDIA | topic::LYRICS | topic::PILL;
                        Said::new(true, "")
                    }
                    None => Said::new(false, "Bu şarkı sarılamıyor"),
                }
            }
            // The other players turn their order through Windows.
            Ask::Shuffle | Ask::Repeat if self.st.aeri_says().is_none() => {
                let (shuffle, repeat) = self.st.order();
                let cmd = match a {
                    Ask::Shuffle => shuffle.map(|on| media::Cmd::Shuffle(!on)),
                    _ => repeat.map(|r| media::Cmd::Repeat(r.turned())),
                };
                match cmd.filter(|_| self.page_track().is_some()) {
                    Some(c) => {
                        let _ = self.to.media.send(c);
                        Said::new(true, "")
                    }
                    None => Said::new(false, "Bu programda çalışmıyor"),
                }
            }
            a => return self.aeri_does(a, back),
        };
        let _ = back.send(said);
    }
    fn page_does(&mut self, d: door::Do) -> Said {
        let a = self.phone_asks(&d, self.st.cfg.remote.browsers);
        Said::new(a.ok, &a.say)
    }
    /// What only Aeri can do, and only while it is the one on show.
    fn aeri_does(&mut self, a: Ask, back: Sender<Said>) {
        let gone = |back: Sender<Said>, why: &str| _ = back.send(Said::new(false, why));
        let Some(s) = self.st.aeri_says() else { return gone(back, "Bunun için Aeri açık olmalı") };
        const MOVED: &str = "Sıra değişti, yeniden dene";
        let what = match a {
            Ask::Like(on) => aeri::like(on),
            Ask::Dislike => aeri::dislike(),
            Ask::Shuffle => aeri::shuffle(),
            Ask::Repeat => aeri::repeat(s.repeat.unwrap_or(aeri::Repeat::Off).turned()),
            Ask::Jump(i, id) if s.row(i, &id).is_some() => aeri::jump(i, &id),
            Ask::Remove(i, id) if s.row(i, &id).is_some() => aeri::remove(i, &id),
            Ask::Move(i, id, to) => match s.row(i, &id).filter(|_| to < s.next.len()) {
                Some(from) => {
                    self.move_song(from, to);
                    let _ = back.send(Said::new(true, ""));
                    return;
                }
                None => return gone(back, MOVED),
            },
            Ask::Enqueue(id, end) => return self.add_song(id, end, Some(back)),
            // They wait for what Aeri says to it. An older one says nothing, and then they give up.
            Ask::Lists => {
                self.page.lists = Some(back);
                return self.tell_aeri(aeri::lists());
            }
            Ask::AddTo(list) => match &s.id {
                Some(id) => {
                    let what = aeri::add_to(&list, id);
                    self.page.adding = Some(back);
                    return self.tell_aeri(what);
                }
                None => return gone(back, "Çalan şarkı yok"),
            },
            _ => return gone(back, MOVED),
        };
        self.tell_aeri(what);
        let _ = back.send(Said::new(true, ""));
    }
}
