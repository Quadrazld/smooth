//! The panel of lights: a card for every room and zone, and under the open one its lights.
use super::quick::line_slider;
use super::widgets::title;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::hue::{singles, target, together, together_tint, Change, Group, Light, Target, ALL};
use smooth_core::tint::{Can, Tint, CHOICE};
use smooth_core::{rect, Rect};
use smooth_platform::hue::Trouble;
use std::borrow::Cow;

const PAD: f32 = 18.0;
const HEAD: f32 = 30.0;
/// The name and the switch; under them, if it can be dimmed, how bright it is.
const ROW: f32 = 46.0;
const LEVEL: f32 = 30.0;
const GAP: f32 = 8.0;
/// The colours to choose from.
const TINTS: f32 = 40.0;
/// The buttons under the cards, and the name above lights that are being put together.
const FOOT: f32 = 44.0;
const NAME: f32 = 46.0;
const PLACE: f32 = 26.0;
const PICK: f32 = 38.0;

fn row(st: &State, t: &Target, level: Option<f32>, can: Can) -> f32 {
    ROW + if level.is_some() { LEVEL } else { 0.0 } + if can.any() && st.lamps.tints.as_ref() == Some(t) { TINTS } else { 0.0 }
}
fn whole(st: &State) -> Option<Lamp> {
    let (_, on, level) = together(st.lamps.groups())?;
    let (can, tint) = together_tint(st.lamps.groups());
    Some(Lamp { on, level, there: true, can, tint, to: Target::Group(ALL.into()), dial: true })
}
/// What a row shows, whether it is one light or many.
struct Lamp {
    on: bool,
    level: Option<f32>,
    there: bool,
    can: Can,
    tint: Option<Tint>,
    to: Target,
    /// The button on the bar can be made to turn it.
    dial: bool,
}
impl Lamp {
    fn group(g: &Group) -> Lamp {
        Lamp { on: g.on, level: g.level, there: true, can: g.can, tint: g.tint, to: Target::Group(g.id.clone()), dial: true }
    }
    fn light(st: &State, l: &Light) -> Lamp {
        let can = if l.there { l.can } else { Can::default() };
        Lamp { on: l.on && l.there, level: l.level, there: l.there, can, tint: l.tint, to: target(st.lamps.groups(), &l.id), dial: false }
    }
    fn height(&self, st: &State) -> f32 {
        row(st, &self.to, self.level, self.can)
    }
}
fn group(st: &State, g: &Group) -> f32 {
    let open = st.lamps.open.as_ref() == Some(&g.id);
    Lamp::group(g).height(st) + if open { g.lights.iter().map(|l| Lamp::light(st, l).height(st)).sum::<f32>() + 4.0 + if own(st, g) { FOOT } else { 0.0 } } else { 0.0 } + GAP
}
/// The lights of this card go with the screen.
fn synced(st: &State, id: &str) -> bool {
    st.lamps.sync.as_ref().is_some_and(|s| s.iter().any(|x| x == id))
}
/// The user put it together.
fn own(st: &State, g: &Group) -> bool {
    st.cfg.lights.merged.iter().any(|m| m.id == g.id)
}
fn list(st: &State) -> f32 {
    let one = |g: Option<Cow<Group>>| g.map_or_else(|| whole(st).map_or(0.0, |l| l.height(st) + GAP), |g| group(st, &g));
    st.light_cards().into_iter().map(one).sum()
}
/// The rooms with their lights, to choose from; those of Govee are in none.
fn places(st: &State) -> Vec<(&str, Vec<Light>)> {
    let mut out: Vec<(&str, Vec<Light>)> = vec![];
    for (g, l) in singles(st.lamps.groups()) {
        let place = if g.lights.is_empty() { "Govee" } else { g.name.as_str() };
        match out.last_mut().filter(|o| o.0 == place) {
            Some(o) => o.1.push(l),
            None => out.push((place, vec![l])),
        }
    }
    out
}
fn choice(st: &State) -> f32 {
    places(st).iter().map(|p| PLACE + PICK * p.1.len() as f32).sum()
}
fn choosing(st: &State) -> Option<&(String, Vec<String>)> {
    st.lamps.merging.as_ref().filter(|_| st.lamps.groups().next().is_some())
}
/// There is something to put together.
fn several(st: &State) -> bool {
    singles(st.lamps.groups()).len() > 1
}
fn foot(st: &State) -> bool {
    several(st) || syncs(st)
}
fn syncs(st: &State) -> bool {
    st.lamps.sync.is_some() || !st.colourful().is_empty()
}
fn feet(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    let mut all = r.columns(usize::from(syncs(st)) + usize::from(several(st)), 8.0).into_iter();
    if let Some(r) = all.next().filter(|_| syncs(st)) {
        let on = st.lamps.sync.is_some();
        let ids = st.lamps.sync.clone().unwrap_or_else(|| st.cfg.lights.synced(st.lamps.groups()).1);
        let name = |id: &String| st.cfg.lights.cards.iter().find(|c| c.id == *id).map_or("Tüm ışıklar", |c| c.name.as_str());
        let name = ids.iter().map(name).collect::<Vec<_>>().join(" ve ");
        let s = ui.button(r, None, if on { "Senkronu durdur" } else { "Senkronu başlat" }, if on { Kind::Primary } else { Kind::Normal }, Act::LightSync);
        s.tip = Some(if on { format!("{name} ekrandaki renklere uyuyor") } else { format!("{name} ekrandaki renklere uysun. Kapalı ışık kapalı kalır") });
        s.detail = name;
        if let Some(r) = all.next() {
            merge(ui, r);
        }
        return;
    }
    merge(ui, r);
}
fn merge(ui: &mut Ui, r: Rect) {
    ui.button(r, None, "Işıkları birleştir", Kind::Normal, Act::LightMerge(String::new()));
}
pub fn height(st: &State) -> f32 {
    if choosing(st).is_some() {
        return 2.0 * PAD + HEAD + NAME + choice(st) + FOOT;
    }
    2.0 * PAD + HEAD + if st.light_cards().is_empty() { 150.0 } else { list(st) - GAP + if foot(st) { FOOT } else { 0.0 } }
}

pub fn draw(ui: &mut Ui, mut a: Rect) {
    let k = &ui.st.lamps;
    let lost = k.lost();
    if let Some((id, of)) = choosing(ui.st) {
        title(ui, &mut a, "Işıkları birleştir", &format!("{} seçili", of.len()));
        let name = a.cut_top(NAME);
        ui.field(rect(name.x, name.y, name.w, 36.0), Field::LightName, "Adı, örneğin Çalışma odası", None, 13.0);
        let [no, yes] = a.cut_bottom(FOOT).columns(2, 8.0)[..] else { return };
        let low = |r: Rect| rect(r.x, r.bottom() - 36.0, r.w, 36.0);
        ui.button(low(no), None, "Vazgeç", Kind::Normal, Act::LightMerged(false));
        let ready = of.len() > 1;
        let s = ui.button(low(yes), None, if id.is_empty() { "Birleştir" } else { "Kaydet" }, if ready { Kind::Primary } else { Kind::Quiet }, Act::LightMerged(true));
        s.tip = (!ready).then(|| "En az iki ışık seç".into());
        ui.out.body = Some((a, choice(ui.st)));
        return;
    }
    let some = k.groups().next().is_some();
    title(ui, &mut a, "Işıklar", if some { lost } else { "" });
    if some {
        if !ui.st.light_cards().is_empty() {
            if foot(ui.st) {
                let r = a.cut_bottom(FOOT);
                feet(ui, rect(r.x, r.bottom() - 36.0, r.w, 36.0));
            }
            ui.out.body = Some((a, list(ui.st) - GAP));
            return;
        }
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::HIDE, "Bütün odalar gizli", "Hangilerinin görüneceğini ayarlardan seç");
        return ui.button(foot, None, "Ayarları aç", Kind::Normal, Act::Open(What::Settings(Page::Lights))).detail.clear();
    }
    let settings = |ui: &mut Ui, r: Rect| {
        ui.button(r, None, "Ayarları aç", Kind::Normal, Act::Open(What::Settings(Page::Lights)));
    };
    let mut top = a;
    let foot = top.cut_bottom(36.0);
    if !k.paired || smooth_core::hue::Lan::read(&ui.st.cfg.hue.address).is_none() {
        match (ui.st.cfg.govee.on, k.govee_taken, &k.govee) {
            (false, ..) => ui.empty(top, g::LAMP, "Işıklar henüz bağlı değil", "Ayarlarda Hue'yu eşleştir ya da Govee'yi aç"),
            (_, true, _) => ui.empty(top, g::OFFLINE, "Govee'yi başka bir program kullanıyor", "Kapatıp bu paneli yeniden aç"),
            (_, _, None) => return ui.empty(a, g::LAMP, "Govee ışıkları aranıyor…", ""),
            _ if k.govee_stopped => ui.empty(top, g::SHIELD, "Güvenlik duvarı engelliyor olabilir", "Windows'ta Smooth'a ağ izni ver"),
            _ if !ui.st.cfg.govee.addresses.is_empty() => ui.empty(top, g::OFFLINE, "Yazdığın adres yanıt vermedi", "Adres doğru mu, LAN Control açık mı?"),
            _ => ui.empty(top, g::OFFLINE, "Govee ışığı bulunamadı", "IP adresini ayarlara elle yazabilirsin"),
        }
        return settings(ui, foot);
    }
    match k.trouble {
        // Somebody else answers at that address, and has learned nothing from us.
        Some(Trouble::Stranger) => ui.empty(top, g::SHIELD, lost, "Sertifikası kayıtlı olanla aynı değil"),
        Some(Trouble::Refused) => ui.empty(top, g::KEY, lost, "Yeniden eşleştirmek gerekiyor"),
        Some(_) => ui.empty(top, g::OFFLINE, lost, "Adresi ve köprünün fişini kontrol et"),
        None if k.home.is_some() => return ui.empty(a, g::LAMP, "Oda ya da bölge yok", "Hue uygulamasında bir oda oluştur"),
        None => return ui.empty(a, g::LAMP, "Köprüye bağlanılıyor…", ""),
    }
    settings(ui, foot);
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area();
    if let Some((_, of)) = choosing(st) {
        for (place, lights) in places(st) {
            ui.text(place, a.cut_top(PLACE), 11.5, 600, ui.c.dim);
            for l in lights {
                pick(ui, a.cut_top(PICK), &l, of.contains(&l.id));
            }
        }
        return;
    }
    let going: Vec<String> = if st.lamps.sync.is_some() { st.colourful().into_iter().map(|l| l.1.id).collect() } else { vec![] };
    for x in st.light_cards() {
        let Some(x) = x else {
            let Some(all) = whole(st) else { continue };
            let mut r = a.cut_top(all.height(st) + GAP);
            r.cut_bottom(GAP);
            ui.card(r);
            lamp(ui, r, "Tüm ışıklar", if synced(st, ALL) { "Ekranla senkron" } else { "Hepsini birlikte ayarlar" }, &all);
            continue;
        };
        let x = x.as_ref();
        let mut r = a.cut_top(group(st, x));
        r.cut_bottom(GAP);
        ui.card(r);
        let open = st.lamps.open.as_ref() == Some(&x.id);
        let lit = x.lights.iter().filter(|l| l.on && l.there).count();
        let about = format!(
            "{} · {} ışıktan {lit} açık",
            if own(st, x) {
                "Birleşik"
            } else if x.zone {
                "Bölge"
            } else {
                "Oda"
            },
            x.lights.len()
        );
        let synced = self::synced(st, &x.id);
        let about = if synced { "Ekranla senkron".into() } else { about };
        let all = Lamp::group(x);
        let head = r.cut_top(all.height(st));
        if x.lights.is_empty() {
            lamp(ui, head, &x.name, if synced { "Ekranla senkron" } else { "Govee" }, &all);
            continue;
        }
        let name = rect(head.x, head.y, head.w - 66.0, ROW);
        let s = ui.spot(name, &x.name, 14.0, Act::LightGroup(x.id.clone()));
        s.role = Role::Toggle(open);
        s.detail = about.clone();
        ui.p.icon(if open { g::UP } else { g::DOWN }, rect(name.right() - 22.0, name.y, 16.0, name.h), 10.0, ui.c.dim);
        lamp(ui, head, &x.name, &about, &all);
        if open {
            for l in &x.lights {
                let one = Lamp::light(st, l);
                let mut q = r.cut_top(one.height(st));
                q.cut_left(14.0);
                let about = match (l.there, going.contains(&l.id)) {
                    (false, _) => "Ulaşılamıyor",
                    (_, true) if l.on => "Ekranla senkron",
                    (_, true) => "Senkron dışında",
                    _ => "",
                };
                lamp(ui, q, &l.name, about, &one);
            }
            if own(st, x) {
                let b = r.cut_top(FOOT).inset(14.0, 4.0).columns(2, 8.0);
                ui.button(b[0], None, "Düzenle", Kind::Normal, Act::LightMerge(x.id.clone())).detail = x.name.clone();
                ui.button(b[1], None, "Ayır", Kind::Normal, Act::LightSplit(x.id.clone())).detail = x.name.clone();
            }
        }
    }
}

/// A light to choose or leave out.
fn pick(ui: &mut Ui, r: Rect, l: &Light, on: bool) {
    let c = ui.c;
    let mut q = r.inset(4.0, 0.0);
    let m = q.cut_right(30.0);
    if on {
        ui.p.circle(m.cx(), m.cy(), 10.0, c.accent);
        ui.p.icon(g::CHECK, m, 11.0, c.on_accent);
    } else {
        ui.p.ring(m.cx(), m.cy(), 9.5, 1.2, 1.0, c.faint, c.faint);
    }
    ui.text(&l.name, q, 13.0, 400, if l.there { c.text } else { c.faint });
    ui.spot(r, &l.name, 12.0, Act::LightPick(l.id.clone())).role = Role::Toggle(on);
}

/// One that cannot be reached is faint and has nothing to press.
fn lamp(ui: &mut Ui, r: Rect, name: &str, about: &str, l: &Lamp) {
    let c = ui.c;
    let Lamp { on, level, there, can, tint, .. } = *l;
    let t = &l.to;
    let mut a = r.inset(14.0, 0.0);
    if can.any() && ui.st.lamps.tints.as_ref() == Some(t) {
        tints(ui, a.cut_bottom(TINTS), name, l);
    }
    let mut top = a.cut_top(ROW);
    let switch = top.cut_right(52.0);
    top.cut_right(26.0);
    if can.any() {
        let r = top.cut_right(34.0).center(30.0, 30.0);
        dot(ui, r, tint, on);
        let open = ui.st.lamps.tints.as_ref() == Some(t);
        let s = ui.spot(r, &format!("{name} rengi"), 15.0, Act::LightTints(t.clone()));
        s.role = Role::Toggle(open);
        s.tip = Some("Renk".into());
    }
    if let (Target::Group(id), true) = (t, l.dial) {
        // Which of them the button on the bar turns.
        let r = top.cut_right(34.0).center(30.0, 30.0);
        let chosen = ui.st.cfg.lights.dialled() == id;
        if chosen {
            ui.p.circle(r.cx(), r.cy(), 11.0, c.accent.alpha(0.85));
        }
        ui.p.icon(g::LAMP, r, 13.0, if chosen { c.text } else { c.faint });
        let s = ui.spot(r, &format!("{name}, çubuktaki düğmeyle ayarla"), 15.0, Act::LightDial(id.clone()));
        s.role = Role::Radio(chosen);
        s.tip = Some(if chosen { "Çubuktaki düğme bunu ayarlıyor" } else { "Çubuktaki düğme bunu ayarlasın" }.into());
    }
    let col = if there { c.text } else { c.faint };
    if about.is_empty() {
        ui.text(name, top, 13.0, 400, col);
    } else {
        ui.text(name, rect(top.x, top.y + 6.0, top.w, 18.0), 13.0, 600, col);
        ui.text(about, rect(top.x, top.y + 24.0, top.w, 16.0), 11.5, 400, if there { c.dim } else { c.faint });
    }
    if there {
        ui.toggle(switch.center(52.0, 34.0), 5.0, 12.0, on, name, Act::Light(t.clone(), !on));
    }
    let Some(v) = level else { return };
    let mut line = rect(a.x, a.y - 2.0, a.w, 20.0);
    if !there {
        return ui.p.fill(rect(line.x, line.cy() - 3.0, line.w, 6.0), 3.0, c.track);
    }
    ui.right(&if on { super::bar::percent(v.max(0.01)) } else { "Kapalı".into() }, line.cut_right(48.0), 11.5, 400, c.dim);
    line.cut_right(6.0);
    line_slider(ui, line, &format!("{name} parlaklığı"), v, on, Slide::Light(t.clone()));
}
/// The colour it has, or three for lights that differ.
fn dot(ui: &Ui, r: Rect, tint: Option<Tint>, on: bool) {
    let dim = |c: Color| if on { c } else { c.alpha(0.45) };
    match tint {
        Some(t) => ui.p.circle(r.cx(), r.cy(), 7.0, dim(shown(t))),
        None => {
            for (x, y, c) in [(-3.5, 2.5, 0xff5a5a), (3.5, 2.5, 0x5a8cff), (0.0, -3.5, 0x55d67a)] {
                ui.p.circle(r.cx() + x, r.cy() + y, 4.2, dim(rgb(c)));
            }
        }
    }
    ui.p.ring(r.cx(), r.cy(), 9.5, 1.2, 1.0, ui.c.faint, ui.c.faint);
}
/// Lamps are brighter than a screen, so their colours look paler.
fn shown(t: Tint) -> Color {
    let [r, g, b] = t.rgb().map(u32::from);
    rgb(r << 16 | g << 8 | b).mix(Color::WHITE, if matches!(t, Tint::White(_)) { 0.05 } else { 0.18 })
}
fn tints(ui: &mut Ui, r: Rect, name: &str, l: &Lamp) {
    let all: Vec<_> = CHOICE.iter().filter(|c| l.can.show(c.1)).collect();
    let w = r.w / CHOICE.len() as f32;
    for (i, (word, t)) in all.into_iter().enumerate() {
        let q = rect(r.x + w * i as f32, r.y, w, 32.0).center(32.0, 32.0);
        let chosen = l.tint.is_some_and(|x| x.like(*t));
        ui.p.circle(q.cx(), q.cy(), 10.5, shown(*t));
        if chosen {
            ui.p.ring(q.cx(), q.cy(), 13.6, 1.8, 1.0, ui.c.text, ui.c.text);
        }
        let s = ui.spot(q, &format!("{name}, {word}"), 16.0, Act::LightTint(l.to.clone(), *t));
        s.role = Role::Radio(chosen);
        s.tip = Some((*word).into());
    }
}

/// What a slider says, as the bridge is to hear it.
pub fn level(on: bool, v: f32) -> Change {
    Change::Level(v.clamp(0.01, 1.0), !on)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_phone_has_the_cards_of_the_panel() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        assert_eq!((st.phone_lamps().len(), st.no_lamps()), (0, "Bilgisayarda bağlı ışık yok. Ayarlar > Işıklar'dan ekle"));
        let light = |id: &str, on| Light { id: id.into(), on, level: Some(0.4), there: true, ..Default::default() };
        let room = |id: &str, on| Group { id: id.into(), name: id.to_uppercase(), on, level: Some(0.4), lights: vec![light(&format!("{id}1"), on)], ..Default::default() };
        st.lamps.home = Some(smooth_core::hue::Home { groups: vec![room("a", true), room("b", false), room("c", true)] });
        st.cfg.lights.learn([(ALL, ""), ("a", ""), ("b", ""), ("c", "")].into_iter());
        let ids = |st: &State| st.phone_lamps().iter().map(|l| l.id.clone()).collect::<Vec<_>>().join(" ");
        assert_eq!(ids(&st), "all a b c");
        // Two rooms put together are one there too, and do not come a second time.
        st.cfg.lights.merge(smooth_core::hue::Merged { name: "İkisi".into(), of: vec!["a1".into(), "b1".into()], ..Default::default() });
        assert_eq!(ids(&st), "merged-1 all c");
        st.lamps.sync = Some(vec!["merged-1".into()]);
        let two = &st.phone_lamps()[0];
        assert_eq!((two.name.as_str(), two.on, two.level, two.sync), ("İkisi", true, Some(40), true));
        st.cfg.lights.cards.iter_mut().filter(|c| c.id == ALL || c.id == "c").for_each(|c| c.hidden = true);
        assert_eq!(ids(&st), "merged-1");
    }
    #[test]
    fn an_open_group_makes_room_for_its_lights() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let empty = height(&st);
        let light = |id: &str, level| Light { id: id.into(), name: id.into(), on: true, level, there: true, ..Default::default() };
        let g = Group { id: "g".into(), name: "Salon".into(), zone: false, on: true, level: Some(0.5), lights: vec![light("a", Some(0.5)), light("b", None)], ..Default::default() };
        st.lamps.home = Some(smooth_core::hue::Home { groups: vec![g] });
        let shut = height(&st);
        st.lamps.open = Some("g".into());
        assert_eq!(height(&st) - shut, 2.0 * ROW + LEVEL + 4.0);
        assert!(shut < empty);
        let names = |st: &State| st.light_cards().iter().map(|c| c.as_ref().map_or("*", |g| g.id.as_str()).to_string()).collect::<String>();
        assert_eq!(names(&st), "*g");
        st.cfg.lights.learn([(ALL, ""), ("g", "")].into_iter());
        st.cfg.lights.first("g");
        assert_eq!((names(&st), height(&st)), ("g*".into(), shut + 2.0 * ROW + LEVEL + 4.0));
        st.cfg.lights.cards[1].hidden = true;
        assert_eq!(names(&st), "g");
        st.cfg.lights.cards[0].hidden = true;
        assert_eq!((names(&st), height(&st)), (String::new(), empty));
        assert!(st.no_lamps().starts_with("Bütün odalar gizli"));
        assert_eq!((level(false, 0.0), level(true, 0.4)), (Change::Level(0.01, true), Change::Level(0.4, false)));
    }
}
