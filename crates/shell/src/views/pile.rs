//! Files on their way from one place to another: a pile next to the pill, and the list of what is in it.
use super::clips::base;
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::{plural, tr};
use smooth_core::{rect, Rect};

const W: f32 = 340.0;
const PAD: f32 = 14.0;
const HEAD: f32 = 40.0;
const ROW: f32 = 48.0;
const GRIP: f32 = 46.0;
const ROWS: usize = 6;

pub fn files(n: usize) -> String {
    plural(n as u64, "file", "files")
}

pub fn size(st: &State) -> (f32, f32) {
    (W, PAD * 2.0 + HEAD + st.pile.len().clamp(1, ROWS) as f32 * ROW + 10.0 + GRIP + 8.0 + 34.0)
}

/// The first few as a fan.
pub fn fan(ui: &Ui, list: &[String], r: Rect, icon: f32, step: f32) {
    for (i, f) in list.iter().take(3).enumerate().rev() {
        ui.picture(&IconRef::File(f.clone()), rect(r.x + i as f32 * step, r.cy() - icon / 2.0, icon, icon));
    }
}
pub fn fan_width(n: usize, icon: f32, step: f32) -> f32 {
    icon + n.clamp(1, 3).saturating_sub(1) as f32 * step
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    head.cut_bottom(8.0);
    ui.icon_button(head.cut_right(30.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(tr("File tray"), head.inset(4.0, 0.0), 15.0, 600, c.text);
    let mut foot = a.cut_bottom(34.0);
    a.cut_bottom(8.0);
    let grip = a.cut_bottom(GRIP);
    a.cut_bottom(10.0);
    if st.pile.is_empty() {
        ui.center(tr("Drop files here"), a, 13.0, 400, c.dim);
        return;
    }
    ui.out.body = Some((a, st.pile.len() as f32 * ROW));

    ui.p.fill(grip, 14.0, c.accent);
    let label = tr("Drag all {} from here").replace("{}", &files(st.pile.len()));
    ui.center(&label, grip, 13.0, 600, c.on_accent);
    let s = ui.spot(grip, &label, 14.0, Act::None);
    s.take = Some(PILE);

    ui.button(foot.cut_left((foot.w - 8.0) / 2.0), Some(g::COPY), tr("Copy all"), Kind::Normal, Act::PileCopy);
    foot.cut_left(8.0);
    ui.button(foot, Some(g::DELETE), tr("Empty it"), Kind::Normal, Act::PileDrop(None));
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let w = ui.p.area().w;
    for (i, f) in st.pile.iter().enumerate() {
        let r = rect(0.0, i as f32 * ROW, w, ROW).inset(0.0, 2.0);
        let s = ui.spot(r, base(f), 12.0, Act::Url(f.clone()));
        s.take = Some(PILE - 1 - i as u64);
        s.tip = Some(f.clone());
        let mut a = r.inset(6.0, 0.0);
        ui.picture(&IconRef::File(f.clone()), a.cut_left(32.0).center(28.0, 28.0));
        a.cut_left(10.0);
        let x = a.cut_right(30.0).center(28.0, 28.0);
        ui.text(base(f), rect(a.x, a.cy() - 17.0, a.w, 18.0), 13.0, 600, c.text);
        let folder = f.trim_end_matches(['\\', '/']).rsplit_once(['\\', '/']).map_or("", |p| base(p.0));
        ui.text(folder, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
        ui.icon_button(x, g::CLOSE, tr("Remove"), Act::PileDrop(Some(i)));
    }
}
