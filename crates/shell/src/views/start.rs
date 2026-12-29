//! Start and search are one panel: typing turns the first into the second.
use super::bar;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::StartIconSize;
use smooth_core::families::{self, Entry, Row};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

const PAD: f32 = 20.0;
const SEARCH_H: f32 = 42.0;
const FOOTER_H: f32 = 40.0;
pub const PHONE_GAP: f32 = 12.0;
pub const PHONE_W: f32 = 264.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;
/// The name of a part of the results.
const HEAD: f32 = 22.0;

/// The letters at the side of the list.
const RAIL: f32 = 26.0;

struct Metrics {
    tile_w: f32,
    tile_h: f32,
    icon: f32,
    folder_box: f32,
    mini: f32,
    font: f32,
}
fn metrics(st: &State) -> Metrics {
    match st.cfg.search.start_icon_size {
        StartIconSize::Compact => Metrics { tile_w: 80.0, tile_h: 82.0, icon: 32.0, folder_box: 40.0, mini: 14.0, font: 11.0 },
        StartIconSize::Normal => Metrics { tile_w: 90.0, tile_h: 92.0, icon: 40.0, folder_box: 48.0, mini: 18.0, font: 11.5 },
        StartIconSize::Large => Metrics { tile_w: 104.0, tile_h: 102.0, icon: 48.0, folder_box: 56.0, mini: 22.0, font: 12.0 },
    }
}
/// Whether the separate floating Phone Link companion panel should slide out beside Start.
pub fn show_phone(st: &State, ctx: Ctx) -> bool {
    st.cfg.search.phone_link && st.phone.connected && !searching(st) && ctx.w >= panel_width(st, ctx) + PHONE_GAP + PHONE_W + 24.0
}
fn cols(st: &State) -> usize {
    st.cfg.search.start_cols.clamp(6, 10) as usize
}
fn panel_width(st: &State, ctx: Ctx) -> f32 {
    let m = metrics(st);
    (cols(st) as f32 * m.tile_w + PAD * 2.0 + 8.0 + RAIL).max(if st.cfg.search.quick_in_start { 760.0 } else { 640.0 }).min(ctx.w - 32.0)
}

fn header_h(_st: &State) -> f32 {
    SEARCH_H
}

/// Whether two app identifiers refer to the same app (case-insensitive ID or resolved executable target).
pub fn same_app(st: &State, a: &str, b: &str) -> bool {
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    fn norm<'a>(st: &'a State, s: &'a str) -> &'a str {
        if let Some(app) = st.app(s).or_else(|| st.apps.iter().find(|x| x.id.eq_ignore_ascii_case(s))) {
            if !app.target.is_empty() {
                return app.target.as_str();
            }
            return app.id.as_str();
        }
        s
    }
    norm(st, a).eq_ignore_ascii_case(norm(st, b))
}

/// What is pinned in Start (excluding apps already placed inside folders): the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    let mut v = match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    };
    if !st.cfg.bar.start_folders.is_empty() {
        v.retain(|id| !st.cfg.bar.start_folders.iter().any(|f| f.apps.iter().any(|a| same_app(st, a, id))));
    }
    v
}
/// Whether an app is pinned in Start, by itself or in a folder.
pub fn in_start(st: &State, id: &str) -> bool {
    pinned(st).iter().any(|p| same_app(st, p, id)) || st.cfg.bar.start_folders.iter().any(|f| f.apps.iter().any(|a| same_app(st, a, id)))
}

fn listed(st: &State) -> &[smooth_platform::apps::App] {
    &st.apps
}
/// Separate Windows 11-inspired Phone Link companion glass panel that springs out from behind Start.
pub fn draw_phone(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let p = &st.phone;
    let mut a = ui.p.area().inset(18.0, 18.0);

    // Footer aligned cleanly with Start's bottom bar.
    let mut foot = a.cut_bottom(FOOTER_H);
    a.cut_bottom(8.0);
    let set_btn = foot.cut_right(34.0).center(32.0, 32.0);
    ui.icon_button(set_btn, g::SETTINGS, tr("Phone Link settings"), Act::Url(p.settings_url.clone())).tip = Some(tr("Phone Link settings").into());
    if let Some(screen_url) = &p.screen_url {
        foot.cut_right(4.0);
        let scr_btn = foot.cut_right(34.0).center(32.0, 32.0);
        ui.icon_button(scr_btn, g::CAST, tr("Phone screen"), Act::Url(screen_url.clone())).tip = Some(tr("Phone screen").into());
    }
    foot.cut_right(6.0);
    ui.button(foot.inset(0.0, 3.0), Some(g::MOBILE), tr("Open"), Kind::Normal, Act::Url(p.open_url.clone())).tip = Some(tr("Open Phone Link").into());

    // Windows 11-style centered phone hero: sleek phone silhouette/preview + centered name + compact status strip.
    let hero = a.cut_top(134.0);
    let head_url = p.screen_url.clone().unwrap_or_else(|| p.open_url.clone());
    let head_tip = if p.screen_url.is_some() { tr("Phone screen") } else { tr("Open Phone Link") };
    ui.spot(hero, head_tip, 16.0, Act::Url(head_url)).tip = Some(head_tip.into());
    let mut h = hero;
    let bezel = h.cut_top(72.0).center(42.0, 70.0);
    ui.p.fill(bezel, 10.0, c.well);
    if let Some(bmp) = &p.screen_thumb {
        ui.p.image(bmp, bezel.inset(2.0, 2.0), 8.0, 1.0);
    } else {
        ui.p.icon(g::MOBILE, bezel, 22.0, c.accent);
    }
    h.cut_top(8.0);
    let title = if p.device_name.is_empty() { tr("Phone Link") } else { p.device_name.as_str() };
    ui.center(title, h.cut_top(22.0), 14.5, 600, c.text);
    h.cut_top(4.0);
    let status_r = h.cut_top(22.0);
    // Compact centered status pills (connected dot, Bluetooth, battery %).
    let pct_s = p.battery.map(|pct| format!("{pct}%"));
    let mut total_w = 14.0; // connected indicator
    if p.bluetooth {
        total_w += 22.0;
    }
    if let Some(s) = &pct_s {
        total_w += ui.p.measure(s, 11.5, 600) + 26.0;
    }
    let mut strip = status_r.center(total_w.min(status_r.w), 22.0);
    let dot_r = strip.cut_left(14.0);
    ui.p.circle(dot_r.cx(), dot_r.cy(), 4.5, if p.connected { c.good } else { c.faint });
    if p.bluetooth {
        strip.cut_left(4.0);
        ui.p.icon(g::BLUETOOTH, strip.cut_left(18.0), 12.5, c.dim);
    }
    if let (Some(pct), Some(s)) = (p.battery, pct_s) {
        strip.cut_left(6.0);
        let idx = ((pct as usize + 5) / 10).min(10);
        let bcol = if pct <= 15 {
            c.bad
        } else if pct >= 80 {
            c.good
        } else {
            c.dim
        };
        ui.p.icon(g::BATTERY[idx], strip.cut_left(16.0), 13.0, bcol);
        strip.cut_left(4.0);
        ui.text(&s, strip, 11.5, 600, c.dim);
    }

    // Clean Windows 11-style vertical quick actions list (borderless hover rows).
    a.cut_top(10.0);
    let actions = [
        (g::MESSAGE, tr("Messages"), tr("View and send messages"), &p.messages_url),
        (g::PHONE, tr("Calls"), tr("Open dialer and calls"), &p.calls_url),
        (g::PICTURE, tr("Photos"), tr("Browse recent photos"), &p.photos_url),
        (g::SHARE, tr("Send files"), tr("Send files to your phone"), &p.files_url),
    ];
    for (gl, label, tip, url) in actions {
        let mut row = a.cut_top(38.0).inset(0.0, 1.0);
        let sp = ui.spot(row, label, 11.0, Act::Url((*url).clone()));
        sp.tip = Some(tip.into());
        row.cut_left(10.0);
        ui.p.icon(gl, row.cut_left(22.0), 15.5, c.accent);
        row.cut_left(10.0);
        ui.text(label, row, 13.0, 500, c.text);
    }

    // Recent phone activity (messages, calls, photos).
    a.cut_top(14.0);
    ui.text(tr("Recent activity"), a.cut_top(24.0).inset(6.0, 0.0), 12.5, 600, c.dim);
    if p.recent.is_empty() {
        ui.para(tr("Open Phone Link to see recent calls, messages and photos"), a.inset(6.0, 4.0), 11.5, c.faint);
        return;
    }
    for item in &p.recent {
        if a.h < 46.0 {
            break;
        }
        let row = a.cut_top(48.0).inset(0.0, 2.0);
        let sp = ui.spot(row, &item.title, 12.0, Act::Url(item.url.clone()));
        if !item.tip.is_empty() {
            sp.tip = Some(item.tip.clone());
        }
        let mut r = row.inset(6.0, 0.0);
        let thumb_r = r.cut_left(34.0).center(34.0, 34.0);
        if let Some(bmp) = &item.thumb {
            ui.p.image(bmp, thumb_r, if item.round { 17.0 } else { 8.0 }, 1.0);
        } else {
            ui.p.fill(thumb_r, if item.round { 17.0 } else { 8.0 }, c.track);
            let gl = match item.kind {
                smooth_core::phone::RecentKind::Message => g::MESSAGE,
                smooth_core::phone::RecentKind::Call => g::PHONE,
                smooth_core::phone::RecentKind::Photo => g::PICTURE,
                smooth_core::phone::RecentKind::Other => g::MOBILE,
            };
            ui.p.icon(gl, thumb_r, 15.0, c.dim);
        }
        r.cut_left(10.0);
        if item.sub.is_empty() {
            ui.text(&item.title, r, 12.5, 600, c.text);
        } else {
            ui.text(&item.title, rect(r.x, r.y + 5.0, r.w, 18.0), 12.5, 600, c.text);
            ui.text(&item.sub, rect(r.x, r.y + 23.0, r.w, 16.0), 11.5, 400, c.dim);
        }
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn suite_key(name: &str) -> String {
    format!("suite:{name}")
}
/// The app list as Start shows it: extras with their app, and programs of several apps in one tile.
fn sort(st: &State) -> families::Sorted {
    let all: Vec<Entry<'_>> = st.apps.iter().map(|a| Entry { name: &a.name, folder: &a.folder, target: &a.target }).collect();
    let apart = &st.cfg.search.apart;
    families::sort(&all, |x| match x {
        Ok(i) => apart.contains(&st.apps[i].id),
        Err(suite) => apart.iter().any(|a| a.strip_prefix("suite:") == Some(suite)),
    })
}
/// The apps in the tile of a program.
pub fn suite(st: &State, name: &str) -> Vec<String> {
    let l = listing(st);
    let v = l.sorted.rows.iter().find_map(|r| if let Row::Suite(n, v) = r { (n == name).then_some(v) } else { None });
    v.into_iter().flatten().map(|i| st.apps[*i].id.clone()).collect()
}

/// The list of apps as it stands in Start, worked out once for as long as the apps stay the same.
pub struct Listing {
    pub sorted: families::Sorted,
    /// Under the letter the name starts with, accents aside. Digits and signs come first, under `#`.
    letters: Vec<(char, Vec<Row>)>,
}
impl Listing {
    fn sizes(&self) -> Vec<usize> {
        self.letters.iter().map(|g| g.1.len()).collect()
    }
}
/// Everything the list depends on, as one number.
fn mark(st: &State) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    for a in &st.apps {
        (&a.id, &a.name, &a.folder, &a.target).hash(&mut h);
    }
    st.cfg.search.apart.hash(&mut h);
    h.finish()
}
pub fn listing(st: &State) -> Rc<Listing> {
    let now = mark(st);
    if let Some((_, l)) = st.listing.borrow().as_ref().filter(|(was, _)| *was == now) {
        return l.clone();
    }
    let sorted = sort(st);
    let l = Rc::new(Listing { letters: by_letter(st, &sorted.rows), sorted });
    *st.listing.borrow_mut() = Some((now, l.clone()));
    l
}
fn by_letter(st: &State, rows: &[Row]) -> Vec<(char, Vec<Row>)> {
    let mut out: std::collections::BTreeMap<char, Vec<_>> = Default::default();
    for r in rows {
        let name = match r {
            Row::App(i) => &st.apps[*i].name,
            Row::Suite(n, _) => n,
        };
        let first = name.trim().chars().next().map(smooth_core::search::fold).filter(|c| c.is_alphabetic()).unwrap_or('#');
        out.entry(first.to_uppercase().next().unwrap_or(first)).or_default().push((smooth_core::search::folded(name), r.clone()));
    }
    // A suite stands where its name belongs, not where the first of its apps was.
    out.into_iter()
        .map(|(c, mut v)| {
            v.sort_by(|a, b| a.0.cmp(&b.0));
            (c, v.into_iter().map(|x| x.1).collect())
        })
        .collect()
}
/// Where the first row of all apps begins.
fn apps_top(st: &State) -> f32 {
    pins_height(st) + recent_height(st) + HEADING
}
/// How far down the list the row is in which this letter begins.
pub fn letter_at(st: &State, letter: char) -> Option<f32> {
    let l = listing(st);
    let g = l.letters.iter().position(|x| x.0 == letter)?;
    Some(apps_top(st) + families::row_of(&l.sizes(), cols(st), g) as f32 * metrics(st).tile_h)
}
/// The letter at the top of what is seen when the list is scrolled this far; none above the list of all apps.
pub fn letter_seen(st: &State, scroll: f32, limit: f32) -> Option<char> {
    let l = listing(st);
    let down = scroll - apps_top(st) + HEADING;
    if down < 0.0 || l.letters.is_empty() {
        return None;
    }
    if scroll >= limit - 1.0 {
        return l.letters.last().map(|x| x.0);
    }
    // A row counts until more than half of it is gone.
    let row = ((down - HEADING) / metrics(st).tile_h).round().max(0.0) as usize;
    families::group_in(&l.sizes(), cols(st), row).map(|g| l.letters[g].0)
}
/// Folders and apps that are pinned.
fn pins_count(st: &State) -> usize {
    st.cfg.bar.start_folders.len() + pinned(st).len()
}
fn pins_height(st: &State) -> f32 {
    match pins_count(st) {
        0 => 0.0,
        n => HEADING + n.div_ceil(cols(st)) as f32 * metrics(st).tile_h,
    }
}
fn recent_height(st: &State) -> f32 {
    if recent(st) > 0 {
        36.0 + recent(st).div_ceil(2) as f32 * 48.0
    } else {
        0.0
    }
}

/// The name of a part of the list.
const HEADING: f32 = 36.0;
const LETTERS_ACROSS: usize = 7;
const LETTER_CELL: f32 = 48.0;
fn body_total(st: &State) -> f32 {
    let (m, l) = (metrics(st), listing(st));
    if st.letters {
        return 36.0 + l.letters.len().div_ceil(LETTERS_ACROSS) as f32 * LETTER_CELL + 8.0;
    }
    let rows = l.sizes().iter().sum::<usize>().div_ceil(cols(st)) as f32;
    pins_height(st) + recent_height(st) + if listed(st).is_empty() { 0.0 } else { HEADING + rows * m.tile_h } + 8.0
}

/// The room the quick settings take under the apps.
fn quick_height(st: &State, ctx: Ctx) -> f32 {
    if st.cfg.search.quick_in_start {
        12.0 + super::quick::in_start_height(st, ctx)
    } else {
        0.0
    }
}

pub fn size(st: &State, _sh: &Shared, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW + heads(st) as f32 * HEAD).max(CARD + 3.0 * LINE);
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    let w = panel_width(st, ctx);
    let quick = quick_height(st, ctx);
    let desired = body_total(st).clamp(if quick > 0.0 { 280.0 } else { 400.0 }, 580.0);
    let max_h = (ctx.h - bar::PILL_H - 36.0).min(760.0 + quick / 2.0);
    (w, (PAD + header_h(st) + 12.0 + desired + quick + 8.0 + FOOTER_H + PAD).min(max_h))
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    if searching(st) {
        let mut a = ui.p.area().inset(PAD, PAD);
        let top = a.cut_top(48.0);
        ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
        a.cut_top(12.0);
        return results(ui, a);
    }

    let mut a = ui.p.area().inset(PAD, 18.0);
    draw_header(ui, a.cut_top(header_h(st)));
    a.cut_top(12.0);
    let foot = a.cut_bottom(FOOTER_H);
    a.cut_bottom(8.0);
    if st.cfg.search.quick_in_start {
        super::quick::in_start(ui, a.cut_bottom(super::quick::in_start_height(st, ui.ctx)));
        a.cut_bottom(12.0);
    }
    let side = a.cut_right(RAIL);
    if !st.letters {
        rail(ui, side);
    }
    ui.out.body = Some((a, body_total(st)));
    draw_footer(ui, foot);
}

/// The letters from top to bottom: one click to the part of the list that begins with it.
fn rail(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let l = listing(st);
    let h = (r.h / l.letters.len().max(1) as f32).min(22.0);
    let size = (h * 0.72).clamp(8.5, 11.5);
    let mut r = rect(r.x + 4.0, r.y + (r.h - h * l.letters.len() as f32) / 2.0, r.w - 4.0, r.h);
    for (letter, _) in &l.letters {
        let at = r.cut_top(h);
        let on = st.letter == Some(*letter);
        if on {
            ui.p.fill(at.center(20.0, h.min(20.0)), 7.0, c.accent.alpha(0.20));
        }
        let name = letter.to_string();
        ui.center(&name, at, size, 600, if on { c.accent } else { c.dim });
        ui.spot(at, &name, 7.0, Act::Letter(*letter));
    }
}

/// Minimal borderless header matching Smooth's native soft-pill aesthetic:
/// pure filled search bar (+ Windows 11-style Phone Link collapse/expand toggle when a phone is connected).
fn draw_header(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut search_row = r.cut_top(SEARCH_H);
    if st.phone.connected {
        let btn_r = search_row.cut_right(SEARCH_H);
        search_row.cut_right(8.0);
        let open = st.cfg.search.phone_link;
        ui.p.fill(btn_r, (btn_r.h / 2.0).min(14.0), if open { c.accent.alpha(0.20) } else { c.well });
        ui.p.icon(g::MOBILE, btn_r, 15.5, if open { c.accent } else { c.dim });
        let sp = ui.spot(btn_r, tr("Phone Link"), (btn_r.h / 2.0).min(14.0), Act::Set(std::rc::Rc::new(|cfg| cfg.search.phone_link ^= true)));
        sp.role = Role::Toggle(open);
        sp.tip = Some(tr("Phone Link").into());
    }
    ui.field(search_row, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 14.5);
}

fn draw_footer(ui: &mut Ui, mut foot: Rect) {
    let (st, c) = (ui.st, ui.c);
    let me = foot.cut_left(220.0);
    let pic = rect(me.x + 2.0, me.cy() - 14.0, 28.0, 28.0);
    ui.p.fill(pic, 14.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 12.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 9.0, me.y, (me.w - 40.0).max(20.0), me.h), 12.5, 600, c.text);
    ui.spot(me, tr("Account settings"), 11.0, Act::Url("ms-settings:yourinfo".into()));

    let buttons =
        [(g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))), (g::LOCK, tr("Lock"), Act::Session(Session::Lock)), (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into()))];
    for (gl, l, act) in buttons {
        let b = foot.cut_right(38.0);
        ui.icon_button(b.center(34.0, 34.0), gl, l, act).tip = Some(l.into());
    }
}

fn is_running(st: &State, id: &str) -> bool {
    st.tasks.iter().any(|t| t.id == id && !t.windows.is_empty())
}
fn is_active_app(st: &State, id: &str) -> bool {
    st.tasks.iter().any(|t| t.id == id && t.windows.contains(&st.active))
}

/// Tile used inside morphing FolderPop & CategoryPop windows.
pub fn draw_popup_tile(ui: &mut Ui, r: Rect, id: &str, draggable: bool) {
    let m = Metrics { tile_w: 96.0, tile_h: 104.0, icon: 42.0, folder_box: 50.0, mini: 18.0, font: 11.5 };
    tile(ui, r, id, &m, draggable, if draggable { Some("pop") } else { None });
}

/// The name of a tile to show next to the pointer, if it does not fit under the tile.
fn whole_name(ui: &Ui, name: &str, m: &Metrics) -> Option<String> {
    (ui.p.measure(name, m.font, 400) > m.tile_w - 6.0).then(|| name.to_string())
}

fn tile(ui: &mut Ui, r: Rect, id: &str, m: &Metrics, draggable: bool, sprite_ns: Option<&str>) {
    let name = ui.st.app_name(id);
    let q = r.inset(3.0, 3.0);
    let tip = whole_name(ui, &name, m);
    let s = ui.spot(q, &name, 16.0, Act::Launch(id.into()));
    s.tip = tip;
    s.alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    if draggable {
        s.drag = Some(id.into());
    }
    let lifted = draggable && ui.st.dragging_start.as_deref() == Some(id);
    let merging = draggable && ui.st.drag_merge_app.as_deref() == Some(id);
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    let running = is_running(ui.st, id);
    let active = running && is_active_app(ui.st, id);

    if let Some(ns) = sprite_ns {
        // Emit as an animated GPU Body sprite so reordering glides smoothly across the grid!
        let icon = ui.st.icon(key);
        ui.out.sprites.push(Sprite {
            key: format!("{ns}:{id}"),
            r,
            draw: Drawn::StartApp { icon, name, icon_sz: m.icon, folder_box: m.folder_box, mini: m.mini, font: m.font, running, active, lifted, merging },
            magnify: false,
        });
        return;
    }

    let icon_r = rect(q.cx() - m.icon / 2.0, q.y + 8.0, m.icon, m.icon);
    let rad = (m.icon * 0.24).round();
    if lifted {
        ui.p.fill(icon_r, rad, ui.c.well);
    } else if merging {
        let box_r = rect(q.cx() - m.folder_box / 2.0, q.y + 5.0, m.folder_box, m.folder_box).inset(-4.0, -4.0);
        ui.p.fill(box_r, 18.0, ui.c.accent.alpha(0.28));
        let gap = (m.folder_box - 2.0 * m.mini) / 3.0;
        let mini_rad = (m.mini * 0.24).round();
        let ir = rect(q.cx() - m.folder_box / 2.0 + gap, q.y + 5.0 + gap, m.mini, m.mini);
        ui.picture_rounded(&IconRef::App(key.into()), ir, mini_rad);
        let slot2 = rect(ir.right() + gap, ir.y, m.mini, m.mini);
        ui.p.fill(slot2, mini_rad, ui.c.accent.alpha(0.42));
    } else {
        ui.picture_rounded(&IconRef::App(key.into()), icon_r, rad);
        if running {
            let w = if active { 12.0 } else { 5.0 };
            let col = if active { ui.c.accent } else { ui.c.faint };
            ui.p.fill(rect(q.cx() - w / 2.0, icon_r.bottom() + 4.0, w, 2.5), 1.25, col);
        }
    }
    let label_y = icon_r.bottom() + 10.0;
    let label_h = q.bottom() - label_y - 2.0;
    let label_txt = if merging { format!("+ {}", tr("Folder")) } else { name };
    let label_col = if merging {
        ui.c.accent
    } else if lifted {
        ui.c.faint
    } else {
        ui.c.text
    };
    name_under(ui.p, &label_txt, rect(q.x, label_y, q.w, label_h), m.font, if merging { 600 } else { 400 }, label_col);
}

/// A folder of pinned apps.
fn folder_tile(ui: &mut Ui, r: Rect, idx: usize, m: &Metrics, live: bool) {
    let st = ui.st;
    let f = &st.cfg.bar.start_folders[idx];
    let key = format!("folder:{idx}");
    let tip = whole_name(ui, &f.name, m);
    let s = ui.spot(r.inset(3.0, 3.0), &f.name, 16.0, Act::Open(What::Menu(Menu::FolderPop(idx))));
    s.alt = Act::Open(What::Menu(Menu::StartFolder(idx)));
    s.tip = tip;
    s.drag = Some(key.clone());
    let first = || f.apps.iter().take(4);
    let draw = Drawn::StartFolder {
        name: f.name.clone(),
        icons: first().map(|id| st.icon(st.cfg.bar.icons.get(id).unwrap_or(id))).collect(),
        names: first().map(|id| st.app_name(id)).collect(),
        folder_box: m.folder_box,
        mini: m.mini,
        font: m.font,
        lifted: st.dragging_start.as_deref() == Some(&key),
        targeted: st.drag_over_folder == Some(idx),
    };
    if live {
        ui.out.sprites.push(Sprite { key: format!("start:{key}"), r, draw, magnify: false });
    } else {
        draw_sprite(ui.p, &ui.c, &draw, r);
    }
}
/// What is pinned: the folders, then the apps. Only while one of them is dragged do they glide.
fn shelf(ui: &mut Ui, a: &mut Rect, m: &Metrics) {
    let (st, c) = (ui.st, ui.c);
    if pins_count(st) == 0 {
        return;
    }
    ui.text(tr("Pinned"), a.cut_top(HEADING).inset(4.0, 0.0), 13.0, 600, c.dim);
    let live = st.dragging_start.is_some();
    let (folders, apps) = (st.cfg.bar.start_folders.len(), pinned(st));
    let all: Vec<usize> = (0..folders + apps.len()).collect();
    for row in all.chunks(cols(st)) {
        for (i, r) in row.iter().zip(a.cut_top(m.tile_h).columns(cols(st), 0.0)) {
            match i.checked_sub(folders) {
                None => folder_tile(ui, r, *i, m, live),
                Some(i) => tile(ui, r, &apps[i], m, true, live.then_some("start")),
            }
        }
    }
}

/// Several apps of one program: up to four of their icons on a small card.
fn suite_tile(ui: &mut Ui, r: Rect, name: &str, apps: &[usize], m: &Metrics) {
    let (st, c) = (ui.st, ui.c);
    let q = r.inset(3.0, 3.0);
    let tip = whole_name(ui, name, m);
    let s = ui.spot(q, name, 16.0, Act::Open(What::Menu(Menu::SuitePop(name.into()))));
    s.tip = tip;
    s.alt = Act::Open(What::Menu(Menu::StartSuite(name.into())));
    let card = rect(q.cx() - m.folder_box / 2.0, q.y + 8.0 - (m.folder_box - m.icon) / 2.0, m.folder_box, m.folder_box);
    ui.p.fill(card, (m.folder_box * 0.28).round(), c.raised);
    let gap = (m.folder_box - 2.0 * m.mini) / 3.0;
    for (k, i) in apps.iter().take(4).enumerate() {
        let id = &st.apps[*i].id;
        let key = st.cfg.bar.icons.get(id).unwrap_or(id);
        let at = rect(card.x + gap + (k % 2) as f32 * (m.mini + gap), card.y + gap + (k / 2) as f32 * (m.mini + gap), m.mini, m.mini);
        ui.picture_rounded(&IconRef::App(key.clone()), at, (m.mini * 0.24).round());
    }
    let label_y = q.y + 8.0 + m.icon + 10.0;
    name_under(ui.p, name, rect(q.x, label_y, q.w, q.bottom() - label_y - 2.0), m.font, 400, c.text);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let (m, l) = (metrics(st), listing(st));
    let mut a = ui.p.area();
    ui.out.follow = st.jump;

    if st.letters {
        let mut head = a.cut_top(36.0);
        let back = head.cut_right(90.0).inset(0.0, 4.0);
        ui.button(back, None, tr("Back"), Kind::Quiet, Act::Letters);
        ui.text(tr("Go to a letter"), head.inset(4.0, 0.0), 13.0, 600, c.dim);
        for row in l.letters.chunks(LETTERS_ACROSS) {
            for ((letter, _), r) in row.iter().zip(a.cut_top(LETTER_CELL).columns(LETTERS_ACROSS, 8.0)) {
                let r = r.inset(0.0, 4.0);
                ui.p.fill(r, 11.0, c.card);
                let name = letter.to_string();
                ui.center(&name, r, 15.0, 600, c.accent);
                ui.spot(r, &name, 11.0, Act::Letter(*letter));
            }
        }
        return;
    }

    shelf(ui, &mut a, &m);
    if recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(36.0).inset(4.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 8.0)) {
                r = r.inset(0.0, 2.0);
                ui.p.fill(r, 11.0, c.card);
                ui.spot(r, name, 11.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(10.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(26.0).center(24.0, 24.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    if !listed(st).is_empty() {
        let head = a.cut_top(HEADING);
        ui.text(tr("All apps"), head.inset(4.0, 0.0), 13.0, 600, c.dim);
        // The letters again, but large: for a finger, or a screen too low for the ones at the side.
        let name = rect(head.x, head.y + 5.0, ui.p.measure(tr("All apps"), 13.0, 600) + 12.0, head.h - 10.0);
        ui.spot(name, tr("Go to a letter"), 8.0, Act::Letters).tip = Some(tr("Go to a letter").into());
    }
    let all: Vec<(char, &Row)> = l.letters.iter().flat_map(|(letter, rows)| rows.iter().map(|r| (*letter, r))).collect();
    // The chosen letter may begin in the middle of a row.
    let chosen = st.letter.filter(|_| st.jump.is_some());
    for row in all.chunks(cols(st)) {
        for ((letter, what), r) in row.iter().zip(a.cut_top(m.tile_h).columns(cols(st), 0.0)) {
            if chosen == Some(*letter) {
                ui.p.fill(r.inset(3.0, 3.0), 16.0, c.accent.alpha(0.12));
            }
            match what {
                Row::App(i) => tile(ui, r, &st.apps[*i].id, &m, false, None),
                Row::Suite(name, apps) => suite_tile(ui, r, name, apps, &m),
            }
        }
    }
}

/// Does a new part of the list begin with this result? The first one stands alone.
fn head(st: &State, i: usize) -> Option<&'static str> {
    let h = &st.results[i];
    (i > 0 && (i == 1 || st.results[i - 1].part != h.part)).then(|| match h.part {
        Part::Apps => tr("Apps"),
        Part::Files => tr("Files and folders"),
        Part::Rest => tr("Settings and commands"),
        Part::Web => tr("On the web"),
    })
}
fn heads(st: &State) -> usize {
    (0..st.results.len().min(ROWS)).filter(|i| head(st, *i).is_some()).count()
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    let enter = st.results.get(st.selected).map_or(tr("Open").to_string(), |h| crate::search::verb(st, h));
    for (key, what) in [("Enter", enter.as_str()), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        if let Some(t) = head(st, i) {
            ui.text(t, a.cut_top(HEAD).inset(10.0, 0.0), 11.5, 600, c.faint);
        }
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        if i == st.selected {
            // What Enter is about to do, before it does it.
            let verb = crate::search::verb(st, h);
            let w = (ui.p.measure(&verb, 11.5, 600) + 18.0).min(r.w * 0.5);
            let b = r.cut_right(w).center(w, 22.0);
            ui.p.fill(b, 11.0, c.accent.alpha(0.18));
            ui.center(&verb, b, 11.5, 600, c.accent);
        } else {
            let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
            ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        }
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, &enter, Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(names: &[&str]) -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.apps = names.iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        st
    }
    #[test]
    fn the_list_is_worked_out_again_only_when_it_changes() {
        let mut st = state(&["Paint", "Calculator"]);
        let first = listing(&st);
        assert!(Rc::ptr_eq(&first, &listing(&st)));
        st.apps[0].name = "Zoom".into();
        let second = listing(&st);
        assert_eq!(second.letters.iter().map(|g| g.0).collect::<Vec<_>>(), ['C', 'Z']);
        st.cfg.search.apart.push("zoom".into());
        assert!(!Rc::ptr_eq(&second, &listing(&st)));
    }
    #[test]
    fn a_letter_is_found_where_it_is_drawn() {
        let mut st = state(&["Alpha", "Beta", "Gamma", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "Juliet", "Kilo", "Lima"]);
        st.cfg.bar.start_pins = Some(vec![]);
        let h = metrics(&st).tile_h;
        // Golf and Gamma share a letter, so A to H fill the first row of eight.
        assert_eq!((letter_at(&st, 'A'), letter_at(&st, 'G')), (Some(36.0), Some(36.0)));
        assert_eq!(letter_at(&st, 'L'), Some(36.0 + h));
        // Pinned apps push the list down by their heading and one row.
        st.cfg.bar.start_pins = Some(vec!["alpha".into()]);
        assert_eq!(letter_at(&st, 'A'), Some(72.0 + h));
        assert_eq!((letter_seen(&st, 0.0, 900.0), letter_seen(&st, 72.0 + h, 900.0)), (None, Some('A')));
        assert_eq!((letter_seen(&st, 72.0 + h * 2.0, 900.0), letter_seen(&st, 900.0, 900.0)), (Some('I'), Some('L')));
    }
    #[test]
    fn pinned_alone_or_in_a_folder() {
        let mut st = state(&["Alpha", "Beta", "Gamma"]);
        st.cfg.bar.start_pins = Some(vec!["alpha".into(), "beta".into()]);
        st.cfg.bar.start_folders = vec![smooth_core::config::StartFolder { name: "F".into(), apps: vec!["beta".into()] }];
        assert_eq!(pinned(&st), ["alpha"]);
        assert_eq!(["alpha", "beta", "gamma"].map(|a| in_start(&st, a)), [true, true, false]);
        assert_eq!(pins_count(&st), 2);
        assert_eq!(letter_at(&st, 'X'), None);
    }
}
