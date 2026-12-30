//! Settings. Each page is a list of rows; every change applies at once.
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::tr;
use smooth_core::release::Version;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 934.0;
pub const H: f32 = 660.0;
const NAV: f32 = 240.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;
const TILE_GAP: f32 = 10.0;
/// The first page of each group in the list on the left, and what the group is called.
const GROUPS: [(Page, &str); 3] = [(Page::Look, "Appearance"), (Page::Music, "Features"), (Page::General, "System")];
const GROUP_H: f32 = 24.0;

/// The sign of a page, the colour it stands on, and its name.
fn page(p: Page) -> (char, u32, &'static str) {
    match p {
        Page::General => (g::SETTINGS, 0x7c8596, tr("General")),
        Page::Look => (g::BRUSH, 0xa06cf0, tr("Colours and type")),
        Page::Bar => (g::APPS, 0xf28a2e, tr("Place and bar")),
        Page::Island => (g::FOCUS, 0x23262e, tr("Island")),
        Page::Music => (g::PLAY, 0x2fb765, tr("Music and lyrics")),
        Page::Home => (g::HOME, 0x3f8ff0, tr("Home panel")),
        Page::Search => (g::SEARCH, 0x5b6cf0, tr("Start and search")),
        Page::Alerts => (g::BELL, 0xec5463, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, 0x7c8596, tr("Shortcuts")),
        Page::Feeds => (g::GLOBE, 0x23a9b8, tr("Weather and calendars")),
        Page::Privacy => (g::SHIELD, 0x3f8ff0, tr("Privacy")),
        Page::About => (g::INFO, 0x7c8596, tr("About")),
    }
}
fn badge(ui: &Ui, p: Page, r: Rect) {
    let (gl, col, _) = page(p);
    ui.p.fill(r, r.h * 0.29, rgb(col));
    ui.p.icon(gl, r, r.h * 0.54, Color::WHITE);
}

/// 1 240 000
fn grouped(n: usize) -> String {
    let s = n.to_string();
    s.char_indices().flat_map(|(i, c)| [(i > 0 && (s.len() - i) % 3 == 0).then_some('\u{a0}'), Some(c)]).flatten().collect()
}
/// What is looked for, without capitals and marks.
fn wanted(st: &State) -> String {
    plain(st.draft(Field::Options).trim())
}
fn plain(s: &str) -> String {
    s.chars().map(smooth_core::search::fold).collect()
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let find = wanted(ui.st);
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(40.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    nav.cut_top(4.0);
    ui.field(nav.cut_top(34.0), Field::Options, tr("Find a setting"), Some(g::SEARCH), 13.0);
    nav.cut_top(10.0);
    let step = ((nav.h - GROUP_H * GROUPS.len() as f32) / Page::ALL.len() as f32).min(42.0);
    for x in Page::ALL {
        if let Some((_, name)) = GROUPS.iter().find(|g| g.0 == x) {
            let r = nav.cut_top(GROUP_H);
            ui.text(tr(name), rect(r.x + 10.0, r.bottom() - 19.0, r.w - 20.0, 16.0), 11.5, 600, c.faint);
        }
        let r = nav.cut_top(step).inset(0.0, 1.5);
        let on = x == p && find.is_empty();
        let name = page(x).2;
        if on {
            ui.p.fill(r, 12.0, c.raised);
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(9.0, 0.0);
        badge(ui, x, q.cut_left(25.0).center(25.0, 25.0));
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    // The way back stands where the way there was.
    let back = if ui.st.undo.as_ref().is_some_and(|u| u.cfg.is_some()) {
        Some((g::UNDO, tr("Undo"), Kind::Normal, Act::Undo))
    } else {
        p.part().filter(|x| find.is_empty() && ui.st.cfg.changed(*x)).map(|x| (g::RESTART, tr("Back to default"), Kind::Quiet, Act::ResetPage(x)))
    };
    if let Some((glyph, label, kind, act)) = back {
        head.cut_right(6.0);
        let w = ui.p.measure(label, 13.0, 600) + 52.0;
        ui.button(head.cut_right(w).center(w, 32.0), Some(glyph), label, kind, act);
    }
    ui.text(if find.is_empty() { page(p).2 } else { tr("Found") }, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    let h = measure(ui, a.w, &find, p).0;
    ui.out.body = Some((a, h + 12.0));
    if h == 0.0 {
        ui.empty(rect(a.x, a.y, a.w, 200.0), g::SEARCH, tr("Nothing found"), tr("Try another word"));
    }
}

/// Lay the page out without painting: how high it is, and how high each of its groups.
fn measure(ui: &mut Ui, w: f32, find: &str, p: Page) -> (f32, Vec<f32>) {
    let mut l = List { ui, a: rect(0.0, 0.0, w, 1e5), dry: true, find: find.into(), groups: vec![], at: 0, open: false };
    all(&mut l, p);
    l.close();
    (1e5 - l.a.h, l.groups)
}
pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    let find = wanted(ui.st);
    let groups = measure(ui, a.w, &find, p).1;
    all(&mut List { ui, a, dry: false, find, groups, at: 0, open: false }, p);
}
/// One page, or what was found on any of them.
fn all(l: &mut List, p: Page) {
    if l.find.is_empty() {
        return rows(l, p);
    }
    for x in Page::ALL {
        // The name of a page stands for all that is on it.
        let find = if plain(page(x).2).contains(&l.find) { String::new() } else { l.find.clone() };
        if found(l.ui, l.a.w, &find, x) {
            l.close();
            let r = l.a.cut_top(34.0);
            if !l.dry {
                badge(l.ui, x, rect(r.x + 4.0, r.y + 6.0, 20.0, 20.0));
                l.ui.text(page(x).2, rect(r.x + 33.0, r.y, r.w - 40.0, 32.0), 12.5, 600, l.ui.c.dim);
            }
            let before = std::mem::replace(&mut l.find, find);
            rows(l, x);
            l.find = before;
        }
    }
}
fn found(ui: &mut Ui, w: f32, find: &str, p: Page) -> bool {
    let mut l = List { ui, a: rect(0.0, 0.0, w, 1e5), dry: true, find: find.into(), groups: vec![], at: 0, open: false };
    rows(&mut l, p);
    l.a.h < 1e5
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// Only rows with this in them.
    find: String,
    /// The heights of the cards the rows stand on, found out in a dry run, and which one is next.
    groups: Vec<f32>,
    at: usize,
    open: bool,
}

type Pick<'x> = (&'x str, bool, Change);
type Draw<'x> = Box<dyn Fn(&Ui, Rect) + 'x>;
/// A choice shown as a picture.
struct Tile<'x> {
    label: String,
    on: bool,
    act: Act,
    /// Takes it away for good.
    gone: Option<Act>,
    draw: Draw<'x>,
}
fn tile<'x>(label: &str, on: bool, f: impl Fn(&mut Config) + 'static, draw: impl Fn(&Ui, Rect) + 'x) -> Tile<'x> {
    Tile { label: label.into(), on, act: Act::Set(Rc::new(f)), gone: None, draw: Box::new(draw) }
}

impl List<'_, '_, '_> {
    /// The card ends here.
    fn close(&mut self) {
        if std::mem::take(&mut self.open) {
            self.a.cut_top(8.0);
        }
    }
    fn matches(&self, title: &str, sub: &str) -> bool {
        self.find.is_empty() || plain(title).contains(&self.find) || plain(sub).contains(&self.find)
    }
    fn section(&mut self, s: &str) {
        if !self.find.is_empty() {
            return;
        }
        self.close();
        self.a.cut_top(4.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Pictures to choose from.
    fn tiles(&mut self, title: &str, across: usize, high: f32, items: Vec<Tile>) {
        if !self.matches(title, "") {
            return;
        }
        self.close();
        if !title.is_empty() {
            let r = self.a.cut_top(26.0);
            if !self.dry {
                self.ui.text(title, r.inset(4.0, 0.0), 13.0, 400, self.ui.c.text);
            }
        }
        let c = self.ui.c;
        for row in items.chunks(across) {
            let r = self.a.cut_top(high + 28.0);
            self.a.cut_top(6.0);
            if self.dry {
                continue;
            }
            for (t, cell) in row.iter().zip(r.columns(across, TILE_GAP)) {
                let pic = rect(cell.x + 3.0, cell.y + 3.0, cell.w - 6.0, high - 3.0);
                (t.draw)(self.ui, pic);
                if t.on {
                    self.ui.p.stroke(pic.inset(-2.5, -2.5), 14.5, 2.0, c.accent);
                }
                self.ui.center(&t.label, rect(cell.x, pic.bottom() + 4.0, cell.w, 20.0), 12.0, if t.on { 600 } else { 400 }, if t.on { c.text } else { c.dim });
                let s = self.ui.spot(cell, &t.label, 14.0, t.act.clone());
                s.role = Role::Radio(t.on);
                s.detail = title.into();
                if let Some(gone) = &t.gone {
                    let x = rect(pic.right() - 24.0, pic.y + 4.0, 20.0, 20.0);
                    self.ui.p.circle(x.cx(), x.cy(), 10.0, c.solid.alpha(0.8));
                    self.ui.p.icon(g::CLOSE, x, 8.5, c.text);
                    self.ui.spot(x, tr("Remove"), 10.0, gone.clone());
                }
            }
        }
        self.a.cut_top(4.0);
    }
    /// The pill of the user, on a piece of desktop.
    fn sample(&mut self) {
        if !self.find.is_empty() {
            return;
        }
        self.close();
        let r = self.a.cut_top(112.0);
        self.a.cut_top(6.0);
        if !self.dry {
            let c = self.ui.c;
            desktop(self.ui, r, &c);
            super::bar::sample(self.ui, r);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire row.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        if !self.matches(title, sub) {
            return None;
        }
        let r = self.a.cut_top(if sub.is_empty() { 46.0 } else { 58.0 });
        let first = !std::mem::replace(&mut self.open, true);
        if self.dry {
            if first {
                self.groups.push(0.0);
            }
            *self.groups.last_mut().unwrap() += r.h;
            return None;
        }
        let c = self.ui.c;
        if first {
            let h = self.groups.get(self.at).copied().unwrap_or(r.h);
            self.at += 1;
            self.ui.p.fill(rect(r.x, r.y, r.w, h), ROW_RADIUS + 2.0, c.card);
        } else {
            self.ui.p.fill(rect(r.x + ROW_PAD, r.y - 0.5, r.w - 2.0 * ROW_PAD, 1.0), 0.0, c.line);
        }
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.dim);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A slider with what it stands at written next to it.
    fn slide(&mut self, title: &str, sub: &str, v: f32, says: &str, slide: Slide) {
        let Some(q) = self.row(title, sub, 270.0) else { return };
        let c = self.ui.c;
        self.ui.slider(rect(q.right() - 262.0, q.cy() - 12.0, 196.0, 24.0), v, None, title, slide);
        self.ui.right(says, rect(q.right() - 62.0, q.y, 62.0, q.h), 12.5, 400, c.dim);
    }
    /// A time of day, half an hour earlier or later at each click.
    fn time(&mut self, title: &str, says: &str, f: fn(&mut Config, i32)) {
        let Some(q) = self.row(title, "", 156.0) else { return };
        let r = rect(q.right() - 156.0, q.cy() - 16.0, 156.0, 32.0);
        for (at, sign, name, by) in [(r.x, "−", tr("Earlier"), -1), (r.right() - 36.0, "+", tr("Later"), 1)] {
            self.ui.button(rect(at, r.y, 36.0, r.h), None, sign, Kind::Normal, Act::Set(Rc::new(move |c| f(c, by)))).detail = format!("{title}: {name}, {says}");
        }
        self.ui.center(says, rect(r.x + 36.0, r.y, r.w - 72.0, r.h), 13.5, 600, self.ui.c.text);
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        if !self.find.is_empty() {
            return;
        }
        self.close();
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Notifications => tr("Notifications"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => "AI",
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::ShowDesktop => tr("Show desktop"),
        Island::Desktops => tr("Virtual desktops"),
        Island::Lyrics => tr("Song lyrics"),
        Island::Settings => tr("Settings"),
        Island::Drop => tr("Timer"),
        Island::Files => tr("File tray"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Seconds"), tr("On the clock of the bar. Takes a little more power"), cfg.general.seconds, |c| c.general.seconds ^= true);
            for &(name, ahead) in &st.cities {
                let (time, apart) = st.city_time(ahead);
                let now = if apart.is_empty() { time } else { format!("{time} ({apart})") };
                l.button(tr(name), &now, tr("Remove"), Act::Set(Rc::new(move |c| c.general.cities.retain(|x| x != name))));
            }
            if st.cities.len() < smooth_core::clocks::MOST {
                l.field(tr("Time in another city"), tr("Above the calendar, and when you point at the clock"), Field::City, tr("Search for a city"));
                let new = smooth_core::clocks::find(st.draft(Field::City), 7).into_iter().filter(|c| !cfg.general.cities.iter().any(|x| x == c.name));
                for c in new.take(4) {
                    l.button(tr(c.name), "", tr("Choose"), Act::City(c.name));
                }
            }
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Colour sets"));
            let mut sets: Vec<Tile> = SCHEMES
                .iter()
                .map(|(name, theme, accent, tint)| {
                    let s = Scheme { name: tr(name).into(), theme: *theme, accent: accent.to_string(), tint: *tint };
                    set(st, s, None)
                })
                .collect();
            for (i, s) in cfg.look.saved.iter().enumerate() {
                let gone: Change = Rc::new(move |c| {
                    if i < c.look.saved.len() {
                        c.look.saved.remove(i);
                    }
                });
                sets.push(set(st, s.clone(), Some(Act::Set(gone))));
            }
            l.tiles("", 4, 76.0, sets);
            let known = SCHEMES.iter().any(|(_, theme, accent, tint)| cfg.look.wears(&Scheme { name: String::new(), theme: *theme, accent: accent.to_string(), tint: *tint }))
                || cfg.look.saved.iter().any(|s| cfg.look.wears(s));
            if !known && cfg.look.saved.len() < Look::SAVED_MAX {
                let name = (1..).map(|n| tr("Mine {}").replace("{}", &n.to_string())).find(|n| !cfg.look.saved.iter().any(|s| s.name == *n)).unwrap_or_default();
                l.button(tr("Keep these colours"), tr("As a set of your own, to come back to"), tr("Keep"), Act::Set(Rc::new(move |c| c.look.keep(&name))));
            }
            l.section(tr("Own colours"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            accent(l);
            l.field(tr("Colour of your own"), tr("Six signs, as in #fb923c"), Field::Accent, "#fb923c");
            l.section(tr("Glass"));
            let clear = 1.0 - (cfg.look.tint - Look::TINT_MIN) / (Look::TINT_MAX - Look::TINT_MIN);
            l.slide(tr("Transparency"), tr("Panels with text stay dense enough to be read"), clear, &smooth_core::i18n::percent((clear * 100.0).round() as i32), Slide::Tint);
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            l.tiles(tr("Typeface"), 5, 66.0, Font::ALL.iter().map(|f| tile(f.name(), cfg.look.font == *f, move |c| c.look.font = *f, move |ui, r| specimen(ui, r, *f))).collect());
            l.section(tr("Windows opening and closing"));
            let kinds = [(tr("Pop"), WindowMotion::Pop), (tr("Glide"), WindowMotion::Glide), (tr("Off"), WindowMotion::Off)];
            l.tiles(tr("Window animation"), 3, 76.0, kinds.map(|(n, k)| tile(n, cfg.look.windows == k, move |c| c.look.windows = k, move |ui, r| flight(ui, r, k))).into());
            if cfg.look.windows != WindowMotion::Off {
                l.toggle(tr("Turn off the Windows animation"), tr("So that two do not play at once; it comes back when you quit or remove Obar"), cfg.look.native_off, |c| c.look.native_off ^= true);
                let (least, most) = (Look::WINDOW_MS_MIN as f32, Look::WINDOW_MS_MAX as f32);
                let ms = cfg.look.window_ms;
                l.slide(tr("Speed of windows"), tr("Further right is faster"), (most - ms as f32) / (most - least), &format!("{ms} ms"), Slide::WindowSpeed);
            }
            l.section(tr("Panels"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed of panels"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.section(tr("Position"));
            let places = [(tr("Island at the top"), Edge::Bottom, true), (tr("All at the bottom"), Edge::Bottom, false), (tr("All at the top"), Edge::Top, false)];
            let now = (cfg.bar.edge, cfg.bar.pill_top());
            l.tiles(
                tr("Place on the screen"),
                3,
                104.0,
                places
                    .map(|(n, edge, apart)| {
                        let to = move |c: &mut Config| {
                            c.bar.edge = edge;
                            if edge == Edge::Bottom {
                                c.bar.island_top = apart;
                            }
                        };
                        tile(n, now == (edge, apart), to, move |ui, r| screen(ui, r, &ui.c, edge, apart, 1.0, false))
                    })
                    .into(),
            );
            let (edge, apart) = now;
            let ways = [(tr("Always"), Hide::Always, 0.28, false), (tr("When in the way"), Hide::Covered, 0.5, true), (tr("Never"), Hide::Never, 1.0, false)];
            l.tiles(
                tr("Hide by itself"),
                3,
                104.0,
                ways.map(|(n, h, seen, big)| tile(n, cfg.bar.hide == h, move |c| c.bar.hide = h, move |ui, r| screen(ui, r, &ui.c, edge, apart, seen, big))).into(),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                _ => l.note(tr("Touch the screen edge to bring it back. The island still comes out for new songs, notifications, codes and the volume.")),
            }
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("Main shows all") => AppsOn::MainAndOwn, tr("Only that screen's") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            let on = cfg.bar.order.contains(&Island::ShowDesktop);
            let desktop = Island::ShowDesktop;
            l.switch(island_name(desktop), tr("A button in the right corner"), on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != desktop) } else { c.bar.order.push(desktop) })));
            let on = cfg.bar.order.contains(&Island::Desktops);
            l.switch(
                island_name(Island::Desktops),
                tr("Task View and your desktops, next to the settings button"),
                on,
                Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Desktops) } else { c.bar.order.insert(0, Island::Desktops) })),
            );
            if st.keyboards.len() > 1 {
                l.toggle(tr("Keyboard language"), "", cfg.bar.language, |c| c.bar.language ^= true);
            }
            l.section(tr("Apps"));
            l.toggle(tr("A button for every window"), tr("With its title, side by side, instead of one icon for each app. Icons do not grow then"), cfg.bar.titles, |c| c.bar.titles ^= true);
            l.toggle(tr("Badges and progress"), tr("What apps put on their icon: unread messages, how far a download is"), cfg.bar.badges, |c| c.bar.badges ^= true);
            l.toggle(tr("Peek at windows"), tr("Point at a preview to see its window, or at the desktop button to see the desktop"), cfg.bar.peek, |c| c.bar.peek ^= true);
            let (size, range) = (cfg.bar.icon_size, Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN);
            l.slide(tr("App icon size"), "", (size - Bar::ICON_SIZE_MIN) / range, &format!("{} px", size as u32), Slide::IconSize);
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            if cfg.bar.magnify {
                let v = cfg.bar.magnify_strength;
                l.slide(tr("Magnification"), "", v, &smooth_core::i18n::percent((v * 100.0).round() as i32), Slide::Magnify);
            }
            l.toggle(tr("Expand on desktop"), tr("Makes the apps dock larger when all windows are minimized"), cfg.bar.desktop_expand, |c| c.bar.desktop_expand ^= true);
            l.toggle(tr("Show recent apps"), tr("Suggests up to 3 recently used unpinned apps on the bar"), cfg.bar.recent_apps, |c| c.bar.recent_apps ^= true);
            l.toggle(tr("Show Recycle Bin"), tr("Adds a Recycle Bin button at the end of the apps island"), cfg.bar.recycle_bin, |c| c.bar.recycle_bin ^= true);
            l.toggle(tr("Show Downloads folder"), tr("Adds a Downloads folder button next to the Recycle Bin"), cfg.bar.downloads_folder, |c| c.bar.downloads_folder ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Island => {
            let my = &cfg.island;
            l.sample();
            l.section(tr("When nothing is going on"));
            l.toggle(tr("Clock"), "", my.clock, |c| c.island.clock ^= true);
            l.toggle(tr("Date"), "", my.date, |c| c.island.date ^= true);
            l.toggle(tr("Weather"), if cfg.weather.town.is_none() { tr("Choose a town first, under Weather and calendars") } else { "" }, my.weather, |c| c.island.weather ^= true);
            if st.battery.is_some() || my.battery {
                l.toggle(tr("Battery"), "", my.battery, |c| c.island.battery ^= true);
            }
            l.toggle(tr("Greeting"), "", my.greeting, |c| c.island.greeting ^= true);
            l.toggle(tr("Next in the calendar"), tr("Takes the place of the rest while there is something today"), my.event, |c| c.island.event ^= true);
            l.field(tr("Words of your own"), tr("Up to 40 letters, then Enter"), Field::Words, tr("One day at a time"));
            l.section(tr("Shape"));
            l.pick(tr("Size of the island"), "", picks!(cfg.island.size, island.size; tr("Small") => PillSize::Small, tr("Normal") => PillSize::Normal, tr("Large") => PillSize::Large));
            l.slide(tr("Roundness"), "", my.corner, &smooth_core::i18n::percent((my.corner * 100.0).round() as i32), Slide::Corner);
            l.toggle(tr("Split in two"), tr("With music and a timer at once, the timer gets a drop of its own"), my.split, |c| c.island.split ^= true);
            l.toggle(tr("Light round the island"), tr("Runs along its edge while music plays, in the colour of the cover"), my.ring, |c| c.island.ring ^= true);
            l.toggle(tr("Downloads and copies"), tr("How far they are, for apps that tell Windows"), my.progress, |c| c.island.progress ^= true);
            l.toggle(tr("Black island"), tr("Like on an iPhone, in light and dark"), cfg.look.island_black, |c| c.look.island_black ^= true);
            l.toggle(tr("Always there"), tr("Also when the bar hides; full-screen programs still cover it"), my.stay, |c| c.island.stay ^= true);
            l.section(tr("The system"));
            l.toggle(tr("Microphone and camera"), tr("Which app begins to use them, with a button that silences the microphone for all apps"), my.privacy, |c| c.island.privacy ^= true);
            l.toggle(tr("USB drives"), tr("Open or eject them when they are plugged in"), my.drives, |c| c.island.drives ^= true);
            l.toggle(tr("Programs that do not respond"), tr("Wait for them or end them"), my.stuck, |c| c.island.stuck ^= true);
        }
        Page::Music => {
            l.section(tr("Song lyrics"));
            let (edge, apart) = (cfg.bar.edge, cfg.bar.pill_top());
            let at = [(tr("On the island"), LyricsAt::Island), (tr("On the bar"), LyricsAt::Bar), (tr("Off"), LyricsAt::Off)];
            l.tiles(tr("Where the lyrics are"), 3, 104.0, at.map(|(n, x)| tile(n, cfg.bar.lyrics_at == x, move |c| c.bar.lyrics_at = x, move |ui, r| sing(ui, r, edge, apart, x))).into());
            if cfg.bar.lyrics_at == LyricsAt::Island {
                l.toggle(tr("Stay while it sings"), tr("Off: the island hides, point at the top edge to read along"), cfg.bar.lyrics_stay, |c| c.bar.lyrics_stay ^= true);
            }
            if cfg.bar.lyrics_at != LyricsAt::Off {
                l.toggle(tr("Also for what plays in the browser"), tr("For YouTube and the like. The titles of what you watch there go to lrclib.net too"), cfg.feeds.browser_lyrics, |c| {
                    c.feeds.browser_lyrics ^= true
                });
            }
            l.note(tr("The song's title and artist are sent to lrclib.net"));
            l.section(tr("Player"));
            l.toggle(tr("Music in the home panel"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Clipboard"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            if cfg.home.calendar {
                l.toggle(tr("Timeline view"), tr("Show day events on an hourly timeline"), cfg.home.timeline, |c| c.home.timeline ^= true);
                l.toggle(tr("Event reminders"), tr("Notify in the pill before and when calendar events start"), cfg.home.event_alerts, |c| c.home.event_alerts ^= true);
            }
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(tr("Search the web with"), "", picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "Bing" => Engine::Bing));
            l.toggle(tr("Find files"), "", cfg.search.files, |c| c.search.files ^= true);
            if cfg.search.files {
                let known = match smooth_platform::names::known() {
                    _ if !cfg.search.everywhere => tr("Only where Windows keeps an index").to_string(),
                    (n, true) => tr("Knows {} names. They stay on this computer").replace("{}", &grouped(n)),
                    _ => tr("Still reading the disks, in the background").to_string(),
                };
                l.toggle(tr("On all disks"), &known, cfg.search.everywhere, |c| c.search.everywhere ^= true);
            }
            l.toggle(tr("Apps and files I open often first"), tr("Switching it off forgets them"), cfg.search.often, |c| c.search.often ^= true);
            l.section(tr("Start"));
            l.pick(tr("Columns"), "", picks!(cfg.search.start_cols, search.start_cols; "6" => 6, "7" => 7, "8" => 8, "9" => 9, "10" => 10));
            l.pick(
                tr("Icon size"),
                "",
                picks!(cfg.search.start_icon_size, search.start_icon_size; tr("Compact") => StartIconSize::Compact, tr("Normal") => StartIconSize::Normal, tr("Large") => StartIconSize::Large),
            );
            l.toggle(tr("Quick settings in Start"), "", cfg.search.quick_in_start, |c| c.search.quick_in_start ^= true);
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Phone Link"), tr("Show phone companion beside Start"), cfg.search.phone_link, |c| c.search.phone_link ^= true);
            l.section(tr("Good to know"));
            l.note(tr("“5 km to mi” or “70 kg to lb” turns one unit into another, without the internet."));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Do not disturb at night"), tr("Goes on and off by itself"), cfg.alerts.quiet_hours, |c| c.alerts.quiet_hours ^= true);
            if cfg.alerts.quiet_hours {
                l.time(tr("From"), &st.clock(cfg.alerts.quiet_from as i64), |c, by| c.alerts.quiet_from = half_hour(c.alerts.quiet_from, by));
                l.time(tr("Until"), &st.clock(cfg.alerts.quiet_to as i64), |c, by| c.alerts.quiet_to = half_hour(c.alerts.quiet_to, by));
            }
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            if cfg.alerts.in_pill {
                l.toggle(tr("Instead of the banners of Windows"), tr("Only Obar shows them. In games the banners of Windows are back"), cfg.alerts.instead, |c| c.alerts.instead ^= true);
            }
            l.toggle(tr("Also from apps with their own banners"), tr("Telegram and others draw theirs past Windows. They arrive as a picture"), cfg.alerts.drawn, |c| c.alerts.drawn ^= true);
            if cfg.alerts.drawn && st.apps.iter().any(|a| a.name.to_lowercase().contains("telegram")) {
                l.note(tr("For real text instead of a picture, and a field to answer: in Telegram open Settings, Notifications and Sounds, and switch on “Use Windows notifications”."));
            }
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            if !cfg.alerts.muted.is_empty() || st.notes_denied {
                l.section(tr("From other programs"));
            }
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9, 0", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Shift + Click", tr("New window of that app")),
                ("Win + Alt + 1…9", tr("Menu of that app")),
                ("Win + Ctrl + 1…9", tr("Next window of that app")),
                ("Win + T", tr("Along the bar, then Enter")),
                ("Win + X", tr("Menu of Windows tools")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    if st.broken.contains(u) { tr("Could not be refreshed. Check the address and the network") } else { tr("Refreshes every half hour") },
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("The clipboard list and its pictures are encrypted. Only your Windows account can read them."));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("The names of your files, which ones you opened from the search, and which apps you start stay here too. Login codes are forgotten when Obar closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            if cfg.feeds.clipboard {
                l.toggle(tr("Read the text in copied pictures"), tr("To find them by their words. Stays on this computer. Vietnamese comes out with mistakes"), cfg.feeds.read_pictures, |c| {
                    c.feeds.read_pictures ^= true
                });
                l.toggle(tr("Leave out passwords and keys"), tr("What looks like one is not remembered, but you can paste it"), cfg.feeds.skip_secrets, |c| c.feeds.skip_secrets ^= true);
            }
            l.toggle(tr("Hide from screen sharing"), tr("You see the bar and the island, others do not. They are missing in your own screenshots too"), cfg.general.private, |c| {
                c.general.private ^= true
            });
            l.section(tr("What goes online"));
            l.toggle(tr("Connect to the internet"), tr("Off: Obar itself asks nothing and sends nothing. Links still open in your browser"), cfg.general.online, |c| c.general.online ^= true);
            if cfg.general.online {
                l.toggle(tr("Song lyrics"), tr("The song's title and artist are sent to lrclib.net"), cfg.may(Net::Lyrics), |c| {
                    c.bar.lyrics_at = if c.bar.lyrics_at == LyricsAt::Off { LyricsAt::Island } else { LyricsAt::Off }
                });
                if cfg.may(Net::Lyrics) {
                    l.toggle(tr("Also for what plays in the browser"), tr("For YouTube and the like. The titles of what you watch there go to lrclib.net too"), cfg.feeds.browser_lyrics, |c| {
                        c.feeds.browser_lyrics ^= true
                    });
                }
                l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
                l.button(tr("Weather and calendars"), tr("Open-Meteo, and the calendar addresses you add. Off until you choose them"), tr("Open"), Act::Open(What::Settings(Page::Feeds)));
            }
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Obar {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => match u.looked {
                    Some(t) => {
                        let at = tr("looked at {}").replace("{}", &st.clock(minutes(t)));
                        l.button(&title, &format!("{} · {at}", tr("This is the newest version")), tr("Look again"), Act::LookForUpdate)
                    }
                    None => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
                },
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.button(tr("What has changed"), "", tr("Show"), Act::Open(What::Update));
            l.note(tr("Based on Smooth by fursonek and its contributors"));
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

/// A set of colours on a small screen.
fn set<'x>(st: &State, s: Scheme, gone: Option<Act>) -> Tile<'x> {
    let dark = match s.theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::Auto => st.look.dark,
    };
    let pal = Palette::new(dark, Color::parse(&s.accent).unwrap_or(st.accent), s.tint);
    let (label, on) = (s.name.clone(), st.cfg.look.wears(&s));
    Tile { label, on, gone, act: Act::Set(Rc::new(move |c| c.look.wear(&s))), draw: Box::new(move |ui, r| screen(ui, r, &pal, Edge::Bottom, true, 1.0, false)) }
}

fn desktop(ui: &Ui, r: Rect, c: &Palette) {
    let far = if c.dark { Color::BLACK } else { Color::WHITE };
    ui.p.fill_gradient(r, 12.0, &[(0.0, c.accent.mix(far, 0.72)), (1.0, c.accent.mix(far, 0.38))], false);
}
fn window(ui: &Ui, r: Rect, c: &Palette, seen: f32) {
    let body = if c.dark { rgb(0x24262e) } else { rgb(0xfbfbfd) };
    ui.p.fill(r, 5.0, body.alpha(0.92 * seen));
    let line = if c.dark { Color::WHITE } else { Color::BLACK };
    for (i, w) in [0.34, 0.7, 0.52].into_iter().enumerate() {
        let y = r.y + 7.0 + i as f32 * 8.0;
        if y + 5.0 < r.bottom() {
            ui.p.fill(rect(r.x + 7.0, y, (r.w - 14.0) * w, 3.0), 1.5, line.alpha(0.20 * seen));
        }
    }
}
/// A small picture of the desktop with the bar on it. `seen`: how much of the bar is there. `big`: a window lies over it.
pub(super) fn screen(ui: &Ui, r: Rect, c: &Palette, edge: Edge, apart: bool, seen: f32, big: bool) {
    desktop(ui, r, c);
    let h = (r.h * 0.13).max(9.0);
    let win = if big { r.inset(r.w * 0.1, h + 8.0) } else { r.center(r.w * 0.46, r.h * 0.40) };
    window(ui, if big { rect(win.x, win.y, win.w, r.bottom() - 4.0 - win.y) } else { win }, c, 1.0);
    let y = if edge == Edge::Bottom { r.bottom() - h - 5.0 } else { r.y + 5.0 };
    let glass = if c.dark { rgb(0x16171c) } else { rgb(0xffffff) };
    let island = |x: f32, w: f32, y: f32| ui.p.fill(rect(x, y, w, h), h / 2.0, glass.alpha(0.88 * seen));
    island(r.x + 6.0, h, y);
    island(r.right() - 6.0 - r.w * 0.17, r.w * 0.17, y);
    let (pill, dots) = (r.w * 0.17, 5);
    let apps = dots as f32 * h * 0.8 + 4.0;
    let left = if apart { r.cx() - apps / 2.0 } else { r.cx() - (apps + pill + 3.0) / 2.0 + pill + 3.0 };
    island(left, apps, y);
    for i in 0..dots {
        let col = if i == 1 { c.accent } else { c.accent.mix(if c.dark { Color::WHITE } else { Color::BLACK }, 0.35 + 0.1 * i as f32) };
        ui.p.fill(rect(left + 4.0 + i as f32 * h * 0.8, y + h * 0.25, h * 0.5, h * 0.5), h * 0.14, col.alpha(seen));
    }
    let (px, py) = if apart { (r.cx() - pill / 2.0, r.y + 5.0) } else { (left - pill - 3.0, y) };
    island(px, pill, py);
    ui.p.fill(rect(px + 5.0, py + h / 2.0 - 1.5, pill * 0.42, 3.0), 1.5, c.accent.alpha(seen));
}
/// Where the words of a song show.
fn sing(ui: &Ui, r: Rect, edge: Edge, apart: bool, at: LyricsAt) {
    let c = &ui.c;
    screen(ui, r, c, edge, apart, 0.55, false);
    let h = 20.0;
    let bar = if edge == Edge::Bottom { r.bottom() - h - 5.0 } else { r.y + 5.0 };
    let q = match at {
        LyricsAt::Off => return,
        LyricsAt::Island => rect(r.cx() - r.w * 0.27, if apart { r.y + 5.0 } else { bar }, r.w * 0.54, h),
        LyricsAt::Bar => rect(r.x + 6.0, bar, r.w * 0.36, h),
    };
    ui.p.fill(q, h / 2.0, if c.dark { rgb(0x16171c) } else { rgb(0xffffff) });
    let line = rect(q.x + 11.0, q.cy() - 2.0, q.w - 22.0, 4.0);
    ui.p.fill(line, 2.0, c.track);
    ui.p.fill(rect(line.x, line.y, line.w * 0.6, line.h), 2.0, c.accent);
}
/// How a window goes to its icon.
/// Both languages and some figures in the typeface itself.
fn specimen(ui: &Ui, r: Rect, f: Font) {
    let c = &ui.c;
    ui.p.fill(r, 12.0, c.raised);
    ui.p.specimen("Xin chào", rect(r.x, r.y + 9.0, r.w, 26.0), f.family(), 18.0, 600, c.text);
    ui.p.specimen("Hello 0123", rect(r.x, r.y + 35.0, r.w, 18.0), f.family(), 12.0, 400, c.dim);
}
fn flight(ui: &Ui, r: Rect, kind: WindowMotion) {
    let c = &ui.c;
    desktop(ui, r, c);
    let icon = rect(r.cx() - 5.0, r.bottom() - 15.0, 10.0, 10.0);
    let win = rect(r.cx() - r.w * 0.27, r.y + 9.0, r.w * 0.54, r.h * 0.46);
    match kind {
        WindowMotion::Pop => {
            window(ui, win.inset(-7.0, -5.0), c, 0.25);
            window(ui, win, c, 0.45);
            window(ui, win.inset(9.0, 6.0), c, 1.0);
        }
        WindowMotion::Glide => {
            for (i, seen) in [0.25, 0.45, 1.0].into_iter().enumerate() {
                window(ui, win.offset(0.0, 14.0 - 7.0 * i as f32), c, seen);
            }
        }
        WindowMotion::Off => window(ui, win, c, 1.0),
    }
    ui.p.fill(icon, 3.0, c.accent);
}
