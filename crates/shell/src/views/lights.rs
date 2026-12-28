//! The panel of lights: a card for every room and zone, and under the open one its lights.
use super::quick::line_slider;
use super::widgets::title;
use crate::state::*;
use crate::ui::*;
use smooth_core::hue::{Change, Group, Light, Target};
use smooth_core::{rect, Rect};
use smooth_platform::hue::Trouble;

const PAD: f32 = 18.0;
const HEAD: f32 = 30.0;
/// The name and the switch; under them, if it can be dimmed, how bright it is.
const ROW: f32 = 46.0;
const LEVEL: f32 = 30.0;
const GAP: f32 = 8.0;

fn row(level: Option<f32>) -> f32 {
    ROW + if level.is_some() { LEVEL } else { 0.0 }
}
fn group(st: &State, g: &Group) -> f32 {
    let open = st.lamps.open.as_ref() == Some(&g.id);
    row(g.level) + if open { g.lights.iter().map(|l| row(l.level)).sum::<f32>() + 4.0 } else { 0.0 } + GAP
}
fn groups(st: &State) -> &[Group] {
    st.lamps.home.as_ref().map_or(&[], |h| &h.groups)
}
fn list(st: &State) -> f32 {
    groups(st).iter().map(|g| group(st, g)).sum()
}
pub fn height(st: &State) -> f32 {
    2.0 * PAD + HEAD + if groups(st).is_empty() { 150.0 } else { list(st) - GAP }
}

pub fn draw(ui: &mut Ui, mut a: Rect) {
    let k = &ui.st.lamps;
    let lost = match k.trouble {
        Some(Trouble::Silent) => "Köprüye ulaşılamıyor",
        Some(Trouble::Stranger) => "Köprü tanınmadı",
        Some(Trouble::Refused) => "Köprü bizi tanımıyor",
        Some(Trouble::Busy | Trouble::Odd) => "Köprüden anlaşılır yanıt gelmedi",
        None => "",
    };
    let some = !groups(ui.st).is_empty();
    title(ui, &mut a, "Işıklar", if some { lost } else { "" });
    if some {
        ui.out.body = Some((a, list(ui.st) - GAP));
        return;
    }
    let settings = |ui: &mut Ui, r: Rect| {
        ui.button(r, None, "Ayarları aç", Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
    };
    let mut top = a;
    let foot = top.cut_bottom(36.0);
    if !k.paired || smooth_core::hue::Lan::read(&ui.st.cfg.hue.address).is_none() {
        ui.empty(top, g::LAMP, "Köprü henüz eşleşmedi", "Adresini ayarlarda yaz ve eşleştir");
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
    for x in groups(st) {
        let mut r = a.cut_top(group(st, x));
        r.cut_bottom(GAP);
        ui.card(r);
        let open = st.lamps.open.as_ref() == Some(&x.id);
        let lit = x.lights.iter().filter(|l| l.on && l.there).count();
        let about = format!("{} · {} ışıktan {lit} açık", if x.zone { "Bölge" } else { "Oda" }, x.lights.len());
        let head = r.cut_top(row(x.level));
        let name = rect(head.x, head.y, head.w - 66.0, ROW);
        let s = ui.spot(name, &x.name, 14.0, Act::LightGroup(x.id.clone()));
        s.role = Role::Toggle(open);
        s.detail = about.clone();
        ui.p.icon(if open { g::UP } else { g::DOWN }, rect(name.right() - 22.0, name.y, 16.0, name.h), 10.0, ui.c.dim);
        lamp(ui, head, &x.name, &about, x.on, x.level, true, Target::Group(x.id.clone()));
        if open {
            for l in &x.lights {
                let Light { id, name, on, level, there } = l;
                let mut q = r.cut_top(row(*level));
                q.cut_left(14.0);
                lamp(ui, q, name, if *there { "" } else { "Ulaşılamıyor" }, *on && *there, *level, *there, Target::Light(id.clone()));
            }
        }
    }
}

/// One that cannot be reached is faint and has nothing to press.
#[allow(clippy::too_many_arguments)]
fn lamp(ui: &mut Ui, r: Rect, name: &str, about: &str, on: bool, level: Option<f32>, there: bool, t: Target) {
    let c = ui.c;
    let mut a = r.inset(14.0, 0.0);
    let mut top = a.cut_top(ROW);
    let switch = top.cut_right(52.0);
    top.cut_right(26.0);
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
    line_slider(ui, line, &format!("{name} parlaklığı"), v, on, Slide::Light(t));
}

/// What a slider says, as the bridge is to hear it.
pub fn level(on: bool, v: f32) -> Change {
    Change::Level(v.clamp(0.01, 1.0), !on)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_open_group_makes_room_for_its_lights() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let empty = height(&st);
        let light = |id: &str, level| Light { id: id.into(), name: id.into(), on: true, level, there: true };
        let g = Group { id: "g".into(), name: "Salon".into(), zone: false, on: true, level: Some(0.5), lights: vec![light("a", Some(0.5)), light("b", None)] };
        st.lamps.home = Some(smooth_core::hue::Home { groups: vec![g] });
        let shut = height(&st);
        st.lamps.open = Some("g".into());
        assert_eq!(height(&st) - shut, 2.0 * ROW + LEVEL + 4.0);
        assert!(shut < empty);
        assert_eq!((level(false, 0.0), level(true, 0.4)), (Change::Level(0.01, true), Change::Level(0.4, false)));
    }
}
