//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{floats, grows_from, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::discord::{Stream, Switch};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::lyrics;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::toast::Click;
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, vault, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

pub fn is_discord(exe: &str) -> bool {
    exe.rsplit('\\').next().is_some_and(|f| ["discord.exe", "discordptb.exe", "discordcanary.exe"].iter().any(|d| f.eq_ignore_ascii_case(d)))
}

/// So many things to do, and dates, can be written down.
const MOST_WRITTEN: usize = 1000;

impl App {
    pub fn show_desktop(&mut self) {
        self.make_way();
        if !taskbar::toggle_desktop() {
            self.say(tr("Show desktop"), tr("That did not work"));
        }
    }
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) | Act::Carry(..) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.make_way();
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(What::Music) if self.shown.pinned.as_ref().is_some_and(|p| p.monitor == at.monitor) => self.pin_music(),
            Act::PinMusic => self.pin_music(),
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (floats(&self.st, &w) || matches!(w, What::Widget(smooth_core::config::Island::Apps))).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close if at.slot == Slot::Pinned => self.pin_music(),
            Act::Close => self.close(true),

            Act::Player => {
                if !self.show_player() {
                    self.act(Act::Toggle(What::Home), at);
                }
            }
            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::Line(e) => {
                self.expect();
                self.make_way();
                let e = (*e).clone();
                util::thread("launch", move || {
                    smooth_platform::jumplist::run(&e);
                });
            }
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::Uninstall(id) => {
                self.expect();
                self.make_way();
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.make_way();
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_app(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_app(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.make_way();
                self.forward(h);
            }
            Act::ShowDesktop => self.show_desktop(),
            Act::CloseWindow(h) => {
                wins::close(h);
                if matches!(self.panel(), Some(What::Windows(_))) {
                    // It may ask whether to save first, so its picture stays until it is really gone.
                    self.after(Tick::Windows, 200);
                    return;
                }
                self.st.wins.retain(|x| x.hwnd != h);
                self.st.switch.retain(|x| *x != h);
                self.switch_all.retain(|x| *x != h);
                self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                self.dirty |= topic::ALL;
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => self.media(c),
            Act::Lyrics(n) => {
                let w = &mut self.st.words;
                match (&w.search, w.song.first()) {
                    (Search::Found(l), Some(song)) if l.timed => {
                        w.late = (w.late + n * lyrics::STEP).clamp(-lyrics::LATEST, lyrics::LATEST);
                        self.unsaved.late = Some((song.clone(), w.late));
                        self.after(Tick::Save, 400);
                    }
                    _ => {}
                }
                self.dirty |= topic::LYRICS | topic::PILL;
            }
            Act::Timer(s) => self.timer(Timer::new(s, false)),
            Act::Lap => {
                if let Some(t) = &mut self.st.timer {
                    t.lap();
                }
                self.dirty |= topic::TIMER;
            }
            Act::Work(w) => {
                self.set_field(None);
                self.st.work = w;
                self.dirty |= topic::TIMER;
            }
            // Only the keys come here; the pointer takes hold of it.
            Act::Drum(minutes) => self.turn_drum(minutes, 1),
            Act::Begin => {
                let secs = self.st.length().map_or(0, |l| l.secs());
                match self.st.work {
                    Work::Stopwatch => self.timer(Timer::up(Duration::ZERO)),
                    _ if secs == 0 => {}
                    Work::Focus | Work::Timer => self.timer(Timer::new(secs, self.st.work == Work::Focus)),
                    Work::Off | Work::Sleep => self.plan_off(Some(smooth_core::shutdown::Plan::new(util::now(), secs, self.st.work == Work::Sleep))),
                }
            }
            Act::OffNever => self.plan_off(None),
            Act::Focus => self.timer(Timer::new(self.st.cfg.home.focus_minutes * 60, true)),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    if t.paused.is_some() {
                        t.go_on();
                    } else {
                        t.paused = Some(t.left());
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                if self.panel() == Some(&What::Widget(smooth_core::config::Island::Timer)) {
                    self.close(true);
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Screen(n) => {
                self.st.screen_tab = n;
                self.dirty |= topic::VIEW;
            }
            Act::Numbers => {
                self.shown.numbers = true;
                self.dirty |= topic::VIEW;
                self.after(Tick::Numbers, 2500);
            }
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::Qr(id) => {
                self.st.qr = (self.st.qr != Some(id)).then_some(id);
                self.dirty |= topic::LISTS;
            }
            Act::Words(path) => {
                self.close(true);
                self.say("Resim okunuyor…", "");
                jobs::read_picture(&self.link, path);
            }
            Act::Eject(n) => {
                if let Some(d) = self.st.drives.iter().find(|d| d.number == n && !self.st.ejecting.contains(&n)).cloned() {
                    self.st.ejecting.push(n);
                    jobs::eject(&self.link, d);
                    self.dirty |= topic::POWER;
                }
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.next_toast();
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { click: Some(Click::Open(l)), .. }) => self.act(Act::Url(l), at),
                    Some(n) if n.click.is_some() && !n.aumid.is_empty() => self.hand_over(&n),
                    Some(n) if !n.aumid.is_empty() => _ = self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                self.to.notes(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toasts.clear();
                self.st.toast_past.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::PaymentsTry => self.try_payments(),
            Act::PaymentLater(name, day, to) => self.put_off_payment(name, day, to),
            Act::PaymentsSeen => {
                let day = self.saw_payments();
                self.dismiss(0);
                self.open(What::Home, Some(at.monitor), None);
                if let Some(d) = day {
                    self.st.day = d;
                    self.dirty |= topic::VIEW;
                }
            }
            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                // From the months it leads back to the days.
                if !std::mem::take(&mut self.st.months) {
                    self.st.month ^= true;
                }
                self.dirty |= topic::VIEW;
            }
            Act::Months => {
                self.st.months ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::InMonth(d) => {
                (self.st.day, self.st.month, self.st.months) = (d, true, false);
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::AskOpen => self.ask(String::new()),
            Act::ShareFace(k) => {
                self.st.share.face = k;
                self.dirty |= topic::VIEW;
            }
            Act::ShareSend => self.share_send(),
            Act::ShareUndraft(i) => self.share_undraft(i),
            Act::ShareDone(id) => self.share_change(&id, |t| t.done ^= true),
            Act::ShareGone(id) => self.share_change(&id, |t| t.gone = true),
            Act::ShareClear => self.share_clear(),
            Act::SharePair(on) => self.share_pair(on),
            Act::ShareLeave => self.share_leave(),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.put_out(id);
            }
            Act::Lit(m) => {
                self.st.lit = m;
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                let _ = self.to.audio.send(audio::Cmd::Watch(self.st.mixer || self.st.hushed || self.sees_music()));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::Light(t, on) => self.light(t, smooth_core::hue::Change::On(on)),
            Act::LightGroup(id) => {
                self.st.lamps.open = if self.st.lamps.open.as_ref() == Some(&id) { None } else { Some(id) };
                self.dirty |= topic::LAMPS;
            }
            Act::LightDial(id) => {
                self.set(|c| c.lights.dial = id);
                self.dirty |= topic::LAMPS;
            }
            Act::LightMerge(id) => {
                let m = self.st.cfg.lights.merged.iter().find(|m| m.id == id).cloned().unwrap_or_default();
                self.st.drafts.insert(Field::LightName, TextBox::new(&m.name));
                (self.st.lamps.merging, self.st.lamps.tints) = (Some((m.id, m.of)), None);
                self.set_field(Some(Field::LightName));
                self.dirty |= topic::LAMPS;
            }
            Act::LightPick(id) => {
                if let Some((_, of)) = &mut self.st.lamps.merging {
                    match of.iter().position(|x| *x == id) {
                        Some(n) => drop(of.remove(n)),
                        None => of.push(id),
                    }
                }
                self.dirty |= topic::LAMPS;
            }
            Act::LightMerged(keep) => {
                if keep && !self.st.lamps.merging.as_ref().is_some_and(|m| m.1.len() > 1) {
                    return;
                }
                self.set_field(None);
                let Some((id, of)) = self.st.lamps.merging.take() else { return };
                if keep {
                    let mut m = smooth_core::hue::Merged { id, name: self.st.draft(Field::LightName).into(), of, whole: vec![] };
                    m.whole = self.st.lamps.groups().filter(|g| m.swallows(g)).map(|g| g.id.clone()).collect();
                    self.set(|c| c.lights.merge(m));
                }
                self.dirty |= topic::LAMPS;
            }
            Act::LightSync => self.sync(),
            Act::LightSplit(id) => {
                self.set(|c| c.lights.split(&id));
                self.dirty |= topic::LAMPS;
            }
            Act::LightTints(t) => {
                let k = &mut self.st.lamps;
                k.tints = if k.tints.as_ref() == Some(&t) { None } else { Some(t) };
                self.dirty |= topic::LAMPS;
            }
            Act::LightTint(t, tint) => {
                let off = self.st.lamp_state(&t).is_some_and(|s| !s.0);
                self.light(t, smooth_core::hue::Change::Tint(tint, off));
            }
            Act::Diary(d) => self.diary(d),
            Act::HuePair => {
                self.commit_field();
                self.pair_hue();
            }
            Act::HueForget => self.forget_hue(),
            Act::DoorKey(show) => self.show_key(show),
            Act::DoorCopy => self.copy_key(),
            Act::DoorNew => self.new_key(),
            Act::PhonePair => self.pair_phone(),
            Act::PhoneCancel => self.end_code(),
            Act::PhoneForget => self.forget_phone(),
            Act::DiscordAsk => {
                self.commit_field();
                self.ask_discord();
            }
            Act::DiscordForget => self.forget_discord(),
            // What comes of it Discord says itself.
            Act::DiscordSwitch(s) => {
                // Discord asks what to share, in its own window.
                let room = self.st.voice.room.as_ref().filter(|r| s == Switch::Stream && r.stream != Stream::On);
                if let Some(link) = room.map(|r| r.link.as_ref().map(|l| l.address())) {
                    if let Some(w) = smooth_core::discord::window(&self.discord_windows(), &self.away, true) {
                        self.make_way();
                        self.forward(w);
                    } else if let Some(link) = link {
                        // Only in the notification area.
                        self.act(Act::Url(link), at);
                    }
                }
                self.switch_discord(s)
            }
            // Only the song the click was meant for; what comes of it Aeri says itself.
            Act::Like(on) => {
                if self.st.aeri_likes() == Some(!on) {
                    self.tell_aeri(smooth_core::aeri::like(on));
                }
            }
            Act::Verse(i) => {
                let at = self.st.words.timed().and_then(|l| l.begins(i, self.st.words.late));
                if let (Some(at), Some(t)) = (at, self.st.track.as_mut().filter(|t| t.can_seek)) {
                    (t.position, t.at) = (at.min(t.duration), Instant::now());
                    let _ = self.to.media.send(media::Cmd::Seek(t.position));
                    self.dirty |= topic::MEDIA | topic::LYRICS | topic::PILL;
                }
            }
            Act::Jump(index, id) => {
                let back = self.st.aeri_says().and_then(|a| a.own.as_ref()).is_some_and(|o| index < o.index);
                self.sides(if back { media::Cmd::Prev } else { media::Cmd::Next });
                self.tell_aeri(smooth_core::aeri::jump(index, &id));
                // Its name stays in the pill until it plays.
                if self.waiting(crate::app::Tick::Peek) {
                    self.after(crate::app::Tick::Peek, 3000);
                }
            }
            Act::Sooner(index, id) => {
                if let Some(n) = self.screens.iter().position(|s| s.m.id == at.monitor) {
                    let _ = self.screens[n].with(&self.st, self.motion, at.slot, |cx, s| s.page.queued(cx, &id));
                }
                if let Some(from) = self.st.aeri_says().and_then(|a| a.row(index, &id)) {
                    self.move_song(from, 0);
                }
            }
            Act::Again(next) => {
                if let Some(id) = self.st.aeri_says().and_then(|a| a.id.clone()) {
                    self.tell_aeri(smooth_core::aeri::enqueue(&id, next));
                }
            }
            Act::Shuffle if self.st.aeri_says().is_some() => self.tell_aeri(smooth_core::aeri::shuffle()),
            Act::Repeat(r) if self.st.aeri_says().is_some() => self.tell_aeri(smooth_core::aeri::repeat(r)),
            // What comes of it the player says itself.
            Act::Shuffle => {
                if let (Some(on), _) = self.st.order() {
                    let _ = self.to.media.send(media::Cmd::Shuffle(!on));
                }
            }
            Act::Repeat(r) => {
                let _ = self.to.media.send(media::Cmd::Repeat(r));
            }
            Act::Chime => audio::chime(self.st.cfg.alerts.sound_level),
            Act::Stretch if !crate::views::home::stretches(&self.st) => {}
            Act::Stretch => {
                use smooth_core::config::Home;
                let other = |h: f32| if h < (Home::WORDS_MIN + Home::WORDS_MAX) / 2.0 { Home::WORDS_MAX } else { Home::WORDS_MIN };
                if self.st.pinned {
                    self.st.pinned_high = other(self.st.pinned_high);
                } else {
                    self.set(|c| c.home.words = other(c.home.words));
                }
                self.dirty |= topic::VIEW;
            }
            Act::Queue(on) => {
                (self.st.queue, self.st.on_lists, self.st.finding) = (on, false, false);
                self.covers_again();
                self.dirty |= topic::VIEW;
            }
            Act::Lists => {
                (self.st.on_lists, self.st.finding) = (true, false);
                self.look_lists();
                self.covers_again();
                self.dirty |= topic::VIEW;
            }
            Act::Find(on) => self.find_songs(on),
            Act::PlaySong(id) => {
                let a = self.phone_asks(&smooth_core::door::Do::Song(smooth_core::door::Song::YouTube(id)), true);
                if !a.ok {
                    self.say("Şarkı açılamadı", &a.say);
                }
            }
            Act::Enqueue(id, end) => {
                if let Some(n) = self.screens.iter().position(|s| s.m.id == at.monitor) {
                    let _ = self.screens[n].with(&self.st, self.motion, at.slot, |cx, s| s.page.queued(cx, &id));
                }
                self.add_song(id, end, None);
            }
            // Aeri comes to the front with it, or stays away; there is nothing more to say here.
            Act::PlayList(id) => _ = self.start_list(&id),
            Act::MuteApp(exe, on) => {
                self.act_mute(exe, on);
            }
            Act::Unhush => {
                if let Some(app) = self.st.track.as_ref().map(|t| t.app.clone()) {
                    self.hush(app, false);
                }
            }
            Act::Mode(m) => {
                self.st.mode = Some(m);
                let _ = self.to.power.send(power::Pick::Mode(m));
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                self.st.plans.iter_mut().for_each(|p| p.active = p.id == id);
                let _ = self.to.power.send(power::Pick::Plan(id));
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::DiscordGo(address) => {
                if !self.put_away(|_, exe| is_discord(exe)) {
                    self.act(Act::Url(address), at);
                }
            }
            Act::Url(u) => {
                self.expect();
                self.make_way();
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    vault::lend(&u);
                    util::open(&u);
                });
            }
            Act::Part(page, part) => {
                self.fold(page, &part, true);
                self.act(Act::Open(What::Settings(page)), at);
            }
            Act::Fold(page, part, open) => {
                self.fold(page, &part, open);
            }
            Act::Guide(g) => match g.put(&util::data_dir()) {
                Ok(p) => self.act(Act::Url(p.to_string_lossy().into_owned()), at),
                Err(_) => self.say("Talimat dosyası yazılamadı", "Diskte yer olup olmadığına bak"),
            },
            Act::FetchApp(source, from) => {
                use smooth_core::clients::Source;
                if source == Source::Steam {
                    return self.act(Act::Url(STEAM_DOWNLOADS.into()), at);
                }
                let Some(id) = self.st.fetch_app(source, from.as_deref()) else { return };
                self.close(false);
                if let (Some(w), Source::Folder) = (self.show(&id), source) {
                    self.show_downloads(w);
                }
            }
            Act::FetchFold(group) => {
                self.st.fetch_folds = None;
                if !self.st.fetch_shut.remove(&group) {
                    self.st.fetch_shut.insert(group.clone());
                    // What goes away does so at the pace of the glass, not at once.
                    if let Some(spring) = self.motion.retreat() {
                        let mut left = smooth_motion::Animated::new(1.0);
                        left.go(std::time::Instant::now(), 0.0, Some(spring));
                        self.st.fetch_folds = Some((group, left));
                        self.after(crate::app::Tick::Fold, 8);
                    }
                }
                self.dirty |= topic::TIMER;
            }
            Act::PutOff(monitor) => {
                self.close(false);
                let off = &mut self.st.put_off;
                let gone = off.contains(&monitor);
                off.retain(|m| *m != monitor && self.screens.iter().any(|s| s.m.id == *m));
                if !gone {
                    off.push(monitor);
                    // Also from under the pointer, which is still there.
                    self.revealed = None;
                }
                self.reserve();
                self.aside();
                self.dirty |= topic::VIEW;
            }
            Act::LeaveScreen(monitor, i) => {
                let screen = self.st.screen_of(monitor);
                self.set(|c| c.bar.put(screen, i, smooth_core::config::Seated::Off));
                self.say("Ada bu ekrandan kaldırıldı", "Ayarlar > Adalar sayfasından geri açabilirsin");
            }
            Act::FetchPause(id, pause) => {
                if let Some(x) = self.st.fetches.iter_mut().find(|f| f.id == id) {
                    (x.paused, x.speed) = (pause, 0);
                    self.dirty |= topic::TIMER;
                }
                smooth_platform::clients::pause(id, pause);
            }
            Act::Fetched(p) => {
                // A game is not started by this, only shown in Steam.
                if let Some(id) = self.st.fetches.iter().find(|f| f.path == p && f.source == smooth_core::clients::Source::Steam).map(|f| f.id.clone()) {
                    self.act(Act::Unfetch(p), at);
                    return self.act(Act::Url(format!("steam://nav/games/details/{id}")), at);
                }
                let act = if smooth_core::downloads::starts_something(&p) { Act::Reveal(p.clone()) } else { Act::Url(p.clone()) };
                self.act(Act::Unfetch(p), at);
                self.act(act, at);
            }
            Act::Unfetch(p) => {
                self.st.fetches.retain(|f| if p.is_empty() { !f.done } else { f.path != p });
                if self.st.fetches.is_empty() && self.panel() == Some(&What::Widget(smooth_core::config::Island::Downloads)) {
                    self.close(true);
                }
                self.dirty |= topic::TIMER;
            }
            Act::Reveal(p) => {
                self.expect();
                self.make_way();
                util::thread("open", move || {
                    vault::lend(&p);
                    util::reveal(&p);
                });
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::Claude(to) => {
                let done = if to == Claude::Code { crate::install::claude_setup() } else { crate::install::claude_undo() };
                match &done {
                    Ok(()) if to == Claude::Code => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), e),
                }
                if done.is_ok() || to == Claude::Off {
                    self.set(|c| c.ai.claude = to != Claude::Off);
                }
                self.after(Tick::Limits, 0);
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::AskBatteries => self.ask_batteries(),
            Act::AskRates => self.ask_rates(),
            Act::AskWeather => self.ask_weather(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::ColorPicker => {
                self.make_way();
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::Restart => self.restart(),
            Act::Outlet => {
                self.cancel(Tick::Outlet);
                self.outlet_goes();
            }
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run(&util::explorer(), "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward or put it away.
    fn app(&mut self, id: &str, monitor: isize) {
        use smooth_core::tasks::Click;
        let all: Vec<(isize, bool)> = self.st.windows_near(id, monitor).iter().map(|w| (w.hwnd, w.minimized)).collect();
        let Some(what) = smooth_core::tasks::click(&all, &self.away, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.make_way();
        match what {
            Click::Hide(w) => {
                self.poke(id, Poke::Dip);
                self.put_down(w);
            }
            Click::Show(w) => {
                self.poke(id, Poke::Hop(STEP));
                let with = self.beside(id, w);
                with.iter().for_each(|w| self.forward(*w));
                self.forward(w);
                if !with.is_empty() {
                    // One that was minimised comes back in its own time, and takes the keyboard with it.
                    self.beside = Some((w, with));
                    self.after(crate::app::Tick::Beside, 200);
                }
            }
        }
    }
    /// What has to come forward together with that window of the app, on the other screens. Nothing comes over a game or a film.
    fn beside(&self, id: &str, shown: isize) -> Vec<isize> {
        let wins = &self.st.wins;
        let Some(here) = wins.iter().find(|w| w.hwnd == shown).map(|w| w.monitor) else { return vec![] };
        let all: Vec<_> = wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| (w.hwnd, w.minimized, w.monitor)).collect();
        let mut with = smooth_core::tasks::beside(&all, &self.away, here);
        with.retain(|h| {
            let monitor = all.iter().find(|w| w.0 == *h).map(|w| w.2);
            let front = wins.iter().find(|w| !w.minimized && Some(w.monitor) == monitor).map(|w| w.hwnd);
            front.is_none_or(|f| f != *h && wins::fullscreen(f).is_none())
        });
        with
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    /// A click on a notification whose program finds the right place by itself, and comes to the front there.
    fn hand_over(&mut self, n: &notify::Note) {
        let Some(click) = n.click.clone() else { return };
        let id = self.st.sender(n);
        self.expect();
        self.make_way();
        // A window that stays where it is has to be brought. A program that is only starting would open two.
        if self.st.owner.values().any(|o| *o == id) {
            self.unanswered = Some((id.clone(), wins::foreground()));
            self.later(crate::app::Tick::Answer, 1000);
        }
        let (link, aumid) = (self.link.clone(), n.aumid.clone());
        util::thread("click", move || {
            if !notify::clicked(&aumid, &click) {
                link.send(crate::jobs::Msg::Unheard(id));
            }
        });
    }
    /// The window that comes, if it has one already.
    pub fn show(&mut self, id: &str) -> Option<isize> {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            self.launch(id.to_string(), false);
            return None;
        };
        self.make_way();
        self.poke(id, Poke::Hop(STEP));
        self.forward(w);
        Some(w)
    }
    /// To the front, on the screen it was on.
    pub fn forward(&self, h: isize) {
        match self.st.wins.iter().find(|w| w.hwnd == h) {
            Some(w) => wins::activate_on(h, w.monitor),
            None => wins::activate(h),
        }
    }
    pub fn put_down(&mut self, h: isize) {
        // It may have moved since, and once it is minimised nobody can tell where it was.
        self.windows();
        self.away.retain(|w| *w != h && wins::exists(*w));
        self.away.push(h);
        wins::minimize(h);
    }
    /// Front to back, each with whether it is minimised. Without what was popped out of it, which stays on top of everything.
    fn discord_windows(&self) -> Vec<(isize, bool)> {
        let all: Vec<_> = self.st.wins.iter().filter(|w| is_discord(&w.exe)).collect();
        let own = all.iter().any(|w| smooth_core::discord::whole(&w.title));
        all.iter().filter(|w| !own || smooth_core::discord::whole(&w.title)).map(|w| (w.hwnd, w.minimized)).collect()
    }
    /// Bring Discord to the front or minimise it.
    pub fn move_discord(&mut self, up: bool) {
        self.windows();
        match smooth_core::discord::window(&self.discord_windows(), &self.away, up) {
            Some(w) if up => {
                self.make_way();
                self.forward(w);
            }
            Some(w) => self.put_down(w),
            // Only in the notification area: started again it comes out.
            None if up => {
                if let Some(id) = crate::views::bar::discord_app(&self.st) {
                    self.launch(id, false);
                }
            }
            None => {}
        }
    }
    /// Minimise the window in front if it is one of these, by the app it belongs to and its program.
    fn put_away(&mut self, which: impl Fn(&str, &str) -> bool) -> bool {
        let Some(w) = self.st.wins.iter().find(|w| w.hwnd == self.st.active && !w.minimized) else { return false };
        let owner = self.st.owner.get(&w.hwnd).cloned().unwrap_or_default();
        if !which(&owner, &w.exe) {
            return false;
        }
        let w = w.hwnd;
        self.make_way();
        self.poke(&owner, Poke::Dip);
        self.put_down(w);
        true
    }
    fn show_tab(&self, id: &str, title: String) {
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        util::thread("tab", move || {
            if let Some(w) = smooth_platform::tabs::show(&all, |tabs| smooth_core::tasks::playing_tab(tabs, &title)) {
                // It may be in another window than the one used last.
                wins::activate(w);
            }
        });
    }
    /// Bring the tab that plays to the front, or minimise the window it is in.
    pub fn move_browser(&mut self, up: bool) {
        self.windows();
        let Some((id, title)) = self.st.browser_plays().zip(self.st.track.as_ref().map(|t| t.title.clone())) else { return };
        if up {
            self.show(&id);
            return self.show_tab(&id, title);
        }
        let all: Vec<_> = self.st.wins.iter().filter(|w| !w.minimized && self.st.owner.get(&w.hwnd).is_some_and(|o| *o == id)).map(|w| (w.hwnd, w.title.as_str())).collect();
        let titles: Vec<&str> = all.iter().map(|w| w.1).collect();
        if let Some(i) = smooth_core::tasks::playing_window(&titles, &title) {
            let w = all[i].0;
            return self.put_down(w);
        }
        // Behind another tab. If it cannot be found it is the window in front.
        let all: Vec<isize> = all.iter().map(|w| w.0).collect();
        let post = self.link.post(crate::jobs::Msg::PutDown);
        util::thread("tab", move || {
            if let Some(w) = smooth_platform::tabs::find(&all, |tabs| smooth_core::tasks::playing_tab(tabs, &title)).or(all.first().copied()) {
                post(w);
            }
        });
    }
    /// Bring what is playing to the front, or put it away if it is there. `false`: nobody knows whose it is, or it does not run any more.
    fn show_player(&mut self) -> bool {
        let Some((source, title)) = self.st.track.as_ref().map(|t| (t.app.clone(), t.title.clone())) else { return false };
        match crate::views::home::player_target(&self.st, &source) {
            // One is looking at it already.
            Some(Act::App(id)) if self.put_away(|o, _| o == id) => true,
            Some(Act::App(id)) => {
                self.show(&id);
                if smooth_core::song::browser(&source) {
                    self.show_tab(&id, title);
                }
                true
            }
            // Without a window: most programs come out when they are started again. Not if that would really start it.
            Some(Act::Launch(id)) => {
                let apps: Vec<(&str, &str)> = self.st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
                let i = self.st.apps.iter().position(|a| a.id == id);
                let on = i.is_some_and(|i| smooth_core::tasks::runs(i, &self.st.apps[i].place, &apps, &util::running()));
                if on {
                    self.launch(id, false);
                }
                on
            }
            _ => false,
        }
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.make_way();
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, t: Timer) {
        self.st.timer = Some(t);
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        self.st.toasts.drop_if(|t| id != 0 && t.note.id == id);
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.next_toast();
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let point = |x: f32, y: f32| (screen.m.x + (x * screen.scale).round() as i32, screen.m.y + (y * screen.scale).round() as i32);
            let (x, y) = point(at.x, at.y);
            let ((left, top), (right, bottom)) = (point(at.from.x, at.from.y), point(at.from.right(), at.from.bottom()));
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y, RECT { left, top, right, bottom });
        }
    }
    /// Have the player do something.
    pub fn media(&mut self, c: media::Cmd) {
        if c == media::Cmd::Toggle {
            // Do not wait for the player to answer.
            if let Some(t) = &mut self.st.track {
                (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                self.dirty |= topic::MEDIA;
            }
        }
        self.sides(c);
        let _ = self.to.media.send(c);
        if matches!(c, media::Cmd::Next | media::Cmd::Prev) {
            self.goes_on();
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// The settings are found next time as they are left.
    fn fold(&mut self, page: Page, part: &str, open: bool) {
        self.st.folds.insert(crate::views::settings::part(page, part), open);
        let _ = smooth_core::store::save(&util::data_dir().join("folds.json"), &self.st.folds);
        self.dirty |= topic::VIEW;
    }
    /// The assistant comes to the front with this question, or without one.
    fn ask(&mut self, text: String) {
        if self.st.asked == Asked::Going {
            return;
        }
        self.st.asked = Asked::Going;
        self.dirty |= topic::VIEW;
        smooth_platform::wins::let_forward();
        jobs::ask(&self.link, text, self.st.cfg.ask.program.clone());
    }
    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Find => {
                self.cancel(Tick::Songs);
                let Some(words) = smooth_core::find::words(&text) else { return };
                let there = matches!(&self.st.hits, Some((w, Hits::Songs(_))) if *w == words);
                if there {
                    self.st.seeking = None;
                } else if self.st.seeking.as_ref() != Some(&words) {
                    self.st.seeking = Some(words.clone());
                    self.look_for(words, false);
                }
                self.dirty |= topic::VIEW;
            }
            Field::Search | Field::Filter | Field::Clips | Field::Settings | Field::Leaf(_) => {}
            Field::LightName => self.act(Act::LightMerged(true), self.keyboard()),
            Field::Ask => {
                if let Some(q) = smooth_core::ask::line(&text) {
                    self.ask(q);
                }
            }
            Field::Share => self.share_draft(),
            Field::ShareCode => self.share_join(),
            Field::DiaryTitle | Field::DiaryAnswer => self.diary(crate::diary::Dia::Save),
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                if self.st.todos.len() >= MOST_WRITTEN || self.st.own.len() >= MOST_WRITTEN {
                    return self.say("Liste dolu", "Yenisi için eskilerden bir kısmını sil");
                }
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Name | Field::Font | Field::Github | Field::Hue | Field::Govee | Field::Discord | Field::Payments | Field::AskProgram | Field::ShareName => self.set_field(None),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::Hue => {
                if self.st.cfg.hue.address != t {
                    self.st.lamps.said = "";
                    self.set(|c| c.hue.address = t);
                }
            }
            Field::Govee => {
                self.st.lamps.govee_odd = smooth_core::govee::addresses(&t).is_none();
                self.dirty |= topic::LAMPS;
                if !self.st.lamps.govee_odd && self.st.cfg.govee.addresses != t {
                    // Whoever types where they are wants them.
                    self.set(|c| (c.govee.on, c.govee.addresses) = (c.govee.on || !t.is_empty(), t));
                }
            }
            Field::Payments => {
                // Explorer puts them around what it copies.
                let t = t.trim_matches('"').to_string();
                if self.st.cfg.feeds.payments != t {
                    self.set(|c| c.feeds.payments = t);
                }
            }
            Field::ShareName => {
                if self.st.cfg.share.name != t {
                    self.set(|c| c.share.name = t);
                    self.share_told();
                }
            }
            Field::AskProgram => {
                let t = t.trim_matches('"').to_string();
                if self.st.cfg.ask.program != t {
                    self.set(|c| c.ask.program = t);
                }
            }
            Field::Discord => {
                self.st.voice.odd_id = !t.is_empty() && smooth_core::discord::id(&t).is_none();
                self.dirty |= topic::VOICE;
                if !self.st.voice.odd_id && self.st.cfg.discord.client_id != t {
                    self.set(|c| c.discord.client_id = t);
                    self.leave_discord();
                }
            }
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
