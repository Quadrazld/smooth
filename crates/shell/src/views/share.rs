//! The lists the computers of a home have in common.
use super::widgets::title;
use crate::state::*;
use crate::ui::*;
use smooth_core::share::Kind as List;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const ROW: f32 = 36.0;

/// What was written for this list and is not confirmed yet, with its place among all of that.
fn drafts(st: &State) -> impl Iterator<Item = (usize, &String)> {
    st.share.kept.drafts.iter().enumerate().filter(|(_, d)| d.0 == st.share.face).map(|(i, d)| (i, &d.1))
}
/// How much is open, in words.
pub fn told(st: &State) -> String {
    let [need, food] = List::ALL.map(|k| st.share.kept.book.open(k));
    match (need, food) {
        (0, 0) => "Boş".into(),
        (n, 0) => format!("{n} eksik"),
        (0, n) => format!("{n} yemek"),
        _ => format!("{need} eksik, {food} yemek"),
    }
}
fn rows(st: &State) -> usize {
    drafts(st).count() + st.share.kept.book.of(st.share.face).len()
}
pub fn height(st: &State) -> f32 {
    PAD * 2.0 + 30.0 + 34.0 + 10.0 + (rows(st) as f32 * ROW).clamp(4.0 * ROW, 10.0 * ROW) + 8.0 + 36.0 + 10.0 + 34.0
}
pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let s = &st.share;
    let mut a = ui.p.area().inset(PAD, PAD);
    let with = match s.kept.mates.as_slice() {
        _ if !st.cfg.share.on => "Yalnızca bu bilgisayarda".into(),
        [] => "Eşleşmiş bilgisayar yok".into(),
        [m] => format!("{} ile ortak", m.name),
        all => format!("{} bilgisayarla ortak", all.len()),
    };
    title(ui, &mut a, "Ortak listeler", &with);
    let items = List::ALL.map(|k| {
        let n = s.kept.book.open(k);
        (if n > 0 { format!("{} {n}", k.title()) } else { k.title().into() }, s.face == k, Act::ShareFace(k))
    });
    ui.segments(a.cut_top(34.0), &items);
    a.cut_top(10.0);
    let mut foot = a.cut_bottom(34.0);
    a.cut_bottom(10.0);
    let (hint, blank, sub) = match s.face {
        List::Need => ("Eksik olanı yaz", "Eksik yok", "Yazdıkların Onayla'ya basınca herkese gider"),
        List::Food => ("Yemek yaz", "Yemek listesi boş", "Yazdıkların Onayla'ya basınca herkese gider"),
    };
    ui.field(a.cut_bottom(36.0), Field::Share, hint, Some(g::ADD), 13.0);
    a.cut_bottom(8.0);
    let n = drafts(st).count();
    let sure = if n > 0 { format!("Onayla ({n})") } else { "Onayla".into() };
    let w = ui.p.measure(&sure, 13.0, 600) + 36.0;
    ui.button(foot.cut_right(w), None, &sure, Kind::Primary, Act::ShareSend);
    foot.cut_right(8.0);
    if s.kept.book.of(s.face).iter().any(|t| t.done) {
        let l = if s.face == List::Need { "Alınanları sil" } else { "Yapılanları sil" };
        let w = ui.p.measure(l, 13.0, 600) + 28.0;
        ui.button(foot.cut_left(w), None, l, Kind::Quiet, Act::ShareClear);
    } else if n > 0 {
        ui.text("Henüz gönderilmedi", foot.inset(4.0, 0.0), 11.5, 400, ui.c.dim);
    } else if !st.cfg.share.on || s.kept.key.is_none() {
        ui.button(foot.cut_left(ui.p.measure("Bilgisayar ekle", 13.0, 600) + 28.0), None, "Bilgisayar ekle", Kind::Quiet, Act::Open(What::Settings(Page::Share)));
    }
    match rows(st) {
        0 => ui.empty(a, g::TODO, blank, sub),
        n => ui.out.body = Some((a, n as f32 * ROW)),
    }
}
fn cross(ui: &mut Ui, r: &mut Rect, act: Act) {
    ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, "Sil", act);
}
pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for (i, t) in drafts(st) {
        let mut r = a.cut_top(ROW);
        r.cut_left(8.0);
        ui.p.icon(g::EDIT, r.cut_left(20.0).center(18.0, 18.0), 13.0, c.accent);
        r.cut_left(10.0);
        cross(ui, &mut r, Act::ShareUndraft(i));
        ui.text(t, r, 13.0, 400, c.dim);
    }
    for t in st.share.kept.book.of(st.share.face) {
        let mut r = a.cut_top(ROW);
        let s = ui.spot(rect(r.x, r.y + 1.0, r.w, ROW - 2.0), &t.text, 10.0, Act::ShareDone(t.id.clone()));
        s.role = Role::Toggle(t.done);
        s.tip = Some(format!("{}: {}", t.by, t.text));
        r.cut_left(8.0);
        let b = r.cut_left(20.0).center(18.0, 18.0);
        if t.done {
            ui.p.fill(b, 6.0, c.accent);
            ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
        } else {
            ui.p.stroke(b, 6.0, 1.6, c.faint);
        }
        r.cut_left(10.0);
        cross(ui, &mut r, Act::ShareGone(t.id.clone()));
        let w = ui.p.measure(&t.by, 11.5, 400).min(110.0) + 4.0;
        ui.right(&t.by, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
    }
}
