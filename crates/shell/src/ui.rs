//! The controls. A view is a function that draws itself and says what can be clicked;
//! anything that has to move is declared here and carried out by the compositor.
use crate::state::*;
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub mod g {
    //! Glyphs of Segoe Fluent Icons.
    pub const SETTINGS: char = '\u{E713}';
    pub const SEARCH: char = '\u{E721}';
    pub const REFRESH: char = '\u{E72C}';
    pub const WIFI: [char; 5] = ['\u{EB5E}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}'];
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const BLUETOOTH: char = '\u{E702}';
    pub const VOLUME: [char; 4] = ['\u{E992}', '\u{E993}', '\u{E994}', '\u{E995}'];
    pub const MUTE: char = '\u{E74F}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    pub const MOON: char = '\u{E708}';
    pub const HIBERNATE: char = '\u{E74E}';
    pub const UNDO: char = '\u{E7A7}';
    pub const RESTART: char = '\u{E777}';
    pub const SIGN_OUT: char = '\u{F3B1}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const NEXT: char = '\u{F8AD}';
    pub const PREV: char = '\u{F8AC}';
    pub const BELL: char = '\u{EA8F}';
    pub const CALENDAR: char = '\u{E787}';
    pub const ADD: char = '\u{E710}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const DELETE: char = '\u{E74D}';
    pub const PIN: char = '\u{E718}';
    pub const UNPIN: char = '\u{E77A}';
    pub const CLOSE: char = '\u{E711}';
    pub const CHECK: char = '\u{E73E}';
    pub const RIGHT: char = '\u{E76C}';
    pub const LEFT: char = '\u{E76B}';
    pub const DOWN: char = '\u{E70D}';
    pub const UP: char = '\u{E70E}';
    pub const BACK: char = '\u{E72B}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const FILE: char = '\u{E8A5}';
    pub const GLOBE: char = '\u{E774}';
    pub const CALC: char = '\u{E8EF}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const CAMERA: char = '\u{E722}';
    pub const MIC: char = '\u{E720}';
    pub const MIC_OFF: char = '\u{F781}';
    pub const USB: char = '\u{E88E}';
    pub const EJECT: char = '\u{F847}';
    pub const SUN: char = '\u{E706}';
    pub const NIGHT: char = '\u{F08C}';
    pub const TIMER: char = '\u{E916}';
    pub const CLOCK: char = '\u{E823}';
    pub const CPU: char = '\u{E950}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    pub const NETWORK: char = '\u{E968}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const PERSON: char = '\u{E77B}';
    pub const BRUSH: char = '\u{E771}';
    pub const APPS: char = '\u{E71D}';
    pub const INFO: char = '\u{E946}';
    pub const LINK: char = '\u{E71B}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const TEXT: char = '\u{E8D2}';
    pub const MORE: char = '\u{E712}';
    pub const SEND: char = '\u{E724}';
    pub const REPLY: char = '\u{E97A}';
    pub const SPEED: char = '\u{EC4A}';
    pub const CODE: char = '\u{E943}';
    pub const HOME: char = '\u{E80F}';
    pub const HIDE: char = '\u{ED1A}';
    pub const WINDOW: char = '\u{E8A7}';
    pub const TASK_VIEW: char = '\u{E7C4}';
    pub const MAXIMIZE: char = '\u{E922}';
    pub const MINIMIZE: char = '\u{E921}';
    pub const RESTORE: char = '\u{E923}';
    pub const FOCUS: char = '\u{F272}';
    pub const TODO: char = '\u{E9D5}';
    pub const STASH: char = '\u{F0E3}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PLACE: char = '\u{E707}';
    pub const CAST: char = '\u{EC15}';
    pub const PICKER: char = '\u{EF3C}';
    pub const ACCESS: char = '\u{E776}';
    pub const EDIT: char = '\u{E70F}';
    pub const KEY: char = '\u{E8D7}';
    pub const STOP: char = '\u{E71A}';
    pub const PHONE: char = '\u{E717}';
    pub const MOBILE: char = '\u{E8EA}';
    pub const MESSAGE: char = '\u{E8BD}';
    pub const SHARE: char = '\u{E72D}';
    pub const BATTERY: [char; 11] = ['\u{E850}', '\u{E851}', '\u{E852}', '\u{E853}', '\u{E854}', '\u{E855}', '\u{E856}', '\u{E857}', '\u{E858}', '\u{E859}', '\u{E83F}'];
    pub const CHARGING: [char; 11] = ['\u{E85A}', '\u{E85B}', '\u{E85C}', '\u{E85D}', '\u{E85E}', '\u{E85F}', '\u{E860}', '\u{E861}', '\u{E862}', '\u{E83E}', '\u{EA93}'];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Toggle(bool),
    Radio(bool),
    Slider,
    Field,
}

#[derive(Clone)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Act,
    /// For screen readers.
    pub label: String,
    /// What it shows at the moment, also for them; may change while the button is held.
    pub detail: String,
    pub role: Role,
    /// Corner radius of the hover highlight; `None`: no highlight.
    pub glow: Option<f32>,
    /// A slider's value.
    pub value: f32,
    /// Shown in a bubble while hovering.
    pub tip: Option<String>,
    /// Can be dragged along the bar.
    pub drag: Option<String>,
    /// Something of the stash that can be dragged into other programs.
    pub take: Option<u64>,
    /// The sprite that gives way when this is pressed.
    pub pic: Option<String>,
}

/// What an app has put on its icon.
#[derive(Clone)]
pub enum Corner {
    Count(String),
    Dot,
    Picture(Rc<Bitmap>),
}
impl PartialEq for Corner {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Corner::Count(a), Corner::Count(b)) => a == b,
            (Corner::Dot, Corner::Dot) => true,
            (Corner::Picture(a), Corner::Picture(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// A picture that keeps its identity between redraws, so it can glide to its new place.
#[derive(Clone)]
pub struct Sprite {
    pub key: String,
    pub r: Rect,
    pub draw: Drawn,
    /// Grows when the pointer comes near.
    pub magnify: bool,
}
#[derive(Clone)]
pub enum Drawn {
    Icon(Rc<Bitmap>, f32),
    /// An icon with something in its corner.
    Marked(Box<Drawn>, Corner),
    /// Name to take a letter from while there is no icon.
    Letter(String),
    Dot(Color),
    /// The mark of Start.
    Mark,
    /// Full Start / FolderPop app tile rendered as an animated GPU sprite so reordering glides with spring physics.
    StartApp {
        icon: Option<Rc<Bitmap>>,
        name: String,
        icon_sz: f32,
        folder_box: f32,
        mini: f32,
        font: f32,
        running: bool,
        active: bool,
        lifted: bool,
        merging: bool,
    },
    /// Full Start folder squircle tile rendered as an animated GPU sprite so folder reordering glides smoothly.
    StartFolder {
        name: String,
        icons: Vec<Option<Rc<Bitmap>>>,
        names: Vec<String>,
        folder_box: f32,
        mini: f32,
        font: f32,
        lifted: bool,
        targeted: bool,
    },
}
fn opt_bmp_eq(a: &Option<Rc<Bitmap>>, b: &Option<Rc<Bitmap>>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => Rc::ptr_eq(x, y),
        (None, None) => true,
        _ => false,
    }
}
impl PartialEq for Drawn {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Drawn::Icon(a, x), Drawn::Icon(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Letter(a), Drawn::Letter(b)) => a == b,
            (Drawn::Marked(a, x), Drawn::Marked(b, y)) => a == b && x == y,
            (Drawn::Dot(a), Drawn::Dot(b)) => a == b,
            (Drawn::Mark, Drawn::Mark) => true,
            (
                Drawn::StartApp { icon: ia, name: na, icon_sz: sa, folder_box: fa, mini: ma, font: fna, running: ra, active: aa, lifted: la, merging: mga },
                Drawn::StartApp { icon: ib, name: nb, icon_sz: sb, folder_box: fb, mini: mb, font: fnb, running: rb, active: ab, lifted: lb, merging: mgb },
            ) => opt_bmp_eq(ia, ib) && na == nb && sa == sb && fa == fb && ma == mb && fna == fnb && ra == rb && aa == ab && la == lb && mga == mgb,
            (
                Drawn::StartFolder { name: na, icons: ia, names: nsa, folder_box: fa, mini: ma, font: fna, lifted: la, targeted: ta },
                Drawn::StartFolder { name: nb, icons: ib, names: nsb, folder_box: fb, mini: mb, font: fnb, lifted: lb, targeted: tb },
            ) => na == nb && ia.len() == ib.len() && ia.iter().zip(ib.iter()).all(|(x, y)| opt_bmp_eq(x, y)) && nsa == nsb && fa == fb && ma == mb && fna == fnb && la == lb && ta == tb,
            _ => false,
        }
    }
}

/// Everything a view declares besides what it paints.
#[derive(Default, Clone)]
pub struct Out {
    pub spots: Vec<Spot>,
    /// Where the scrolled part goes and how tall it is.
    pub body: Option<(Rect, f32)>,
    pub caret: Option<Rect>,
    /// The selection frame; it glides between places.
    pub ring: Option<(Rect, f32)>,
    pub sprites: Vec<Sprite>,
    pub wave: Option<(Rect, Color)>,
    /// Colours that drift behind the whole page.
    pub aura: Option<Rc<Bitmap>>,
    /// The part of the list that moves with the music. It is painted often, the rest is not.
    pub live: Option<Rect>,
    /// Where the list wants to be scrolled to by itself.
    pub follow: Option<f32>,
    pub thumbs: Vec<(isize, Rect)>,
    /// Text too long for its place: it scrolls by.
    pub marquee: Option<(Rect, String, TextStyle)>,
    /// Text fields: where the text starts, how wide it is, its size.
    pub edits: Vec<(Field, Rect, f32)>,
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
    pub ctx: Ctx,
}

/// What depends on the screen the view is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctx {
    /// How wide the button of a window is; 0 while they share the icon of their app.
    pub label: f32,
    /// How many app buttons fit in the bar.
    pub apps: usize,
    pub monitor: isize,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
}

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx) -> Self {
        Ui { p, st, c: st.pal, out: Out::default(), ctx }
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// The part of a line that has been sung, `w` wide, over the rest of it. Its edge is soft.
    pub fn sung(&self, s: &str, r: Rect, w: f32, size: f32) {
        const SOFT: f32 = 18.0;
        const STEPS: usize = 6;
        let step = SOFT / STEPS as f32;
        for i in 0..=STEPS {
            // First what is sung for sure, then narrow pieces, each fainter than the one before.
            let (x, wide) = if i == 0 { (r.x, w) } else { (r.x + w + (i - 1) as f32 * step, step) };
            let a = 1.0 - i as f32 / (STEPS + 1) as f32;
            self.p.within(rect(x, r.y, wide, r.h), |p| p.text(s, r, Self::style(size, 600, Color::WHITE.alpha(a), Align::Left)));
        }
    }
    /// Wrapped text. Returns its height.
    pub fn para(&self, s: &str, r: Rect, size: f32, color: Color) -> f32 {
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.p.text(s, rect(r.x, r.y, r.w, h.min(r.h) + 1.0), TextStyle { size, weight: 400, align: Align::Left, color, wrap: true });
        h
    }
    pub fn card(&self, r: Rect) {
        self.p.fill(r, 16.0, self.c.card);
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, label: &str, glow: f32, act: Act) -> &mut Spot {
        self.out.spots.push(Spot {
            r,
            act,
            alt: Act::None,
            label: label.into(),
            detail: String::new(),
            role: Role::Button,
            glow: Some(glow),
            value: 0.0,
            tip: None,
            drag: None,
            take: None,
            pic: None,
        });
        self.out.spots.last_mut().unwrap()
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        self.p.icon(glyph, r, 15.0, self.c.dim);
        self.spot(r, label, r.h / 2.0, act)
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) -> &mut Spot {
        let (bg, fg) = match kind {
            Kind::Primary => (self.c.accent, self.c.on_accent),
            Kind::Normal => (self.c.track, self.c.text),
            Kind::Quiet => (Color::BLACK.alpha(0.0), self.c.dim),
        };
        let q = (r.h / 2.0).min(14.0);
        self.p.fill(r, q, bg);
        match glyph {
            Some(gl) if label.is_empty() => self.p.icon(gl, r, 14.0, fg),
            Some(gl) => {
                // A little to spare: with exactly its own width a word can end in dots.
                let w = self.p.measure(label, 13.0, 600).ceil() + 24.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.p.icon(gl, row.cut_left(16.0), 14.0, fg);
                row.cut_left(6.0);
                self.text(label, row, 13.0, 600, fg);
            }
            None => self.center(label, r.inset(8.0, 0.0), 13.0, 600, fg),
        }
        self.spot(r, label, q, act)
    }
    /// The whole row is interactive. Padding positions only the switch itself.
    pub fn toggle(&mut self, r: Rect, pad: f32, radius: f32, on: bool, label: &str, act: Act) {
        self.draw_toggle(r, pad, on);
        self.spot(r, label, radius, act).role = Role::Toggle(on);
    }
    fn draw_toggle(&self, r: Rect, pad: f32, on: bool) {
        let t = rect(r.right() - pad - 42.0, r.cy() - 12.0, 42.0, 24.0);
        self.p.fill(t, 12.0, if on { self.c.accent } else { self.c.track });
        let x = if on { t.right() - 12.0 } else { t.x + 12.0 };
        self.p.circle(x, t.cy(), 8.5, if on { self.c.on_accent } else { self.c.dim });
    }
    /// A thick slider with an icon inside.
    pub fn slider(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) {
        let v = value.clamp(0.0, 1.0);
        let q = r.h / 2.0;
        self.p.fill(r, q, self.c.track);
        let fill = rect(r.x, r.y, (r.h + (r.w - r.h) * v).max(r.h), r.h);
        self.p.fill(fill, q, self.c.accent);
        if let Some(gl) = glyph {
            self.p.icon(gl, rect(r.x, r.y, r.h, r.h), (r.h * 0.44).min(17.0), self.c.on_accent);
        }
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    /// The same with its value in percent at the far end.
    pub fn slider_percent(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) {
        self.slider(r, value, glyph, label, slide);
        let v = value.clamp(0.0, 1.0);
        let number = rect(r.right() - 52.0, r.y, 42.0, r.h);
        // The filled part has a colour of its own to be read on.
        let covered = r.x + r.h + (r.w - r.h) * v > number.cx();
        let col = if covered { self.c.on_accent } else { self.c.text };
        self.center(&smooth_core::i18n::percent((v * 100.0).round() as i32), number, 12.0, 600, col);
    }
    pub fn segments(&mut self, r: Rect, items: &[(String, bool, Act)]) {
        self.p.fill(r, 12.0, self.c.well);
        let cells = r.inset(3.0, 3.0).columns(items.len(), 3.0);
        for ((label, on, act), cell) in items.iter().zip(cells) {
            if *on {
                self.p.fill(cell, 9.5, self.c.raised);
            }
            self.center(label, cell.inset(4.0, 0.0), 12.5, if *on { 600 } else { 400 }, if *on { self.c.text } else { self.c.dim });
            let s = self.spot(cell, label, 9.5, act.clone());
            s.role = Role::Radio(*on);
        }
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        let on = self.st.field == Some(f);
        self.p.fill(r, (r.h / 2.0).min(14.0), if on { self.c.raised } else { self.c.well });
        let mut a = r.inset(14.0, 0.0);
        if let Some(gl) = glyph {
            self.p.icon(gl, a.cut_left(18.0), 15.0, self.c.dim);
            a.cut_left(8.0);
        }
        let s = self.spot(r, placeholder, 14.0, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        self.edit(a, f, placeholder, size);
    }
    /// The text of a field, its selection, inline IME composition and caret.
    pub fn edit(&mut self, a: Rect, f: Field, placeholder: &str, size: f32) {
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let on = self.st.field == Some(f);
        let secret = f == Field::WifiPassword;
        let mask = |s: String| if secret { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(if on { t.display_text() } else { t.text.clone() });
        if shown.is_empty() {
            self.text(placeholder, a, size, 400, self.c.dim);
        }
        let x = |at: usize| {
            let prefix: String = shown.chars().take(at).collect();
            self.p.measure(&prefix, size, 400)
        };
        let caret = x(if on { t.display_caret() } else { t.caret });
        let preedit = on.then(|| t.preedit_range()).flatten().map(|(l, r)| (x(l), x(r)));
        let marked = if preedit.is_some() {
            None
        } else {
            let m = t.selection();
            (m.0 != m.1).then(|| (x(m.0), x(m.1)))
        };
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        self.p.clip(a.inset(-1.0, 0.0));
        if let Some((l, r)) = marked.filter(|_| on) {
            self.p.fill(rect(a.x + l - shift, a.cy() - size * 0.75, r - l, size * 1.5), 4.0, self.c.accent.alpha(0.35));
        }
        if !shown.is_empty() {
            self.text(&shown, rect(a.x - shift, a.y, a.w + shift + 1000.0, a.h), size, 400, self.c.text);
        }
        if let Some((l, r)) = preedit {
            let y = a.cy() + size * 0.65;
            self.p.fill(rect(a.x + l - shift, y, (r - l).max(2.0), 1.5), 0.75, self.c.accent.alpha(0.85));
        }
        self.p.unclip();
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// Draw an app or file picture, or its first letter until it arrives.
    pub fn picture(&self, i: &IconRef, r: Rect) {
        // Out of sight there is no need to load anything either.
        if !self.p.sees(r) {
            return;
        }
        match i {
            IconRef::Glyph(gl) => self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) | IconRef::File(k) => match self.st.icon(k) {
                Some(b) => self.p.image_fit(&b, r, 1.0),
                None => letter(self.p, &self.c, &self.st.app_name(k), r),
            },
        }
    }
    /// Draw an app or file picture clipped to smooth rounded corners (squircle feel for square icons).
    pub fn picture_rounded(&self, i: &IconRef, r: Rect, radius: f32) {
        if !self.p.sees(r) {
            return;
        }
        match i {
            IconRef::Glyph(gl) => self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) | IconRef::File(k) => match self.st.icon(k) {
                Some(b) => self.p.image(&b, r, radius, 1.0),
                None => letter(self.p, &self.c, &self.st.app_name(k), r),
            },
        }
    }
    /// Who a notification is from: their picture with the app in the corner, or just the app.
    pub fn sender(&self, n: &smooth_platform::notify::Note, r: Rect) {
        let app = if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(self.st.sender(n)) };
        match n.face.as_ref().filter(|_| self.p.sees(r)).and_then(|f| Some((self.st.icon(&format!("{}{}", crate::icons::FACE, f.path))?, f.round))) {
            Some((b, round)) => {
                self.p.image(&b, r, if round { r.h / 2.0 } else { r.h * 0.26 }, 1.0);
                if !n.aumid.is_empty() {
                    let s = (r.h * 0.5).round();
                    self.picture(&app, rect(r.right() - s + 3.0, r.bottom() - s + 3.0, s, s));
                }
            }
            None => self.picture(&app, r),
        }
    }
    pub fn empty(&self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 40.0, 78.0);
        self.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.dim);
    }
}

/// The orange: the sign of the program and the button of Start.
/// Marks the word about a timer that has run out.
pub const TIMER_NOTE: &str = "obar:timer";
/// How long it glows.
pub const RINGS: std::time::Duration = std::time::Duration::from_secs(4);

pub fn logo(p: &Painter, r: Rect) {
    thread_local! {
        static ORANGE: Rc<Bitmap> = Bitmap::new(128, 128, include_bytes!("../res/orange-128.bgra").to_vec());
    }
    ORANGE.with(|b| p.image_fit(b, r, 1.0));
}

/// Stands for the icon of a button in the pictures for tests.
pub fn dot_picture() -> Rc<Bitmap> {
    Bitmap::new(8, 8, [255u8; 256].to_vec())
}

/// Red enough for white figures, on light and on dark.
const BADGE: Color = smooth_core::color::rgb(0xD92D33);

pub fn letter(p: &Painter, c: &Palette, name: &str, r: Rect) {
    p.fill(r, r.h * 0.26, c.track);
    let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    p.text(&l, r, Ui::style(r.h * 0.5, 600, c.dim, Align::Center));
}

pub fn draw_sprite(p: &Painter, c: &Palette, d: &Drawn, r: Rect) {
    match d {
        Drawn::Icon(b, o) => p.image_fit(b, r, *o),
        Drawn::Letter(n) => letter(p, c, n, r),
        Drawn::Marked(icon, what) => {
            draw_sprite(p, c, icon, r);
            match what {
                // The app has drawn it for this corner.
                Corner::Picture(b) => {
                    let s = (r.h * 0.56).round();
                    p.image_fit(b, rect(r.right() - s, r.bottom() - s, s, s), 1.0);
                }
                Corner::Count(n) => {
                    let h = (r.h * 0.5).max(11.0);
                    let style = Ui::style(h * 0.74, 600, Color::WHITE, Align::Center);
                    let w = (p.measure(n, h * 0.74, 600) + h * 0.5).clamp(h, r.w);
                    let q = rect(r.right() - w, r.y, w, h);
                    p.fill(q, h / 2.0, BADGE);
                    p.text(n, q, style);
                }
                Corner::Dot => p.circle(r.right() - r.h * 0.17, r.y + r.h * 0.17, r.h * 0.17, BADGE),
            }
        }
        Drawn::Dot(col) => p.fill(r, r.h / 2.0, *col),
        Drawn::Mark => logo(p, r),
        Drawn::StartApp { icon, name, icon_sz, folder_box, mini, font, running, active, lifted, merging } => {
            let q = r.inset(3.0, 3.0);
            let icon_r = rect(q.cx() - icon_sz / 2.0, q.y + 8.0, *icon_sz, *icon_sz);
            let rad = (icon_sz * 0.24).round();
            if *lifted {
                p.fill(icon_r, rad, c.well);
            } else if *merging {
                let box_r = rect(q.cx() - folder_box / 2.0, q.y + 5.0, *folder_box, *folder_box).inset(-4.0, -4.0);
                p.fill(box_r, 18.0, c.accent.alpha(0.30));
                let gap = (folder_box - 2.0 * mini) / 3.0;
                let mini_rad = (mini * 0.24).round();
                let ir = rect(q.cx() - folder_box / 2.0 + gap, q.y + 5.0 + gap, *mini, *mini);
                match icon {
                    Some(b) => p.image(b, ir, mini_rad, 1.0),
                    None => letter(p, c, name, ir),
                }
                let slot2 = rect(ir.right() + gap, ir.y, *mini, *mini);
                p.fill(slot2, mini_rad, c.accent.alpha(0.45));
            } else {
                match icon {
                    Some(b) => p.image(b, icon_r, rad, 1.0),
                    None => letter(p, c, name, icon_r),
                }
                if *running {
                    let w = if *active { 12.0 } else { 5.0 };
                    let col = if *active { c.accent } else { c.faint };
                    p.fill(rect(q.cx() - w / 2.0, icon_r.bottom() + 4.0, w, 2.5), 1.25, col);
                }
            }
            let label_y = icon_r.bottom() + 10.0;
            let label_h = q.bottom() - label_y - 2.0;
            let label_txt = if *merging { format!("+ {}", smooth_core::i18n::tr("Folder")) } else { name.clone() };
            let label_col = if *merging {
                c.accent
            } else if *lifted {
                c.faint
            } else {
                c.text
            };
            name_under(p, &label_txt, rect(q.x, label_y, q.w, label_h), *font, if *merging { 600 } else { 400 }, label_col);
        }
        Drawn::StartFolder { name, icons, names, folder_box, mini, font, lifted, targeted } => {
            let q = r.inset(3.0, 3.0);
            let box_r = rect(q.cx() - folder_box / 2.0, q.y + 5.0, *folder_box, *folder_box);
            if *lifted {
                p.fill(box_r, 16.0, c.well);
            } else {
                let visual_r = if *targeted { box_r.inset(-3.0, -3.0) } else { box_r };
                if *targeted {
                    p.fill(visual_r, 18.0, c.accent.alpha(0.32));
                } else {
                    p.fill_gradient(visual_r, 16.0, &[(0.0, c.raised), (1.0, c.card)], false);
                }
                if icons.is_empty() {
                    p.icon(g::FOLDER, box_r, folder_box * 0.42, c.dim);
                } else {
                    let gap = (folder_box - 2.0 * mini) / 3.0;
                    let mini_rad = (mini * 0.24).round();
                    for (i, bmp) in icons.iter().take(4).enumerate() {
                        let (col, row) = ((i % 2) as f32, (i / 2) as f32);
                        let ir = rect(box_r.x + gap + col * (mini + gap), box_r.y + gap + row * (mini + gap), *mini, *mini);
                        match bmp {
                            Some(b) => p.image(b, ir, mini_rad, 1.0),
                            None => letter(p, c, names.get(i).map_or("?", String::as_str), ir),
                        }
                    }
                }
            }
            let label_y = box_r.bottom() + 6.0;
            let label_h = q.bottom() - label_y - 2.0;
            name_under(p, name, rect(q.x, label_y, q.w, label_h), *font, 400, if *lifted { c.faint } else { c.text });
        }
    }
}

/// The name under a tile: two lines where there is room for them, otherwise one that ends in dots.
pub fn name_under(p: &Painter, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
    p.text(s, r, TextStyle { size, weight, align: Align::Center, color, wrap: r.h >= 30.0 });
}

/// `1,5 GB` style, short.
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    let (v, u) = match n {
        n if n >= 1e12 => (n / 1099511627776.0, "TB"),
        n if n >= 1e9 => (n / 1073741824.0, "GB"),
        n if n >= 1e6 => (n / 1048576.0, "MB"),
        _ => (n / 1024.0, "KB"),
    };
    let s = if v >= 100.0 || u == "KB" { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {}", if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s }, smooth_core::i18n::tr(u))
}
