//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg, StatsAsk};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Config, DiskShows, Edge, Glass, Hide, Island, MotionSpeed, MotionStyle, Theme};
use smooth_core::config::{LyricsAt, Net, WindowMotion};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::jump::Progress;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::flight;
use smooth_platform::{audio, keys, layouts, marks, media, net, notify, power, taskbar, tray, under, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Foundation::RECT;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    /// Programs that were there first are to say again what belongs on their icon.
    Marks,
    Second,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// The pointer has rested on a preview or on the desktop button: let the windows step aside.
    Peek,
    /// The pointer has rested on the pill, or has been away from it for a moment.
    Expand,
    Collapse,
    /// The pointer has rested at the top edge.
    RevealPill,
    /// Tell how Telegram can give its words instead of pictures.
    Words,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Something from another program is held over an app: bring its window.
    Bring,
    /// The line being sung has moved on.
    Lyrics,
    /// Back to the line being sung.
    LookedAround,
    /// New files have been seen for long enough.
    Piled,
    /// The timer beside the pill opens under the pointer, and closes after it.
    DropOpen,
    DropClose,
    /// The glow of a timer that has run out.
    Ring,
    /// Icons of what is being started hop again.
    Hop,
    /// Reveal the floating Phone Link companion once Start finishes its open spring.
    PhoneReveal,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    Weather,
    Calendars,
    Github,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Ask for the songs that go by what was typed.
    Songs,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
    /// Hovering a dragged Start app over the center of another app blooms the folder-creation preview.
    FolderMerge,
    /// Hovering a dragged Start app near the side edge of another app slides icons smoothly into the new order.
    StartReorder,
    /// See which language the keyboard has.
    Keyboard,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
    pub net_usage: bool,
    pub opened: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<StatsAsk>,
    pub clips: Sender<()>,
    pub under: Sender<under::Ask>,
    pub loader: Loader,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    _shell_hook: win::ShellHook,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// Calendar events already notified: `(title, start, is_start_alert)`.
    alerted_events: std::collections::HashSet<(String, i64, bool)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The last key pressed what has the focus, so the letter it makes is not for the field.
    pub key_used: bool,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// What the windows have stepped aside for.
    pub peeked: Option<smooth_core::peek::Target>,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// Screens with a window where the island would be.
    crowded: Vec<isize>,
    /// The keyboard is on the buttons of the bar of this screen.
    pub walk: Option<isize>,
    /// The last answers about what is under the island, by screen, and how often in a row it was nothing.
    beneath: HashMap<isize, (bool, u8)>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    /// The same for a pill at the top.
    pub revealed_pill: Option<isize>,
    pub game: bool,
    visible: bool,
    /// The player whose sound moves the bars.
    listening: Option<String>,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// A message that came while another one was being answered.
    held: Option<notify::Note>,
    /// Counts the songs that were chosen.
    turn: u32,
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// A picture is being read.
    pub reading: bool,
    /// What Windows shows the volume in, and whether the pill does it instead.
    bubble: (isize, smooth_core::bubble::Bubble),
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// The app or the window that something from another program is held over.
    pub under: Option<crate::input::Under>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    /// Last known Recycle Bin item count (for live gulp/empty reaction when files are deleted in Explorer).
    pub recycle_count: i64,
    pub recycle_gulped_at: Option<Instant>,
    pub recycle_hovered: bool,
    /// Snapshot of Start folders & pins before a live drag begins, restored if the user cancels (drops outside Start or hits Esc).
    pub drag_backup: Option<(Vec<smooth_core::config::StartFolder>, Option<Vec<String>>)>,
    quit: bool,
}

/// Notes made of what programs have drawn have numbers from here on, far from those of Windows.
pub const DRAWN_FROM: u32 = 0xE000_0000;
/// Where their pictures are.
const DRAWN: &str = "drawn";

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load(&file("config.toml"));
        // Before anything can ask for something.
        smooth_platform::web::allow(cfg.general.online);
        let look = util::system_look();
        win::register()?;
        let (host, shell_hook) = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.downloads_dir = util::downloads_dir();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = store::load(&file("stash.json"));
        st.shifts = store::load(&file("lyrics.json"));
        st.used = store::load(&file("opened.json"));
        st.launched = store::load(&file("launched.json"));
        st.pile = store::load(&file("tray.json"));
        st.pile.retain(|f| std::path::Path::new(f).exists());
        st.screen = store::load(&file("screen.json"));
        st.net_usage = store::load(&file("net.json"));
        st.battery = power::battery();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            under: under::start(link.post(Msg::Under)),
            loader: Loader::new(&link),
        };
        let recycle_count = util::recycle_bin_count();
        if !run.hands_off {
            util::watch_recycle_bin(link.post(Msg::RecycleBin));
        }
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            _shell_hook: shell_hook,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            alerted_events: Default::default(),
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            key_used: false,
            turned: 0,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            peeked: None,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            crowded: vec![],
            walk: None,
            beneath: HashMap::new(),
            revealed: None,
            revealed_pill: None,
            game: false,
            visible: true,
            listening: None,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            held: None,
            turn: 0,
            failed: 0,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            reading: false,
            bubble: Default::default(),
            sketch: None,
            taking: None,
            under: None,
            reveal: false,
            apps_at: None,
            apps_again: vec![],
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            recycle_count,
            recycle_gulped_at: None,
            recycle_hovered: false,
            drag_backup: None,
            quit: false,
        };
        if !a.run.trial && !a.run.hands_off {
            crate::install::start_early();
        }
        a.native_motion();
        a.tidy();
        if a.st.stash.forget_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        a.look();
        a.windows();
        a.build()?;
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        a.later(Tick::Keyboard, 0);
        // Everything else arrives while the bar is already there.
        os::popups::start(a.link.post(Msg::Popup));
        let _ = std::fs::remove_dir_all(file(DRAWN));
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        os::desktops::watch(a.link.post(Msg::Desktops));
        a.refresh_apps();
        jobs::spotify(&a.link);
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Look] {
            a.at(t, now);
        }
        a.arrived();
        a.names();
        util::thread("clear-out", crate::install::clear_out);
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    /// Ask for the words of a new song.
    fn lyrics_for_track(&mut self) {
        if !self.st.cfg.may(Net::Lyrics) {
            return;
        }
        let (Some(t), Some(wanted)) = (&self.st.track, self.st.wanted()) else {
            // It may have been wanted until now.
            if self.st.lyrics.take().is_some() {
                self.dirty |= topic::MEDIA | topic::LYRICS | topic::STAGE;
            }
            return;
        };
        let song = crate::state::song(t);
        let found = self.st.lyrics.as_ref().is_some_and(|l| !l.1.is_empty());
        if self.st.lyrics.as_ref().is_some_and(|l| l.0 == song) && (found || (t.duration - self.st.lyrics_length).abs() < 1.5) {
            if !self.waiting(Tick::Lyrics) {
                self.after(Tick::Lyrics, 0);
            }
            return;
        }
        let (searches, duration) = (smooth_core::lyrics::asks(&wanted), t.duration);
        self.st.lyrics = Some((song.clone(), vec![]));
        (self.st.lyrics_asked, self.st.lyrics_length) = (true, duration);
        let link = self.link.clone();
        util::thread("lyrics", move || {
            let (mut lines, mut answered) = (vec![], false);
            for (url, within) in searches {
                if let Ok(json) = smooth_platform::web::get(&url) {
                    answered = true;
                    lines = smooth_core::lyrics::pick(&json, duration, within);
                    if !lines.is_empty() {
                        break;
                    }
                }
            }
            link.send(Msg::Lyrics(song, duration, answered.then_some(lines)));
        });
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        // Whatever took the preview away (a click, a key, the window closing), the desktop comes back with it.
        if self.peek_lost() {
            self.peek(None);
        }
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
        self.check_focus();
        self.demand();
        // Only visible app icons on the window's screen (or the sole main bar).
        let replace = !self.run.trial && self.st.cfg.general.replace_taskbar && self.visible && !self.game;
        win::minimize_targets(self.st.wins.iter().filter_map(|w| {
            if !replace {
                return None;
            }
            let screen = self.screen(if self.st.cfg.bar.all_screens { w.monitor } else { self.st.main })?;
            let id = self.st.owner.get(&w.hwnd)?;
            Some((w.hwnd, screen.minimize_rect(&crate::views::bar::button_key(w.hwnd)).or_else(|| screen.minimize_rect(id))?))
        }));
        let style = match self.st.cfg.look.windows {
            WindowMotion::Pop => Some(flight::Style::Pop),
            WindowMotion::Glide => Some(flight::Style::Glide),
            WindowMotion::Off => None,
        };
        flight::configure(style.filter(|_| replace && !self.motion.reduced), self.st.cfg.look.window_ms, !self.covered.is_empty());
        flight::set_homes(self.screens.iter().filter_map(|s| s.apps_home().map(|[left, top, right, bottom]| (s.m.id, RECT { left, top, right, bottom }))).collect());
        flight::set_icon_rects(self.st.wins.iter().filter_map(|w| {
            let screen = self.screen(if self.st.cfg.bar.all_screens { w.monitor } else { self.st.main })?;
            let own = screen.resting_rect(&crate::views::bar::button_key(w.hwnd));
            let [left, top, right, bottom] = own.or_else(|| screen.resting_rect(self.st.owner.get(&w.hwnd)?))?.map(i32::from);
            Some((w.hwnd, RECT { left, top, right, bottom }))
        }));
        crate::uia::publish(self);
    }

    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side.bar());
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Disk | Island::Network);
        let stats = widget.is_some_and(|i| measured(&i)) || bar && self.st.cfg.bar.order.iter().any(measured);
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Home | What::Stage));
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if home && playing {
            self.after(Tick::Second, 1000);
        }
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.brightness_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until), self.st.song_until];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let dance = self.visible && !self.game && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
            }
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA | topic::PILL;
                self.power();
                if self.visible && self.st.net.bluetooth == Some(true) {
                    let _ = self.to.net.send(net::Cmd::Refresh);
                }
                self.screen_time();
                self.quiet_hours();
                self.check_event_alerts();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                self.dirty |= topic::TIMER | if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Home | What::Stage)) { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(i)) => Some(*i),
                    _ => None,
                };
                let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side.bar());
                let disk_bar = bar && self.st.cfg.bar.order.contains(&Island::Disk);
                let ask = StatsAsk {
                    disks: widget == Some(Island::Disk) || disk_bar,
                    disk_activity: widget == Some(Island::Disk) || disk_bar && self.st.cfg.bar.disk == DiskShows::Activity,
                    top: match widget {
                        Some(Island::Memory) => Some(true),
                        Some(Island::Cpu) => Some(false),
                        _ => None,
                    },
                };
                let _ = self.to.stats.send(ask);
            }
            Tick::Pill => {
                let now = Instant::now();
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.toast = None;
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.say_held();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Marks => marks::ask(&self.st.wins.iter().map(|w| w.hwnd).collect::<Vec<_>>()),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Bring => self.bring(),
            Tick::Lyrics => {
                if self.visible && self.st.track.as_ref().is_some_and(|t| t.playing) && self.st.lyrics.as_ref().is_some_and(|l| !l.1.is_empty()) {
                    let on = if self.st.cfg.bar.lyrics_at == LyricsAt::Bar { Island::Lyrics } else { Island::Pill };
                    let stage = self.panel() == Some(&What::Stage);
                    let seen = stage || self.st.cfg.bar.lyrics_at != LyricsAt::Off && self.screens.iter().any(|s| s.side.shows(on));
                    if seen {
                        self.dirty |= topic::LYRICS;
                    }
                    let ms = match () {
                        // Large letters need smaller steps.
                        _ if stage => 33,
                        _ if seen => 66,
                        _ => 400,
                    };
                    self.after(Tick::Lyrics, ms);
                }
            }
            Tick::Piled => self.look_around(),
            Tick::DropOpen | Tick::DropClose => {
                self.st.drop_open = matches!(t, Tick::DropOpen);
                self.dirty |= topic::TIMER | topic::VIEW;
            }
            Tick::Ring => {
                self.dirty |= topic::PILL;
                if self.st.rang_until.is_some_and(|t| t > Instant::now()) {
                    self.after(Tick::Ring, if self.motion.reduced { 4000 } else { 40 });
                } else {
                    self.st.rang_until = None;
                }
            }
            Tick::LookedAround => match self.st.looking_until.map(|t| t.saturating_duration_since(Instant::now())) {
                Some(left) if !left.is_zero() => self.after(Tick::LookedAround, left.as_millis() as u64 + 5),
                _ => {
                    self.st.looking_until = None;
                    self.dirty |= topic::STAGE;
                }
            },
            Tick::Look => {
                self.look_around();
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Peek => self.peek_now(),
            Tick::Expand | Tick::Collapse => {
                self.st.island_open = matches!(t, Tick::Expand);
                self.dirty |= topic::MEDIA | topic::VIEW;
            }
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::RevealPill => self.call_pill(),
            Tick::Words => {
                self.set(|c| c.alerts.hinted = true);
                self.say(tr("Real text from Telegram"), tr("Click to see the one switch it takes"));
                if let Some(t) = &mut self.st.toast {
                    t.to = To::Alerts;
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| !s.side.bar() && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::PhoneReveal => {
                if self.panel() == Some(&What::Start) {
                    self.shown.phone_ready = true;
                    self.dirty |= topic::VIEW;
                }
            }
            Tick::FolderMerge => {
                if let Some(target) = self.st.drag_merge_pending.clone() {
                    if self.st.drag_merge_app.as_deref() != Some(target.as_str()) {
                        self.st.drag_merge_app = Some(target);
                        self.dirty |= topic::VIEW;
                    }
                }
            }
            Tick::StartReorder => {
                self.apply_pending_start_reorder();
            }
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    let often = if self.st.cfg.search.often { self.st.used.find(&q, util::now(), 3) } else { vec![] };
                    jobs::files(&self.link, q, often, self.st.cfg.search.everywhere);
                }
            }
            Tick::Songs => {
                let q = self.st.draft(Field::Song).trim().to_string();
                if let Some(f) = self.st.find.as_mut().filter(|_| q.chars().count() >= 2 && self.st.cfg.may(Net::Songs)) {
                    f.looking = true;
                    jobs::songs(&self.link, q, self.st.spotify.name.is_some());
                    self.dirty |= topic::SEARCH;
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 && self.st.cfg.general.online {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                let cmd = match self.panel() {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    Some(What::Quick(Quick::Bluetooth)) => net::Cmd::Devices,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Weather => {
                if let Some(t) = self.st.cfg.weather.town.as_ref().filter(|_| self.st.cfg.may(Net::Weather)) {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if self.st.cfg.may(Net::Github) {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Update => {
                if self.st.cfg.may(Net::Updates) && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Display => self.rebuild(),
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::Keyboard => self.keyboard_language(),
        }
    }
    /// Look again at the languages of the keyboard, and at the one in use.
    pub fn keyboard_language(&mut self) {
        // While a menu is open the keyboard is ours, and it is about the window behind.
        if self.shown.menu.is_some() {
            return;
        }
        let (all, now) = (layouts::list(), layouts::of(wins::foreground()).unwrap_or(self.st.keyboard));
        if (&all, now) != (&self.st.keyboards, self.st.keyboard) {
            (self.st.keyboards, self.st.keyboard) = (all, now);
            self.dirty |= topic::KEYBOARD;
        }
        self.layout_keys();
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // The first click on an icon may bring its program forward; the second one still needs the icon.
                if !on && self.tray_click.is_some() {
                    return;
                }
                // Clicking anywhere else closes what is open. If it is on another screen, the keyboard has only gone there.
                let here = |p: &Option<Panel>| p.as_ref().is_some_and(|p| self.screen(p.monitor).is_none_or(|s| s.input == h));
                // What is in the middle of the screen is a window of its own, and stays next to the others.
                // Spotify comes forward while it is told what to play, and leaves again.
                let choosing = self.panel() == Some(&What::Stage) && self.st.find.as_ref().is_some_and(|f| f.chosen.is_some());
                if !on && choosing {
                    return;
                }
                if !on && !self.soft && here(&self.shown.panel) && !self.panel().is_some_and(in_the_middle) {
                    self.close(false);
                } else if !on {
                    if here(&self.shown.menu) {
                        self.close_menu();
                    }
                    if matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) {
                        // What is typed now goes elsewhere.
                        self.set_field(None);
                    }
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.dirty |= topic::CLOCK;
            }
            Ev::Brightness(pct) => {
                let v = (pct as f32 / 100.0).clamp(0.0, 1.0);
                let prev = self.st.brightness_level.replace(v);
                let idx = self.st.screens.iter().position(|s| s.monitor == self.st.main).unwrap_or(0);
                if let Some(s) = self.st.screens.get_mut(idx) {
                    s.level = v;
                }
                // Skip the initial notification Windows fires on registration; show Pill only on real changes.
                if prev.is_some_and(|old| (old - v).abs() > 0.005) {
                    self.st.brightness_until = Some(Instant::now() + Duration::from_millis(1500));
                    self.dirty |= topic::SOUND | topic::PILL;
                }
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, at, files, text) => self.dropped(h, at, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            self.later(Tick::Keyboard, 120);
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side.bar()) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        if self.st.cfg.search.often {
            self.st.launched.open(id, false, util::now());
            self.unsaved.opened = true;
            self.after(Tick::Save, 400);
        }
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        self.end_walk(false);
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
            flight::warm(h);
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => {
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                            st.aura = Some(crate::views::stage::light(&p));
                        }
                    }
                    None => (st.cover, st.aura) = (None, None),
                }
                st.track = t;
                // A song that starts comes out for a moment, then the pill goes back.
                if let Some(t) = st.track.as_ref().filter(|t| t.playing && !t.title.is_empty() && t.title != st.announced) {
                    st.announced = t.title.clone();
                    st.song_until = Some(Instant::now() + Duration::from_secs(5));
                    self.dirty |= topic::VIEW;
                }
                self.dirty |= topic::MEDIA;
                self.lyrics_for_track();
            }
            Msg::Lyrics(song, duration, lines) => {
                // An answer about a song that is over is of no use.
                if st.lyrics.as_ref().is_some_and(|l| l.0 == song) && st.lyrics_length == duration {
                    st.lyrics_asked = false;
                    // No answer at all, as with no network: ask again at the next chance.
                    st.lyrics = lines.map(|l| (song, l));
                    self.dirty |= topic::MEDIA | topic::LYRICS | topic::STAGE;
                    self.later(Tick::Lyrics, 0);
                }
            }
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Schemes((mode, plans)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Popup(p) => self.popup(p),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => {
                self.tray_foreground(false);
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Under((screen, used)) => {
                let was = self.beneath.get(&screen).copied();
                // One empty moment between two tabs is not enough to come back for.
                let now = match (used, was) {
                    (true, _) => (true, 0),
                    (false, Some((true, 0))) => (true, 1),
                    _ => (false, 0),
                };
                self.beneath.insert(screen, now);
                if now == (true, 1) {
                    self.after(Tick::Look, 250);
                }
                if was.map(|w| w.0) != Some(now.0) {
                    self.look_around();
                }
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble();
                }
            }
            // Its words are there by now, so do not wait for the next look.
            Msg::Windows(wins::Change::Banner) => self.to.notes(notify::Cmd::Look),
            Msg::Mark(marks::Said(h, what)) => {
                match what {
                    marks::Mark::Progress(Progress::None) => {
                        st.progress.remove(&h);
                    }
                    marks::Mark::Progress(p) => {
                        st.progress.insert(h, p);
                    }
                    marks::Mark::Picture(Some(p)) => {
                        st.overlays.insert(h, Bitmap::new(p.w, p.h, p.bgra));
                    }
                    marks::Mark::Picture(None) => {
                        st.overlays.remove(&h);
                    }
                    marks::Mark::Buttons(all) => {
                        let all = all.into_iter().map(|b| {
                            let picture = b.icon.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                            (b, picture)
                        });
                        st.buttons.insert(h, all.collect());
                    }
                }
                self.dirty |= topic::APPS;
            }
            Msg::Desktops(d) => {
                st.desktops = d;
                self.dirty |= topic::APPS;
            }
            Msg::Jumps(id, all) => {
                let open = self.shown.menu.as_ref().filter(|p| matches!(&p.what, What::Menu(Menu::App(a)) if *a == id)).map(|p| p.monitor);
                if let Some(s) = open.and_then(|m| self.screens.iter().find(|s| s.m.id == m)) {
                    // The rest of the menu needs its place, too.
                    let room = ((s.m.h as f32 / s.scale - 470.0) / 34.0).max(0.0) as usize;
                    let all = os::jump::fit(all, room.saturating_sub(st.cfg.bar.kept.get(&id).map_or(0, |k| k.len())));
                    st.jumps = Some((id, all));
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                let save_net = s.rx_delta > 0 || s.tx_delta > 0;
                if save_net {
                    st.net_usage.add(util::now(), s.rx_delta, s.tx_delta);
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                if save_net {
                    self.unsaved.net_usage = true;
                    self.after(Tick::Save, 60_000);
                }
                self.dirty |= topic::STATS;
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Read(id, text) => self.picture_read(id, text),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::NotOpened(name) => self.say(tr("That did not work"), &name),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Phone(phone) => {
                st.phone = PhoneState::from_phone(phone);
                self.dirty |= topic::VIEW;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    crate::search::add_files(&mut st.results, &mut st.selected, &q, &v);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Songs(q, v) => {
                // A cover that did not come gets another chance.
                st.icons.borrow_mut().retain(|k, p| p.is_some() || !k.starts_with(crate::icons::COVER));
                if st.draft(Field::Song).trim() == q {
                    if let Some(f) = &mut st.find {
                        (f.looking, f.silent, f.at, f.asked, f.songs, f.trouble) = (false, v.is_none(), 0, q, v.unwrap_or_default(), None);
                        self.dirty |= topic::SEARCH;
                    }
                }
            }
            Msg::MoreSongs(q, v) => {
                if let Some(f) = st.find.as_mut().filter(|f| f.asked == q) {
                    for s in v {
                        if !f.songs.iter().any(|x| x.uri == s.uri) {
                            f.songs.push(s);
                        }
                    }
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Spotify(said) => {
                let was = std::mem::take(&mut st.spotify);
                match said {
                    Ok(name) => st.spotify.name = name,
                    // Somebody who gave up may have begun anew meanwhile.
                    Err(e) => st.spotify.trouble = Some(e),
                }
                self.dirty |= topic::VIEW | topic::SEARCH;
                if let Some(n) = st.spotify.name.clone().filter(|_| was.waiting) {
                    self.say(tr("Connected to Spotify"), &n);
                }
            }
            Msg::Played(turn, how) => self.played(turn, how),
            Msg::Answered(id, went) => self.answered(id, went),
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::BackedUp(Ok(path)) => self.say(tr("Settings saved"), &path),
            Msg::BackedUp(Err(e)) => self.say(tr("That did not work"), &e),
            Msg::Backup(None) => self.say(tr("That did not work"), tr("This is not a file with settings of Obar")),
            Msg::Backup(Some(b)) => self.bring_back(*b),
            Msg::ImportStartLayout(path) => {
                self.import_start_layout(&path);
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Picked(p) => self.picked(p),
            Msg::RecycleBin(count) => {
                let prev = std::mem::replace(&mut self.recycle_count, count);
                let empty_changed = (prev == 0) != (count == 0);
                if empty_changed {
                    self.st.icons.borrow_mut().remove("::{645FF040-5081-101B-9F08-00AA002F954E}");
                    self.dirty |= topic::ICONS | topic::APPS;
                }
                if self.st.cfg.bar.recycle_bin {
                    let recently_gulped = self.recycle_gulped_at.is_some_and(|t| t.elapsed() < Duration::from_millis(1200));
                    if count > prev && !recently_gulped {
                        self.recycle_gulped_at = Some(Instant::now());
                        self.poke("sys:recycle", Poke::Gulp);
                        for s in &self.screens {
                            s.land(Island::Apps, self.motion);
                        }
                    } else if count == 0 && prev > 0 {
                        self.poke("sys:recycle", Poke::Dip);
                    }
                }
            }
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            c => Color::parse(c),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.pal = Palette::new(dark, accent, cfg.look.tint);
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            for s in &mut self.screens {
                s.check_strip(&self.st);
            }
            return;
        }
        self.start_over();
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            // Monitor handles may have changed with the layout.
            self.after(Tick::Windows, 0);
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                wins::hide_banners(false);
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Win+Space and Alt+Shift are ours when the Windows key is, and when there is something to choose between.
    fn layout_keys(&self) {
        let on = !self.run.trial && self.st.cfg.general.win_key && self.st.keyboards.len() > 1;
        keys::LAYOUT.store(on, Relaxed);
        keys::ALT_SHIFT.store(on && layouts::alt_shift(), Relaxed);
    }
    /// Something other than the keys has changed the volume, and Windows is about to say so.
    fn instead_of_bubble(&mut self) {
        // Whoever leaves the volume keys to Windows wants its bubble, and in a game nothing of ours is in the way.
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown();
        }
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial && !self.game;
        let win_only = !self.run.trial && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        let alt_tab = !self.run.trial && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        self.layout_keys();
        keys::NOTES.store(on && self.st.cfg.reads_notifications(), Relaxed);
        self.banners();
        if win_only || alt_tab || on && (g.win_key || g.media_keys || clips) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Windows stays quiet only while its notifications are sure to be shown here.
    fn banners(&self) {
        let a = &self.st.cfg.alerts;
        wins::hide_banners(!self.run.trial && !self.game && a.in_pill && a.instead && !self.st.notes_denied);
        // In a game nothing of ours is on the screen.
        os::popups::set(!self.run.hands_off && !self.game && a.drawn && self.st.cfg.reads_notifications(), !self.run.trial && a.in_pill && a.instead);
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray), self.link.post(Msg::Mark));
            self.after(Tick::Marks, 1500);
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
            (self.st.progress, self.st.overlays, self.st.buttons) = Default::default();
        }
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(c.bar.hide == Hide::Covered || c.island.shy, Relaxed);
        let on = c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial;
        for s in &mut self.screens {
            s.reserve(&self.st, on);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        st.progress.retain(|h, _| marks::alive(*h));
        st.overlays.retain(|h, _| marks::alive(*h));
        st.buttons.retain(|h, _| marks::alive(*h));
        st.opened.retain(|h| owner.contains_key(h));
        // New ones from the back to the front: the front one was opened last.
        for w in list.iter().rev() {
            if owner.contains_key(&w.hwnd) && !st.opened.contains(&w.hwnd) {
                st.opened.push(w.hwnd);
            }
        }
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.activated();
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        self.crowded.clear();
        let mut watch = false;
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            if self.st.cfg.island.shy && (self.st.cfg.bar.edge == Edge::Top || self.st.cfg.bar.pill_top()) {
                let there = s.pill_place(&self.st);
                let windows: Vec<isize> = self.st.wins.iter().filter(|w| !w.minimized && wins::reaches(w.hwnd, s.m.id, there)).map(|w| w.hwnd).collect();
                if windows.is_empty() {
                    self.beneath.remove(&s.m.id);
                } else {
                    // Until the first answer it is better not to be in the way.
                    if self.beneath.get(&s.m.id).is_none_or(|u| u.0) {
                        self.crowded.push(s.m.id);
                    }
                    let _ = self.to.under.send(under::Ask { screen: s.m.id, place: there, windows });
                    // Tabs come and go without anyone telling, so look again as long as it makes a difference.
                    watch |= self.news(false, false) || self.st.cfg.bar.hide != Hide::Always;
                }
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        if watch && self.visible {
            self.after(Tick::Look, 1000);
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        if game != self.game {
            self.game = game;
            if game {
                self.close(false);
                self.take_keys();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy =
                self.walk == Some(m) || self.shown.panel.is_some() || self.shown.folder.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        if let Some(m) = self.revealed_pill {
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near_top(s));
            if near {
                self.after(Tick::Look, 400);
            } else {
                self.revealed_pill = None;
            }
        }
        self.covered = covered;
        // The settings stay open next to other windows, but not on top of a video.
        if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && wins::fullscreen(front) == Some(p.monitor)) {
            self.close(false);
        }
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id) || self.game && self.covered.is_empty();
            self.screens[n].keep_off(&self.st, full);
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            let crowded = self.crowded.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side.bar() && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id) || self.shown.folder.as_ref().is_some_and(|p| p.monitor == id);
            let apart = self.st.cfg.bar.pill_top();
            // What belongs to the pill at the top does not need the bar at the bottom.
            let of_pill =
                apart && self.shown.panel.as_ref().is_some_and(|p| p.monitor == id && p.what != What::Start && (p.what == What::Pile || crate::overlay::panel_owner(&p.what) == Some(Island::Pill)));
            let menu_of_pill = apart && self.shown.menu.as_ref().is_some_and(|p| p.monitor == id && p.from.y < crate::layout::STRIP);
            // The settings stand by their button.
            let settings = self.shown.panel.as_ref().is_some_and(|p| p.monitor == id && matches!(p.what, What::Settings(_)));
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = (s.side == Side::Pill || apart && s.side.shows(Island::Pill)) && matches!(self.hover, Some((w, Slot::Bar(i), _)) if i.of_pill() && w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot && !of_pill || panel.is_none() && menu && !menu_of_pill || settings,
                middle: panel == Some(true) || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full, crowded),
                apart,
                shy: crowded,
                pill: of_pill || menu_of_pill || self.revealed_pill == Some(id),
            });
            // Where the island would be in the way of something it leaves a line, to be found again.
            let known = self.beneath.get(&id).is_some_and(|u| u.0);
            let line = apart && crowded && known && !full && !self.game && !side.shows(Island::Pill) && (!away || self.news(false, false));
            self.screens[n].line(&self.st, self.motion, crowded, line, side);
            let s = &self.screens[n];
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
    }
    /// Bring the pill out where the pointer is at the top edge.
    pub fn call_pill(&mut self) {
        if let Some(s) = self.screens.iter().find(|s| !s.side.shows(Island::Pill) && !self.covered.contains(&s.m.id) && self.at_top(s)) {
            self.revealed_pill = Some(s.m.id);
            self.look_around();
        }
    }
    pub fn crowded(&self, monitor: isize) -> bool {
        self.crowded.contains(&monitor)
    }
    /// Windows' own window animation is off for as long as ours takes its place.
    fn native_motion(&self) {
        if self.run.trial || self.run.hands_off {
            return;
        }
        let c = &self.st.cfg;
        let off = c.look.native_off && c.look.windows != WindowMotion::Off && c.general.replace_taskbar;
        util::thread("native-motion", move || crate::install::native_motion(off));
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    /// A crowded top is only covered for what is brief or was asked for, not for as long as music plays.
    fn news(&self, full: bool, crowded: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        st.volume_until.is_some_and(|t| t > now)
            || st.layout_until.is_some_and(|t| t > now)
            || !full
                && (st.cfg.island.stay && !crowded
                    || st.hauling
                    || st.pile_until.is_some_and(|t| t > now)
                    || shot
                    || st.song_news()
                    || st.cfg.bar.lyrics_stay && st.sung().is_some() && st.pill() == Pill::Media && !crowded
                    || st.toast.as_ref().is_some_and(|t| t.until > now)
                    || code)
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    /// How far the pointer is from the top and from the middle, if it is on that screen.
    fn off_top(&self, s: &Overlay) -> Option<(f32, f32)> {
        let (x, y) = self.pointer();
        (self.st.cfg.bar.pill_top() && util::monitor_at(x, y) == s.m.id).then(|| ((y - s.m.y) as f32 / s.scale, ((x - s.m.x) as f32 - s.m.w as f32 / 2.0).abs() / s.scale))
    }
    /// At the part of the top edge that calls the pill.
    pub fn at_top(&self, s: &Overlay) -> bool {
        let half = if self.crowded.contains(&s.m.id) { crate::overlay::LINE_CALL } else { crate::overlay::TOP_CALL };
        self.off_top(s).is_some_and(|(y, x)| y <= if s.has_line() { 7.0 } else { 4.0 } && x <= half)
    }
    /// Close enough for the pill to stay, open or not.
    fn near_top(&self, s: &Overlay) -> bool {
        // What hangs beside the pill has to be reached as well.
        let wide = if self.st.split() || !self.st.pile.is_empty() { 420.0 } else { 230.0 };
        let deep = if self.crowded.contains(&s.m.id) { 70.0 } else { 150.0 };
        self.off_top(s).is_some_and(|(y, x)| y < deep && x < wide)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        power_source_changed(before, b)
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.clear_tray_menu();
        self.close_menu();
        self.close_folder();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            What::Widget(i) => *i,
            What::Weather | What::Quick(_) => Island::Status,
            What::Start if self.st.cfg.bar.floating_panels || self.st.cfg.bar.pill_top() => Island::Apps,
            What::Settings(_) => Island::Settings,
            What::Windows(_) => Island::Apps,
            _ => Island::Pill,
        };
        // The settings open out of their button, whatever asked for them.
        let from = from.filter(|_| !matches!(what, What::Settings(_)));
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            if !self.st.cfg.bar.floating_panels || crate::overlay::panel_owner(&what).is_none() {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let bar = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        if self.game && matches!(what, What::Start | What::Switcher) {
            if let Some(screen) = self.screen(monitor) {
                screen.vanish(false);
            }
        }
        // A page chosen from the list ends a search in the settings.
        if matches!(what, What::Settings(_)) && self.st.drafts.remove(&Field::Options).is_some_and(|t| !t.text.is_empty()) {
            self.dirty |= topic::VIEW | topic::EDIT;
        }
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        // A game can keep recentering the pointer until it loses foreground focus.
        let switcher = what == What::Switcher;
        if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
                if switcher && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
                }
            }
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.panel = Some(Panel { what, monitor, from });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        self.st.mixer = false;
        let watch = matches!(w, What::Quick(Quick::Sound) | What::Stage);
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.st.start_folder_adding = false;
                (self.st.letters, self.st.jump) = (false, None);
                self.st.popup_folder = None;
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.quick_in_start {
                    let _ = self.to.power.send(power::Pick::Refresh);
                    let _ = self.to.light.send(power::Cmd::Refresh);
                }
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
                if self.st.cfg.search.phone_link {
                    jobs::phone(&self.link);
                }
                self.shown.phone_ready = self.motion.reduced;
                if !self.motion.reduced {
                    self.after(Tick::PhoneReveal, 230);
                }
            }
            What::Clips => self.open_clips(),
            What::Stage => {
                self.st.looking_until = None;
                // With nothing on there is only one thing to do here.
                if self.st.track.is_none() && self.st.find.is_none() {
                    self.find_song();
                }
                self.lyrics_for_track();
                self.later(Tick::Lyrics, 0);
            }
            What::Home => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
                self.st.selected_event = None;
            }
            What::Quick(q) => {
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        // The calendar under it starts at today.
                        self.st.day = self.st.today();
                        self.st.now = util::local_now();
                        self.st.selected_event = None;
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.newer().is_none() && !self.st.update.busy() => {
                self.st.update.stage = Stage::Rest;
                self.st.update.release = Some(smooth_core::release::history(smooth_core::i18n::tag().starts_with("vi")));
            }
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(page) => {
                self.st.settings_page = *page;
                let c = &self.st.cfg;
                for (f, t) in [
                    (Field::Name, &c.general.name),
                    (Field::Font, &c.look.font),
                    (Field::Accent, &c.look.accent),
                    (Field::Words, &c.island.words),
                    (Field::Options, &String::new()),
                    (Field::Github, &c.feeds.github),
                    (Field::Spotify, &c.feeds.spotify),
                ] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.autostart = crate::install::autostart();
            }
            _ => {}
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.clear_tray_menu();
        self.close_menu();
        self.close_folder();
        self.shown.phone_ready = false;
        self.cancel(Tick::PhoneReveal);
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        if p.what == What::Reply {
            self.say_held();
        }
        if p.what == What::Switcher {
            self.clear_switch();
        }
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        if p.what == What::Stage {
            self.st.find = None;
            self.cancel(Tick::Songs);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(false));
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
        if self.game {
            if let Some(screen) = self.screen(p.monitor) {
                screen.vanish(true);
            }
        }
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_folder(&mut self) {
        if self.shown.folder.take().is_some() {
            self.st.popup_folder = None;
            if self.st.start_folder_renaming.take().is_some() && self.st.field == Some(Field::StartFolderRename) {
                self.set_field(self.panel().filter(|w| **w == What::Start).map(|_| Field::Search));
            }
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_folder(&mut self, what: What, monitor: isize, from: Rect) {
        self.close_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.st.popup_folder = match &what {
            What::Menu(Menu::FolderPop(idx)) => Some(*idx),
            _ => None,
        };
        self.shown.folder = Some(Panel { what, monitor, from });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.open_menu_from(what, monitor, rect(x, y, 0.0, 0.0));
    }
    pub fn open_menu_from(&mut self, what: What, monitor: isize, from: Rect) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        if let What::Menu(Menu::App(id)) = &what {
            // Kept for the same app: it comes again a moment later, and is mostly the same.
            self.st.jumps = self.st.jumps.take().filter(|j| j.0 == *id);
            if !self.run.hands_off {
                jobs::jumps(&self.link, id.clone());
            }
        }
        self.shown.menu = Some(Panel { what, monitor, from });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(Quick::Main)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            // Read before they were switched off.
            return;
        }
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::Badges(b) => {
                self.st.badges = b;
                self.dirty |= topic::APPS;
                return;
            }
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                self.st.notes.extend(self.st.drawn.values().map(|d| d.note.clone()));
                self.st.notes.sort_by_key(|n| std::cmp::Reverse(n.at));
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.banners();
        self.dirty |= topic::NOTES;
    }
    /// A program has drawn a notification itself. Its picture becomes one of ours.
    fn popup(&mut self, mut p: os::popups::Popup) {
        let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&p.exe)).map_or(p.exe.clone(), |a| a.id.clone());
        let now = util::now();
        if self.st.cfg.alerts.muted.contains(&id) {
            return;
        }
        // What stands in it goes onto our glass, without the frame and the button to close.
        let ink = self.st.palette(&What::Island(Island::Pill)).text;
        let telegram = p.picture.as_ref().and_then(|x| smooth_core::drawn::telegram(&x.bgra, x.w as usize, x.h as usize, [ink.b, ink.g, ink.r].map(|v| (v * 255.0).round() as u8)));
        let lifted = telegram.is_some();
        if let (Some(x), Some(was)) = (telegram, &p.picture) {
            let k = was.w as f32 / p.size.0;
            p.size = (x.w as f32 / k, x.h as f32 / k);
            p.picture = Some(os::image::Pixels { w: x.w as u32, h: x.h as u32, bgra: x.bgra });
        }
        if p.again {
            // Its face may have been late.
            let Some(d) = self.st.drawn.values_mut().rev().find(|d| d.hwnd == p.hwnd) else { return };
            (d.size, d.lifted) = (p.size, lifted);
            if let (Some(path), Some(x)) = (d.note.picture.clone(), p.picture) {
                self.st.icons.borrow_mut().insert(format!("{}{path}", crate::icons::BIG), Some(Bitmap::new(x.w, x.h, x.bgra.clone())));
                util::thread("drawn", move || drop(os::image::save_png(std::path::Path::new(&path), &x)));
                self.dirty |= topic::NOTES;
            }
            return;
        }
        if lifted && !self.st.cfg.alerts.hinted && !self.waiting(Tick::Words) {
            // Once, when there is something to see of it.
            self.after(Tick::Words, 9000);
        }
        // Said through Windows as well: that one has words.
        if self.st.notes.iter().any(|n| n.id < DRAWN_FROM && (n.at - now).abs() <= 3 && self.st.sender(n) == id) {
            return;
        }
        let n = self.st.drawn.last_key_value().map_or(DRAWN_FROM, |(k, _)| k.wrapping_add(1).max(DRAWN_FROM));
        let app = self.st.app_name(&id);
        let body = if p.message { tr("New message") } else { tr("New notification") };
        let path = p.picture.as_ref().map(|_| file(DRAWN).join(format!("{now}-{n}.png")).to_string_lossy().into_owned());
        let note = notify::Note { id: n, title: app.clone(), app, aumid: id, body: body.into(), at: now, face: None, picture: path.clone(), actions: vec![], link: None, reply: None };
        if let (Some(path), Some(p)) = (path, p.picture) {
            // Kept on the disk only until it is dismissed, as the pictures in memory are thrown out now and then.
            self.st.icons.borrow_mut().insert(format!("{}{path}", crate::icons::BIG), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
            util::thread("drawn", move || {
                let _ = std::fs::create_dir_all(file(DRAWN));
                let _ = os::image::save_png(std::path::Path::new(&path), &p);
            });
        }
        self.st.drawn.insert(n, crate::state::Drawing { note: note.clone(), hwnd: p.hwnd, size: p.size, lifted });
        while self.st.drawn.len() > 20 {
            let Some(oldest) = self.st.drawn.keys().next().copied() else { break };
            self.forget_drawn(oldest);
        }
        self.st.notes.insert(0, note.clone());
        self.dirty |= topic::NOTES;
        self.toast(note);
    }
    /// It has been seen to.
    pub fn forget_drawn(&mut self, id: u32) {
        if let Some(path) = self.st.drawn.remove(&id).and_then(|d| d.note.picture) {
            self.st.icons.borrow_mut().remove(&format!("{}{path}", crate::icons::BIG));
            let _ = std::fs::remove_file(path);
        }
        self.st.notes.retain(|n| n.id != id);
    }
    /// Do not disturb goes on and off when it is time.
    fn quiet_hours(&mut self) {
        let minute = (self.st.now.rem_euclid(86_400) / 60) as u16;
        let mut a = self.st.cfg.alerts.clone();
        if a.by_clock(minute) {
            self.set(|c| c.alerts = a);
        }
    }
    /// Know the names of all files, or forget them.
    fn names(&self) {
        let s = &self.st.cfg.search;
        if !self.run.hands_off {
            os::names::run(s.files && s.everywhere);
        }
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let mut text = format!("{}\n{}", n.title, n.body);
        // These all have the same words.
        if n.id >= DRAWN_FROM {
            text += &n.id.to_string();
        }
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                return;
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            // Behind an answer that is being written nobody would see it, so it waits.
            if self.panel() == Some(&What::Reply) && self.st.answer.as_ref().is_some_and(|a| a.note.id != n.id) {
                self.held = Some(n);
                return;
            }
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.dirty |= topic::NOTES;
        }
    }
    /// Say what came while an answer was being written.
    fn say_held(&mut self) {
        if self.panel() != Some(&What::Reply) {
            if let Some(n) = self.held.take() {
                self.said.0.clear();
                self.toast(n);
            }
        }
    }
    /// Pointed at, a message can be answered on the spot.
    pub fn offer_reply(&mut self, monitor: isize, from: Rect) {
        let Some(note) = self.st.toast.as_ref().map(|t| t.note.clone()) else { return };
        self.reply_to(note, None, monitor, from);
    }
    /// `back`: the list it was picked from.
    pub fn reply_to(&mut self, note: notify::Note, back: Option<What>, monitor: isize, from: Rect) {
        // What was begun for another message is not sent to this one.
        if self.st.answer.as_ref().is_none_or(|a| a.note.id != note.id) {
            self.st.drafts.insert(Field::Reply, TextBox::default());
            self.st.answer = Some(crate::state::Answer { note, stage: Default::default(), back: None });
        }
        if let Some(a) = &mut self.st.answer {
            a.back = back;
        }
        self.open_soft(What::Reply, monitor, from);
    }
    fn answered(&mut self, id: u32, went: Option<bool>) {
        let Some(a) = self.st.answer.as_mut().filter(|a| a.note.id == id) else { return };
        self.dirty |= topic::NOTES;
        if went != Some(true) {
            a.stage = if went.is_some() { crate::state::Sending::Failed } else { crate::state::Sending::Unsure };
            let who = a.note.title.clone();
            if self.panel() != Some(&What::Reply) {
                self.say(if went.is_some() { tr("Your answer did not go out") } else { tr("The program does not say whether it got your answer") }, &who);
            }
            return;
        }
        let (app, back) = (a.note.app.clone(), a.back.take());
        self.st.answer = None;
        self.st.drafts.remove(&Field::Reply);
        let waiting = self.held.as_ref().is_some_and(|n| n.id != id);
        self.dismiss(id);
        if self.panel() == Some(&What::Reply) {
            match back {
                // Whoever goes through the list has more to answer.
                Some(w) if !self.st.notes.is_empty() => self.open(w, None, None),
                _ => self.close(true),
            }
        }
        // A new message says more than that the last answer is on its way.
        if !waiting {
            // Whether it has arrived only the program knows.
            self.say(tr("Handed to the program"), &app);
            if let Some(t) = &mut self.st.toast {
                t.until = Instant::now() + Duration::from_millis(1800);
            }
        }
    }
    /// Look for a song on the stage, or stop looking.
    pub fn find_song(&mut self) {
        self.dirty |= topic::VIEW | topic::SEARCH;
        if self.st.find.take().is_some() {
            self.cancel(Tick::Songs);
            return self.set_field(None);
        }
        if !self.st.cfg.may(Net::Songs) {
            return self.say(tr("Finding music is switched off"), tr("Switch it on in Settings, Privacy"));
        }
        self.st.find = Some(Default::default());
        if self.st.spotify.name.is_some() && !self.run.hands_off {
            util::thread("spotify", os::spotify::ready);
        }
        self.st.drafts.insert(Field::Song, TextBox::default());
        self.set_field(Some(Field::Song));
    }
    pub fn play_song(&mut self, i: usize) {
        let Some(s) = self.st.find.as_ref().filter(|f| f.chosen != Some(i)).and_then(|f| f.songs.get(i).cloned()) else { return };
        let (spotify, own) = (self.st.spotify_plays(), self.st.spotify.name.is_some());
        if !spotify {
            let url = format!("https://music.youtube.com/search?q={}", smooth_core::search::encode(&smooth_core::songs::words(&s)));
            self.expect();
            self.close(false);
            util::thread("open", move || {
                util::open(&url);
            });
            return;
        }
        if let Some(f) = &mut self.st.find {
            (f.at, f.chosen, f.trouble) = (i, Some(i), None);
        }
        self.dirty |= topic::SEARCH;
        wins::let_forward();
        // What was chosen before this one is given up, and what comes of it is not listened to.
        self.turn = os::songs::choose();
        if !self.run.hands_off {
            jobs::play(&self.link, s, own, self.turn);
        }
    }
    fn played(&mut self, turn: u32, how: std::result::Result<(), Option<smooth_core::spotify::No>>) {
        if turn != self.turn {
            return;
        }
        let chosen = self.st.find.as_mut().and_then(|f| {
            let i = f.chosen.take()?;
            f.songs.get(i).cloned()
        });
        let Some(s) = chosen else { return };
        self.dirty |= topic::SEARCH;
        if self.panel() != Some(&What::Stage) {
            return;
        }
        if let Err(Some(e)) = how {
            // The song can be tried again from where it is.
            if e == smooth_core::spotify::No::SignIn {
                self.st.spotify = crate::state::Account { trouble: Some(e), ..Default::default() };
            }
            if let Some(f) = &mut self.st.find {
                f.trouble = Some(e);
            }
            return;
        }
        if how.is_ok() {
            // Back to the stage, and to the words of the new song.
            self.find_song();
            let h = self.shown.panel.as_ref().and_then(|p| self.screen(p.monitor)).map(|s| s.input);
            if let Some(h) = h.filter(|h| !self.run.hands_off && wins::foreground() != *h) {
                win::focus(h);
            }
        } else {
            // Spotify is in front and shows it.
            self.close(false);
            self.say(tr("Press play in Spotify"), &s.title);
        }
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note {
            id: 0,
            app: smooth_core::APP.into(),
            aumid: String::new(),
            title: title.into(),
            body: body.into(),
            at: util::now(),
            face: None,
            picture: None,
            actions: vec![],
            link: None,
            reply: None,
        };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Settings from a file take the place of the ones of now. Those are kept in the data folder, in case it was a mistake.
    fn bring_back(&mut self, b: smooth_core::backup::Backup) {
        let st = &self.st;
        let now = smooth_core::backup::Backup::new(&st.cfg, &st.todos, &st.own, &st.shifts).map(|b| b.text());
        let kept = now.is_some_and(|t| store::write_atomic(&file("before.obar"), t.as_bytes()).is_ok());
        if !kept {
            return self.say(tr("That did not work"), tr("The settings of now could not be kept, so nothing was changed"));
        }
        let cfg = b.config();
        (self.st.todos, self.st.own, self.st.shifts) = (b.todos, b.events, b.lyrics);
        let _ = store::save(&file("lyrics.json"), &self.st.shifts);
        (self.unsaved.todos, self.unsaved.own) = (true, true);
        self.after(Tick::Save, 0);
        self.set(|c| *c = cfg);
        self.dirty = topic::ALL;
        self.say(tr("Your settings are back"), tr("The ones before are in the data folder, as before.obar"));
    }
    /// Import Start folders and pinned apps from a JSON layout file.
    pub fn import_start_layout(&mut self, path: &str) -> bool {
        let path = path.trim().trim_matches('"');
        if path.is_empty() {
            return false;
        }
        let Ok(raw) = std::fs::read_to_string(path) else {
            self.say(tr("There is no such file"), path);
            return false;
        };
        let apps: Vec<(&str, &str, &str)> = self.st.apps.iter().map(|a| (a.id.as_str(), a.name.as_str(), a.target.as_str())).collect();
        if let Some(imported) = smooth_core::start_layout::import_json(&raw, &apps) {
            let fc = imported.folders.len();
            let pc = imported.pins.len();
            self.set(|c| {
                if !imported.folders.is_empty() {
                    c.bar.start_folders = imported.folders;
                }
                if !imported.pins.is_empty() {
                    c.bar.start_pins = Some(imported.pins);
                }
            });
            self.say(tr("Start layout imported"), &format!("{fc} · {pc}"));
            true
        } else {
            self.say(tr("That did not work"), path);
            false
        }
    }

    /// Notify in the pill 10 minutes before and at the start of upcoming calendar events.
    fn check_event_alerts(&mut self) {
        if !self.st.cfg.home.event_alerts || self.quiet() {
            return;
        }
        let now = self.st.now;
        self.alerted_events.retain(|(_, start, _)| *start >= now - 86_400);
        let candidates: Vec<(String, i64, String, String)> = self
            .st
            .events
            .iter()
            .filter(|e| !e.all_day)
            .map(|e| (e.title.clone(), e.start, e.place.clone(), e.link.clone()))
            .chain(self.st.own.iter().filter(|e| smooth_core::date::minutes(e.start) > 0).map(|e| (e.title.clone(), e.start, String::new(), String::new())))
            .collect();
        for (title, start, place, link) in candidates {
            let diff = start - now;
            let (is_start, label) = if (-120..=0).contains(&diff) {
                (true, tr("Starting now").to_string())
            } else if (1..=600).contains(&diff) {
                let m = ((diff + 59) / 60).max(1);
                (false, format!("{} {m} min", tr("Starts in")))
            } else {
                continue;
            };
            if self.alerted_events.insert((title.clone(), start, is_start)) {
                let body = if place.is_empty() { label } else { format!("{label} · {place}") };
                let has_link = !link.is_empty();
                let n = notify::Note {
                    id: 0,
                    app: tr("Calendar").into(),
                    aumid: String::new(),
                    title: title.clone(),
                    body: body.clone(),
                    at: util::now(),
                    face: None,
                    picture: None,
                    actions: vec![],
                    link: has_link.then_some(link),
                    reply: None,
                };
                self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds.max(8) as u64), to: if has_link { To::Sender } else { To::Home } });
                crate::uia::announce(self, &format!("{title} {body}"));
                self.dirty |= topic::NOTES | topic::PILL;
                break;
            }
        }
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    /// Is the menu of a tray icon open, or about to be? The bar does not leave from under it.
    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, picture: None, actions: vec![], link: None, reply: None });
                }
            }
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("Obar is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("Obar {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.dirty |= topic::UPDATE;
            if !self.st.cfg.general.online {
                self.st.update.stage = Stage::Failed(tr("Obar is set to stay offline").into());
                return;
            }
            self.st.update.stage = Stage::Looking;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Obar {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::i18n::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Home;
            t.note.link = Some(crate::ui::TIMER_NOTE.into());
        }
        self.st.drop_open = false;
        self.st.rang_until = Some(Instant::now() + crate::ui::RINGS);
        self.after(Tick::Ring, 0);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.general.online != now.general.online {
            smooth_platform::web::allow(now.general.online);
            if now.general.online {
                // What was left out meanwhile.
                for t in [Tick::Weather, Tick::Calendars, Tick::Github, Tick::Update] {
                    self.later(t, 0);
                }
                self.lyrics_for_track();
            }
        }
        if was.look.native_off != now.look.native_off || was.look.windows != now.look.windows || was.general.replace_taskbar != now.general.replace_taskbar {
            self.native_motion();
        }
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.general.private != now.general.private {
            // Every screen gets its turn, also after one that has failed.
            let mut done = true;
            for s in &self.screens {
                done &= win::secret(s.show, now.general.private);
            }
            if !done {
                // Better to say so than to let somebody believe in it.
                self.st.cfg.general.private = was.general.private;
                self.say(tr("That did not work"), tr("Windows does not hide windows from sharing on this computer"));
            }
        }
        if (was.bar.lyrics_at, was.feeds.browser_lyrics) != (now.bar.lyrics_at, now.feeds.browser_lyrics) {
            self.lyrics_for_track();
        }
        if was.feeds.read_pictures != now.feeds.read_pictures {
            if now.feeds.read_pictures {
                self.read_pictures();
            } else {
                self.st.stash.forget_seen();
                self.unsaved.stash = true;
            }
        }
        if (was.search.files, was.search.everywhere) != (now.search.files, now.search.everywhere) {
            self.names();
        }
        if !now.search.often && !(self.st.used.is_empty() && self.st.launched.is_empty()) {
            (self.st.used, self.st.launched) = Default::default();
            self.unsaved.opened = true;
        }
        let hours = |c: &Config| (c.alerts.quiet_hours, c.alerts.quiet_from, c.alerts.quiet_to);
        if hours(&was) != hours(&now) {
            self.quiet_hours();
        }
        if was.look.accent != now.look.accent {
            self.st.drafts.insert(Field::Accent, TextBox::new(&now.look.accent));
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.all_screens != now.bar.all_screens {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.home.notifications, c.bar.reserve_space, c.bar.hide)
        };
        if g(&was) != g(&now) || was.island.shy != now.island.shy {
            self.take_over();
            self.look_around();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            while let Some(k) = self.st.drawn.keys().next().copied() {
                self.forget_drawn(k);
            }
            self.st.notes_denied = false;
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if (was.bar.order != now.bar.order || was.bar.disk != now.bar.disk) && now.bar.order.contains(&Island::Disk) {
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if u.net_usage {
            ok &= store::save(&file("net.json"), &st.net_usage).is_ok();
        }
        if u.opened {
            ok &= store::save(&file("opened.json"), &st.used).is_ok();
            ok &= store::save(&file("launched.json"), &st.launched).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.peek(None);
        self.screen_time();
        self.save();
        audio::stop_listening();
        wins::hide_banners(false);
        keys::stop();
        tray::stop();
        // They are to look for the taskbar of Windows again.
        marks::ask(&self.st.wins.iter().map(|w| w.hwnd).collect::<Vec<_>>());
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Whether Smooth should step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening Smooth's bar and Start menu underneath it.
fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside_game(true, false, true, true, false));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, true, false, true));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, false, false, true));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }
}
