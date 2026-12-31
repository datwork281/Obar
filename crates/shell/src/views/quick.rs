//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 384.0;
const PAD: f32 = 16.0;
const TRAY_COLS: usize = 8;
/// A wide tile, and the space between two of them.
const WIDE: f32 = 62.0;
const GAP: f32 = 8.0;
const SLIDER: f32 = 38.0;
/// Between the parts of the panel.
const PART: f32 = 10.0;
/// One row of small tiles, and both with what is below them.
const SMALL: f32 = 66.0;
const SMALLS: f32 = 2.0 * (SMALL + GAP) + 4.0;

fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

/// Programs in the background are on the bar. Those that do not fit are here, and all of them for whoever asks with Win+B.
fn shows_background(st: &State, ctx: Ctx) -> bool {
    super::bar::tray_overflows(st, ctx) || st.background_asked && !tray(st).is_empty()
}

fn tray_label(st: &State, i: usize) -> String {
    let (tip, name) = (&st.tray[i].tip, &st.tray[i].name);
    if tip.trim().is_empty() {
        if name.is_empty() {
            tr("App in the background").to_string()
        } else {
            name.clone()
        }
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { label: 0.0, apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

#[test]
fn the_way_a_day_is_shown_does_not_change_the_size() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    for h in [1440.0, 1080.0, 768.0] {
        let ctx = Ctx { label: 0.0, apps: 10, monitor: 1, w: 1920.0, h };
        let mut sizes = vec![];
        for timeline in [false, true] {
            st.cfg.home.timeline = timeline;
            // Months of four, five and six weeks.
            for day in [smooth_core::date::Date::new(2027, 2, 10), smooth_core::date::Date::new(2027, 4, 10), smooth_core::date::Date::new(2027, 5, 10)] {
                st.day = day;
                sizes.push(size(&st, ctx, Quick::Main));
            }
        }
        assert!(sizes.iter().all(|s| *s == sizes[0] && s.1 <= h), "{sizes:?}");
        st.cfg.home.timeline = false;
        let grid = super::home::calendar_grid_height(&st, ctx);
        st.cfg.home.timeline = true;
        assert_eq!(grid > super::home::calendar_grid_height(&st, ctx), h > 800.0, "a low screen keeps to one week");
    }
}

/// The least a panel with tiles and calendar needs: room for one thing on the day and the line to add.
fn least_with_calendar(st: &State, ctx: Ctx, without: f32) -> f32 {
    without + 12.0 + cities_height(st, ctx) + super::home::calendar_grid_height(st, ctx) + 108.0
}
/// Is there room for a calendar with a grid this high, without anything else giving way?
pub(super) fn fits_with_calendar(st: &State, ctx: Ctx, grid: f32) -> bool {
    main_height(st, ctx) + 12.0 + cities_height(st, ctx) + grid + 108.0 <= ctx.h - 24.0
}
/// The time in other cities goes first where there is no room, and is then only told by the clock itself.
pub(super) fn shows_cities(st: &State, ctx: Ctx) -> bool {
    !st.cities.is_empty() && main_height(st, ctx) + 12.0 + super::home::CITIES + super::home::WEEK_GRID + 108.0 <= ctx.h - 24.0
}
fn cities_height(st: &State, ctx: Ctx) -> f32 {
    if shows_cities(st, ctx) {
        super::home::CITIES
    } else {
        0.0
    }
}
/// The quick settings without the calendar.
fn main_height(st: &State, ctx: Ctx) -> f32 {
    let sliders = 1.0 + if brightness(st, ctx).is_some() { 1.0 } else { 0.0 };
    let rows = if shows_background(st, ctx) { tray(st).len().div_ceil(TRAY_COLS) as f32 } else { 0.0 };
    PAD * 2.0 + tiles_height(st) + 12.0 + sliders * (SLIDER + PART) + SMALLS + if rows > 0.0 { 36.0 + rows * 42.0 } else { 0.0 } + 36.0
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Main => {
            let without = main_height(st, ctx);
            if !st.cfg.home.calendar {
                without
            } else {
                let full = without + 12.0 + cities_height(st, ctx) + super::home::CALENDAR_H;
                // Too high for the screen: the tiles make room.
                if full > ctx.h - 24.0 && least_with_calendar(st, ctx, without) > ctx.h - 24.0 {
                    (full - SMALLS).min(least_with_calendar(st, ctx, without) - 1.0)
                } else {
                    full
                }
            }
        }

        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Tray => (PAD * 2.0 + 48.0 + tray(st).len().max(1) as f32 * 46.0).min(500.0),
        Quick::Sound => (PAD * 2.0 + 48.0 + 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)).min(620.0),
        Quick::Power => PAD * 2.0 + 48.0 + if st.battery.is_some() { 76.0 } else { 0.0 } + if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 } + 28.0 + st.plans.len() as f32 * 42.0 + 44.0,
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui, a),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 46.0));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)));
        }
        Quick::Power => power(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// A wide tile: the left part switches, the arrow leads further. Without `on` it is no switch and does not look like one.
#[allow(clippy::too_many_arguments)]
fn wide(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: Option<bool>, act: Act, more: Option<Act>) {
    let c = ui.c;
    let lit = on == Some(true);
    ui.p.fill(r, 17.0, if lit { c.accent.alpha(0.24) } else { c.card });
    let s = ui.spot(r, &format!("{title}: {sub}"), 17.0, act);
    if let Some(on) = on {
        s.role = Role::Toggle(on);
    }
    let mut a = r.inset(11.0, 0.0);
    let i = a.cut_left(36.0).center(36.0, 36.0);
    ui.p.circle(i.cx(), i.cy(), 18.0, if lit { c.accent } else { c.track });
    ui.p.icon(glyph, i, 16.0, if lit { c.on_accent } else { c.text });
    a.cut_left(10.0);
    if let Some(m) = more {
        let b = a.cut_right(22.0);
        ui.p.icon(g::RIGHT, b, 11.0, c.dim);
        ui.spot(rect(b.x - 6.0, r.y, r.right() - b.x + 6.0, r.h), &format!("{title}: {}", tr("more")), 17.0, m);
    }
    ui.text(title, rect(a.x, a.cy() - 18.0, a.w, 18.0), 13.0, 600, c.text);
    ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
}

fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let lit = on == Some(true);
    ui.p.fill(r, 15.0, if lit { c.accent } else { c.card });
    ui.p.icon(glyph, rect(r.x, r.y + 9.0, r.w, 24.0), 17.0, if lit { c.on_accent } else { c.text });
    ui.center(label, rect(r.x + 3.0, r.bottom() - 25.0, r.w - 6.0, 16.0), 10.8, 400, if lit { c.on_accent } else { c.dim });
    let s = ui.spot(r, label, 15.0, act);
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

/// What a wide tile is about.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tile {
    Network,
    Wifi,
    Bluetooth,
    Sound,
}
/// The tiles this computer has a use for. On Wi-Fi the tile of the network would say the same as the one of Wi-Fi.
fn tiles(st: &State) -> Vec<Tile> {
    let n = &st.net;
    let cable = !n.wireless && !n.name.is_empty();
    [(Tile::Network, cable || n.wifi.is_none()), (Tile::Wifi, n.wifi.is_some()), (Tile::Bluetooth, n.bluetooth.is_some()), (Tile::Sound, true)].into_iter().filter(|t| t.1).map(|t| t.0).collect()
}
fn tiles_height(st: &State) -> f32 {
    let rows = tiles(st).len().div_ceil(2) as f32;
    rows * (WIDE + GAP) - GAP
}

fn connection(ui: &mut Ui, r: Rect, t: Tile) {
    let st = ui.st;
    let n = &st.net;
    match t {
        Tile::Network => {
            let sub = if !n.online { tr("Not connected") } else { &n.name };
            wide(ui, r, net_glyph(st), tr("Network"), sub, None, Act::Url("ms-settings:network".into()), None);
        }
        Tile::Wifi => {
            let wifi = n.wifi.unwrap_or(false);
            let sub = match () {
                _ if !wifi => tr("Off"),
                _ if n.wireless && !n.name.is_empty() => &n.name,
                _ => tr("Not connected"),
            };
            let icon = if wifi && n.wireless { net_glyph(st) } else { g::WIFI[if wifi { g::WIFI.len() - 1 } else { 0 }] };
            wide(ui, r, icon, "Wi-Fi", sub, Some(wifi), Act::Wifi(!wifi), Some(Act::Open(What::Quick(Quick::Wifi))));
        }
        Tile::Bluetooth => {
            let bt = n.bluetooth.unwrap_or(false);
            let sub = match n.devices.iter().find(|d| d.connected) {
                _ if !bt => tr("Off"),
                Some(d) => &d.name,
                None => tr("On"),
            };
            wide(ui, r, g::BLUETOOTH, "Bluetooth", sub, Some(bt), Act::Bluetooth(!bt), Some(Act::Open(What::Quick(Quick::Bluetooth))));
        }
        Tile::Sound => {
            let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
            let icon = if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER };
            let sub = out.map_or(tr("No output"), |d| &d.name);
            wide(ui, r, icon, tr("Sound"), sub, Some(!st.sound.muted && out.is_some()), Act::Mute, Some(Act::Open(What::Quick(Quick::Sound))));
        }
    }
}

/// The height of the quick settings inside Start.
pub(super) fn in_start_height(st: &State, ctx: Ctx) -> f32 {
    if !st.cfg.search.quick_open {
        return WIDE;
    }
    WIDE + PART + SLIDER + if ctx.h < LOW { 0.0 } else { PART + SMALL }
}
/// On a screen lower than this the apps need the room more than the switches, which are a click on the clock away.
const LOW: f32 = 800.0;
/// The quick settings under the apps of Start: the connections, and once opened the sliders and switches too.
pub(super) fn in_start(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let open = st.cfg.search.quick_open;
    let mut top = a.cut_top(WIDE);
    let more = top.cut_right(34.0);
    top.cut_right(6.0);
    let label = if open { tr("Show less") } else { tr("Show more") };
    let s = ui.icon_button(more.center(34.0, 34.0), if open { g::DOWN } else { g::UP }, label, Act::Set(Rc::new(|c| c.search.quick_open ^= true)));
    s.role = Role::Toggle(open);
    s.tip = Some(label.into());
    let which = tiles(st);
    for (t, r) in which.iter().zip(top.columns(which.len(), GAP)) {
        connection(ui, r, *t);
    }
    if !open {
        return;
    }
    a.cut_top(PART);
    let mut line = a.cut_top(SLIDER);
    if let Some(s) = brightness(st, ui.ctx) {
        let half = line.cut_left((line.w - 12.0) / 2.0);
        line.cut_left(12.0);
        ui.slider_percent(half, s.level, Some(g::SUN), tr("Brightness"), Slide::Brightness(s.monitor));
    }
    ui.slider_percent(line, if st.sound.muted { 0.0 } else { st.sound.volume }, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
    if ui.ctx.h >= LOW {
        a.cut_top(PART);
        shortcuts(ui, a, 8);
    }
}

fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    // The same rule as in `size`, read back from the height it chose.
    let tight = st.cfg.home.calendar && a.h + 2.0 * PAD < least_with_calendar(st, ui.ctx, main_height(st, ui.ctx)) - 0.5;
    if st.cfg.home.calendar {
        // The calendar takes what is left, so the settings stay where they are however much the day holds.
        let below = main_height(st, ui.ctx) - 2.0 * PAD - if tight { SMALLS } else { 0.0 };
        let settings = a.cut_bottom(below);
        a.cut_bottom(12.0);
        super::home::calendar(ui, a);
        a = settings;
    }
    for row in tiles(st).chunks(2) {
        for (t, r) in row.iter().zip(a.cut_top(WIDE).columns(row.len(), GAP)) {
            connection(ui, r, *t);
        }
        a.cut_top(GAP);
    }
    a.cut_top(12.0 - GAP);
    if let Some(s) = brightness(st, ui.ctx) {
        ui.slider_percent(a.cut_top(SLIDER), s.level, Some(g::SUN), tr("Brightness"), Slide::Brightness(s.monitor));
        a.cut_top(PART);
    }
    let mut volume = a.cut_top(SLIDER);
    let button = volume.cut_right(38.0);
    volume.cut_right(6.0);
    ui.slider_percent(volume, if st.sound.muted { 0.0 } else { st.sound.volume }, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
    a.cut_top(PART);

    let label = tr("Volume mixer");
    ui.icon_button(button, g::RIGHT, label, Act::Open(What::Quick(Quick::Sound))).tip = Some(label.into());

    if !tight {
        shortcuts(ui, a.cut_top(SMALLS), 4);
    }
    let icons = tray(st);
    if shows_background(st, ui.ctx) {
        let mut heading = a.cut_top(28.0).inset(4.0, 0.0);
        let label = tr("Pin icons");
        let width = ui.p.measure(label, 13.0, 600) + 40.0;
        ui.button(heading.cut_right(width), Some(g::PIN), label, Kind::Normal, Act::Open(What::Quick(Quick::Tray)));
        ui.text(tr("In the background"), heading, 12.5, 600, c.dim);
        for row in icons.chunks(TRAY_COLS) {
            for (i, r) in row.iter().zip(a.cut_top(42.0).columns(TRAY_COLS, 0.0)) {
                tray_icon(ui, *i, r.center(38.0, 38.0));
            }
        }
        a.cut_top(8.0);
    }
    let mut foot = a.cut_top(36.0);
    ui.icon_button(foot.cut_right(36.0), g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)));
    ui.icon_button(foot.cut_right(36.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.icon_button(foot.cut_right(36.0), g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60))).unwrap_or_default();
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, 12.5, 400, c.dim);
    } else if let Some(m) = st.in_use.microphone.first() {
        ui.p.icon(g::MIC, foot.cut_left(20.0), 14.0, c.warn);
        foot.cut_left(6.0);
        ui.text(&tr("{} is listening").replace("{}", &st.program(m)), foot, 12.5, 400, c.dim);
    }
}

fn shortcuts(ui: &mut Ui, mut a: Rect, across: usize) {
    let (st, c) = (ui.st, ui.c);
    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let tiles: [(char, &str, Option<bool>, Act); 8] = [
        (g::BELL, tr("Quiet"), Some(st.cfg.alerts.do_not_disturb), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        (g::BRUSH, if c.dark { tr("Dark") } else { tr("Light") }, Some(c.dark), {
            let dark = c.dark;
            Act::Set(Rc::new(move |c| c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark }))
        }),
        (g::PICTURE, tr("Screenshot"), None, Act::Url("ms-screenclip:".into())),
        (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        match st.night {
            Some(on) => (g::NIGHT, tr("Night light"), Some(on), Act::NightLight(!on)),
            None => (g::NIGHT, tr("Night light"), None, Act::Url("ms-settings:nightlight".into())),
        },
        (g::CAST, tr("Cast"), None, Act::Url("ms-settings-connectabledevices:devicediscovery".into())),
        (g::ACCESS, tr("Accessibility"), None, Act::Url("ms-settings:easeofaccess".into())),
    ];
    let mut it = tiles.into_iter();
    for _ in 0..8 / across {
        for r in a.cut_top(SMALL).columns(across, GAP) {
            if let Some((gl, l, on, act)) = it.next() {
                small(ui, r, gl, l, on, act);
            }
        }
        a.cut_top(GAP);
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    for p in &st.plans {
        let r = a.cut_top(42.0).inset(0.0, 2.0);
        choice(ui, r, &p.name, p.active, Act::Plan(p.id));
    }
    a.cut_top(8.0);
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 12.0, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, 12.0, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            for i in tray(st) {
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let pin = st.tray_pin(&key).map(str::to_owned);
                let on = pin.is_some();
                ui.p.fill(r, 13.0, c.card);
                ui.toggle(r, 12.0, 13.0, on, &label, toggle_pin(pin.unwrap_or(key)));
                let mut row = r.inset(12.0, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(54.0);
                ui.text(&label, row, 13.0, 500, c.text);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let busy = st.net.turning.as_ref() == Some(&d.address);
                // A keyboard comes back when a key is pressed; only what plays sound can be called.
                if d.sound && st.net.turning.is_none() {
                    let what = if d.connected { tr("Disconnect") } else { tr("Connect") };
                    let s = ui.spot(r, &format!("{what}: {}", d.name), 12.0, Act::BluetoothLink(d.address.clone(), !d.connected));
                    s.role = Role::Toggle(d.connected);
                    s.tip = Some(what.into());
                }
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(if d.sound { g::HEADPHONES } else { g::BLUETOOTH }, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                let (state, col) = match () {
                    _ if busy && d.connected => (tr("Disconnecting…"), c.dim),
                    _ if busy => (tr("Connecting…"), c.dim),
                    _ if st.net.silent.as_ref() == Some(&d.address) => (tr("Could not connect"), c.warn),
                    _ if d.connected => (tr("Connected"), c.dim),
                    _ => (tr("Paired"), c.dim),
                };
                ui.text(state, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, col);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        _ => {}
    }
}

fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * 56.0
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
    for s in &st.sound.sessions {
        let mut r = a.cut_top(56.0).inset(4.0, 2.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(24.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(92.0), 11.5, 400, c.dim);
        ui.text(&name, top, 12.5, 600, c.text);
        let line = r.cut_top(18.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
        ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tiles_that_mean_something() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        // A desktop on a cable, without radios.
        (st.net.online, st.net.name) = (true, "Ethernet".into());
        assert_eq!(tiles(&st), [Tile::Network, Tile::Sound]);
        assert_eq!(tiles_height(&st), WIDE);
        (st.net.wifi, st.net.bluetooth) = (Some(true), Some(true));
        assert_eq!(tiles(&st), [Tile::Network, Tile::Wifi, Tile::Bluetooth, Tile::Sound]);
        st.net.wireless = true;
        assert_eq!(tiles(&st), [Tile::Wifi, Tile::Bluetooth, Tile::Sound]);
        assert_eq!(tiles_height(&st), 2.0 * WIDE + GAP);
        // Between two networks nothing jumps.
        (st.net.online, st.net.wireless) = (false, false);
        st.net.name.clear();
        assert_eq!(tiles(&st), [Tile::Wifi, Tile::Bluetooth, Tile::Sound]);
    }
}
