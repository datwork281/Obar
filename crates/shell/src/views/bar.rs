//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{DiskShows, Island, PillSize};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::jump::Progress;
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
pub(super) struct Flow<'u, 'a, 'p> {
    pub(super) ui: Option<&'u mut Ui<'a, 'p>>,
    pub(super) sh: &'u Shared,
    pub(super) c: Palette,
    pub(super) x: f32,
    pub(super) h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    pub(super) fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    pub(super) fn gap(&mut self, w: f32) {
        self.x += w;
    }
    pub(super) fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    pub(super) fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    /// As wide as any time with as many figures, so that nothing moves each minute and 1:07 leaves no hole.
    pub(super) fn time(&mut self, s: &str, size: f32, col: Color) {
        let like: String = s.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
        self.sized(s, &like, size, 600, col);
    }
    pub(super) fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn app_slot(st: &State) -> f32 {
    if st.on_desktop() {
        48.0
    } else {
        SLOT
    }
}
pub fn app_extras_width(st: &State) -> f32 {
    let slot = app_slot(st);
    let recents = recent_bar_apps(st).len();
    let mut extra = if recents > 0 { 10.0 + recents as f32 * slot } else { 0.0 };
    let show_dl = st.cfg.bar.downloads_folder && st.downloads_dir.is_some();
    if st.cfg.bar.recycle_bin || show_dl {
        extra += 10.0;
    }
    if st.cfg.bar.recycle_bin {
        extra += slot;
    }
    if show_dl {
        extra += slot;
    }
    extra
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill {
        pill_height(st)
    } else if i == Island::Drop && st.drop_open && st.split() {
        TIMER_H
    } else if i.guest() {
        pill_rest(st)
    } else if i == Island::Notifications && st.toast_in_notifs() {
        62.0
    } else if i == Island::Apps && st.on_desktop() {
        54.0
    } else {
        H
    };
    let mut f = Flow { ui: None, sh, c: st.palette(&What::Island(i)), x: 0.0, h };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
/// The line of the song on the pill. While a song is being announced its name is there instead.
pub fn line(st: &State) -> Option<(usize, &str, f32)> {
    st.sung().filter(|_| !st.song_news())
}

const TIMER_W: f32 = 304.0;
const TIMER_H: f32 = 108.0;
/// The pill pointed at while a timer is on it.
fn timer_open(st: &State) -> bool {
    st.island_open && st.pill() == Pill::Timer && st.timer.is_some()
}
/// What is left, large, and all there is to do about it.
fn timer_card(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.timer else { return };
    let left = t.left().as_secs_f32();
    let rest = t.paused.is_some();
    let mut a = r.inset(14.0, 12.0);
    let mut keys = a.cut_bottom(34.0);
    a.cut_bottom(8.0);
    let q = a.cut_left(36.0);
    ui.p.ring(q.cx(), q.cy(), 15.5, 3.4, left / t.total.max(1) as f32, if rest { c.dim } else { c.accent }, c.track);
    ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, q, 12.0, c.dim);
    a.cut_left(12.0);
    let says = if rest {
        tr("Paused")
    } else if t.focus {
        tr("Focus")
    } else {
        tr("Timer")
    };
    ui.text(&countdown(left.ceil() as i64), a, 25.0, 600, if rest { c.dim } else { c.text });
    ui.right(says, a, 12.5, 400, c.dim);
    let w = (keys.w - 12.0) / 3.0;
    ui.button(keys.cut_left(w), None, tr("+1 min"), Kind::Normal, Act::TimerMore(60)).label = tr("One minute more").into();
    keys.cut_left(6.0);
    let (label, kind) = if rest { (tr("Resume"), Kind::Primary) } else { (tr("Pause"), Kind::Normal) };
    ui.button(keys.cut_left(w), None, label, kind, Act::TimerPause);
    keys.cut_left(6.0);
    ui.button(keys, None, tr("End"), Kind::Normal, Act::TimerStop);
}

/// How high the pill is with nothing special on it.
pub fn pill_rest(st: &State) -> f32 {
    match st.cfg.island.size {
        PillSize::Small => 38.0,
        PillSize::Normal => PILL_H,
        PillSize::Large => 54.0,
    }
}
pub fn pill_height(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => st.toast_drawing().map_or(62.0, |(_, _, h)| (h + 16.0).max(62.0)),
        _ if timer_open(st) => TIMER_H,
        _ => pill_rest(st),
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = match i {
            Island::Files => (!st.pile.is_empty()).then_some(PILE),
            _ => st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot),
        };
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::ShowDesktop | Island::Files => Some(s.label.clone()),
            _ => None,
        };
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Notifications => {
            if st.notes.is_empty() {
                tr("No notifications").into()
            } else {
                format!("{} {}", st.notes.len(), tr("Notifications"))
            }
        }
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Alerts => Act::Open(What::Settings(Page::Alerts)),
                        To::Update => Act::Open(What::Update),
                        To::Home => Act::Open(What::Home),
                        To::Notes => Act::Notes,
                    },
                )
            }
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Word => {
                let s = &st.word.as_ref()?.said;
                let (title, sub) = super::system::words(st, s);
                (if sub.is_empty() { title } else { format!("{title}. {sub}") }, super::system::main_act(s))
            }
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(st.song_panel())),
            Pill::Job => {
                let (h, part, _) = st.job()?;
                (format!("{}: {}", job_name(st, h), percent(part)), Act::Window(h))
            }
            Pill::Next => (st.pill_event().map_or_else(|| tr("Home").to_string(), |(e, _)| e.title.clone()), Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Notifications => {
            if st.toast_in_notifs() {
                let t = st.toast.as_ref()?;
                Some((
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Alerts => Act::Open(What::Settings(Page::Alerts)),
                        To::Update => Act::Open(What::Update),
                        To::Home => Act::Open(What::Home),
                        To::Notes => Act::Notes,
                    },
                ))
            } else {
                w("Notifications")
            }
        }
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Drop => Some((tr("Timer").into(), Act::Toggle(What::Home))),
        Island::Files => Some((format!("{}: {}", tr("File tray"), super::pile::files(st.pile.len())), Act::Toggle(What::Pile))),
        Island::Ai | Island::Status | Island::Apps | Island::Tray | Island::Lyrics | Island::Settings | Island::Desktops => None,
    }
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

/// Every program in the background, pinned ones first.
fn background(st: &State) -> Vec<usize> {
    let mut v: Vec<usize> = st.cfg.bar.tray_pins.iter().filter_map(|pin| st.tray.iter().position(|t| t.available() && st.tray_pin(&t.pin_key) == Some(pin))).collect();
    let rest: Vec<usize> = (0..st.tray.len()).filter(|i| st.tray[*i].available() && !v.contains(i)).collect();
    v.extend(rest);
    v
}
fn tray_slots(ctx: Ctx) -> usize {
    ((ctx.w * 0.18 / 32.0) as usize).max(3)
}
/// Are there more than fit next to the clock?
pub fn tray_overflows(st: &State, ctx: Ctx) -> bool {
    background(st).len() > tray_slots(ctx)
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let all = background(st);
    if all.is_empty() {
        return;
    }
    let visible = if all.len() > tray_slots(ctx) { tray_slots(ctx) - 1 } else { all.len() };
    f.gap(5.0);
    for &i in &all[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < all.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", all.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

/// A line of a song, lit as far as it has been sung.
fn karaoke(ui: &mut Ui, a: Rect, text: &str, passed: f32, lit: Color) {
    // One size smaller for a long line; a longer one still slides along as it is sung.
    let size = if ui.p.measure(text, 14.0, 600) > a.w { 12.5 } else { 14.0 };
    let full = ui.p.measure(text, size, 600).ceil() + 2.0;
    let done = full * passed;
    let shift = (done - a.w * 0.6).clamp(0.0, (full - a.w).max(0.0));
    let line = rect(a.x - shift, a.y, full.max(a.w), a.h);
    let dim = ui.c.dim;
    ui.p.clip(a);
    ui.text(text, line, size, 600, dim);
    ui.p.clip(rect(line.x, a.y, done, a.h));
    ui.text(text, line, size, 600, lit);
    ui.p.unclip();
    ui.p.unclip();
}

/// The lyrics in the left corner.
fn lyrics(f: &mut Flow, st: &State, ctx: Ctx) {
    let Some((key, lines)) = &st.lyrics else { return };
    let Some(t) = st.track.as_ref().filter(|t| *key == crate::state::song(t)) else { return };
    let w = (ctx.w * 0.22).clamp(220.0, 440.0).floor();
    let (i, passed) = smooth_core::lyrics::at(lines, st.song_time(t)).map_or((None, 0.0), |(i, p)| (Some(i), p));
    let text = match i.map(|i| lines[i].text.as_str()) {
        _ if lines.is_empty() => t.title.as_str(),
        Some(s) if !s.is_empty() => s,
        _ => "\u{266a}",
    };
    let col = super::bar::music_color(st);
    f.add(w, |ui, r| {
        let mut a = r.inset(12.0, 0.0);
        ui.p.icon(g::PLAY, a.cut_left(14.0), 10.0, col);
        a.cut_left(8.0);
        karaoke(ui, a, text, passed, col);
        ui.spot(r.inset(0.0, 4.0), text, 16.0, Act::Toggle(st.song_panel()));
    });
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st),
        Island::Drop => return drop(f, st),
        Island::Files => return files(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Lyrics => return lyrics(f, st, ctx),
        Island::Desktops => return desktops(f, st),
        Island::Settings => {
            // Pointed at, it widens to say what it is.
            let name = tr("Settings");
            let w = if st.settings_hover { H + f.sh.measure(name, 13.0, 600, None).0.ceil() + 14.0 } else { H };
            return f.add(w, |ui, r| {
                let mut a = r;
                ui.p.icon(g::SETTINGS, a.cut_left(H), 17.0, ui.c.text);
                if ui.st.settings_hover {
                    ui.text(name, a, 13.0, 600, ui.c.text);
                }
                ui.spot(r, name, r.h / 2.0, Act::Toggle(What::Settings(ui.st.settings_page)));
            });
        }
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Status => {
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, menu: Menu, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                draw(f);
                f.gap(9.0);
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(menu));
                    s.tip = Some(if detail.is_empty() { label.to_owned() } else { detail.clone() });
                    s.detail = detail;
                }
            };
            if let Some(w) = &st.weather {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), Menu::Bar, &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            // With only one there is nothing to tell.
            let active_kb = st.layout_choice.unwrap_or(st.keyboard);
            if let Some(k) = st.keyboards.iter().find(|k| k.id == active_kb).filter(|_| st.cfg.bar.language && st.keyboards.len() > 1) {
                chunk(f, tr("Keyboard language"), k.name.clone(), Act::Open(What::Menu(Menu::Keyboard)), Menu::Bar, &mut |f| f.text(&k.short, 12.5, 600, c.text));
            }
            if st.mic.off || !st.in_use.microphone.is_empty() {
                let (glyph, col, says) = if st.mic.off { (g::MIC_OFF, c.bad, tr("Turn the microphone on")) } else { (g::MIC, c.warn, tr("Turn the microphone off")) };
                let who = st.in_use.microphone.first().map_or(String::new(), |a| tr("{} is listening").replace("{}", &st.program(a)));
                chunk(f, says, who, Act::MicOff(!st.mic.off), Menu::Bar, &mut |f| f.icon(glyph, 14.0, col));
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            let now = match st.in_use.location.first() {
                Some(a) => format!("{now} · {}", tr("{} is using the location").replace("{}", &st.program(a))),
                None => now,
            };
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), Menu::Corner, &mut |f| {
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0, c.good);
                    f.gap(7.0);
                }
                if !st.in_use.location.is_empty() {
                    f.icon(g::PLACE, 13.0, c.dim);
                    f.gap(7.0);
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(3.0);
                    f.sized(&smooth_core::i18n::percent(b.percent), "88%", 12.5, 400, c.dim);
                }
            });
            let active_hp = st.sound.devices.iter().find(|d| d.id == st.sound.device && d.headphones).map(|d| d.name.as_str());
            let bt_devs: Vec<_> = st.net.devices.iter().map(|d| smooth_core::bt::BtDevice { name: &d.name, connected: d.connected, battery: d.battery }).collect();
            if let Some(bt) = smooth_core::bt::pick_battery(&bt_devs, active_hp) {
                let from = f.x;
                f.gap(4.0);
                let pct = bt.battery as f32 / 100.0;
                let (ring_col, track_col, icon_col) = if bt.battery <= 15 {
                    (c.bad, c.bad.alpha(0.3), c.bad)
                } else if bt.battery <= 30 {
                    (c.warn, c.warn.alpha(0.3), c.warn)
                } else {
                    (c.good, c.track, c.text)
                };
                f.add(24.0, |ui, r| {
                    ui.p.ring(r.cx(), r.cy(), 10.5, 2.3, pct, ring_col, track_col);
                    ui.p.icon(g::HEADPHONES, r, 10.0, icon_col);
                });
                f.gap(4.0);
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, &bt.tip, 16.0, Act::Toggle(What::Quick(Quick::Bluetooth)));
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = bt.tip.clone();
                    s.tip = Some(bt.tip);
                }
            }
            let cal = st.cfg.general.calendar;
            let jalali = cal.is_jalali();
            let mut now = if cal.is_dual() {
                format!("{} · {}, {}", smooth_core::i18n::jalali_long_date(day), smooth_core::i18n::long_date(day), st.clock(minutes(st.now)))
            } else if jalali {
                smooth_core::i18n::jalali_long_date(day) + ", " + &st.clock(minutes(st.now))
            } else {
                smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now))
            };
            for (name, ahead) in &st.cities {
                let (time, apart) = st.city_time(*ahead);
                now += &format!("\n{} {time}", tr(name));
                if !apart.is_empty() {
                    now += &format!(" ({apart})");
                }
            }
            let date_label = if jalali { smooth_core::i18n::jalali_short_date(day) } else { format!("{} {}", weekday_short(day.weekday()), day.d) };
            chunk(f, tr("Calendar"), now, Act::Toggle(What::Quick(Quick::Main)), Menu::Clock, &mut |f| {
                f.text(&date_label, 13.0, 400, c.dim);
                f.gap(7.0);
                f.time(&st.clock_now(), 13.5, c.text);
            });
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Notifications => {
            if st.toast_in_notifs() {
                f.x = 0.0;
                draw_toast_banner(f, st);
                return;
            }
            if st.notes.is_empty() {
                // Sleek compact circular bell bubble when quiet; morphs wider when notifications arrive.
                f.x = (f.h - 20.0) / 2.0;
                f.add(20.0, |ui, r| ui.p.icon(g::BELL, r, 15.0, c.dim));
                f.x += (f.h - 20.0) / 2.0;
                return;
            }
            // Collect up to 3 distinct sender apps from the newest notifications.
            let mut senders: Vec<smooth_platform::notify::Note> = vec![];
            for n in &st.notes {
                let key = st.sender(n);
                if !senders.iter().any(|x| st.sender(x) == key) {
                    senders.push(n.clone());
                    if senders.len() == 3 {
                        break;
                    }
                }
            }
            let icon_sz = 22.0;
            let step = 15.0;
            let stack_w = icon_sz + (senders.len().saturating_sub(1)) as f32 * step;
            f.add(stack_w, |ui, r| {
                // Draw back-to-front so the newest app icon sits crisply on top.
                for (idx, n) in senders.iter().enumerate().rev() {
                    let x = r.x + idx as f32 * step;
                    let ir = rect(x, r.cy() - icon_sz / 2.0, icon_sz, icon_sz);
                    if idx + 1 < senders.len() {
                        // Subtle dark ring cutout between overlapping icons for crisp iOS/macOS stacking.
                        ui.p.fill(ir.inset(-1.8, -1.8), 8.5, c.solid.alpha(0.92));
                    }
                    let app_id = st.sender(n);
                    if !app_id.is_empty() {
                        let key = st.cfg.bar.icons.get(&app_id).map_or(app_id.as_str(), |s| s.as_str());
                        ui.picture_rounded(&IconRef::App(key.into()), ir, 6.5);
                    } else {
                        ui.p.fill(ir, 6.5, c.accent.alpha(0.2));
                        ui.p.icon(g::BELL, ir, 12.0, c.accent);
                    }
                }
            });
            f.gap(8.0);
            f.text(&st.notes.len().to_string(), 13.0, 700, c.text);
        }
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), "88%", 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        Island::ShowDesktop => {
            f.gap(2.0);
            f.icon(g::SCREEN, 15.0, c.text);
            f.gap(12.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn recent_bar_apps(st: &State) -> Vec<String> {
    if !st.cfg.bar.recent_apps {
        return vec![];
    }
    st.screen
        .recent_apps(Date::of(st.now), 12)
        .into_iter()
        .filter(|id| !st.tasks.iter().any(|t| t.id == *id) && !st.cfg.bar.hidden_apps.contains(id) && st.apps.iter().any(|a| a.id == *id))
        .take(3)
        .collect()
}

fn divider(f: &mut Flow) {
    let c = f.c;
    f.add(10.0, |ui, r| {
        ui.p.fill(rect(r.cx() - 0.5, r.cy() - 10.0, 1.0, 20.0), 0.5, c.line);
    });
}

/// The way to all windows, and one place for each desktop when there are several.
fn desktops(f: &mut Flow, st: &State) {
    let c = f.c;
    let all = &st.desktops;
    let n = all.names.len();
    let menu = || Act::Open(What::Menu(Menu::Desktops));
    f.gap(3.0);
    f.add(H - 6.0, |ui, r| {
        ui.p.icon(g::TASK_VIEW, r, 16.0, c.text);
        let s = ui.spot(r.center(H - 6.0, r.h - 8.0), tr("Task View"), 16.0, Act::TaskView);
        s.alt = menu();
        s.tip = Some(tr("Task View").into());
    });
    if n > 6 {
        // Too many for a place each.
        f.gap(2.0);
        f.add(f.sh.measure(&format!("{n}/{n}"), 13.0, 600, None).0.ceil() + 4.0, |ui, r| {
            ui.center(&format!("{}/{n}", all.at + 1), r, 13.0, 600, c.text);
            let s = ui.spot(r, &st.desktop_name(all.at), 10.0, menu());
            s.alt = menu();
        });
        f.gap(8.0);
    } else if n > 1 {
        for i in 0..n {
            f.add(27.0, |ui, r| {
                let on = i == all.at;
                let a = r.center(24.0, 24.0);
                if on {
                    ui.p.fill(a, 12.0, c.accent);
                }
                ui.center(&(i + 1).to_string(), a, 12.5, 600, if on { c.on_accent } else { c.dim });
                let name = st.desktop_name(i);
                let s = ui.spot(a, &name, 12.0, Act::Desktop(i));
                s.role = Role::Radio(on);
                s.alt = menu();
                s.tip = Some(name);
            });
        }
        f.gap(6.0);
    } else {
        f.gap(3.0);
    }
}

pub fn button_key(h: isize) -> String {
    format!("win:{h}")
}
/// The button of one window: the icon of its app and its title.
fn button(f: &mut Flow, st: &State, t: &smooth_core::tasks::Task, h: isize, first: bool, w: f32, icon_sz: f32) {
    let (c, fh) = (f.c, f.h);
    f.add(w, |ui, r| {
        let name = st.app_name(&t.id);
        let win = st.wins.iter().find(|x| x.hwnd == h);
        let title = win.map(|x| x.title.trim()).filter(|t| !t.is_empty()).unwrap_or(&name).to_string();
        let (on, alert) = (st.active == h && win.is_some_and(|x| !x.minimized), st.attention.contains(&h));
        let a = r.center(w - 4.0, fh - 8.0);
        let ground = if alert {
            c.warn.alpha(0.24)
        } else if on {
            c.accent.alpha(0.2)
        } else {
            c.card
        };
        ui.p.fill(a, 11.0, ground);
        let s = ui.spot(a, &title, 11.0, Act::Button(h));
        s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
        s.drag = Some(t.id.clone());
        s.pic = Some(button_key(h));
        let wide = w > icon_sz + 40.0;
        let icon = if wide { rect(a.x + 8.0, a.cy() - icon_sz / 2.0, icon_sz, icon_sz) } else { a.center(icon_sz, icon_sz) };
        let draw = match ui.st.icon(st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id)) {
            Some(b) => Drawn::Icon(b, 1.0),
            None => Drawn::Letter(name),
        };
        // What counts for the whole app is on its first button only.
        let own = st.overlays.get(&h).filter(|_| st.cfg.bar.badges).map(|b| Corner::Picture(b.clone()));
        let draw = match own.or_else(|| st.badge(t).filter(|b| first && !matches!(b, Corner::Picture(_)))) {
            Some(b) => Drawn::Marked(Box::new(draw), b),
            None => draw,
        };
        ui.out.sprites.push(Sprite { key: button_key(h), r: icon, draw, magnify: false });
        if wide {
            let x = icon.right() + 8.0;
            ui.text(&title, rect(x, a.y, (a.right() - x - 10.0).max(0.0), a.h), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        }
        let done = st.progress.get(&h).copied().filter(|_| st.cfg.bar.badges).unwrap_or_default();
        let line = |w: f32| rect(a.cx() - w / 2.0, a.bottom() - 4.0, w, 2.6);
        if done != Progress::None {
            let all = line(a.w - 20.0);
            let col = match done {
                Progress::Failed(_) => c.bad,
                Progress::Paused(_) => c.warn,
                _ => c.accent,
            };
            ui.p.fill(all, 1.3, c.track);
            ui.p.fill(rect(all.x, all.y, (all.w * done.part()).max(2.6), all.h), 1.3, col);
        } else if on {
            ui.p.fill(line(16.0), 1.3, c.accent);
        }
    });
}

const RECYCLE_BIN_ID: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let fh = f.h;
    let expanded = st.on_desktop();
    let slot = app_slot(st);
    let icon_sz = if expanded { (st.cfg.bar.icon_size + 8.0).max(34.0) } else { st.cfg.bar.icon_size };
    let mag = st.magnifies();
    f.gap(5.0);
    f.add(slot, |ui, r| {
        let a = r.center(slot - 6.0, fh - 8.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon_sz, icon_sz), draw: Drawn::Mark, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::System));
        s.pic = Some(START.into());
        if mag {
            s.glow = None;
        }
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        if ctx.label > 0.0 && !t.windows.is_empty() {
            for (k, h) in st.standing(t).into_iter().enumerate() {
                button(f, st, t, h, k == 0, ctx.label, icon_sz.min(28.0));
            }
            continue;
        }
        f.add(slot, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(r.center(slot - 4.0, fh - 6.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            if mag {
                s.glow = None;
            }
            let icon = rect(r.cx() - icon_sz / 2.0, r.cy() - icon_sz / 2.0 - 1.0, icon_sz, icon_sz);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            let draw = match st.badge(t) {
                Some(b) => {
                    if let (Corner::Count(n), Some(s)) = (&b, ui.out.spots.last_mut()) {
                        s.label = format!("{}, {}", s.label, tr("{} unread").replace("{}", n));
                    }
                    Drawn::Marked(Box::new(draw), b)
                }
                None => draw,
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            let done = st.progress(t);
            if done != Progress::None {
                let w = icon_sz - 2.0;
                let col = match done {
                    Progress::Failed(_) => c.bad,
                    Progress::Paused(_) => c.warn,
                    Progress::Busy => c.accent.alpha(0.55),
                    _ => c.accent,
                };
                let (x, y) = (r.cx() - w / 2.0, r.bottom() - 6.0);
                // What comes later lies below.
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(x, y, (w * done.part()).max(3.4), 3.4), draw: Drawn::Dot(col), magnify: false });
                ui.out.sprites.push(Sprite { key: format!("way:{}", t.id), r: rect(x, y, w, 3.4), draw: Drawn::Dot(c.track), magnify: false });
            } else if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(slot, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(slot - 6.0, fh - 8.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    let recents = recent_bar_apps(st);
    if !recents.is_empty() {
        divider(f);
        for id in recents {
            f.add(slot, |ui, r| {
                let name = st.app_name(&id);
                let s = ui.spot(r.center(slot - 4.0, fh - 6.0), &name, 11.0, Act::Launch(id.clone()));
                s.alt = Act::Open(What::Menu(Menu::App(id.clone())));
                s.tip = Some(name.clone());
                if mag {
                    s.glow = None;
                }
                let key = st.cfg.bar.icons.get(&id).unwrap_or(&id);
                let draw = match ui.st.icon(key) {
                    Some(b) => Drawn::Icon(b, 0.88),
                    None => Drawn::Letter(name),
                };
                ui.out.sprites.push(Sprite { key: format!("recent:{id}"), r: rect(r.cx() - icon_sz / 2.0, r.cy() - icon_sz / 2.0, icon_sz, icon_sz), draw, magnify: true });
            });
        }
    }
    let show_dl = st.cfg.bar.downloads_folder && st.downloads_dir.is_some();
    if st.cfg.bar.recycle_bin || show_dl {
        divider(f);
    }
    if st.cfg.bar.recycle_bin {
        f.add(slot, |ui, r| {
            let a = r.center(slot - 4.0, fh - 6.0);
            let icon = rect(r.cx() - icon_sz / 2.0, r.cy() - icon_sz / 2.0, icon_sz, icon_sz);
            if let Some(b) = ui.st.icon(RECYCLE_BIN_ID) {
                ui.out.sprites.push(Sprite { key: "sys:recycle".into(), r: icon, draw: Drawn::Icon(b, 1.0), magnify: true });
            } else {
                ui.p.icon(g::DELETE, a, if expanded { 19.0 } else { 17.0 }, c.dim);
            }
            let s = ui.spot(a, tr("Recycle Bin"), 11.0, Act::Url("shell:RecycleBinFolder".into()));
            s.alt = Act::Open(What::Menu(Menu::RecycleBin));
            s.tip = Some(tr("Recycle Bin").into());
            s.pic = Some("sys:recycle".into());
            if mag {
                s.glow = None;
            }
        });
    }
    if let Some(dl) = st.downloads_dir.as_ref().filter(|_| st.cfg.bar.downloads_folder) {
        let dl = dl.clone();
        f.add(slot, |ui, r| {
            let a = r.center(slot - 4.0, fh - 6.0);
            let icon = rect(r.cx() - icon_sz / 2.0, r.cy() - icon_sz / 2.0, icon_sz, icon_sz);
            if let Some(b) = ui.st.icon(&dl) {
                ui.out.sprites.push(Sprite { key: "sys:downloads".into(), r: icon, draw: Drawn::Icon(b, 1.0), magnify: true });
            } else {
                ui.p.icon(g::DOWNLOAD, a, if expanded { 19.0 } else { 17.0 }, c.dim);
            }
            let s = ui.spot(a, tr("Downloads"), 11.0, Act::Url(dl.clone()));
            s.tip = Some(tr("Downloads").into());
            s.pic = Some("sys:downloads".into());
            if mag {
                s.glow = None;
            }
        });
    }
    f.gap(5.0);
}

pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (pill_rest(st) - SHOT_H) / 2.0, w, SHOT_H))
}

/// The pill with nothing going on: what its owner wants to see there.
fn idle(f: &mut Flow, st: &State) {
    let (c, my) = (f.c, &st.cfg.island);
    let large = my.size == PillSize::Large;
    let size = if large { 15.0 } else { 13.5 };
    f.gap(18.0);
    let from = f.x;
    let sep = |f: &mut Flow| {
        if f.x > from {
            f.gap(10.0);
            f.add(3.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 1.5, c.faint));
            f.gap(10.0);
        }
    };
    if my.clock {
        f.time(&st.clock(minutes(st.now)), size + 1.0, c.text);
    }
    if my.date {
        sep(f);
        let day = st.today();
        f.text(&smooth_core::i18n::long_date(day), size, 400, c.dim);
    }
    if let Some(w) = st.weather.as_ref().filter(|_| my.weather) {
        sep(f);
        f.text(sky_glyph(w.sky, w.day), size + 0.5, 400, c.text);
        f.gap(5.0);
        f.text(&degrees(st, w.temp), size, 600, c.text);
    }
    if let Some(b) = st.battery.as_ref().filter(|_| my.battery) {
        sep(f);
        f.icon(battery_glyph(b), size + 3.0, c.text);
        f.gap(5.0);
        f.text(&smooth_core::i18n::percent(b.percent), size, 600, c.text);
    }
    if !my.words.is_empty() {
        sep(f);
        f.text(&my.words, size, 600, c.accent);
    }
    if my.greeting || f.x == from {
        sep(f);
        f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
        f.gap(9.0);
        f.text(&greeting(st), size, 600, c.text);
    }
    f.gap(20.0);
}
/// The resting pill as it is going to look, in the middle of `r`.
pub fn sample(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    let what = What::Island(Island::Pill);
    let (c, h) = (st.palette(&what), pill_rest(st));
    let sh = ui.p.shared();
    let mut f = Flow { ui: None, sh, c, x: 0.0, h };
    idle(&mut f, st);
    let q = r.center(f.x.ceil().min(r.w - 20.0), h);
    let round = super::radius(st, &what, h);
    ui.p.fill(q, round, if st.cfg.look.island_black { Color::BLACK } else { c.solid.alpha(0.55 + 0.4 * st.cfg.look.tint) });
    ui.p.stroke(q, round, 1.0, c.rim);
    let ctx = ui.ctx;
    ui.p.inner(q, |p| {
        let mut ui = Ui::new(p, st, ctx);
        ui.c = c;
        idle(&mut Flow { ui: Some(&mut ui), sh, c, x: 0.0, h }, st);
    });
}

/// The timer next to a song.
fn drop(f: &mut Flow, st: &State) {
    let Some(t) = st.timer.as_ref().filter(|_| st.split()) else { return };
    if st.drop_open {
        return f.add(TIMER_W, timer_card);
    }
    let c = f.c;
    let left = t.left().as_secs_f32();
    let rest = t.paused.is_some();
    f.gap(10.0);
    f.add(26.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.5, 2.8, left / t.total.max(1) as f32, if rest { c.dim } else { c.accent }, c.track);
        ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 10.0, c.dim);
    });
    f.gap(8.0);
    f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 14.0, 600, if rest { c.dim } else { c.text });
    f.gap(14.0);
}

/// The files that wait, or the place to let go of some.
fn files(f: &mut Flow, st: &State) {
    let c = f.c;
    if st.hauling {
        let text = tr("Drop here");
        f.gap(12.0);
        f.icon(g::ADD, 13.0, c.accent);
        f.gap(7.0);
        f.text(text, 13.0, 600, c.text);
        return f.gap(16.0);
    }
    if st.pile.is_empty() {
        return;
    }
    let (icon, step) = (24.0, 9.0);
    f.gap(11.0);
    f.add(super::pile::fan_width(st.pile.len(), icon, step), |ui, r| super::pile::fan(ui, &st.pile, r, icon, step));
    f.gap(8.0);
    f.text(&st.pile.len().to_string(), 14.0, 600, c.text);
    f.gap(14.0);
}

/// The app whose window reports how far it is.
fn job_name(st: &State, h: isize) -> String {
    st.owner.get(&h).map_or(String::new(), |id| st.app_name(id))
}
/// Beside a song there is only room for a ring.
fn job_ring(f: &mut Flow, st: &State) {
    let c = f.c;
    if let Some((_, part, _)) = st.job() {
        f.gap(10.0);
        f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.0, 2.6, part, c.accent, c.track));
    }
}

fn pill(f: &mut Flow, st: &State) {
    let c = f.c;
    match st.pill() {
        Pill::Idle => {
            idle(f, st);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            if let Some((_, line, passed)) = line(st) {
                // As wide as the line, so the pill breathes with the song.
                let w = f.sh.measure(line, 14.0, 600, None).0.ceil() + 2.0;
                f.add(w.clamp(30.0, 420.0), |ui, r| karaoke(ui, r, line, passed, music_color(st)));
                f.gap(14.0);
                f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
                job_ring(f, st);
                return f.gap(16.0);
            }
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
            let shown = w.clamp(60.0, 210.0);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, r.cy() - 17.0, r.w, 18.0), Some(rect(r.x, r.cy(), r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, 11.5, 400, c.dim);
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
            job_ring(f, st);
            f.gap(16.0);
        }
        Pill::Job => {
            let Some((h, part, runs)) = st.job() else { return };
            let icon = st.owner.get(&h).cloned().unwrap_or_default();
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 14.0, 2.6, part, if runs { c.accent } else { c.warn }, c.track);
                ui.picture(&IconRef::App(icon), r.center(17.0, 17.0));
            });
            f.gap(10.0);
            let name = job_name(st, h);
            let w = f.sh.measure(&name, 13.0, 600, None).0.min(180.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&name, r, 13.0, 600, c.text));
            f.gap(9.0);
            if runs {
                f.sized(&percent(part), "100%", 13.0, 600, c.accent);
            } else {
                f.text(tr("Paused"), 12.5, 400, c.dim);
            }
            f.gap(16.0);
        }
        Pill::Timer if timer_open(st) => f.add(TIMER_W, timer_card),
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => draw_toast_banner(f, st),
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, r.cy() - 17.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, r.cy(), r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Word => super::system::pill(f, st),
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Brightness => {
            let v = st.brightness_level.or_else(|| st.screens.first().map(|s| s.level)).unwrap_or(0.0).clamp(0.0, 1.0);
            f.gap(16.0);
            f.icon(g::SUN, 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next => {
            let Some((e, kind)) = st.pill_event() else { return };
            let col = e.color.unwrap_or(c.accent);
            f.gap(14.0);
            match kind {
                PillEventKind::Ongoing => {
                    f.add(16.0, |ui, r| {
                        ui.p.circle(r.cx(), r.cy(), 7.0, col.alpha(0.26));
                        ui.p.circle(r.cx(), r.cy(), 3.8, col);
                    });
                    f.gap(8.0);
                    let w = f.sh.measure(&e.title, 13.0, 600, None).0.min(200.0).ceil() + 1.0;
                    f.add(w, |ui, r| ui.text(&e.title, r, 13.0, 600, c.text));
                    f.gap(8.0);
                    let tag = if e.end > e.start { format!("{} {}", span((e.end - st.now).max(60)), tr("left")) } else { tr("now").to_string() };
                    f.text(&tag, 12.0, 600, col);
                }
                PillEventKind::NextToday => {
                    draw_mini_calendar(f, st, col);
                    f.gap(9.0);
                    let w = f.sh.measure(&e.title, 13.0, 600, None).0.min(200.0).ceil() + 1.0;
                    f.add(w, |ui, r| ui.text(&e.title, r, 13.0, 600, c.text));
                    f.gap(8.0);
                    let left = (e.start - st.now).max(60);
                    f.text(&format!("{} {}", tr("in"), span(left)), 12.0, 600, col);
                }
                PillEventKind::AllDayToday => {
                    draw_mini_calendar(f, st, col);
                    f.gap(9.0);
                    let w = f.sh.measure(&e.title, 13.0, 600, None).0.min(200.0).ceil() + 1.0;
                    f.add(w, |ui, r| ui.text(&e.title, r, 13.0, 600, c.text));
                    f.gap(8.0);
                    f.text(tr("Today"), 12.0, 500, col);
                }
            }
            f.gap(16.0);
        }
    }
}

/// Live toast notification banner: rendered inside the dedicated Notifications island when enabled, or in the Pill.
fn draw_toast_banner(f: &mut Flow, st: &State) {
    let c = f.c;
    let Some(Toast { note: n, ids, .. }) = &st.toast else { return };
    let timer = n.link.as_deref() == Some(TIMER_NOTE);
    if let Some(left) = st.rang_until.filter(|_| timer).map(|t| t.saturating_duration_since(std::time::Instant::now())) {
        // It swells and fades a few times, and is gone at the end.
        let gone = 1.0 - left.as_secs_f32() / RINGS.as_secs_f32();
        let glow = if st.look.animations { (gone * std::f32::consts::PI * 4.0).sin().powi(2) } else { 0.5 };
        if let Some(ui) = &mut f.ui {
            let a = ui.p.area();
            ui.p.fill(a, a.h / 2.0, c.accent.alpha(0.5 * glow));
        }
    }
    // The words are in the picture.
    if let Some((d, w, h)) = st.toast_drawing().filter(|_| !st.toast_in_notifs()) {
        let lifted = d.lifted;
        let key = format!("{}{}", crate::icons::BIG, n.picture.as_deref().unwrap_or(""));
        f.gap(14.0);
        if !lifted {
            f.add(28.0, |ui, r| ui.sender(n, r.center(28.0, 28.0)));
            f.gap(10.0);
        }
        f.add(w, |ui, r| match st.icon(&key) {
            // The face has the sign of its program in the corner, like those of notifications with words.
            Some(b) if lifted => {
                let q = r.center(w, h);
                ui.p.image(&b, q, 0.0, 1.0);
                let face = h * smooth_core::drawn::FACE_SHARE;
                ui.sender(n, rect(q.x + face - 17.0, q.cy() + face / 2.0 - 17.0, 20.0, 20.0));
            }
            Some(b) => ui.p.image(&b, r.center(w, h), 12.0, 1.0),
            None => ui.p.fill(r.center(w, h), 12.0, c.track),
        });
        f.gap(6.0);
        f.add(30.0, |ui, r| {
            ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::ToastDismiss);
        });
        return f.gap(10.0);
    }
    f.gap(16.0);
    f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
        Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
        None if timer => {
            let q = r.center(32.0, 32.0);
            ui.p.circle(q.cx(), q.cy(), 16.0, c.accent);
            ui.p.icon(g::TIMER, q, 16.0, c.on_accent);
        }
        None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
        None => ui.p.icon(g::BELL, r, 20.0, c.dim),
    });
    f.gap(13.0);
    let body = n.body.replace('\n', " · ");
    let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
    // How much this sender has said, beside the name.
    let count = (ids.len() > 1).then(|| ids.len().to_string());
    let cw = count.as_ref().map_or(0.0, |s| (f.sh.measure(s, 11.0, 600, None).0.ceil() + 14.0).max(22.0));
    let name = f.sh.measure(if n.title.is_empty() { &n.app } else { &n.title }, 13.5, 600, None).0.ceil() + 2.0;
    let w = if count.is_some() { w.max((name + 8.0 + cw).min(332.0)) } else { w };
    f.add(w, |ui, r| {
        if let Some(s) = &count {
            let q = rect(r.x + (name + 8.0).min(r.w - cw), 12.0, cw, 18.0);
            ui.p.fill(q, 9.0, c.accent.alpha(0.2));
            ui.center(s, q, 11.0, 600, c.accent);
        }
        let r = rect(r.x, r.y, if count.is_some() { r.w - cw - 6.0 } else { r.w }, r.h);
        ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
        ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, w, 18.0), 12.5, 400, c.dim);
    });
    f.gap(8.0);
    if st.reminders.iter().any(|r| r.0.id == n.id) {
        let label = tr("In 5 min");
        let w = f.sh.measure(label, 13.0, 600, None).0.ceil() + 26.0;
        f.add(w, |ui, r| ui.button(r.center(w, 30.0), None, label, Kind::Normal, Act::Snooze(n.id)).label = tr("Remind me again in 5 minutes").into());
        f.gap(4.0);
    }
    // Pointing anywhere opens the field; this says that there is one.
    if n.reply.is_some() {
        f.add(30.0, |ui, r| {
            ui.icon_button(r.center(28.0, 28.0), g::REPLY, tr("Reply"), Act::NoteReply(n.id));
        });
        f.gap(2.0);
    }
    f.add(30.0, |ui, r| {
        ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::ToastDismiss);
    });
    f.gap(12.0);
}

pub const REPLY_WIDE: f32 = 430.0;
/// One line of the message and three of them.
const LINE: f32 = 18.0;
const LINES: f32 = 3.0;
pub fn reply_size(st: &State, sh: &Shared) -> (f32, f32) {
    let h = st.answer.as_ref().map_or(LINE, |a| sh.measure(&said(a), 12.5, 400, Some(REPLY_WIDE - 104.0)).1);
    (REPLY_WIDE, 106.0 + h.clamp(LINE, LINE * LINES).ceil())
}
/// What stands under the name of the sender.
fn said(a: &crate::state::Answer) -> String {
    let n = &a.note;
    match a.stage {
        Sending::Failed => tr("It did not go out. Click here to answer in the program").to_string(),
        Sending::Unsure => tr("No word from the program. Click here to look there").to_string(),
        _ if n.body.is_empty() => n.app.clone(),
        _ => n.body.trim().to_string(),
    }
}
/// The message as it stood on the pill, with a field under it.
pub fn reply(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(a) = &st.answer else { return };
    let n = &a.note;
    let mut area = ui.p.area();
    let tall = area.h - 106.0;
    let mut head = area.cut_top(48.0 + tall);
    // As before, a click on it opens the program.
    ui.spot(head.inset(8.0, 6.0), &format!("{}: {}. {}", n.app, n.title, n.body), 18.0, Act::NoteOpen(n.id));
    head.cut_left(16.0);
    let face = head.cut_left(34.0);
    ui.sender(n, rect(face.x, 14.0, 34.0, 34.0));
    head.cut_left(12.0);
    let x = head.cut_right(42.0);
    ui.icon_button(rect(x.x, 17.0, 28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    let failed = matches!(a.stage, Sending::Failed | Sending::Unsure);
    ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(head.x, 14.0, head.w, 20.0), 13.5, 600, c.text);
    ui.para(&said(a), rect(head.x, 35.0, head.w, tall), 12.5, if failed { c.bad } else { c.dim });
    let mut row = rect(area.x + 14.0, area.y, area.w - 28.0, 42.0);
    let send = row.cut_right(42.0);
    row.cut_right(8.0);
    let hint = n.reply.as_ref().map(|r| r.hint.trim()).filter(|h| !h.is_empty() && h.chars().count() < 40).unwrap_or(tr("Reply…"));
    ui.field(row, Field::Reply, hint, None, 13.5);
    let going = a.stage == Sending::Going;
    let ready = !going && !st.draft(Field::Reply).trim().is_empty();
    ui.p.fill(send, 14.0, if ready { c.accent } else { c.track });
    ui.p.icon(if going { g::MORE } else { g::SEND }, send, 16.0, if ready { c.on_accent } else { c.dim });
    ui.spot(send, if going { tr("Sending…") } else { tr("Send") }, 14.0, if ready { Act::Submit(Field::Reply) } else { Act::Field(Field::Reply) });
}

/// Crisp Apple-style live Calendar squircle: clipped accent header + clean bright page + bold day number (zero stroke).
fn draw_mini_calendar(f: &mut Flow, st: &State, col: Color) {
    let day = st.today();
    let num = if st.cfg.general.calendar.is_jalali() { smooth_core::date::persian_digits(&day.to_jalali().d.to_string()) } else { day.d.to_string() };
    f.add(24.0, |ui, r| {
        let b = r.center(22.0, 22.0);
        let sheet = smooth_core::color::rgb(0xF3F5F9);
        let ink = smooth_core::color::rgb(0x14161D);
        // Clean full squircle page body.
        ui.p.fill(b, 6.5, sheet);
        // Razor-sharp top color header clipped cleanly to the exact squircle top corners with a flat bottom seam.
        ui.p.clip(rect(b.x, b.y, b.w, 6.5));
        ui.p.fill(b, 6.5, col);
        ui.p.unclip();
        // Two subtle binding rings on the header.
        let ring = Color::WHITE.alpha(0.55);
        ui.p.circle(b.x + 6.0, b.y + 3.2, 1.05, ring);
        ui.p.circle(b.right() - 6.0, b.y + 3.2, 1.05, ring);
        // Crisp bold day number optically centered in the sheet.
        ui.center(&num, rect(b.x, b.y + 6.0, b.w, b.h - 6.5), 11.5, 700, ink);
    });
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
