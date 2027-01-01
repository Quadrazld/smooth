//! The lists the computers of a home have in common: when the way to the others is open, and what comes of what they say.
use crate::app::{file, App, Tick};
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::share::{self as rules, Kept, Kind, Pack, Thing};
use smooth_core::store;
use smooth_platform::share::{self as way, Heard, Line, Mine};
use smooth_platform::{self as os, util};
use std::sync::Arc;

const FILE: &str = "share.sealed";

/// What is needed for it while it is on.
#[derive(Default)]
pub struct Common {
    line: Option<Line>,
    number: u32,
    loaded: bool,
    /// How often it could not be opened.
    failed: u32,
    /// How often the others were called since something changed.
    called: u32,
}
/// In milliseconds, as two things are often written in one second.
fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
fn new_id() -> String {
    smooth_core::diary::hex(&way::chance::<16>().unwrap_or_default())
}

impl App {
    /// The way is open as long as the settings say so. The lists themselves are also there without it.
    pub fn follow_share(&mut self) {
        let on = self.st.cfg.share.on;
        if !self.common.loaded && (on || self.st.shows(Island::Lists)) {
            self.common.loaded = true;
            self.st.share.kept = store::load_with(&file(FILE), os::vault::unseal);
            self.st.share.kept.sound(new_id);
            self.st.share.kept.book.tidy(now());
            self.dirty |= topic::LISTS;
        }
        if !on {
            if self.common.line.take().is_some() || self.common.failed > 0 {
                self.common.failed = 0;
                (self.st.share.code, self.st.share.joining, self.st.share.said) = (None, false, "");
                [Tick::Share, Tick::ShareSay, Tick::ShareCode].into_iter().for_each(|t| self.cancel(t));
                self.dirty |= topic::VIEW;
            }
        } else if self.common.line.is_none() && self.common.failed == 0 {
            self.open_share();
        }
    }
    fn open_share(&mut self) {
        let Some(at) = way::place() else {
            // Windows tells when there is a network.
            (self.common.failed, self.st.share.said) = (1, "Ev ağı bulunamadı");
            self.dirty |= topic::VIEW;
            return;
        };
        self.common.number = self.common.number.wrapping_add(1);
        let (n, link) = (self.common.number, std::sync::Mutex::new(self.link.clone()));
        let post = Arc::new(move |h| link.lock().unwrap().send(Msg::Share(n, h)));
        self.common.line = Line::open(at, self.share_mine(), post);
        if self.common.line.is_some() {
            (self.common.failed, self.st.share.said) = (0, "");
            self.share_calls();
            self.share_news();
        } else {
            self.common.failed += 1;
            self.st.share.said = "Ağa açılamadı, başka bir program aynı kapıyı kullanıyor olabilir";
            // The one before may not be quite gone.
            self.later(Tick::Share, if self.common.failed < 3 { 3000 } else { 10 * 60_000 });
        }
        self.dirty |= topic::VIEW;
    }
    /// This computer may have another address now.
    pub fn move_share(&mut self) {
        let here = way::place().map(|p| (p.own, p.port));
        if self.st.cfg.share.on && here.is_some() && here != self.common.line.as_ref().map(|l| (l.at().own, l.at().port)) {
            (self.common.line, self.common.failed, self.st.share.code, self.st.share.joining) = (None, 0, None, false);
        }
    }
    fn share_name(&self) -> String {
        [&self.st.cfg.share.name, &self.st.user].into_iter().find_map(|n| rules::line(n, rules::NAME)).unwrap_or_else(|| "Biri".into())
    }
    fn share_mine(&self) -> Mine {
        let k = &self.st.share.kept;
        let pack = Pack { id: k.id.clone(), name: self.share_name(), things: k.book.things.clone(), key: None };
        Mine { key: k.key, pack: Some(Arc::new(pack)), digest: k.book.digest(os::door::sha256) }
    }
    pub fn share_told(&mut self) {
        if let Some(l) = &self.common.line {
            l.mine(self.share_mine());
        }
    }
    /// All hear of it now, and twice more, as calls get lost. After that now and then.
    pub fn share_calls(&mut self) {
        self.common.called = 0;
        self.later(Tick::Share, 0);
    }
    pub fn share_tick(&mut self) {
        let Some(l) = &self.common.line else {
            if self.st.cfg.share.on && self.common.failed > 0 {
                self.open_share();
            }
            return;
        };
        if self.st.share.kept.key.is_none() {
            return;
        }
        l.call();
        self.common.called += 1;
        self.later(
            Tick::Share,
            match self.common.called {
                1 => 700,
                2 => 4000,
                _ => rules::EVERY as u64,
            },
        );
    }
    /// Something was changed here: it is kept, and the others hear of it.
    fn share_changed(&mut self) {
        self.share_kept();
        self.share_told();
        self.share_calls();
    }
    fn share_kept(&mut self) {
        self.unsaved.share = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS | topic::VIEW;
    }
    pub fn write_share(&self) -> bool {
        store::save_with(&file(FILE), &self.st.share.kept, os::vault::seal).is_ok()
    }
    /// It stays here until it is confirmed.
    pub fn share_draft(&mut self) {
        let Some(t) = rules::line(self.st.draft(Field::Share), rules::LONGEST) else { return };
        let face = self.st.share.face;
        if self.st.share.kept.drafts.len() >= rules::MOST {
            return self.say("Liste dolu", "Önce yazdıklarını onayla");
        }
        self.st.share.kept.drafts.push((face, t));
        self.st.drafts.insert(Field::Share, TextBox::default());
        self.dirty |= topic::EDIT;
        self.share_kept();
    }
    /// All that was written for this list goes to everybody at once.
    pub fn share_send(&mut self) {
        self.share_draft();
        let (by, face, at) = (self.share_name(), self.st.share.face, now());
        let k = &mut self.st.share.kept;
        let (ready, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut k.drafts).into_iter().partition(|d| d.0 == face);
        k.drafts = rest;
        let mut full = false;
        // The first one written stands first.
        let n = ready.len() as i64;
        for (i, (kind, t)) in ready.into_iter().enumerate() {
            if k.book.add(new_id(), kind, &t, &by, &k.id, at + n - i as i64).is_none() {
                full = true;
                k.drafts.push((kind, t));
            }
        }
        if n > 0 {
            self.share_changed();
        }
        if full {
            self.say("Liste dolu", "Yenisi için eskilerden bir kısmını sil");
        }
    }
    pub fn share_undraft(&mut self, i: usize) {
        if i < self.st.share.kept.drafts.len() {
            self.st.share.kept.drafts.remove(i);
            self.share_kept();
        }
    }
    pub fn share_change(&mut self, id: &str, f: impl FnOnce(&mut Thing)) {
        let k = &mut self.st.share.kept;
        if k.book.change(id, &k.id, now(), f) {
            self.share_changed();
        }
    }
    /// What is done leaves this list.
    pub fn share_clear(&mut self) {
        let k = &mut self.st.share.kept;
        let done: Vec<String> = k.book.of(self.st.share.face).iter().filter(|t| t.done).map(|t| t.id.clone()).collect();
        done.iter().for_each(|id| _ = k.book.change(id, &k.id, now(), |t| t.gone = true));
        if !done.is_empty() {
            self.share_changed();
        }
    }
    /// A code for another computer. The first one also makes the key that all of them will share.
    pub fn share_pair(&mut self, on: bool) {
        if on && self.st.share.kept.key.is_none() {
            self.st.share.kept.key = way::chance();
            self.share_kept();
            self.share_told();
        }
        let has_key = self.st.share.kept.key.is_some();
        self.st.share.code = self.common.line.as_ref().and_then(|l| l.show(on && has_key));
        self.st.share.said = "";
        self.cancel(Tick::ShareCode);
        if self.st.share.code.is_some() {
            self.after(Tick::ShareCode, rules::FRESH * 60_000);
        }
        self.dirty |= topic::VIEW;
    }
    pub fn share_join(&mut self) {
        if self.st.share.joining {
            return;
        }
        let code = rules::read_code(self.st.draft(Field::ShareCode));
        self.st.share.said = match (&self.common.line, code) {
            (Some(l), Some(c)) => {
                l.join(c);
                self.st.share.joining = true;
                ""
            }
            (None, _) => "Ağa bağlı değil",
            (_, None) => "Kod 6 rakamdan oluşur",
        };
        self.dirty |= topic::VIEW;
    }
    /// The lists stay, but nobody hears of them any more.
    pub fn share_leave(&mut self) {
        let k = &mut self.st.share.kept;
        (k.key, k.mates) = (None, vec![]);
        self.share_pair(false);
        self.share_kept();
        self.share_told();
    }
    pub fn share_said(&mut self, n: u32, h: Heard) {
        if self.common.line.is_none() || n != self.common.number {
            return;
        }
        self.dirty |= topic::VIEW;
        match h {
            Heard::Mate(id, name) => self.st.share.kept.met(&id, &name, now()),
            Heard::Book(p) => {
                let quiet = !self.st.cfg.share.news;
                self.share_learns(p, quiet);
            }
            // What was there before is no news.
            Heard::Let(p) => {
                self.cancel(Tick::ShareCode);
                (self.st.share.code, self.st.share.said) = (None, "");
                self.say("Bilgisayar eşleşti", &format!("{} artık aynı listeleri görüyor", p.name));
                self.share_learns(p, true);
            }
            Heard::In(p) => {
                (self.st.share.joining, self.st.share.said) = (false, "");
                self.st.drafts.insert(Field::ShareCode, TextBox::default());
                self.dirty |= topic::EDIT;
                self.st.share.kept.key = p.key;
                self.say("Bilgisayar eşleşti", &format!("{} ile aynı listeleri görüyorsun", p.name));
                self.share_learns(p, true);
                self.share_changed();
            }
            Heard::NotIn(why) => (self.st.share.joining, self.st.share.said) = (false, why),
            Heard::Code(c) => {
                self.st.share.said = if c.is_some() { "Öbür bilgisayarda yanlış yazıldı, bu yeni kod" } else { "Çok kez yanlış yazıldı. Yeniden dene" };
                self.st.share.code = c;
            }
            Heard::Closed => {
                (self.common.line, self.common.failed, self.st.share.said) = (None, 1, "Bağlantı kapandı");
                self.later(Tick::Share, 3000);
            }
        }
    }
    fn share_learns(&mut self, p: Pack, quiet: bool) {
        let k = &mut self.st.share.kept;
        k.met(&p.id, &p.name, now());
        let own = k.id.clone();
        let mut m = k.book.merge(p.things, now());
        // What was once written here and comes back is no news either.
        m.new.retain(|id| k.book.things.iter().any(|t| t.id == *id && t.from != own));
        if !m.changed {
            return;
        }
        if !quiet {
            k.herald.hears(m.new);
        }
        // Others may know of it only through us.
        self.share_changed();
        self.share_news();
    }
    /// Say what others have added, or find out when it may be said.
    pub fn share_news(&mut self) {
        let Some(wait) = self.st.share.kept.herald.wait(now()).filter(|_| self.st.cfg.share.on) else { return };
        if wait > 0 {
            return self.later(Tick::ShareSay, wait as u64 + 50);
        }
        // Nobody would see it, or it would take the place of something else.
        if self.game || self.st.toast.is_some() || util::idle_seconds() > 60 {
            return self.later(Tick::ShareSay, 30_000);
        }
        let k = &mut self.st.share.kept;
        let said = k.herald.tell(&k.book, now());
        self.share_kept();
        if let Some((title, body)) = said {
            self.say(&title, &body);
            if let Some(t) = &mut self.st.toast {
                t.to = To::Lists;
            }
        }
    }
}

/// What the views know of it.
#[derive(Clone, Debug, Default)]
pub struct Share {
    pub kept: Kept,
    /// The list that is open.
    pub face: Kind,
    /// The code that lets another computer in, while it is shown.
    pub code: Option<String>,
    pub joining: bool,
    /// What went wrong.
    pub said: &'static str,
}
