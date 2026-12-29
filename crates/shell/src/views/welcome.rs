//! The first run: a few short questions, and the two moves everything else follows from.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Edge, Theme};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const SIZE: (f32, f32) = (520.0, 400.0);
/// The number of the last page.
pub const LAST: u8 = 3;

pub fn draw(ui: &mut Ui, step: u8) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(34.0, 30.0);
    let mut foot = a.cut_bottom(40.0);
    for i in 0..=LAST {
        let on = i == step;
        ui.p.fill(rect(foot.x + i as f32 * 14.0 + if i > step { 14.0 } else { 0.0 }, foot.cy() - 3.5, if on { 21.0 } else { 7.0 }, 7.0), 3.5, if on { c.accent } else { c.track });
    }
    let next = foot.cut_right(140.0);
    match step {
        0 => {
            mark(ui, rect(a.x, a.y, 44.0, 44.0));
            a.cut_top(62.0);
            ui.text(&tr("This is {}").replace("{}", smooth_core::APP), a.cut_top(36.0), 26.0, 600, c.text);
            a.cut_top(6.0);
            let h = ui.para(tr("A floating bar instead of the taskbar, and one pill in the middle that turns into whatever you need: music, search, notes, a timer."), a, 14.0, c.dim);
            a.cut_top(h + 20.0);
            for (gl, t) in
                [(g::KEYBOARD, tr("The Windows key opens Start and search")), (g::SHIELD, tr("No account needed, no tracking")), (g::RESTART, tr("Quit at any time and your taskbar comes back"))]
            {
                let mut r = a.cut_top(30.0);
                ui.p.icon(gl, r.cut_left(20.0), 15.0, c.accent);
                r.cut_left(12.0);
                ui.text(t, r, 13.5, 400, c.text);
            }
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(1)));
        }
        1 => {
            head(ui, &mut a, tr("How should it look?"), tr("You can change all of this later in settings."));
            ui.text(tr("Theme"), a.cut_top(26.0), 12.5, 600, c.dim);
            let t = st.cfg.look.theme;
            let set = |t: Theme| Act::Set(Rc::new(move |c| c.look.theme = t));
            ui.segments(
                a.cut_top(42.0),
                &[(tr("Dark").into(), t == Theme::Dark, set(Theme::Dark)), (tr("Light").into(), t == Theme::Light, set(Theme::Light)), (tr("Like Windows").into(), t == Theme::Auto, set(Theme::Auto))],
            );
            a.cut_top(8.0);
            ui.text(tr("Place on the screen"), a.cut_top(24.0), 12.5, 600, c.dim);
            // The same three pictures as in the settings.
            let places = [(tr("Island at the top"), Edge::Bottom, true), (tr("All at the bottom"), Edge::Bottom, false), (tr("All at the top"), Edge::Top, false)];
            let now = (st.cfg.bar.edge, st.cfg.bar.pill_top());
            for ((name, edge, apart), cell) in places.into_iter().zip(a.cut_top(116.0).columns(3, 10.0)) {
                let on = now == (edge, apart);
                let pic = rect(cell.x + 3.0, cell.y + 3.0, cell.w - 6.0, 88.0);
                super::settings::screen(ui, pic, &c, edge, apart, 1.0, false);
                if on {
                    ui.p.stroke(pic.inset(-2.5, -2.5), 14.5, 2.0, c.accent);
                }
                ui.center(name, rect(cell.x, pic.bottom() + 4.0, cell.w, 20.0), 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
                let set = Act::Set(Rc::new(move |c| {
                    c.bar.edge = edge;
                    if edge == Edge::Bottom {
                        c.bar.island_top = apart;
                    }
                }));
                ui.spot(cell, name, 14.0, set).role = Role::Radio(on);
            }
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(0)));
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(2)));
        }
        2 => {
            head(ui, &mut a, tr("Try it now"), tr("The bar hides by itself and comes when you call it."));
            let top = st.cfg.bar.edge == Edge::Top;
            let call = if top { tr("Move the pointer to the top edge of the screen") } else { tr("Move the pointer to the bottom edge of the screen") };
            let mut steps = vec![(if top { g::UP } else { g::DOWN }, call, tr("The bar comes out, and leaves again after you"), st.tried.0)];
            if st.cfg.bar.pill_top() {
                steps.push((g::UP, tr("Point at the top edge, then drag the island up"), tr("It goes away and stays away for five seconds"), st.tried.1));
            }
            for (glyph, t, s, done) in steps {
                let r = a.cut_top(76.0).inset(0.0, 5.0);
                ui.card(r);
                let mut q = r.inset(16.0, 0.0);
                let i = q.cut_left(34.0).center(34.0, 34.0);
                ui.p.circle(i.cx(), i.cy(), 17.0, if done { c.good } else { c.track });
                ui.p.icon(if done { g::CHECK } else { glyph }, i, 14.0, if done { c.on_accent } else { c.text });
                q.cut_left(14.0);
                ui.text(t, rect(q.x, q.cy() - 20.0, q.w, 20.0), 13.5, 600, c.text);
                ui.text(s, rect(q.x, q.cy() + 1.0, q.w, 18.0), 12.0, 400, c.dim);
            }
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(1)));
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(LAST)));
        }
        _ => {
            head(ui, &mut a, tr("How deep should it go?"), tr("Everything here can be undone with one click."));
            let g = &st.cfg.general;
            type Row<'a> = (&'a str, &'a str, bool, Act);
            let rows: [Row; 2] = [
                (tr("Windows key and Alt+Tab"), tr("Open Start and the window switcher from here"), g.win_key && g.alt_tab, {
                    let on = !(g.win_key && g.alt_tab);
                    Act::Set(Rc::new(move |c| (c.general.win_key, c.general.alt_tab) = (on, on)))
                }),
                (tr("Start with Windows"), tr("Be there right after signing in"), st.autostart, Act::Autostart(!st.autostart)),
            ];
            for (t, s, on, act) in rows {
                let r = a.cut_top(60.0).inset(0.0, 4.0);
                ui.card(r);
                let pad = 16.0;
                let q = r.inset(pad, 0.0);
                ui.text(t, rect(q.x, q.y + 7.0, q.w - 60.0, 20.0), 13.5, 600, c.text);
                ui.text(s, rect(q.x, q.y + 27.0, q.w - 60.0, 18.0), 12.0, 400, c.dim);
                ui.toggle(r, pad, 16.0, on, t, act);
            }
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(2)));
            ui.button(next, None, tr("Get started"), Kind::Primary, Act::Close);
        }
    }
}
fn head(ui: &mut Ui, a: &mut Rect, title: &str, sub: &str) {
    ui.text(title, a.cut_top(36.0), 24.0, 600, ui.c.text);
    ui.text(sub, a.cut_top(24.0), 13.5, 400, ui.c.dim);
    a.cut_top(18.0);
}
/// The mark of the app.
pub fn mark(ui: &Ui, r: Rect) {
    logo(ui.p, r);
}
