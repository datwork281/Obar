//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// The typefaces in the program. Each has every sign of Vietnamese.
    Font { BeVietnamPro, Inter, Nunito, Lexend, Montserrat }
);
impl Font {
    pub fn name(self) -> &'static str {
        match self {
            Font::BeVietnamPro => "Be Vietnam Pro",
            Font::Inter => "Inter",
            Font::Nunito => "Nunito",
            Font::Lexend => "Lexend",
            Font::Montserrat => "Montserrat",
        }
    }
    /// What it is called inside, so an installed one of the same name is never taken for it.
    pub fn family(self) -> &'static str {
        match self {
            Font::BeVietnamPro => "Obar Sans",
            Font::Inter => "Obar Inter",
            Font::Nunito => "Obar Nunito",
            Font::Lexend => "Obar Lexend",
            Font::Montserrat => "Obar Montserrat",
        }
    }
}
choice!(
    /// How windows go to their icon on the bar and come back.
    WindowMotion { Pop, Glide, Off }
);
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// Where the line being sung is: in the pill, on an island of its own on the bar, or nowhere.
    LyricsAt { Island, Bar, Off }
);
choice!(
    /// How high the pill is.
    PillSize { Normal, Small, Large }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Calendar { Jalali, Gregorian, Dual });
impl Calendar {
    pub fn is_jalali(self) -> bool {
        matches!(self, Calendar::Jalali | Calendar::Dual)
    }
    pub fn is_dual(self) -> bool {
        self == Calendar::Dual
    }
}
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(StartIconSize { Normal, Compact, Large });
choice!(StartLayout { Sidebar, TopTabs });
choice!(Engine { Google, Bing });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::Bing => "Bing",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Notifications,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    #[serde(alias = "Desktop")]
    ShowDesktop,
    /// The line being sung in Spotify.
    Lyrics,
    /// The way into the settings, in the far corner.
    Settings,
    /// A second thing that goes on, split off from the pill like a drop.
    Drop,
    /// Files kept for a moment, on the other side of the pill.
    Files,
    /// The virtual desktops, next to the settings.
    Desktops,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Notifications,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
        Island::Lyrics,
        Island::Settings,
        Island::Drop,
        Island::Files,
        Island::Desktops,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
    /// These come out of the pill when there is something for them, so nobody puts them on the bar.
    pub fn guest(self) -> bool {
        matches!(self, Island::Drop | Island::Files)
    }
    /// Those that keep to the left corner.
    pub fn left(self) -> bool {
        matches!(self, Island::Settings | Island::Desktops | Island::Lyrics)
    }
    /// The pill and what comes out of it.
    pub fn of_pill(self) -> bool {
        self == Island::Pill || self.guest()
    }
    /// Islands this build no longer has. The names stay, so that an old settings file still reads.
    pub fn removed(self) -> bool {
        matches!(self, Island::Notifications | Island::Memory | Island::Cpu | Island::Disk | Island::Network | Island::Ai | Island::Github | Island::ScreenTime | Island::Wallpaper)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub island: Mine,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    /// Left out of screenshots, recordings and shared screens.
    pub private: bool,
    pub clock: Clock,
    /// On the clock of the bar.
    pub seconds: bool,
    /// Other cities to know the time in, by their names in `clocks`.
    pub cities: Vec<String>,
    pub calendar: Calendar,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Off: this program sends nothing and asks nothing, whatever else is switched on.
    pub online: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    /// Copies before 1.1 had no place to get new versions from, and wrote down that this is off. It is switched on once.
    #[serde(default)]
    pub updates_offered: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.15 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: Font,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
    pub windows: WindowMotion,
    /// How long a window is on its way to its icon, in milliseconds.
    pub window_ms: u32,
    /// Windows' own animation of minimizing and maximizing is switched off while ours is used.
    pub native_off: bool,
    /// The pill as black as the edge of a screen, in light and dark.
    pub island_black: bool,
    /// The glass has been made clearer once.
    #[serde(default)]
    pub clear_offered: bool,
    /// Sets of colours the user has put together.
    pub saved: Vec<Scheme>,
}

/// Colours that go together, put on with one click.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scheme {
    pub name: String,
    pub theme: Theme,
    pub accent: String,
    pub tint: f32,
}
/// The sets that come with the program: name, light or dark, accent, strength of the glass.
pub const SCHEMES: [(&str, Theme, &str, f32); 8] = [
    ("Orange", Theme::Dark, "#fb923c", 0.40),
    ("Ocean", Theme::Dark, "#38bdf8", 0.40),
    ("Forest", Theme::Dark, "#4ade80", 0.42),
    ("Lavender", Theme::Dark, "#a78bfa", 0.40),
    ("Graphite", Theme::Dark, "#94a3b8", 0.66),
    ("Blossom", Theme::Light, "#f472b6", 0.45),
    ("Morning", Theme::Light, "#f59e0b", 0.45),
    ("Like the wallpaper", Theme::Auto, "", 0.40),
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartFolder {
    pub name: String,
    #[serde(default)]
    pub apps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    /// The desktop island has been put on this bar once. Settings from before there was one lack this, and get it then.
    #[serde(default)]
    pub desktop_offered: bool,
    /// The same for the one with the virtual desktops.
    #[serde(default)]
    pub desktops_offered: bool,
    pub lyrics_at: LyricsAt,
    /// The pill stays out while there is something to sing along to.
    pub lyrics_stay: bool,
    /// The same for a bar that hides by itself.
    #[serde(default)]
    pub hide_offered: bool,
    /// With the bar at the bottom, the pill stays at the top of the screen.
    pub island_top: bool,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    /// Continuous magnification strength (0.0 = subtle, 1.0 = strong macOS-style wave).
    pub magnify_strength: f32,
    /// Pointing at the preview of a window shows the window itself, and at the desktop button the desktop.
    pub peek: bool,
    pub labels: bool,
    /// Show the language of the keyboard when there are several.
    pub language: bool,
    /// Every window has a button of its own, with its title.
    pub titles: bool,
    /// Numbers and progress that apps put on their icon.
    pub badges: bool,
    pub disk: DiskShows,
    pub desktop_expand: bool,
    pub recycle_bin: bool,
    pub downloads_folder: bool,
    pub recent_apps: bool,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    /// Files and folders kept in the menu of an app.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kept: BTreeMap<String, Vec<String>>,
    pub start_pins: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start_folders: Vec<StartFolder>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;

    /// Keep a file in the menu of an app, or stop doing so.
    pub fn toggle_kept(&mut self, app: &str, path: &str) {
        let list = self.kept.entry(app.to_owned()).or_default();
        let n = list.len();
        list.retain(|p| !p.eq_ignore_ascii_case(path));
        if list.len() == n {
            list.push(path.to_owned());
        }
        self.kept.retain(|_, v| !v.is_empty());
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub timeline: bool,
    pub event_alerts: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    /// Keep the names of the files on all disks, not only ask the index of Windows.
    pub everywhere: bool,
    /// Files opened from the search come first the next time.
    pub often: bool,
    pub recent: bool,
    /// Columns in Start pinned & all-apps grids (6–10).
    pub start_cols: u8,
    /// Columns in the popup of a folder in Start (3–6).
    pub folder_popup_cols: u8,
    pub start_icon_size: StartIconSize,
    pub start_layout: StartLayout,
    /// The quick settings are under the apps of Start too.
    pub quick_in_start: bool,
    /// All of them, not only the first row.
    pub quick_open: bool,
    /// What stands in the list of Start by itself although it belongs to something: an app, or `suite:` and a name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apart: Vec<String>,
    /// The Phone Link companion beside Start, while a phone is connected.
    pub phone_link: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    /// Switched on and off by the clock, at these minutes of the day.
    pub quiet_hours: bool,
    pub quiet_from: u16,
    pub quiet_to: u16,
    /// What the clock did last. Whoever decides otherwise in between is left alone until it is time again.
    pub quiet_now: bool,
    pub in_pill: bool,
    /// Those of Windows stay away while ours are shown.
    pub instead: bool,
    /// Also what programs draw themselves, past Windows.
    pub drawn: bool,
    /// It was told how Telegram can send words.
    pub hinted: bool,
    pub codes: bool,
    pub seconds: u32,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    /// Look for the words of what plays in a browser too, which tells what is watched there.
    pub browser_lyrics: bool,
    /// Read the text in copied pictures, to find them by it.
    pub read_pictures: bool,
    /// Keep what looks like a password or a key out of the list.
    pub skip_secrets: bool,
}

/// Settings that go back to how they came together: one page of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    General,
    Look,
    Bar,
    Island,
    Music,
    Home,
    Search,
    Alerts,
    Keys,
    Feeds,
    Privacy,
}
impl Part {
    pub const ALL: [Part; 11] = [Part::General, Part::Look, Part::Bar, Part::Island, Part::Music, Part::Home, Part::Search, Part::Alerts, Part::Keys, Part::Feeds, Part::Privacy];
}

/// What this program goes online for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Net {
    Lyrics,
    Updates,
    Weather,
    Calendars,
    Github,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            private: false,
            clock: Clock::Auto,
            seconds: false,
            cities: vec![],
            calendar: Calendar::Gregorian,
            week_starts_monday: true,
            welcomed: false,
            online: true,
            updates: true,
            updates_offered: true,
        }
    }
}
impl Look {
    pub const TINT: f32 = 0.4;
    pub const TINT_MIN: f32 = 0.15;
    pub const TINT_MAX: f32 = 0.95;
    pub const WINDOW_MS_MIN: u32 = 120;
    pub const WINDOW_MS_MAX: u32 = 1000;
    pub const SAVED_MAX: usize = 8;

    pub fn wear(&mut self, s: &Scheme) {
        (self.theme, self.accent, self.tint) = (s.theme, s.accent.clone(), s.tint);
    }
    pub fn wears(&self, s: &Scheme) -> bool {
        self.theme == s.theme && self.accent == s.accent && (self.tint - s.tint).abs() < 0.005
    }
    /// Keep the colours of now as a set, unless there is one like it.
    pub fn keep(&mut self, name: &str) {
        let s = Scheme { name: name.into(), theme: self.theme, accent: self.accent.clone(), tint: self.tint };
        if self.saved.len() < Self::SAVED_MAX && !self.saved.iter().any(|x| self.wears(x)) {
            self.saved.push(s);
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: Look::TINT,
            accent: String::new(),
            font: Font::default(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
            windows: WindowMotion::Pop,
            window_ms: 350,
            native_off: true,
            island_black: false,
            clear_offered: true,
            saved: vec![],
        }
    }
}
/// What the pill shows while nothing is going on, and its shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mine {
    pub greeting: bool,
    pub clock: bool,
    pub date: bool,
    pub weather: bool,
    pub battery: bool,
    /// What is next in the calendar takes the place of the rest.
    pub event: bool,
    pub words: String,
    pub size: PillSize,
    /// 0 (nearly square) – 1 (round).
    pub corner: f32,
    /// Always there, also when the bar hides.
    pub stay: bool,
    /// Two things at once make two islands.
    pub split: bool,
    /// Light runs round it while music plays.
    pub ring: bool,
    /// How far downloads and copies are, for apps that tell.
    pub progress: bool,
    /// Apps that begin to use the microphone or the camera.
    pub privacy: bool,
    /// USB drives that are plugged in.
    pub drives: bool,
    /// Programs that do not answer.
    pub stuck: bool,
}
impl Mine {
    pub const WORDS_MAX: usize = 40;
}
impl Default for Mine {
    fn default() -> Self {
        Self {
            greeting: true,
            clock: false,
            date: false,
            weather: false,
            battery: false,
            event: true,
            words: String::new(),
            size: PillSize::Normal,
            corner: 1.0,
            stay: false,
            split: true,
            ring: true,
            progress: true,
            privacy: true,
            drives: true,
            stuck: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Settings, Desktops, Pill, Apps, Tray, Status, ShowDesktop],
            desktop_offered: true,
            desktops_offered: true,
            lyrics_at: LyricsAt::Island,
            lyrics_stay: true,
            hide_offered: true,
            island_top: true,
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Always,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            magnify_strength: 0.45,
            peek: true,
            labels: true,
            language: true,
            titles: false,
            badges: true,
            disk: DiskShows::Free,
            desktop_expand: false,
            recycle_bin: false,
            downloads_folder: false,
            recent_apps: false,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            kept: BTreeMap::new(),
            start_pins: None,
            start_folders: vec![],
            tray_pins: vec![],
        }
    }
}
impl Bar {
    /// Maximum icon scale under the pointer (1.15x – 2.00x, matching macOS Dock range).
    pub fn magnify_factor(&self) -> f32 {
        1.15 + 0.85 * self.magnify_strength.clamp(0.0, 1.0)
    }
    /// Horizontal cosine-bell wave radius in logical pixels (110 – 185, covering ~5–7 icons).
    pub fn magnify_reach(&self) -> f32 {
        110.0 + 75.0 * self.magnify_strength.clamp(0.0, 1.0)
    }
}

impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, timeline: false, event_alerts: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self {
            engine: Engine::Google,
            files: true,
            everywhere: true,
            often: true,
            recent: true,
            start_cols: 8,
            folder_popup_cols: 4,
            start_icon_size: StartIconSize::Normal,
            start_layout: StartLayout::Sidebar,
            quick_in_start: true,
            quick_open: false,
            apart: vec![],
            phone_link: true,
        }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            quiet_hours: false,
            quiet_from: 23 * 60,
            quiet_to: 7 * 60,
            quiet_now: false,
            in_pill: true,
            instead: true,
            drawn: true,
            hinted: false,
            codes: true,
            seconds: 6,
            shots: true,
            muted: vec![],
        }
    }
}
impl Alerts {
    /// Let the clock have its say. Whether anything changed.
    pub fn by_clock(&mut self, minute: u16) -> bool {
        let (from, to) = (self.quiet_from, self.quiet_to);
        let now = self.quiet_hours && if from <= to { (from..to).contains(&minute) } else { minute >= from || minute < to };
        if now == self.quiet_now {
            return false;
        }
        (self.quiet_now, self.do_not_disturb) = (now, now);
        true
    }
}
/// Half an hour earlier or later, around the clock.
pub fn half_hour(minute: u16, by: i32) -> u16 {
    (minute as i32 + by * 30).rem_euclid(24 * 60) as u16
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true, browser_lyrics: false, read_pictures: true, skip_secrets: true }
    }
}

impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            island: section(&t, "island"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
        };
        c.repair();
        c
    }
    /// Put one page back to how it came. What the user has put in stays: names, words, pins, folders, towns, calendars, lists of apps.
    pub fn reset(&mut self, part: Part) {
        let new = Config::default();
        match part {
            Part::General => {
                let (g, n) = (&mut self.general, new.general);
                (g.size, g.clock, g.week_starts_monday) = (n.size, n.clock, n.week_starts_monday);
                self.games.step_aside = new.games.step_aside;
            }
            Part::Look => {
                let was = std::mem::replace(&mut self.look, new.look);
                self.look.saved = was.saved;
                // These are on the pages of the island and of music.
                (self.look.island_black, self.look.album_colour, self.look.marquee) = (was.island_black, was.album_colour, was.marquee);
            }
            Part::Bar => {
                let was = std::mem::replace(&mut self.bar, new.bar);
                let b = &mut self.bar;
                (b.pins, b.hidden_apps, b.icons, b.kept) = (was.pins, was.hidden_apps, was.icons, was.kept);
                (b.start_pins, b.start_folders, b.tray_pins) = (was.start_pins, was.start_folders, was.tray_pins);
                (b.lyrics_at, b.lyrics_stay) = (was.lyrics_at, was.lyrics_stay);
            }
            Part::Island => {
                let words = std::mem::take(&mut self.island.words);
                self.island = Mine { words, ..new.island };
                self.look.island_black = new.look.island_black;
            }
            Part::Music => {
                (self.bar.lyrics_at, self.bar.lyrics_stay) = (new.bar.lyrics_at, new.bar.lyrics_stay);
                self.feeds.browser_lyrics = new.feeds.browser_lyrics;
                self.home.media = new.home.media;
                (self.look.album_colour, self.look.marquee) = (new.look.album_colour, new.look.marquee);
            }
            Part::Home => self.home = Home { media: self.home.media, ..new.home },
            Part::Search => {
                // Whether the quick settings stand open in Start is no setting anyone looks for here.
                let (apart, quick_open) = (std::mem::take(&mut self.search.apart), self.search.quick_open);
                self.search = SearchCfg { apart, quick_open, ..new.search };
            }
            Part::Alerts => {
                let was = std::mem::take(&mut self.alerts);
                (self.alerts.muted, self.alerts.hinted) = (was.muted, was.hinted);
            }
            Part::Keys => {
                let (g, n) = (&mut self.general, new.general);
                (g.win_key, g.alt_tab, g.media_keys, g.clips_key) = (n.win_key, n.alt_tab, n.media_keys, n.clips_key);
            }
            Part::Feeds => self.weather.units = new.weather.units,
            Part::Privacy => {
                (self.feeds.clipboard, self.feeds.read_pictures, self.feeds.skip_secrets) = (new.feeds.clipboard, new.feeds.read_pictures, new.feeds.skip_secrets);
                let (g, n) = (&mut self.general, new.general);
                (g.private, g.online, g.updates) = (n.private, n.online, n.updates);
            }
        }
        // The island with the lyrics comes and goes with where they are.
        self.repair();
    }
    /// Is there anything on this page to put back?
    pub fn changed(&self, part: Part) -> bool {
        let mut new = self.clone();
        new.reset(part);
        new != *self
    }
    /// Has the user left this connection on?
    pub fn may(&self, what: Net) -> bool {
        self.general.online
            && match what {
                Net::Lyrics => self.bar.lyrics_at != LyricsAt::Off,
                Net::Updates => self.general.updates,
                Net::Weather => self.weather.town.is_some(),
                Net::Calendars => !self.feeds.calendars.is_empty(),
                Net::Github => !self.feeds.github.is_empty(),
            }
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.general.cities.retain(|c| crate::clocks::city(c).is_some() && seen.insert(c.clone()));
        self.general.cities.truncate(crate::clocks::MOST);
        self.alerts.quiet_from %= 24 * 60;
        self.alerts.quiet_to %= 24 * 60;
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| !i.removed() && !i.guest() && seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        // New islands are not forced on anyone, but this one is shown once: whoever takes it off keeps it off.
        if !std::mem::replace(&mut self.bar.desktop_offered, true) && !self.bar.order.contains(&Island::ShowDesktop) {
            self.bar.order.push(Island::ShowDesktop);
        }
        if !std::mem::replace(&mut self.bar.desktops_offered, true) && !self.bar.order.contains(&Island::Desktops) {
            self.bar.order.insert(0, Island::Desktops);
        }
        self.bar.order.retain(|i| *i != Island::Lyrics || self.bar.lyrics_at == LyricsAt::Bar);
        if self.bar.lyrics_at == LyricsAt::Bar && !self.bar.order.contains(&Island::Lyrics) {
            self.bar.order.insert(0, Island::Lyrics);
        }
        if !std::mem::replace(&mut self.bar.hide_offered, true) {
            self.bar.hide = Hide::Always;
        }
        // Programs in the background sit next to the clock.
        if !self.bar.order.contains(&Island::Tray) {
            let at = self.bar.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
            self.bar.order.insert(at, Island::Tray);
        }
        // This build speaks English and Vietnamese: one calendar, whatever an old file says.
        self.general.calendar = Calendar::Gregorian;
        // The settings can always be reached from the bar.
        if !self.bar.order.contains(&Island::Settings) {
            self.bar.order.insert(0, Island::Settings);
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(Look::TINT_MIN, Look::TINT_MAX) } else { Look::TINT };
        if !std::mem::replace(&mut self.look.clear_offered, true) {
            self.look.tint = self.look.tint.min(Look::TINT);
        }
        self.island.corner = if self.island.corner.is_finite() { self.island.corner.clamp(0.0, 1.0) } else { 1.0 };
        self.island.words = self.island.words.chars().take(Mine::WORDS_MAX).collect();
        self.look.window_ms = self.look.window_ms.clamp(Look::WINDOW_MS_MIN, Look::WINDOW_MS_MAX);
        self.look.saved.truncate(Look::SAVED_MAX);
        for s in &mut self.look.saved {
            s.tint = if s.tint.is_finite() { s.tint.clamp(Look::TINT_MIN, Look::TINT_MAX) } else { Look::TINT };
        }
        if !std::mem::replace(&mut self.general.updates_offered, true) {
            self.general.updates = true;
        }
        self.bar.magnify_strength = if self.bar.magnify_strength.is_finite() { self.bar.magnify_strength.clamp(0.0, 1.0) } else { 0.45 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.search.start_cols = self.search.start_cols.clamp(6, 10);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

impl Bar {
    /// Is the pill apart from the rest, at the top?
    pub fn pill_top(&self) -> bool {
        self.island_top && self.edge == Edge::Bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_goes_back_and_keeps_what_was_put_in() {
        let new = Config::default();
        assert!(Part::ALL.iter().all(|p| !new.changed(*p)));
        let mut c = Config::default();
        c.general.name = "Ada".into();
        c.general.size = Size::Large;
        c.general.win_key = false;
        c.general.online = false;
        c.look.tint = 0.9;
        c.look.saved = vec![Scheme { tint: 0.4, ..Default::default() }];
        c.look.island_black = true;
        c.look.marquee = false;
        c.bar.pins = Some(vec!["a".into()]);
        c.bar.hide = Hide::Never;
        c.bar.order.retain(|i| *i != Island::ShowDesktop);
        c.bar.lyrics_at = LyricsAt::Bar;
        c.island.words = "Một chút".into();
        c.island.ring = false;
        c.home.todo = false;
        c.search.start_cols = 6;
        c.alerts.seconds = 20;
        c.alerts.muted = vec!["b".into()];
        c.weather.units = Units::Fahrenheit;
        c.feeds.calendars = vec!["https://a/b.ics".into()];
        c.repair();
        // Each page only touches its own.
        for p in Part::ALL {
            let mut one = c.clone();
            assert!(one.changed(p), "{p:?}");
            one.reset(p);
            assert!(!one.changed(p), "{p:?}");
            for other in Part::ALL.into_iter().filter(|o| *o != p) {
                assert!(one.changed(other), "{p:?} also put back {other:?}");
            }
        }
        for p in Part::ALL {
            c.reset(p);
        }
        let mut want = Config::default();
        want.general.name = "Ada".into();
        want.look.saved = vec![Scheme { tint: 0.4, ..Default::default() }];
        want.bar.pins = Some(vec!["a".into()]);
        want.island.words = "Một chút".into();
        want.alerts.muted = vec!["b".into()];
        want.feeds.calendars = vec!["https://a/b.ics".into()];
        assert_eq!(c, want);
    }
    #[test]
    fn every_connection_can_be_switched_off() {
        const ALL: [Net; 5] = [Net::Lyrics, Net::Updates, Net::Weather, Net::Calendars, Net::Github];
        let mut c = Config::default();
        // What has to be set up first asks nobody before that.
        assert!(!c.may(Net::Weather) && !c.may(Net::Calendars) && !c.may(Net::Github));
        c.weather.town = Some(Town { name: "Huế".into(), region: String::new(), lat: 16.46, lon: 107.59 });
        c.feeds.calendars = vec!["https://a.example/x.ics".into()];
        c.feeds.github = "someone".into();
        assert!(ALL.iter().all(|n| c.may(*n)));
        // One at a time.
        for (off, net) in [
            ((|c| c.bar.lyrics_at = LyricsAt::Off) as fn(&mut Config), Net::Lyrics),
            (|c| c.general.updates = false, Net::Updates),
            (|c| c.weather.town = None, Net::Weather),
            (|c| c.feeds.calendars.clear(), Net::Calendars),
            (|c| c.feeds.github.clear(), Net::Github),
        ] {
            let mut one = c.clone();
            off(&mut one);
            assert!(ALL.iter().all(|n| one.may(*n) == (*n != net)), "{net:?}");
        }
        // And all at once. It stays off in the file.
        c.general.online = false;
        let back = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(ALL.iter().all(|n| !back.may(*n)));
        // A file from before there was such a switch.
        assert!(Config::parse("[general]\nupdates = true\n[feeds]\nclipboard = true\n").may(Net::Updates));
    }
    #[test]
    fn quiet_by_the_clock() {
        let mut a = Alerts { quiet_hours: true, ..Default::default() };
        assert!(!a.by_clock(12 * 60) && !a.do_not_disturb);
        assert!(a.by_clock(23 * 60) && a.do_not_disturb);
        // Switched off by hand it stays off, through midnight too.
        a.do_not_disturb = false;
        assert!(!a.by_clock(5) && !a.do_not_disturb);
        a.do_not_disturb = true;
        assert!(!a.by_clock(6 * 60 + 59) && a.do_not_disturb);
        assert!(a.by_clock(7 * 60) && !a.do_not_disturb);
        // Switching the clock off in the night ends the quiet, and one by hand is not touched.
        a.by_clock(0);
        a.quiet_hours = false;
        assert!(a.by_clock(1) && !a.do_not_disturb);
        a.do_not_disturb = true;
        assert!(!a.by_clock(2) && a.do_not_disturb);
        // In one day, and never.
        let mut a = Alerts { quiet_hours: true, quiet_from: 60, quiet_to: 120, ..Default::default() };
        assert!(!a.by_clock(59) && a.by_clock(60) && a.by_clock(120));
        a.quiet_to = 60;
        assert!(!a.by_clock(60));
        assert_eq!((half_hour(0, -1), half_hour(23 * 60 + 30, 1)), (23 * 60 + 30, 0));
    }
    #[test]
    fn a_window_animation_that_is_gone_becomes_the_usual_one() {
        let c = Config::parse("[look]\nwindows = \"genie\"\nwindow_ms = 420\nalbum_colour = false");
        assert_eq!((c.look.windows, c.look.window_ms, c.look.album_colour), (WindowMotion::Pop, 420, false));
        assert_eq!(Config::parse("[look]\nwindows = \"glide\"").look.windows, WindowMotion::Glide);
    }
    #[test]
    fn peeking_is_on_until_it_is_switched_off() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(c.bar.peek);
        c.bar.peek = false;
        assert!(!Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.peek);
    }

    #[test]
    fn the_desktop_island_comes_once_and_stays_away_when_taken_off() {
        assert_eq!(Config::default().bar.order.last(), Some(&Island::ShowDesktop));
        // Settings written before there was one.
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]\nlyrics_offered = true");
        assert_eq!(c.bar.order.last(), Some(&Island::ShowDesktop));
        c.bar.order.retain(|i| *i != Island::ShowDesktop);
        let again = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(!again.bar.order.contains(&Island::ShowDesktop));
    }

    #[test]
    fn the_desktops_come_once_too() {
        let mut c = Config::parse("[bar]\norder = [\"settings\", \"status\", \"pill\", \"apps\"]");
        assert!(c.bar.order.contains(&Island::Desktops));
        c.bar.order.retain(|i| *i != Island::Desktops);
        assert!(!Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.order.contains(&Island::Desktops));
    }

    #[test]
    fn files_are_kept_by_app() {
        let mut c = Config::default();
        c.bar.toggle_kept("Word", "C:\\a.docx");
        c.bar.toggle_kept("Word", "C:\\b.docx");
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.kept["Word"], ["C:\\a.docx", "C:\\b.docx"]);
        c.bar.toggle_kept("Word", "c:\\A.docx");
        c.bar.toggle_kept("Word", "C:\\b.docx");
        assert!(c.bar.kept.is_empty());
    }

    #[test]
    fn updates_come_on_once_and_stay_off_when_switched_off() {
        assert!(Config::default().general.updates);
        // As copies before 1.1 wrote it.
        let mut c = Config::parse("[general]\nupdates = false");
        assert!(c.general.updates);
        c.general.updates = false;
        assert!(!Config::parse(&toml::to_string_pretty(&c).unwrap()).general.updates);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(c.bar.order.contains(&Island::ShowDesktop));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]\nlyrics_offered = true");
        assert!(c.bar.tray_pins.is_empty() && c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        // The left corner is not what is being moved here.
        c.bar.order.retain(|i| !i.left());
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "vi"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn a_typeface_from_before_is_the_usual_one() {
        for old in ["", "Arial", "Segoe UI"] {
            let c = Config::parse(&format!("[look]\nfont = \"{old}\"\nisland_black = true\n"));
            assert!(c.look.font == Font::BeVietnamPro && c.look.island_black);
        }
        assert_eq!(Config::parse("[look]\nfont = \"montserrat\"").look.font, Font::Montserrat);
        assert_eq!(Font::ALL.len(), 5);
    }
    #[test]
    fn what_is_gone_leaves_the_rest_alone() {
        let c = Config::parse(
            "[general]\nreplace_taskbar = false\nname = \"Ola\"\n[search]\nengine = \"brave\"\nfiles = false\n[bar]\nmiddle_click_closes = true\nmagnify = false\n[island]\nshy = false\nstay = true\n[feeds]\nspotify = \"0123\"\nsongs = false\ngithub = \"ola\"\n",
        );
        assert_eq!((c.general.name.as_str(), c.search.engine, c.search.files, c.bar.magnify, c.island.stay, c.feeds.github.as_str()), ("Ola", Engine::Google, false, false, true, "ola"));
        assert_eq!(Config::parse("[search]\nengine = \"bing\"").search.engine, Engine::Bing);
        let again = toml::to_string_pretty(&c).unwrap();
        assert!(!["replace_taskbar", "middle_click", "shy", "spotify", "songs", "brave"].iter().any(|k| again.contains(k)));
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, Look::TINT, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn colours_are_put_on_and_kept() {
        let mut l = Look::default();
        for (name, theme, accent, tint) in SCHEMES {
            let s = Scheme { name: name.into(), theme, accent: accent.into(), tint };
            l.wear(&s);
            assert!(l.wears(&s), "{name}");
        }
        l.accent = "#123456".into();
        l.keep("Mine 1");
        l.keep("Mine 2");
        assert_eq!(l.saved.len(), 1);
        // They come back from the file.
        let c = Config { look: l, ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).look.saved, c.look.saved);
    }
    #[test]
    fn the_pill_of_the_user_is_remembered() {
        let island = Mine { words: "Mỗi ngày một chút".into(), corner: 0.5, size: PillSize::Large, stay: true, ..Default::default() };
        let c = Config { island, ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).island, c.island);
        let odd = Config::parse(&format!("[island]\ncorner = 7.0\nwords = \"{}\"", "x".repeat(99))).island;
        assert_eq!((odd.corner, odd.words.len()), (1.0, Mine::WORDS_MAX));
    }
    #[test]
    fn lyrics_are_in_one_place() {
        let at = |s: &str| Config::parse(&format!("[bar]\nlyrics_at = \"{s}\"\norder = [\"lyrics\", \"pill\"]")).bar.order.contains(&Island::Lyrics);
        assert_eq!((at("island"), at("bar"), at("off")), (false, true, false));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\nclear_offered = true\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
