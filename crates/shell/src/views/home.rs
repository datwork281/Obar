//! The pill's main panel: music, timer, tabs (Calendar, To do, Notifications, Stash).
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::alerts::Row;
use smooth_core::color::Color;
use smooth_core::config::Island;
use smooth_core::date::{clock, countdown, minutes, persian_digits, span, Date, JalaliDate};
use smooth_core::i18n::{capital, jalali_long_date, jalali_month, jalali_month_title, jalali_weekday_short, long_date, month, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};
use std::rc::Rc;

const W: f32 = 472.0;
const PAD: f32 = 18.0;
const TAB_BODY_H: f32 = 384.0;
const TIMELINE_H: f32 = 224.0;
/// The line that says how many events did not fit.
const MORE: f32 = 30.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    // When Notifications has its own dedicated island on the bar, keep Home clean without a redundant Notifications tab.
    let show_notes = h.notifications && !st.cfg.bar.order.contains(&Island::Notifications);
    [(h.todo, Tab::Todo), (show_notes, Tab::Notes), (h.stash, Tab::Stash)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
/// The weeks and what is under them. It does not depend on the day, the month or the way the day is shown, so the panel
/// keeps its size: what the month does not need belongs to the list.
const CALENDAR_BODY: f32 = 6.0 * WEEK + 110.0;
const WEEK: f32 = 38.0;
/// The month and its name, and the names of the days.
const CALENDAR_HEAD: f32 = 34.0 + 22.0 + 8.0;
/// The least there is of it.
pub(super) const WEEK_GRID: f32 = CALENDAR_HEAD + WEEK;

/// The list leaves room for the whole month, the timeline needs that room itself. What is told about one event does too.
fn month_shown(st: &State, ctx: Ctx) -> bool {
    let fits = || super::quick::fits_with_calendar(st, ctx, CALENDAR_HEAD + 6.0 * WEEK);
    st.selected_event.is_none() && st.month.unwrap_or_else(|| !st.cfg.home.timeline && fits())
}
fn weeks(st: &State, month: bool) -> usize {
    if !month {
        return 1;
    }
    if st.cfg.general.calendar.is_jalali() {
        let j = st.day.to_jalali();
        let first = JalaliDate::new(j.y, j.m, 1).to_gregorian();
        let start = first.week_start_day(5);
        return ((first.days() - start.days()) as usize + j.month_len() as usize).div_ceil(7);
    }
    let first = Date::new(st.day.y, st.day.m, 1);
    let start = first.week_start(st.cfg.general.week_starts_monday);
    ((first.days() - start.days()) as usize + first.month_len() as usize).div_ceil(7)
}
fn short_greg_month(m: u8) -> String {
    month(m).chars().take(3).collect()
}

fn is_selected_event(st: &State, item: &AgendaItem) -> bool {
    st.selected_event.as_ref().is_some_and(|(s, t)| *s == item.start && t == &item.title)
}

fn measure_event_detail(sh: &Shared, item: &AgendaItem, card_w: f32) -> f32 {
    let inner_w = (card_w - 28.0).max(120.0);
    let title_w = (inner_w - 42.0).max(80.0);
    let title_h = sh.measure(&item.title, 14.5, 600, Some(title_w)).1.clamp(20.0, 62.0);
    // Top padding (12) + title + gap (8) + chips row (24) + bottom padding (12) + actions row (30 + 10 gap).
    let mut h = 12.0 + title_h + 8.0 + 24.0 + 10.0 + 30.0 + 12.0;
    if !item.place.is_empty() {
        let pw = (inner_w - 22.0).max(80.0);
        let ph = sh.measure(&item.place, 12.5, 400, Some(pw)).1.clamp(18.0, 38.0);
        h += 8.0 + ph;
    }
    if !item.description.is_empty() {
        let desc = item.description.replace('\n', " ");
        let dw = (inner_w - 20.0).max(80.0);
        let dh = sh.measure(&desc, 12.0, 400, Some(dw)).1.clamp(18.0, 96.0);
        h += 8.0 + dh + 16.0;
    }
    h.ceil()
}

fn calendar_body_height(st: &State, sh: &Shared, w: f32) -> f32 {
    let list = st.agenda(st.day);
    if st.cfg.home.timeline {
        let mut h = 0.0;
        if let Some(sel) = list.iter().find(|e| is_selected_event(st, e)) {
            h += measure_event_detail(sh, sel, w) + 10.0;
        }
        let all_day = list.iter().filter(|e| e.all_day).count();
        if all_day > 0 {
            h += all_day as f32 * 36.0 + 6.0;
        }
        h + TIMELINE_H + 4.0
    } else if list.is_empty() {
        110.0
    } else {
        let mut h = 0.0;
        for item in &list {
            let row_h = if !item.place.is_empty() { 50.0 } else { 44.0 };
            h += row_h;
            if is_selected_event(st, item) {
                h += 4.0 + measure_event_detail(sh, item, w) + 6.0;
            }
        }
        h + 4.0
    }
}

struct TodoRow<'a> {
    key: String,
    title: &'a str,
    notes: &'a str,
    due: Option<Date>,
    done: bool,
    toggle_act: Act,
    delete_act: Act,
}

fn collect_todos(st: &State) -> (Vec<TodoRow<'_>>, Vec<TodoRow<'_>>) {
    let (mut active, mut completed) = (vec![], vec![]);
    for (i, t) in st.todos.iter().enumerate() {
        let row = TodoRow { key: format!("l:{i}"), title: &t.text, notes: "", due: None, done: t.done, toggle_act: Act::TodoDone(i), delete_act: Act::TodoDelete(i) };
        if t.done {
            completed.push(row);
        } else {
            active.push(row);
        }
    }
    (active, completed)
}

fn todo_card_height(sh: &Shared, item: &TodoRow<'_>, expanded: bool, w: f32) -> f32 {
    if !expanded {
        return if item.notes.is_empty() { 46.0 } else { 60.0 };
    }
    let inner_w = (w - 58.0).max(120.0);
    let title_h = sh.measure(item.title, 13.5, 600, Some(inner_w)).1.clamp(20.0, 62.0);
    let mut h = 14.0 + title_h + 10.0 + 30.0 + 12.0;
    if !item.notes.is_empty() {
        let note = item.notes.replace('\n', " ");
        let nh = sh.measure(&note, 12.0, 400, Some((inner_w - 16.0).max(80.0))).1.clamp(18.0, 84.0);
        h += 6.0 + nh + 14.0;
    }
    h.ceil() + 6.0
}
fn body_height(st: &State, sh: &Shared, on: Tab, w: f32) -> f32 {
    match on {
        Tab::Calendar => calendar_body_height(st, sh, w),
        Tab::Stash => st.stash.items.len() as f32 * 46.0 + 34.0,
        Tab::Todo => {
            let (active, completed) = collect_todos(st);
            let mut h: f32 = active.iter().map(|t| todo_card_height(sh, t, st.selected_todo.as_deref() == Some(t.key.as_str()), w)).sum();
            if !completed.is_empty() {
                h += 38.0;
                if st.todo_show_done {
                    h += completed.iter().map(|t| todo_card_height(sh, t, st.selected_todo.as_deref() == Some(t.key.as_str()), w)).sum::<f32>();
                }
            }
            h + 6.0
        }
        Tab::Notes => st.note_rows().iter().map(|r| if matches!(r, Row::One(_)) { 62.0 } else { super::widgets::REST }).sum::<f32>() + 34.0,
    }
}

pub fn size(st: &State, _sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let h = &st.cfg.home;
    let mut y = PAD + 50.0 + 12.0;
    if h.media && st.track.is_some() {
        y += 116.0 + 10.0;
    }
    if h.timer {
        y += 52.0 + 10.0;
    }
    if tab(st).is_some() {
        y += 36.0 + 10.0;
        let max_h = (ctx.h - 24.0 - y - PAD).max(240.0);
        y += TAB_BODY_H.min(max_h) + PAD;
    } else {
        y += PAD;
    }
    (W, y.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    let cal = st.cfg.general.calendar;
    let today_str = if cal.is_dual() {
        let t = st.today();
        format!("{}  ·  {} {}", jalali_long_date(t), short_greg_month(t.m), t.d)
    } else if cal.is_jalali() {
        jalali_long_date(st.today())
    } else {
        capital(&long_date(st.today()))
    };
    ui.text(&today_str, rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if h.media && st.track.is_some() {
        media(ui, a.cut_top(116.0));
        a.cut_top(10.0);
    }
    if h.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(10.0);
    }

    if let Some(on) = tab(st) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Calendar => (tr("Calendar"), 0),
                    Tab::Stash => (tr("Clipboard"), 0),
                    Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
            })
            .collect();
        ui.segments(a.cut_top(36.0), &items);
        a.cut_top(10.0);
        draw_tab_list(ui, on, a);
    }
}

/// The head, the names of the days and the weeks shown.
pub(super) fn calendar_grid_height(st: &State, ctx: Ctx) -> f32 {
    CALENDAR_HEAD + weeks(st, month_shown(st, ctx)) as f32 * WEEK
}
pub(super) const CALENDAR_H: f32 = CALENDAR_HEAD + CALENDAR_BODY + 8.0 + 40.0;
/// The row with the time in other cities, and what is under it.
pub(super) const CITIES: f32 = 46.0 + 8.0;
fn cities(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    for ((name, ahead), r) in st.cities.iter().zip(r.columns(st.cities.len(), 8.0)) {
        let (time, apart) = st.city_time(*ahead);
        let name = tr(name);
        ui.p.fill(r, 12.0, c.card);
        let mut a = r.inset(8.0, 5.0);
        ui.text(name, a.cut_top(17.0), 11.5, 400, c.dim);
        let w = ui.p.measure(&time, 13.5, 600) + 5.0;
        ui.text(&time, a.cut_left(w), 13.5, 600, c.text);
        // Another day says more than the hours, and there is no room for both.
        let short = match smooth_core::clocks::day_apart(st.now, *ahead) {
            1 => tr("Tomorrow").to_lowercase(),
            -1 => tr("Yesterday").to_lowercase(),
            _ => smooth_core::clocks::ahead(*ahead),
        };
        ui.text(&short, a, 11.0, 400, c.faint);
        let label = if apart.is_empty() { format!("{name} {time}") } else { format!("{name} {time}, {apart}") };
        ui.spot(r, &label, 12.0, Act::Open(What::Settings(Page::General))).tip = Some(label.clone());
    }
}
/// The month or week, what is on the chosen day, and a line to add to it.
pub(super) fn calendar(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    if super::quick::shows_cities(st, ui.ctx) {
        cities(ui, a.cut_top(CITIES - 8.0));
        a.cut_top(8.0);
    }
    draw_calendar_chrome(ui, &mut a);
    let add_r = a.cut_bottom(a.h.min(40.0));
    a.cut_bottom(a.h.min(8.0));
    let list = st.agenda(st.day);
    if a.h >= 30.0 {
        if st.cfg.home.timeline {
            draw_timeline_body(ui, &mut a, &list, true);
        } else {
            draw_agenda_list_body(ui, &mut a, &list, true);
        }
    }
    let hint = if st.day == st.today() { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(add_r, Field::Agenda, hint, Some(g::ADD), 13.0);
}

fn draw_tab_list(ui: &mut Ui, on: Tab, mut list: Rect) {
    let st = ui.st;
    if on == Tab::Todo {
        ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
        list.cut_bottom(6.0);
    }
    let rows = rows(st, on);
    if rows == 0 {
        match on {
            Tab::Calendar => {}
            Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
            Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
            Tab::Notes if st.notes_denied => {
                ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
            }
            Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
        }
    } else {
        ui.out.body = Some((list, body_height(st, ui.p.shared(), on, list.w)));
    }
}

fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::match_app(source, source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let open = player_target(st, &t.app);
    ui.p.fill_gradient(r, 18.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.p.fill(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    let b = top.cut_right(30.0);
    ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::MIC, tr("Music stage"), Act::Open(What::Stage));
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
    }
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        let line = rect(a.x, a.y + 3.0, a.w, 14.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        ui.text(&countdown(now as i64), keys.cut_left(w), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), keys.cut_right(w), 11.5, 400, c.dim);
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&countdown(left.ceil() as i64), a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        ui.text(if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }, a, 12.5, 400, c.dim);
        return;
    }
    // As wide as the words are in this language and typeface.
    let label = format!("{} {}", tr("Focus"), st.cfg.home.focus_minutes);
    let focus = a.cut_right((ui.p.measure(&label, 13.0, 600) + 50.0).clamp(110.0, 150.0));
    ui.button(focus, Some(g::FOCUS), &label, Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    for n in [15, 5] {
        let short = format!("{n} {}", tr("min"));
        let w = (ui.p.measure(&short, 13.0, 600) + 20.0).clamp(52.0, 90.0);
        ui.button(a.cut_right(w), None, &short, Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} {}", tr("Timer"), tr("min"));
        a.cut_right(6.0);
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Calendar => st.agenda(st.day).len(),
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => {
            let (active, completed) = collect_todos(st);
            active.len() + completed.len()
        }
        Tab::Notes => st.notes.len(),
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

/// The colour of a calendar as words: many are too dark to read on dark glass.
fn ink(c: &smooth_core::color::Palette, col: Color) -> Color {
    if c.dark {
        smooth_core::color::readable(col)
    } else {
        col
    }
}

fn due_label(st: &State, d: Date) -> String {
    let today = st.today();
    let cal = st.cfg.general.calendar;
    if d == today {
        tr("Today").into()
    } else if d == today.add(1) {
        tr("Tomorrow").into()
    } else if cal.is_dual() {
        let j = d.to_jalali();
        format!("\u{200F}{} {} · {} {}", persian_digits(&j.d.to_string()), jalali_month(j.m), short_greg_month(d.m), d.d)
    } else if cal.is_jalali() {
        let j = d.to_jalali();
        format!("\u{200F}{} {}", persian_digits(&j.d.to_string()), jalali_month(j.m))
    } else {
        format!("{} {}", short_greg_month(d.m), d.d)
    }
}

/// Friendly task card: clicking ONLY the circular checkbox toggles done; clicking the card body expands notes & actions.
fn draw_todo_card(ui: &mut Ui, a: &mut Rect, item: &TodoRow<'_>) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let expanded = st.selected_todo.as_deref() == Some(item.key.as_str());
    let h = todo_card_height(ui.p.shared(), item, expanded, a.w);
    let outer = a.cut_top(h);
    let card = outer.inset(0.0, 3.0);
    let bg = if expanded {
        c.raised
    } else if item.done {
        c.well
    } else {
        c.card
    };
    ui.p.fill(card, 12.0, bg);

    // Separate click zones: left 38px is ONLY the checkbox; the rest of the card expands/collapses details.
    let mut r = card;
    let check_zone = r.cut_left(38.0);
    let cb_hit = rect(check_zone.x + 2.0, check_zone.y + 4.0, check_zone.w - 4.0, (check_zone.h - 8.0).min(36.0));
    let cb = cb_hit.center(20.0, 20.0);
    if item.done {
        ui.p.fill(cb, 10.0, c.accent);
        ui.p.icon(g::CHECK, cb, 11.5, c.on_accent);
    } else {
        ui.p.stroke(cb, 10.0, 1.8, c.dim);
    }
    let cs = ui.spot(cb_hit, if item.done { tr("Restore") } else { tr("Mark done") }, 10.0, item.toggle_act.clone());
    cs.role = Role::Toggle(item.done);
    cs.tip = Some(if item.done { tr("Restore") } else { tr("Mark done") }.into());

    if !expanded {
        let mut body = r.inset(0.0, 2.0);
        let del_r = body.cut_right(30.0).center(24.0, 24.0);
        let mut due_w = 0.0;
        let due_badge = item.due.map(|due| {
            let lbl = due_label(st, due);
            let w = (ui.p.measure(&lbl, 11.0, 600) + 14.0).clamp(44.0, 96.0);
            due_w = w + 6.0;
            (due, lbl, w)
        });
        let hit_body = rect(body.x, card.y, body.w, card.h);
        ui.spot(hit_body, item.title, 12.0, Act::TodoSelect(Some(item.key.clone())));
        ui.icon_button(del_r, g::CLOSE, tr("Delete"), item.delete_act.clone()).tip = Some(tr("Delete").into());
        if let Some((due, lbl, w)) = due_badge {
            let badge = body.cut_right(w).center(w, 20.0);
            let (bg, fg) = if !item.done && due < today {
                (c.bad.alpha(0.18), c.bad)
            } else if !item.done && due == today {
                (c.accent.alpha(0.18), c.accent)
            } else {
                (c.track, c.dim)
            };
            ui.p.fill(badge, 7.0, bg);
            ui.center(&lbl, badge, 11.0, 600, fg);
            body.cut_right(6.0);
        }
        let col = if item.done { c.dim } else { c.text };
        if item.notes.is_empty() {
            ui.text(item.title, body, 13.0, if item.done { 400 } else { 500 }, col);
        } else {
            ui.text(item.title, rect(body.x, body.y + 6.0, body.w, 19.0), 13.0, if item.done { 400 } else { 500 }, col);
            let note = item.notes.replace('\n', " ");
            ui.text(&note, rect(body.x, body.y + 27.0, body.w, 16.0), 11.5, 400, c.faint);
        }
        return;
    }

    // Expanded view: full wrapped title, full notes card, due badge, and explicit Done/Restore + Delete actions.
    let mut inner = rect(r.x, card.y + 8.0, (r.w - 12.0).max(80.0), card.h - 16.0);
    let title_h = ui.p.shared().measure(item.title, 13.5, 600, Some(inner.w)).1.clamp(20.0, 62.0);
    let title_r = inner.cut_top(title_h);
    ui.spot(title_r, item.title, 8.0, Act::TodoSelect(None));
    ui.p.text(item.title, title_r, smooth_compose::TextStyle { size: 13.5, weight: 600, align: Align::Left, color: if item.done { c.dim } else { c.text }, wrap: true });

    if !item.notes.is_empty() {
        inner.cut_top(6.0);
        let note = item.notes.replace('\n', " ");
        let nh = ui.p.shared().measure(&note, 12.0, 400, Some((inner.w - 16.0).max(80.0))).1.clamp(18.0, 84.0);
        let nbox = inner.cut_top(nh + 14.0);
        ui.p.fill(nbox, 9.0, if c.dark { Color::BLACK.alpha(0.22) } else { c.track });
        ui.p.text(&note, nbox.inset(8.0, 7.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
    }

    inner.cut_top(10.0);
    let mut acts = inner.cut_top(28.0);
    let toggle_lbl = if item.done { tr("Restore") } else { tr("Mark done") };
    let tw = (ui.p.measure(toggle_lbl, 13.0, 600) + 46.0).clamp(108.0, 160.0);
    ui.button(acts.cut_left(tw), Some(if item.done { g::RESTART } else { g::CHECK }), toggle_lbl, if item.done { Kind::Normal } else { Kind::Primary }, item.toggle_act.clone());
    acts.cut_left(8.0);
    if let Some(due) = item.due {
        let lbl = due_label(st, due);
        let dw = (ui.p.measure(&lbl, 11.0, 600) + 16.0).clamp(48.0, 100.0);
        let badge = acts.cut_left(dw).center(dw, 22.0);
        let (bg, fg) = if !item.done && due < today {
            (c.bad.alpha(0.18), c.bad)
        } else if !item.done && due == today {
            (c.accent.alpha(0.18), c.accent)
        } else {
            (c.track, c.dim)
        };
        ui.p.fill(badge, 8.0, bg);
        ui.center(&lbl, badge, 11.0, 600, fg);
    }
    ui.icon_button(acts.cut_right(28.0).center(26.0, 26.0), g::DELETE, tr("Delete"), item.delete_act.clone()).tip = Some(tr("Delete").into());
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    match t {
        Tab::Calendar => {
            let list = st.agenda(st.day);
            if st.cfg.home.timeline {
                draw_timeline_body(ui, &mut a, &list, false);
            } else {
                draw_agenda_list_body(ui, &mut a, &list, false);
            }
        }
        Tab::Stash => {
            let h = 46.0;
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            let (active, completed) = collect_todos(st);
            for item in &active {
                draw_todo_card(ui, &mut a, item);
            }
            if !completed.is_empty() {
                a.cut_top(6.0);
                let mut hdr = a.cut_top(30.0);
                ui.spot(hdr, tr("Completed"), 10.0, Act::TodoToggleDoneFilter).role = Role::Toggle(st.todo_show_done);
                hdr.cut_left(6.0);
                ui.p.icon(if st.todo_show_done { g::DOWN } else { g::RIGHT }, hdr.cut_left(16.0), 10.5, c.dim);
                hdr.cut_left(6.0);
                let lbl = tr("Completed");
                let lw = ui.p.measure(lbl, 12.5, 600) + 6.0;
                ui.text(lbl, hdr.cut_left(lw), 12.5, 600, c.dim);
                hdr.cut_left(4.0);
                let cnt = completed.len().to_string();
                let cw = (ui.p.measure(&cnt, 11.0, 600) + 14.0).max(22.0);
                let cr = hdr.cut_left(cw).center(cw, 19.0);
                ui.p.fill(cr, 9.5, c.track);
                ui.center(&cnt, cr, 11.0, 600, c.dim);
                a.cut_top(2.0);
                if st.todo_show_done {
                    for item in &completed {
                        draw_todo_card(ui, &mut a, item);
                    }
                }
            }
        }
        Tab::Notes => {
            let h = 62.0;
            for row in st.note_rows() {
                let n = match row {
                    Row::One(i) => &st.notes[i],
                    Row::Rest { first, n, open } => {
                        super::widgets::rest(ui, a.cut_top(super::widgets::REST), &st.notes[first], n, open);
                        continue;
                    }
                };
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                if n.reply.is_some() {
                    ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::REPLY, tr("Reply"), Act::NoteReply(n.id)).tip = Some(tr("Reply").into());
                }
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
            ui.button(a.center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
        }
    }
}

fn draw_calendar_chrome(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let month = month_shown(st, ui.ctx);
    let cal = st.cfg.general.calendar;
    let jalali = cal.is_jalali();
    let dual = cal.is_dual();
    let monday = st.cfg.general.week_starts_monday;
    let today = st.today();
    let jday = st.day.to_jalali();
    let mut head = a.cut_top(34.0);
    let step = |n: i64| {
        let next = if month {
            if jalali {
                jday.add_months(n as i32).to_gregorian()
            } else {
                st.day.add_months(n as i32)
            }
        } else {
            st.day.add(n * 7)
        };
        Act::Day(next)
    };
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    let mode_lbl = if st.cfg.home.timeline { tr("List") } else { tr("Timeline") };
    let mode_gl = if st.cfg.home.timeline { g::CALENDAR } else { g::CLOCK };
    let mb = head.cut_right(30.0).center(28.0, 28.0);
    if st.cfg.home.timeline {
        ui.p.fill(mb, 9.0, c.accent.alpha(0.18));
    }
    let ms = ui.icon_button(mb, mode_gl, mode_lbl, Act::Set(Rc::new(|c| c.home.timeline ^= true)));
    ms.tip = Some(mode_lbl.into());
    if st.day != today {
        ui.button(head.cut_right(64.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = if jalali { jalali_month_title(jday) } else { smooth_core::i18n::month_year(st.day) };
    let w = ui.p.measure(&title, 14.0, 600) + 34.0;
    let mut t = head.cut_left(w);
    ui.spot(t.inset(-4.0, 3.0), tr("Whole month"), 9.0, Act::Month(!month)).role = Role::Toggle(month);
    ui.p.icon(g::DOWN, t.cut_right(20.0), 10.0, c.dim);
    ui.text(&title, t, 14.0, 600, c.text);

    let first = if jalali {
        let anchor = if month { JalaliDate::new(jday.y, jday.m, 1).to_gregorian() } else { st.day };
        anchor.week_start_day(5)
    } else {
        if month { Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(monday)
    };
    if dual && head.w > 46.0 {
        let span_first = if month { JalaliDate::new(jday.y, jday.m, 1).to_gregorian() } else { first };
        let span_last = if month { JalaliDate::new(jday.y, jday.m, jday.month_len()).to_gregorian() } else { first.add(6) };
        let greg_span = if span_first.m == span_last.m {
            format!("{} {}", short_greg_month(span_first.m), span_first.y)
        } else if span_first.y == span_last.y {
            format!("{} – {} {}", short_greg_month(span_first.m), short_greg_month(span_last.m), span_first.y)
        } else {
            format!("{} – {}", short_greg_month(span_first.m), short_greg_month(span_last.m))
        };
        head.cut_left(4.0);
        ui.text(&greg_span, head, 11.5, 400, c.faint);
    }

    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        let wday = first.add(i as i64).weekday();
        let name = if jalali { jalali_weekday_short(wday) } else { weekday_short(wday).trim_end_matches('.') };
        ui.center(name, r, 11.5, 400, c.faint);
    }
    for week in 0..weeks(st, month) {
        for (i, r) in a.cut_top(WEEK).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let dj = jalali.then(|| d.to_jalali());
            let on = d == st.day;
            let q = r.center(if dual { 40.0 } else { 35.0 }, 36.0);
            if on {
                ui.p.fill(q, 11.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 11.0, 1.5, c.accent);
            }
            let outside = if let Some(dj) = dj { month && dj.m != jday.m } else { month && d.m != st.day.m };
            let col = if on {
                c.on_accent
            } else if outside {
                c.faint
            } else {
                c.text
            };
            let day_num = if let Some(dj) = dj { persian_digits(&dj.d.to_string()) } else { d.d.to_string() };
            if dual {
                ui.center(&day_num, rect(q.x, q.y + 3.0, q.w - 6.0, q.h - 10.0), 13.0, 600, col);
                let gcol = if on { c.on_accent.alpha(0.78) } else { c.faint };
                ui.right(&d.d.to_string(), rect(q.right() - 16.0, q.y + 2.0, 13.0, 11.0), 8.5, 500, gcol);
            } else {
                ui.center(&day_num, rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 13.0, 600, col);
            }
            let day_events = st.agenda(d);
            let n = day_events.len().min(3);
            for (k, ev) in day_events.iter().take(n).enumerate() {
                let dot_col = if on { c.on_accent } else { ev.color.unwrap_or(c.accent) };
                ui.p.circle(q.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, q.bottom() - 5.5, 1.8, dot_col);
            }
            let spot_label = if dual {
                format!("{} · {}", jalali_long_date(d), long_date(d))
            } else if jalali {
                jalali_long_date(d)
            } else {
                long_date(d)
            };
            ui.spot(q, &spot_label, 11.0, Act::Day(d)).role = Role::Radio(on);
        }
    }
    a.cut_top(8.0);
}

fn draw_agenda_list_body(ui: &mut Ui, a: &mut Rect, list: &[AgendaItem], clamp: bool) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    if list.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h.min(110.0)), g::CALENDAR, tr("Nothing planned"), "");
        return;
    }
    let row = |item: &AgendaItem| if item.place.is_empty() { 44.0 } else { 50.0 };
    for (n, item) in list.iter().enumerate() {
        let row_h = row(item);
        // The last line says what did not fit.
        let last = n + 1 == list.len();
        if clamp && (a.h < row_h || !last && a.h < row_h + MORE && a.h < list[n..].iter().map(row).sum::<f32>()) {
            let r = a.cut_top(a.h.min(MORE)).inset(0.0, 2.0);
            // A week leaves room for more of them, and the timeline has room for all.
            let act = if month_shown(st, ui.ctx) { Act::Month(false) } else { Act::Set(Rc::new(|c| c.home.timeline = true)) };
            ui.button(r, None, &tr("{} more events").replace("{}", &(list.len() - n).to_string()), Kind::Quiet, act);
            break;
        }
        let mut r = a.cut_top(row_h).inset(0.0, 2.5);
        let past = if item.all_day { st.day < today } else { item.end.max(item.start) < st.now };
        let ongoing = !item.all_day && item.start <= st.now && item.end.max(item.start + 60) > st.now;
        let selected = is_selected_event(st, item);
        let ev_col = item.color.unwrap_or(c.accent);
        ui.p.fill(
            r,
            12.0,
            if selected {
                if c.dark {
                    c.raised
                } else {
                    ev_col.alpha(0.18)
                }
            } else if ongoing {
                ev_col.alpha(0.15)
            } else {
                c.card
            },
        );
        ui.spot(r, &item.title, 12.0, Act::EventSelect(Some((item.start, item.title.clone()))));
        ui.p.fill(rect(r.x + 7.0, r.y + 7.0, 3.8, r.h - 14.0), 1.9, if past { c.faint } else { ev_col });
        r.cut_left(18.0);

        let time_col = r.cut_left(68.0);
        if item.all_day {
            let b = time_col.center(58.0, 20.0);
            ui.p.fill(b, 7.0, ev_col.alpha(0.18));
            ui.center(tr("All day"), b, 10.5, 600, if past { c.dim } else { ink(&c, ev_col) });
        } else if item.end > item.start {
            ui.text(&clock(minutes(item.start), st.h24()), rect(time_col.x, time_col.y + 5.0, time_col.w, 16.0), 12.0, 600, if ongoing { ink(&c, ev_col) } else { c.text });
            ui.text(&clock(minutes(item.end), st.h24()), rect(time_col.x, time_col.y + 21.0, time_col.w, 15.0), 10.5, 400, c.faint);
        } else {
            ui.text(&clock(minutes(item.start), st.h24()), time_col, 12.0, 600, if ongoing { ink(&c, ev_col) } else { c.dim });
        }
        r.cut_left(4.0);

        if let Some(k) = item.own {
            ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(k));
        }
        if ongoing {
            let nw = ui.p.measure(tr("Now"), 10.5, 600) + 12.0;
            let nb = r.cut_right(nw).center(nw, 19.0);
            ui.p.fill(nb, 7.0, ev_col);
            ui.center(tr("Now"), nb, 10.5, 600, c.on_accent);
            r.cut_right(6.0);
        } else if !item.link.is_empty() {
            let meet = is_meeting_link(&item.link);
            ui.p.icon(if meet { g::CAMERA } else { g::GLOBE }, r.cut_right(22.0), 12.0, ev_col.alpha(0.85));
            r.cut_right(4.0);
        }
        r.cut_right(6.0);
        if item.place.is_empty() {
            ui.text(&item.title, r, 13.0, if ongoing { 600 } else { 500 }, if past { c.dim } else { c.text });
        } else {
            ui.text(&item.title, rect(r.x, r.y + 5.0, r.w, 19.0), 13.0, if ongoing { 600 } else { 500 }, if past { c.dim } else { c.text });
            ui.text(&item.place, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.faint);
        }

        if selected {
            let dh = measure_event_detail(ui.p.shared(), item, ui.p.area().w);
            if !clamp || a.h >= dh + 4.0 {
                a.cut_top(4.0);
                draw_event_detail(ui, a.cut_top(dh), item);
                a.cut_top(6.0);
            }
        }
    }
}

fn draw_timeline_body(ui: &mut Ui, a: &mut Rect, list: &[AgendaItem], clamp: bool) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let all_day: Vec<&AgendaItem> = list.iter().filter(|e| e.all_day).collect();
    let timed: Vec<&AgendaItem> = list.iter().filter(|e| !e.all_day).collect();
    let sel_ev = list.iter().find(|e| is_selected_event(st, e));

    // Show selected event's full detail card right at the top so clicking any block opens it immediately in view.
    if let Some(sel) = sel_ev {
        let dh = measure_event_detail(ui.p.shared(), sel, a.w);
        if !clamp || a.h >= dh + 96.0 {
            draw_event_detail(ui, a.cut_top(dh), sel);
            a.cut_top(10.0);
        }
    }

    // Show ALL all-day events as full-width colored rows (zero limit, zero 140px truncation).
    if !all_day.is_empty() {
        for item in &all_day {
            if clamp && a.h < 120.0 {
                break;
            }
            let col = item.color.unwrap_or(c.accent);
            let sel = is_selected_event(st, item);
            let mut r = a.cut_top(34.0).inset(0.0, 2.0);
            ui.p.fill(r, 10.0, col.alpha(if sel { 0.30 } else { 0.16 }));
            ui.p.fill(rect(r.x + 5.0, r.y + 5.0, 3.5, r.h - 10.0), 1.7, col);
            ui.spot(r, &item.title, 10.0, Act::EventSelect(Some((item.start, item.title.clone()))));
            r.cut_left(15.0);
            let tag_w = ui.p.measure(tr("All day"), 10.5, 600) + 14.0;
            let tag = r.cut_right(tag_w).center(tag_w - 4.0, 18.0);
            ui.p.fill(tag, 6.0, col.alpha(0.22));
            ui.center(tr("All day"), tag, 10.5, 600, ink(&c, col));
            r.cut_right(6.0);
            ui.text(&item.title, r, 12.5, 600, c.text);
        }
        a.cut_top(6.0);
    }

    let tl_h = if clamp { a.h.max(110.0) } else { TIMELINE_H };
    let box_r = a.cut_top(tl_h);
    ui.p.fill(box_r, 14.0, c.card);
    let inner = box_r.inset(10.0, 10.0);
    let (mut start_h, mut end_h) = if timed.is_empty() {
        (8i64, 21i64)
    } else {
        let mut lo = 23i64;
        let mut hi = 1i64;
        for e in &timed {
            let sm = minutes(e.start);
            let em = if e.end > e.start { minutes(e.end) } else { sm + 45 };
            lo = lo.min((sm / 60).clamp(0, 23));
            hi = hi.max(((em + 59) / 60).clamp(1, 24));
        }
        if st.day == today {
            let cur_h = minutes(st.now) / 60;
            lo = lo.min(cur_h.clamp(0, 23));
            hi = hi.max((cur_h + 1).clamp(1, 24));
        }
        let s = (lo - 1).max(0);
        let e = (hi + 1).min(24).max((s + 6).min(24));
        (s, e)
    };
    if end_h - start_h < 4 {
        start_h = (end_h - 4).max(0);
        end_h = (start_h + 4).min(24);
    }
    let min_from = (start_h * 60) as f32;
    let min_span = ((end_h - start_h).max(4) * 60) as f32;
    let y_of = |m: f32| inner.y + ((m - min_from) / min_span).clamp(0.0, 1.0) * inner.h;

    let step_h = ((end_h - start_h) as f32 / 4.0).ceil().max(1.0) as i64;
    let track_x = inner.x + 54.0;
    let track_w = (inner.w - 56.0).max(40.0);
    let mut h = start_h;
    while h <= end_h {
        let y = y_of((h * 60) as f32);
        ui.p.fill(rect(track_x, y, track_w, 1.0), 0.0, c.line);
        let lbl = clock((h % 24) * 60, st.h24());
        ui.text(&lbl, rect(inner.x, y - 7.0, 50.0, 14.0), 10.5, 400, c.faint);
        h += step_h;
    }

    if timed.is_empty() {
        ui.center(tr("Nothing planned"), rect(track_x, inner.y, track_w, inner.h), 12.5, 400, c.dim);
    } else {
        // Visual-pixel greedy lane assignment so blocks never overlap vertically.
        let mut lane_bottoms: Vec<f32> = vec![];
        let mut assigned: Vec<(usize, &AgendaItem, i64, f32, f32)> = vec![];
        for e in &timed {
            let sm = minutes(e.start);
            let em = if e.end > e.start { minutes(e.end).max(sm + 25) } else { sm + 45 };
            let y0 = y_of(sm as f32) + 1.0;
            let y1 = y_of(em as f32) - 1.0;
            let bh = (y1 - y0).max(24.0).min((inner.bottom() - y0).max(18.0));
            let lane = lane_bottoms.iter().position(|&bot| bot + 3.0 <= y0).unwrap_or_else(|| {
                lane_bottoms.push(0.0);
                lane_bottoms.len() - 1
            });
            lane_bottoms[lane] = y0 + bh;
            assigned.push((lane, e, sm, y0, bh));
        }
        let lanes = lane_bottoms.len().max(1) as f32;
        let col_w = (track_w - (lanes - 1.0) * 5.0) / lanes;
        for (lane, e, sm, y0, bh) in assigned {
            let r = rect(track_x + lane as f32 * (col_w + 5.0), y0, col_w, bh);
            let col = e.color.unwrap_or(c.accent);
            let sel = is_selected_event(st, e);
            ui.p.fill(r, 8.0, col.alpha(if sel { 0.36 } else { 0.20 }));
            ui.p.fill(rect(r.x + 3.0, r.y + 3.0, 3.2, (r.h - 6.0).max(4.0)), 1.6, col);
            ui.spot(r, &e.title, 8.0, Act::EventSelect(Some((e.start, e.title.clone()))));
            let mut tx = rect(r.x + 10.0, r.y + 2.0, (r.w - 14.0).max(10.0), (r.h - 4.0).max(16.0));
            // Separate time column from title so RTL Persian titles and LTR times never scramble.
            if tx.w > 145.0 {
                let ts = clock(sm, st.h24());
                let tw = (ui.p.measure(&ts, 11.0, 600) + 8.0).min(64.0);
                ui.text(&ts, rect(tx.x, tx.y, tw, tx.h.min(18.0)), 11.0, 600, col);
                tx.cut_left(tw + 2.0);
            }
            ui.text(&e.title, rect(tx.x, tx.y, tx.w, tx.h.min(18.0)), 12.0, 600, c.text);
            if r.h >= 38.0 && !e.place.is_empty() {
                ui.text(&e.place, rect(r.x + 10.0, r.y + 20.0, (r.w - 14.0).max(10.0), 15.0), 10.5, 400, c.dim);
            }
        }
    }

    if st.day == today {
        let cur_m = minutes(st.now) as f32;
        if cur_m >= min_from && cur_m <= min_from + min_span {
            let y = y_of(cur_m);
            ui.p.fill(rect(track_x, y - 0.85, track_w, 1.7), 0.85, c.bad);
            ui.p.circle(track_x, y, 3.8, c.bad);
        }
    }
}

fn is_meeting_link(link: &str) -> bool {
    link.contains("meet.google.com") || link.contains("zoom.us") || link.contains("teams.microsoft.com")
}

fn draw_event_detail(ui: &mut Ui, r: Rect, item: &AgendaItem) {
    let (st, c) = (ui.st, ui.c);
    let ev_col = item.color.unwrap_or(c.accent);
    let ongoing = !item.all_day && item.start <= st.now && item.end.max(item.start + 60) > st.now;
    ui.p.fill_gradient(r, 15.0, &[(0.0, ev_col.alpha(0.18)), (1.0, c.card)], false);

    let mut a = r.inset(14.0, 12.0);
    // Header: colored accent bar + full wrapped title + circular close button.
    let title_w = (a.w - 42.0).max(80.0);
    let title_h = ui.p.shared().measure(&item.title, 14.5, 600, Some(title_w)).1.clamp(20.0, 62.0);
    let mut head = a.cut_top(title_h);
    let close_r = rect(head.right() - 26.0, head.y - 2.0, 26.0, 26.0);
    ui.p.fill(close_r, 13.0, c.track);
    ui.icon_button(close_r, g::CLOSE, tr("Close"), Act::EventSelect(None));
    head.cut_right(32.0);
    ui.p.fill(rect(head.x, head.y + 2.0, 4.0, (title_h - 4.0).max(14.0)), 2.0, ev_col);
    head.cut_left(10.0);
    ui.p.text(&item.title, head, smooth_compose::TextStyle { size: 14.5, weight: 600, align: Align::Left, color: c.text, wrap: true });

    // Metadata pills row: Time + Duration + Ongoing badge.
    a.cut_top(8.0);
    let mut chips = a.cut_top(24.0);
    let when = if item.all_day {
        tr("All day").to_string()
    } else if item.end > item.start {
        format!("{} – {}", clock(minutes(item.start), st.h24()), clock(minutes(item.end), st.h24()))
    } else {
        clock(minutes(item.start), st.h24())
    };
    let tw = (ui.p.measure(&when, 11.5, 600) + 32.0).min(chips.w);
    let mut time_chip = chips.cut_left(tw);
    ui.p.fill(time_chip, 8.0, ev_col.alpha(0.20));
    time_chip.cut_left(7.0);
    ui.p.icon(g::CLOCK, time_chip.cut_left(14.0), 11.5, ev_col);
    time_chip.cut_left(5.0);
    ui.text(&when, time_chip, 11.5, 600, ev_col);
    chips.cut_left(6.0);

    if !item.all_day && item.end > item.start {
        let dur = span(item.end - item.start);
        let dw = (ui.p.measure(&dur, 11.5, 600) + 16.0).min(chips.w);
        if dw >= 32.0 {
            let dc = chips.cut_left(dw);
            ui.p.fill(dc, 8.0, c.track);
            ui.center(&dur, dc, 11.5, 600, c.dim);
            chips.cut_left(6.0);
        }
    }
    if ongoing {
        let nw = (ui.p.measure(tr("Now"), 11.0, 600) + 14.0).min(chips.w);
        if nw >= 28.0 {
            let nc = chips.cut_left(nw);
            ui.p.fill(nc, 8.0, ev_col);
            ui.center(tr("Now"), nc, 11.0, 600, c.on_accent);
        }
    }

    // Location row.
    if !item.place.is_empty() {
        a.cut_top(8.0);
        let pw = (a.w - 22.0).max(80.0);
        let ph = ui.p.shared().measure(&item.place, 12.5, 400, Some(pw)).1.clamp(18.0, 38.0);
        let mut loc = a.cut_top(ph);
        ui.p.icon(g::PLACE, rect(loc.x, loc.y + 1.0, 16.0, 16.0), 13.0, ev_col);
        loc.cut_left(22.0);
        ui.p.text(&item.place, loc, smooth_compose::TextStyle { size: 12.5, weight: 400, align: Align::Left, color: c.text, wrap: true });
    }

    // Recessed description card.
    if !item.description.is_empty() {
        a.cut_top(8.0);
        let desc = item.description.replace('\n', " ");
        let dw = (a.w - 20.0).max(80.0);
        let dh = ui.p.shared().measure(&desc, 12.0, 400, Some(dw)).1.clamp(18.0, 96.0);
        let dbox = a.cut_top(dh + 16.0);
        ui.p.fill(dbox, 10.0, if c.dark { Color::BLACK.alpha(0.22) } else { c.track });
        ui.p.text(&desc, dbox.inset(10.0, 8.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
    }

    // Bottom action bar.
    a.cut_top(10.0);
    let mut actions = a.cut_top(30.0);
    if !item.link.is_empty() {
        let meet = is_meeting_link(&item.link);
        let lbl = if meet { tr("Join meeting") } else { tr("Open in Calendar") };
        let gl = if meet { g::CAMERA } else { g::GLOBE };
        let bw = (ui.p.measure(lbl, 13.0, 600) + 46.0).clamp(108.0, 200.0).min(actions.w);
        ui.button(actions.cut_left(bw), Some(gl), lbl, Kind::Primary, Act::Url(item.link.clone()));
        actions.cut_left(8.0);
    }
    let copy_text = [item.title.as_str(), when.as_str(), item.place.as_str(), item.link.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    let cw = (ui.p.measure(tr("Copy"), 13.0, 600) + 46.0).clamp(68.0, 120.0).min(actions.w);
    ui.button(actions.cut_left(cw), Some(g::COPY), tr("Copy"), Kind::Normal, Act::Copy(copy_text));
    if let Some(k) = item.own {
        let dr = actions.cut_right(30.0).center(28.0, 28.0);
        ui.icon_button(dr, g::DELETE, tr("Delete"), Act::EventDelete(k));
    }
}
