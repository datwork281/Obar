//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod clips;
pub mod home;
pub mod menu;
pub mod pile;
pub mod quick;
pub mod settings;
pub mod stage;
pub mod start;
pub mod switcher;
pub mod system;
pub mod update;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use smooth_compose::painter::Shared;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const STATS: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    /// Every second, and only for a clock that shows them.
    pub const SECONDS: u32 = 1 << 15;
    pub const GITHUB: u32 = 1 << 16;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const UPDATE: u32 = 1 << 23;
    pub const PLAYERS: u32 = 1 << 24;
    pub const KEYBOARD: u32 = 1 << 25;
    pub const LYRICS: u32 = 1 << 26;
    pub const STAGE: u32 = 1 << 27;
    pub const ALL: u32 = u32::MAX;
}

/// Each line of a tip that has several.
const TIP_LINE: f32 = 19.0;

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Start => tr("Start").into(),
        What::Phone => tr("Phone Link").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update => tr("New version").into(),
        What::Stage => tr("Music stage").into(),
        What::Reply => tr("Reply").into(),
        What::Pile => tr("File tray").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Windows(id) => st.app_name(id),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::APP.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(w: &What) -> u32 {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS | LYRICS | POWER | WEATHER,
        What::Island(I::Status) => CLOCK | SECONDS | NET | SOUND | POWER | WEATHER | PRIVACY | KEYBOARD,
        What::Island(I::Tray) => TRAY | ICONS,
        What::Island(I::ShowDesktop) => 0,
        What::Island(I::Desktops) => APPS,
        What::Island(I::Lyrics) => LYRICS | MEDIA,
        What::Island(I::Drop) => TIMER | MEDIA,
        What::Island(I::Files) => LISTS | ICONS,
        What::Pile => LISTS | ICONS | VIEW,
        What::Island(I::Settings | I::Ai) => VIEW,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Notifications) => NOTES | ICONS | PILL,
        What::Widget(I::Notifications) => NOTES | ICONS | VIEW,
        What::Island(I::Memory | I::Cpu | I::Disk | I::Network) => STATS,
        What::Widget(I::Memory | I::Cpu | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Widget(_) => VIEW,
        What::Home => MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE,
        What::Start => SEARCH | ICONS | APPS | EDIT | VIEW | SOUND | NET | POWER | TIMER,
        What::Phone => VIEW | ICONS,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Stage => STAGE | MEDIA | LYRICS | SOUND | VIEW | ICONS | EDIT | SEARCH,
        What::Reply => NOTES | EDIT | VIEW | ICONS,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Quick(_) => SOUND | NET | POWER | TRAY | ICONS | VIEW | EDIT | TIMER | AGENDA | CLOCK | LISTS,
        What::Weather => WEATHER,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA,
        What::Carried(_) => APPS | ICONS,
        What::Menu(_) => VIEW | ICONS | APPS | EDIT,
        What::Tip(_) => 0,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: opening it only makes the panel taller, painted in place.
pub struct Key {
    shell: String,
    content: String,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else {
        Change::InPlace
    }
}

pub fn key(st: &State, w: &What) -> Key {
    use smooth_core::config::Island as I;
    let (shell, content) = match w {
        What::Island(I::Pill) => (
            match st.pill() {
                Pill::Media => format!("m{:?}{}", bar::line(st).map(|l| l.0), st.track.as_ref().map_or("", |t| t.title.as_str())),
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
                Pill::Next => st.pill_event().map_or_else(|| "n".into(), |(e, kind)| format!("n{kind:?}{}", e.title)),
                Pill::Job => format!("j{:?}", st.job().map(|j| j.0)),
                Pill::Word => format!("w{:?}{}", st.word.as_ref().map(|w| &w.said), st.mic.off),
                p => format!("{p:?}"),
            },
            String::new(),
        ),
        What::Island(I::Notifications) => {
            (if st.toast_in_notifs() { st.toast.as_ref().map_or_else(|| "nt".into(), |t| format!("nt{}{}", t.note.id, t.note.title)) } else { "nc".into() }, String::new())
        }
        What::Island(i) => (format!("{i:?}"), String::new()),
        What::Home => ("home".into(), format!("{:?}:{}", st.tab, st.todo_show_done)),
        What::Clips => ("clips".into(), format!("{:?}:{}", st.sort, st.clip_cat.as_deref().unwrap_or(""))),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", st.draft(Field::Search).is_empty()), String::new()),
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        What::Stage => (format!("stage{}", st.wordless()), stage::list(st)),
        What::Reply => (format!("reply{}", st.answer.as_ref().map_or(0, |a| a.note.id)), String::new()),
        What::Settings(p) => ("settings".into(), if st.draft(Field::Options).trim().is_empty() { format!("{p:?}") } else { "found".into() }),
        w => (format!("{w:?}"), String::new()),
    };
    Key { shell, content }
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Home => home::size(st, sh, ctx),
        What::Start => start::size(st, sh, ctx),
        What::Phone => (start::PHONE_W, start::size(st, sh, ctx).1.max(490.0)),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Update => update::size(st, sh, ctx),
        What::Stage => stage::size(st, ctx),
        What::Reply => bar::reply_size(st, sh),
        What::Pile => pile::size(st),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::size(st, sh, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Tip(t) => {
            let w = t.lines().map(|l| sh.measure(l, 12.5, 400, None).0).fold(0.0, f32::max);
            let more = t.lines().count().saturating_sub(1) as f32 * TIP_LINE;
            (w.min(420.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0 + more)
        }
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

/// Corner radius of the glass.
pub fn radius(st: &State, w: &What, h: f32) -> f32 {
    match w {
        // Round at rest, but never rounder than an open player looks good.
        What::Island(i) if i.of_pill() => (h / 2.0).min(27.0) * (0.2 + 0.8 * st.cfg.island.corner),
        What::Island(_) => (h / 2.0).min(24.0),
        What::Menu(Menu::FolderPop(_) | Menu::SuitePop(_)) => 26.0,
        What::Menu(_) => 18.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        What::Widget(_) | What::Weather | What::Windows(_) => 24.0,
        _ => 28.0,
    }
}

pub fn draw(ui: &mut Ui, w: &What) {
    page(ui, w);
    if matches!(w, What::Home | What::Clips | What::Widget(smooth_core::config::Island::Notifications)) {
        undo_bar(ui, matches!(w, What::Widget(_)));
    }
}
/// What was deleted, and the way back. It lies between the list and what is under it.
fn undo_bar(ui: &mut Ui, low: bool) {
    use smooth_core::i18n::tr;
    const H: f32 = 40.0;
    let Some(n) = ui.st.undo.as_ref().map(|u| u.count()).filter(|n| *n > 0) else { return };
    let (a, c) = (ui.p.area(), ui.c);
    let y = match &mut ui.out.body {
        // The list ends a little higher for as long.
        Some((list, _)) => {
            list.h -= H + 8.0;
            list.bottom() + 8.0
        }
        None => a.bottom() - H - if low { 14.0 } else { 62.0 },
    };
    let (says, back) = (tr("{} deleted").replace("{}", &n.to_string()), tr("Undo"));
    let (sw, bw) = (ui.p.measure(&says, 13.0, 400).ceil() + 4.0, ui.p.measure(back, 13.0, 600).ceil() + 24.0);
    let w = 18.0 + sw + 10.0 + bw + 5.0;
    let mut r = smooth_core::rect(a.cx() - w / 2.0, y, w, H);
    ui.p.fill(r, H / 2.0, c.solid);
    ui.p.fill(r, H / 2.0, c.raised);
    r.cut_left(18.0);
    ui.text(&says, r.cut_left(sw), 13.0, 400, c.text);
    r.cut_left(10.0);
    ui.button(r.cut_left(bw).center(bw, 30.0), None, back, crate::ui::Kind::Primary, Act::Undo);
}
fn page(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Start => start::draw(ui),
        What::Phone => start::draw_phone(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update => update::draw(ui),
        What::Stage => stage::draw(ui),
        What::Reply => bar::reply(ui),
        What::Pile => pile::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            let mut a = a.inset(6.0, 0.0);
            let lines = t.lines().count();
            if lines > 1 {
                a = a.inset(0.0, (a.h - lines as f32 * TIP_LINE) / 2.0);
                for (n, l) in t.lines().enumerate() {
                    ui.center(l, a.cut_top(TIP_LINE), 12.5, 400, if n == 0 { ui.c.text } else { ui.c.dim });
                }
            } else {
                ui.center(t, a, 12.5, 400, ui.c.text)
            }
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home => home::body(ui),
        What::Start => start::body(ui),
        What::Clips => clips::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update => update::body(ui),
        What::Stage => stage::body(ui),
        What::Pile => pile::body(ui),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        What::Menu(m) => menu::body(ui, m),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, &What::Home);
        st.tab = Tab::Todo;
        let todo = key(&st, &What::Home);
        assert_eq!(change(&home, &todo), Change::Content);
        st.month = Some(true);
        assert_eq!(change(&todo, &key(&st, &What::Home)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Settings(Page::General)), &key(&st, &What::Settings(Page::Look))), Change::Content);
        let clips = key(&st, &What::Clips);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips)), Change::Content);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main)), &key(&st, &What::Quick(Quick::Wifi))), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0)), &key(&st, &What::Welcome(1))), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General))), Change::Page);
    }
}
