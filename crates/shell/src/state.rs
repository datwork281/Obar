//! Everything the interface can show, and everything it can ask for.
use crate::ui::Corner;
use smooth_compose::Bitmap;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{AppsOn, Config, Island};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::jump::{Badge, Progress};
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{NetUsage, OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How a featured calendar event in the Pill relates to right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillEventKind {
    Ongoing,
    NextToday,
    AllDayToday,
}

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    /// Separate floating Phone Link companion glass panel beside Start.
    Phone,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    /// The song as large as it gets: its cover, its colours and all of its words.
    Stage,
    /// A message, and a field to answer it.
    Reply,
    /// The files that wait beside the pill.
    Pile,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrange {
    Maximize,
    Restore,
    Minimize,
    OnTop(bool),
    NextScreen,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    #[allow(dead_code)]
    StartFolder(usize),
    /// What can be done with a program that is one tile in Start for several apps.
    StartSuite(String),
    /// Bubbly floating popup showing all apps in a Start folder.
    FolderPop(usize),
    /// The apps of such a program, in a popup.
    SuitePop(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    /// That of the bar, with what belongs to the clock or to sound and network first.
    Clock,
    Corner,
    /// What can be done with a window.
    Window(isize),
    Desktops,
    /// Behind Start: what Windows has under Win+X.
    System,
    Power,
    Keyboard,
    /// The languages to choose from.
    Language,
    Stash(u64),
    ClipCategory(String),
    RecycleBin,
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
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
    About,
}
impl Page {
    /// Those in the list on the left.
    pub const ALL: [Page; 12] = [Page::Look, Page::Bar, Page::Island, Page::Music, Page::Home, Page::Search, Page::Alerts, Page::Feeds, Page::Keys, Page::General, Page::Privacy, Page::About];
    /// What can be put back to how it came. There is nothing of that kind on the last page.
    pub fn part(self) -> Option<smooth_core::config::Part> {
        use smooth_core::config::Part;
        Some(match self {
            Page::General => Part::General,
            Page::Look => Part::Look,
            Page::Bar => Part::Bar,
            Page::Island => Part::Island,
            Page::Music => Part::Music,
            Page::Home => Part::Home,
            Page::Search => Part::Search,
            Page::Alerts => Part::Alerts,
            Page::Keys => Part::Keys,
            Page::Feeds => Part::Feeds,
            Page::Privacy => Part::Privacy,
            Page::About => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Calendar,
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    /// The answer to a message.
    Reply,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    /// Another city for the clock.
    City,
    Github,
    Calendar,
    Name,
    /// `#rrggbb` for the accent.
    Accent,
    /// The words on the pill.
    Words,
    /// The search in the settings.
    Options,
    Filter,
    /// The search in what was copied.
    Clips,
    /// Note on the selected clipboard item.
    ClipNote,
    /// Inline input for adding a new clipboard category.
    ClipCategory,
    /// Inline input for creating a new Start folder.
    #[allow(dead_code)]
    StartFolder,
    /// Inline input for renaming a Start folder inside `FolderPop`.
    StartFolderRename,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    Magnify,
    IconSize,
    WindowSpeed,
    Corner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    Hibernate,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    /// Something from the list of an app.
    Jump(String, os::jump::To),
    /// As administrator?
    Terminal(bool),
    /// Keep a file in the menu of an app, or not.
    Keep(String, String),
    TaskView,
    Desktop(usize),
    DesktopNew,
    DesktopClose,
    /// A button of an app under the picture of its window.
    Thumb(isize, u32),
    Arrange(isize, Arrange),
    /// The window that runs a command.
    RunBox,
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    #[allow(dead_code)]
    StartPin(String, bool),
    StartFolderRenameStart(usize),
    StartFolderMove(usize, i32),
    StartFolderDelete(usize),
    StartFolderAddApp(usize, String),
    StartFolderRemoveApp(usize, String),
    #[allow(dead_code)]
    ChooseStartLayout,
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    /// Its button on the bar: brings it to the front, or puts it away if it is there.
    Button(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    /// Let the words of this song come so many thousandths of a second earlier; `None`: as they are.
    LyricShift(Option<i32>),
    /// Take one file out of the pile, or all of them.
    PileDrop(Option<usize>),
    PileCopy,
    /// Write all settings into a file, or read them from one.
    Timer(i64),
    Focus,
    TimerPause,
    /// So many seconds more.
    TimerMore(u64),
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    /// Bring back what was just deleted, or the settings of a page.
    Undo,
    ResetPage(smooth_core::config::Part),
    StashCategory(u64, Option<String>),
    ClipCategoryFilter(Option<String>),
    ClipCategoryAddStart,
    ClipCategoryDelete(String),
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    /// Show the letters of Start to choose one from, or go to one.
    Letters,
    Letter(char),
    NoteOpen(u32),
    /// Open the field to answer a message.
    NoteReply(u32),
    NoteSelect(Option<u32>),
    /// Show all of this sender, or only the last.
    NoteSender(String),
    /// Away with what the pill shows, all that sender said.
    ToastDismiss,
    /// The list of notifications.
    Notes,
    /// Remind of it again in a few minutes.
    Snooze(u32),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    /// Switch every microphone off, or on again.
    MicOff(bool),
    OpenDrive(char),
    Eject(char),
    /// End the program that does not answer; asks first.
    EndStuck,
    /// What the system says on the pill has been seen.
    WordDone,
    Day(Date),
    Month(bool),
    EventSelect(Option<(i64, String)>),
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    /// Call the device with this address, or let it go.
    BluetoothLink(String, bool),
    NightLight(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    /// Another language for the keyboard.
    Keyboard(isize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    /// One more city for the clock.
    City(&'static str),
    Set(Change),
    Autostart(bool),
    TodoToggleDoneFilter,
    TodoSelect(Option<String>),
    /// Ask for a new version now.
    #[allow(dead_code)]
    LookForUpdate,
    Update,
    ColorPicker,
    EmptyRecycleBin,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

/// The parts of the list of results, in their order when nothing speaks for another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Apps,
    Files,
    Rest,
    Web,
}
#[derive(Clone)]
pub struct Hit {
    pub part: Part,
    /// Found by the index of Windows, which answers later than the rest.
    pub late: bool,
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    /// Let it run so much longer.
    pub fn add(&mut self, secs: u64) {
        let more = Duration::from_secs(secs);
        match &mut self.paused {
            Some(left) => *left += more,
            None => self.ends = self.ends.max(Instant::now()) + more,
        }
        // The ring is never more than full.
        self.total = self.total.max(self.left().as_secs_f32().ceil() as i64);
    }
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

#[test]
fn a_timer_can_be_given_more_time() {
    let mut t = Timer { total: 60, ends: Instant::now() + Duration::from_secs(50), paused: None, focus: false };
    t.add(60);
    assert!((109..=110).contains(&t.left().as_secs()) && t.total == 110);
    // At rest, and one that is just about to ring.
    let mut t = Timer { total: 300, ends: Instant::now(), paused: Some(Duration::from_secs(10)), focus: false };
    t.add(60);
    assert_eq!((t.left().as_secs(), t.total), (70, 300));
    let mut t = Timer { total: 60, ends: Instant::now() - Duration::from_millis(1), paused: None, focus: false };
    t.add(60);
    assert!(t.left() > Duration::from_secs(59));
}

/// A notification that is only there as a picture.
#[derive(Clone)]
pub struct Drawing {
    pub note: os::notify::Note,
    pub hwnd: isize,
    /// In device-independent pixels.
    pub size: (f32, f32),
    /// Face and words without the frame they were in.
    pub lifted: bool,
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
    pub since: Instant,
    /// All that this sender has said meanwhile; the one shown is the last.
    pub ids: Vec<u32>,
    pub who: String,
}
impl Toast {
    pub fn new(note: os::notify::Note, secs: u64, to: To) -> Toast {
        let since = Instant::now();
        Toast { ids: vec![note.id], who: String::new(), until: since + Duration::from_secs(secs), since, note, to }
    }
}
/// An appointment to be reminded of.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub title: String,
    pub start: i64,
    pub place: String,
    pub link: String,
    /// Written here by the user, so it is said whatever else is quiet.
    pub own: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    Alerts,
    Update,
    Home,
    /// The list of notifications.
    Notes,
}

/// A message that is being answered.
#[derive(Clone, Debug)]
pub struct Answer {
    pub note: os::notify::Note,
    pub stage: Sending,
    /// The list it was picked from, to go back to for the next one.
    pub back: Option<What>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Sending {
    #[default]
    Rest,
    Going,
    Failed,
    /// Handed over, and nothing has come back.
    Unsure,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// Something the system says on the pill, with a button to do something about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub said: Said,
    pub until: Instant,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// The app that has begun to listen; nobody when the user has switched the microphone.
    Mic(Option<String>),
    Camera(String),
    Drive(os::drives::Drive, DriveStage),
    /// `sure`: the user wants to end it and is asked once more.
    Stuck {
        win: isize,
        pid: u32,
        app: String,
        sure: bool,
    },
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DriveStage {
    Here,
    Going,
    Safe,
    /// It is still there, and why.
    Kept(os::drives::Gone),
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    Volume,
    Brightness,
    Toast,
    Shot,
    Code,
    /// The system has something to say.
    Word,
    Timer,
    Media,
    /// How far an app has come with what it is doing.
    Job,
    Next,
    Idle,
}

/// Taken away a moment ago. For as long as this is here, nothing of it is gone for good.
#[derive(Default)]
pub struct Undo {
    pub todos: smooth_core::undo::Bin<Todo>,
    pub stash: Vec<smooth_core::stash::StashItem>,
    pub notes: Vec<os::notify::Note>,
    pub drawn: Vec<(u32, Drawing)>,
    pub reminders: Vec<(os::notify::Note, Plan)>,
    /// The settings before a page of them was put back.
    pub cfg: Option<Box<Config>>,
}
impl Undo {
    /// How many things were deleted.
    pub fn count(&self) -> usize {
        self.todos.len() + self.stash.len() + self.notes.len()
    }
}

/// One event on a day's agenda (from `.ics`, or a quick-added own event).
#[derive(Clone, Debug)]
pub struct AgendaItem {
    pub start: i64,
    pub end: i64,
    pub title: String,
    pub place: String,
    pub color: Option<Color>,
    pub description: String,
    pub link: String,
    pub all_day: bool,
    pub own: Option<usize>,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,
    pub downloads_dir: Option<String>,

    pub apps: Vec<os::apps::App>,
    /// The apps as Start lists them, kept until they change.
    pub listing: RefCell<Option<(u64, Rc<crate::views::start::Listing>)>>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    /// How far the work in a window has come.
    pub progress: HashMap<isize, Progress>,
    /// The small picture a window has put on its icon.
    pub overlays: HashMap<isize, Rc<Bitmap>>,
    /// The buttons an app has put under the picture of a window.
    pub buttons: HashMap<isize, Vec<PictureButton>>,
    /// The virtual desktops.
    pub desktops: smooth_core::desktops::Desktops,
    /// The numbers of store apps, by app.
    pub badges: HashMap<String, Badge>,
    /// What the app has in its menu, once it is known.
    pub jumps: Option<(String, Vec<os::jump::Jump>)>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    /// Its colours, blurred, to stand behind the words.
    pub aura: Option<Rc<Bitmap>>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    /// Whether the night light is on; `None` if Windows does not say.
    pub night: Option<bool>,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,
    pub mic: os::audio::Mic,
    /// Nothing before the first look.
    pub drives: Option<Vec<os::drives::Drive>>,
    pub word: Option<Word>,
    pub keyboards: Vec<os::layouts::Layout>,
    /// The one of the window in front.
    pub keyboard: isize,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    /// Currently expanded notification id in the Notifications panel.
    pub selected_note: Option<u32>,
    /// The sender whose notifications are all shown in the list.
    pub open_sender: Option<String>,
    /// Reminders that were said; they stand in the list until they are seen to.
    pub reminders: Vec<(os::notify::Note, Plan)>,
    pub toast: Option<Toast>,
    pub answer: Option<Answer>,
    /// Notifications that programs have drawn themselves, by the number of the note made of each.
    pub drawn: std::collections::BTreeMap<u32, Drawing>,
    /// All windows, the oldest first.
    pub opened: Vec<isize>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub brightness_until: Option<Instant>,
    pub brightness_level: Option<f32>,
    pub layout_until: Option<Instant>,
    /// What Win+Space has come to while Win is still down.
    pub layout_choice: Option<isize>,
    pub tray: Vec<os::tray::Icon>,
    /// Quick settings was opened with Win+B.
    pub background_asked: bool,

    pub weather: Option<Weather>,
    /// When it was asked for, in local time.
    pub weather_at: Option<i64>,
    /// The calendars that could not be fetched.
    pub broken: Vec<String>,
    pub towns: Vec<Town>,
    /// The other cities of the clock, by name, and how many seconds they are ahead.
    pub cities: Vec<(&'static str, i64)>,
    pub events: Vec<Event>,
    pub todo_show_done: bool,
    /// Currently expanded task key (`"l:<idx>"`) in the To-do tab.
    pub selected_todo: Option<String>,
    pub selected_event: Option<(i64, String)>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub net_usage: NetUsage,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    /// The whole month in the calendar, or one week; `None` for what suits the way the day is shown.
    pub month: Option<bool>,
    /// The pointer rests on the pill, which opens if there is a timer on it.
    pub island_open: bool,
    /// A song that has just started is shown until then.
    pub song_until: Option<Instant>,
    /// The pill comes out to show that a download or a copy is going on.
    pub job_until: Option<Instant>,
    pub undo: Option<Undo>,
    /// What the welcome has seen the user do: call the bar, and push the pill away.
    pub tried: (bool, bool),
    /// The song shown that way last.
    pub announced: String,
    /// The pointer is on the settings button.
    pub settings_hover: bool,
    /// Where the settings were left.
    pub settings_page: Page,
    /// The song asked about last, and its timed lines.
    pub lyrics: Option<(String, Vec<smooth_core::lyrics::Line>)>,
    /// The drop of the timer is pointed at, and shows its buttons.
    pub drop_open: bool,
    /// A timer has run out, and the word about it glows until then.
    pub rang_until: Option<Instant>,
    /// Files kept beside the pill, to be dragged on from there.
    pub pile: Vec<String>,
    /// It was added to a moment ago, and shows itself until then.
    pub pile_until: Option<Instant>,
    /// Something is being dragged over the pill.
    pub hauling: bool,
    /// They are on their way.
    pub lyrics_asked: bool,
    /// How long the song was said to be when they were asked for. Browsers name the next one before they know.
    pub lyrics_length: f64,
    pub shifts: smooth_core::lyrics::Shifts,
    pub used: smooth_core::opened::Opened,
    /// The apps that were started from here.
    pub launched: smooth_core::opened::Opened,
    /// The words on the stage stay where somebody has scrolled them until then.
    pub looking_until: Option<Instant>,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    pub clip_cat: Option<String>,
    pub clip_cat_adding: bool,
    pub start_folder_adding: bool,
    /// The letters are shown in place of the list of apps.
    pub letters: bool,
    /// The letter the list has got to. It is lit among the letters at the side.
    pub letter: Option<char>,
    /// How far down the list the chosen letter is.
    pub jump: Option<f32>,
    /// Folder index currently being renamed inline inside `FolderPop`.
    pub start_folder_renaming: Option<usize>,
    /// Folder index currently shown in a `FolderPop` bubble (for context-menu "Remove from folder").
    pub popup_folder: Option<usize>,
    /// Key of the app or folder (`"folder:idx"`) currently being dragged live in Start / FolderPop.
    pub dragging_start: Option<String>,
    /// Folder tile currently highlighted as a drop target while dragging an app.
    pub drag_over_folder: Option<usize>,
    /// Pinned app currently being held over for hover-to-create-folder (before the delay fires).
    pub drag_merge_pending: Option<String>,
    /// Pinned app showing the live Windows 11 folder-creation preview ring around it.
    pub drag_merge_app: Option<String>,
    /// Pending side-edge reorder target `(target_app_id, insert_after)` while dragging a Start app.
    pub drag_reorder_pending: Option<(String, bool)>,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub autostart: bool,
    pub phone: PhoneState,
}

/// One recent call, message or photo from the linked phone.
#[derive(Clone)]
pub struct PhoneRecent {
    pub kind: smooth_core::phone::RecentKind,
    pub title: String,
    pub sub: String,
    pub tip: String,
    pub url: String,
    pub round: bool,
    pub thumb: Option<Rc<Bitmap>>,
}

/// The Phone Link companion beside Start, as last read when Start opened.
#[derive(Clone)]
pub struct PhoneState {
    pub device_name: String,
    pub connected: bool,
    pub battery: Option<u8>,
    pub bluetooth: bool,
    pub screen_url: Option<String>,
    pub screen_thumb: Option<Rc<Bitmap>>,
    pub calls_url: String,
    pub messages_url: String,
    pub photos_url: String,
    pub files_url: String,
    pub open_url: String,
    pub settings_url: String,
    pub recent: Vec<PhoneRecent>,
}

impl Default for PhoneState {
    fn default() -> Self {
        Self::from_phone(os::phone::Phone::default())
    }
}

impl PhoneState {
    pub fn from_phone(phone: os::phone::Phone) -> Self {
        let bitmap = |pixels: Option<Pixels>| pixels.map(|p| Bitmap::new(p.w, p.h, p.bgra));
        let mut thumbs = phone.recent_thumbs.into_iter();
        Self {
            device_name: phone.link.device_name,
            connected: phone.link.connected,
            battery: phone.link.battery,
            bluetooth: phone.link.bluetooth,
            screen_url: phone.link.screen_url,
            screen_thumb: bitmap(phone.screen_thumb),
            calls_url: phone.link.calls_url,
            messages_url: phone.link.messages_url,
            photos_url: phone.link.photos_url,
            files_url: phone.link.files_url,
            open_url: phone.link.open_url,
            settings_url: phone.link.settings_url,
            recent: phone
                .link
                .recent
                .into_iter()
                .map(|item| PhoneRecent { kind: item.kind, title: item.title, sub: item.sub, tip: item.tip, url: item.url, round: item.round, thumb: bitmap(thumbs.next().flatten()) })
                .collect(),
        }
    }
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            downloads_dir: None,
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            progress: Default::default(),
            overlays: Default::default(),
            buttons: Default::default(),
            desktops: Default::default(),
            badges: Default::default(),
            jumps: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            aura: None,
            levels: Default::default(),
            sound: Default::default(),
            night: None,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            mic: Default::default(),
            drives: None,
            word: None,
            keyboards: vec![],
            keyboard: 0,
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            selected_note: None,
            open_sender: None,
            reminders: vec![],
            toast: None,
            answer: None,
            drawn: Default::default(),
            opened: vec![],
            code: None,
            shot: None,
            volume_until: None,
            brightness_until: None,
            brightness_level: None,
            layout_until: None,
            layout_choice: None,
            tray: vec![],
            weather: None,
            weather_at: None,
            broken: vec![],
            towns: vec![],
            cities: vec![],
            listing: Default::default(),
            events: vec![],
            todo_show_done: false,
            selected_todo: None,
            selected_event: None,
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            net_usage: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Calendar,
            day: Date::of(now),
            month: None,
            background_asked: false,
            island_open: false,
            song_until: None,
            job_until: None,
            undo: None,
            tried: (false, false),
            announced: String::new(),
            settings_hover: false,
            settings_page: Page::General,
            lyrics: None,
            drop_open: false,
            rang_until: None,
            pile: vec![],
            pile_until: None,
            hauling: false,
            lyrics_asked: false,
            lyrics_length: 0.0,
            shifts: Default::default(),
            used: Default::default(),
            launched: Default::default(),
            looking_until: None,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            clip_cat: None,
            clip_cat_adding: false,
            start_folder_adding: false,
            start_folder_renaming: None,
            popup_folder: None,
            letters: false,
            letter: None,
            jump: None,
            dragging_start: None,
            drag_over_folder: None,
            drag_merge_pending: None,
            drag_merge_app: None,
            drag_reorder_pending: None,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            autostart: false,
            phone: PhoneState::default(),
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn open_start_folder(&self) -> Option<usize> {
        self.popup_folder
    }
    /// True when the user enabled desktop expansion and all normal windows are minimized.
    /// Icons grow under the pointer. Not next to titles, which would not grow with them.
    pub fn magnifies(&self) -> bool {
        self.cfg.bar.magnify && !self.cfg.bar.titles
    }
    /// The windows of an app in the order they were opened, for buttons that stay where they are.
    pub fn standing(&self, t: &Task) -> Vec<isize> {
        let mut v = t.windows.clone();
        v.sort_by_key(|h| self.opened.iter().position(|o| o == h).unwrap_or(usize::MAX));
        v
    }
    pub fn on_desktop(&self) -> bool {
        self.cfg.bar.desktop_expand && !self.wins.iter().any(|w| !w.minimized)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    /// On the bar, where it may tell the seconds.
    pub fn clock_now(&self) -> String {
        if self.cfg.general.seconds {
            smooth_core::date::clock_seconds(self.now, self.h24())
        } else {
            self.clock(smooth_core::date::minutes(self.now))
        }
    }
    /// The time in another city, and how far ahead it is: `+2 h`, `−13 h, yesterday`.
    pub fn city_time(&self, ahead: i64) -> (String, String) {
        use smooth_core::clocks;
        let mut apart = clocks::ahead(ahead);
        if !apart.is_empty() {
            apart = smooth_core::i18n::tr("{} h").replace("{}", &apart);
        }
        match clocks::day_apart(self.now, ahead) {
            1 => apart = format!("{apart}, {}", smooth_core::i18n::tr("Tomorrow").to_lowercase()),
            -1 => apart = format!("{apart}, {}", smooth_core::i18n::tr("Yesterday").to_lowercase()),
            _ => {}
        }
        (self.clock(smooth_core::date::minutes(self.now + ahead)), apart)
    }
    /// Look again where the clocks stand in the other cities. They change with the seasons, and not on the same day.
    pub fn count_cities(&mut self) {
        let now = os::util::now();
        let here = os::util::to_local(now);
        let ahead = |c: &'static smooth_core::clocks::City| c.zones.iter().find_map(|z| os::util::zone_time(z, now)).map(|t| (c.name, t - here));
        self.cities = self.cfg.general.cities.iter().filter_map(|c| ahead(smooth_core::clocks::city(c)?)).collect();
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    /// Those with the same are from the same person, group or program.
    pub fn who(&self, n: &os::notify::Note) -> String {
        if n.id >= crate::app::REMIND_FROM && n.id < crate::app::DRAWN_FROM {
            return format!("reminder {}", n.id);
        }
        format!("{}\n{}", if n.aumid.is_empty() { &n.app } else { &n.aumid }, n.title)
    }
    pub fn note_rows(&self) -> Vec<smooth_core::alerts::Row> {
        let who: Vec<String> = self.notes.iter().map(|n| self.who(n)).collect();
        smooth_core::alerts::rows(&who, self.open_sender.as_deref())
    }
    /// The app behind an icon whose program cannot be told about clicks, and whether there is no doubt about it.
    pub fn tray_app(&self, t: &os::tray::Icon) -> Option<(&os::apps::App, bool)> {
        use smooth_core::background::{app_for, Installed};
        let all: Vec<Installed> = self.apps.iter().map(|a| Installed { id: &a.id, name: &a.name, target: &a.target, place: &a.place }).collect();
        app_for(&t.program, &t.tip, &all).map(|(i, sure)| (&self.apps[i], sure))
    }
    /// The pin of an icon, by the name it has in the settings.
    pub fn tray_pin(&self, key: &str) -> Option<&str> {
        let keys: Vec<&str> = self.tray.iter().filter(|t| t.available()).map(|t| t.pin_key.as_str()).collect();
        smooth_core::background::pin_for(&self.cfg.bar.tray_pins, key, &keys)
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    /// The name of a program known by its path, as its windows have it.
    pub fn program(&self, exe: &str) -> String {
        let own = self.wins.iter().find(|w| w.exe.eq_ignore_ascii_case(exe)).and_then(|w| self.owner.get(&w.hwnd));
        self.app_name(own.map_or(exe, |o| o))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// The drawing the toast shows, and how large.
    pub fn toast_drawing(&self) -> Option<(&Drawing, f32, f32)> {
        let d = self.drawn.get(&self.toast.as_ref()?.note.id).filter(|d| d.note.picture.is_some())?;
        let k = (100.0 / d.size.1).min(400.0 / d.size.0).min(1.0);
        Some((d, (d.size.0 * k).floor(), (d.size.1 * k).floor()))
    }
    /// Whether an active toast should expand the dedicated Notifications island instead of the Pill.
    pub fn toast_in_notifs(&self) -> bool {
        self.cfg.bar.order.contains(&Island::Notifications) && self.toast.as_ref().is_some_and(|t| t.until > Instant::now())
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// The line being sung and how much of it has passed, if the pill is to show it.
    pub fn sung(&self) -> Option<(usize, &str, f32)> {
        let t = self.track.as_ref().filter(|t| t.playing && self.cfg.bar.lyrics_at == smooth_core::config::LyricsAt::Island)?;
        let lines = self.words()?;
        let (i, passed) = smooth_core::lyrics::at(lines, self.song_time(t))?;
        Some((i, Some(lines[i].text.as_str()).filter(|s| !s.is_empty()).unwrap_or("\u{266a}"), passed))
    }
    /// The timed words of the song that is on, if there are any.
    pub fn words(&self) -> Option<&[smooth_core::lyrics::Line]> {
        let t = self.track.as_ref()?;
        self.lyrics.as_ref().filter(|l| l.0 == song(t) && !l.1.is_empty()).map(|l| l.1.as_slice())
    }
    /// Where the song is for its words, which may have been moved.
    pub fn song_time(&self, t: &os::media::Track) -> f64 {
        t.now() + self.shifts.get(&song(t)) as f64 / 1000.0
    }
    pub fn looking_around(&self) -> bool {
        self.looking_until.is_some_and(|t| t > Instant::now())
    }
    /// What a click on the song opens.
    pub fn song_panel(&self) -> What {
        What::Stage
    }
    /// The song whose words are to be shown, if what plays is one and they are wanted.
    pub fn wanted(&self) -> Option<smooth_core::lyrics::Song> {
        let t = self.track.as_ref().filter(|_| self.cfg.bar.lyrics_at != smooth_core::config::LyricsAt::Off)?;
        smooth_core::lyrics::wanted(&t.app, &t.title, &t.artist, t.duration, self.cfg.feeds.browser_lyrics)
    }
    pub fn wordless(&self) -> bool {
        self.wanted().is_none()
    }
    /// The program that plays the song, as the volume list has it.
    pub fn player(&self) -> Option<&os::audio::Session> {
        let t = self.track.as_ref()?;
        let heard: Vec<(&str, bool)> = self.sound.sessions.iter().map(|s| (s.exe.as_str(), s.playing)).collect();
        let exe = smooth_core::player::program(&t.app, t.playing, self.wins.iter().map(|w| (w.aumid.as_str(), w.exe.as_str())), &heard)?;
        self.sound.sessions.iter().find(|s| s.exe == exe)
    }
    /// The colours of a view. A black pill is black in both themes, and so is what grows out of it.
    pub fn palette(&self, w: &What) -> Palette {
        if *w == What::Stage {
            // White on the colours of the cover, whatever the theme is.
            let mut p = Palette::new(true, Color::WHITE, 0.95);
            p.tint = (smooth_core::color::rgb(0x17171b), smooth_core::color::rgb(0x101013));
            (p.text, p.dim, p.faint) = (Color::WHITE, Color::WHITE.alpha(0.72), Color::WHITE.alpha(0.5));
            (p.track, p.glow, p.rim) = (Color::WHITE.alpha(0.16), Color::WHITE.alpha(0.1), Color::WHITE.alpha(0.14));
            return p;
        }
        let of_pill = matches!(w, What::Island(i) if i.of_pill()) || crate::overlay::grows_from(self, w) == Some(Island::Pill);
        if !self.cfg.look.island_black || !of_pill {
            // The bar is as clear as the user likes it. A panel is there to be read.
            return if matches!(w, What::Island(_)) { self.pal } else { self.pal.legible() };
        }
        let mut p = Palette::new(true, self.pal.accent, 0.95);
        p.tint = (Color::BLACK.alpha(0.97), Color::BLACK.alpha(0.97));
        (p.solid, p.rim) = (Color::BLACK, Color::WHITE.alpha(0.09));
        p
    }
    /// Is a song being announced?
    pub fn song_news(&self) -> bool {
        self.song_until.is_some_and(|t| t > Instant::now())
    }
    /// A timer and a song at once: the song stays on the pill, and the timer has a drop of its own.
    pub fn split(&self) -> bool {
        self.cfg.island.split && self.timer.is_some() && self.track.as_ref().is_some_and(|t| t.playing)
    }
    /// The window with the progress worth showing by itself, how far it is, and whether it goes on.
    pub fn job(&self) -> Option<(isize, f32, bool)> {
        if !self.cfg.island.progress {
            return None;
        }
        let known = self.progress.iter().filter(|(h, _)| self.owner.contains_key(h)).map(|(h, p)| (*h, *p));
        smooth_core::jump::leading(known).map(|(h, p)| (h, p.part(), matches!(p, Progress::Run(_))))
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now && !self.cfg.bar.order.contains(&Island::Notifications));
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        let vol = self.volume_until.filter(|t| *t > now);
        let br = self.brightness_until.filter(|t| *t > now);
        if br.is_some() && br >= vol {
            Pill::Brightness
        } else if vol.is_some() {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.word.as_ref().is_some_and(|w| w.until > now) {
            Pill::Word
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.track.is_some() && self.song_news() {
            Pill::Media
        } else if self.timer.is_some() && !self.split() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if self.job().is_some() {
            Pill::Job
        } else if self.track.as_ref().is_some_and(|t| t.app.to_lowercase().contains("spotify")) {
            Pill::Media
        } else if self.cfg.island.event && self.pill_event().is_some() {
            Pill::Next
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    pub fn desktop_name(&self, i: usize) -> String {
        self.desktops.names.get(i).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| smooth_core::i18n::tr("Desktop {}").replace("{}", &(i + 1).to_string()))
    }
    /// What an app shows in the corner of its icon.
    pub fn badge(&self, t: &Task) -> Option<Corner> {
        if !self.cfg.bar.badges {
            return None;
        }
        let picture = t.windows.iter().find_map(|w| self.overlays.get(w)).map(|b| Corner::Picture(b.clone()));
        picture.or_else(|| {
            self.badges.iter().find(|(app, _)| app.eq_ignore_ascii_case(&t.id)).map(|(_, b)| match b {
                Badge::Count(n) => Corner::Count(smooth_core::jump::short(*n)),
                Badge::Dot => Corner::Dot,
            })
        })
    }
    pub fn progress(&self, t: &Task) -> Progress {
        if !self.cfg.bar.badges {
            return Progress::None;
        }
        t.windows.iter().find_map(|w| self.progress.get(w)).copied().unwrap_or_default()
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w))
    }
    /// Event to feature in the Pill when idle, by strict user priority:
    /// 1. Ongoing timed event right now
    /// 2. Next upcoming timed event today
    /// 3. Today's all-day event
    /// 4. None (falls back to greeting)
    pub fn pill_event(&self) -> Option<(AgendaItem, PillEventKind)> {
        let list = self.agenda(self.today());
        if let Some(e) = list.iter().find(|e| !e.all_day && e.start <= self.now && e.end.max(e.start + 60) > self.now) {
            return Some((e.clone(), PillEventKind::Ongoing));
        }
        if let Some(e) = list.iter().find(|e| !e.all_day && e.start > self.now) {
            return Some((e.clone(), PillEventKind::NextToday));
        }
        list.into_iter().find(|e| e.all_day).map(|e| (e, PillEventKind::AllDayToday))
    }
    /// Events of one day, own ones included, in chronological order.
    pub fn agenda(&self, day: Date) -> Vec<AgendaItem> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<AgendaItem> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| AgendaItem {
                start: if e.all_day { a } else { e.start },
                end: if e.all_day { b } else { e.end },
                title: e.title.clone(),
                place: e.place.clone(),
                color: e.color,
                description: e.description.clone(),
                link: e.link.clone(),
                all_day: e.all_day || e.end - e.start >= 86400,
                own: None,
            })
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| AgendaItem {
            start: e.start,
            end: e.start,
            title: e.title.clone(),
            place: String::new(),
            color: None,
            description: String::new(),
            link: String::new(),
            all_day: smooth_core::date::minutes(e.start) == 0,
            own: Some(i),
        }));
        v.sort_by(|a, b| a.start.cmp(&b.start).then(a.title.cmp(&b.title)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

/// A button under the picture of a window, with its own picture.
pub type PictureButton = (os::marks::Button, Option<Rc<Bitmap>>);

/// Stands for the whole pile where a thing to drag is told by its number; counting down from here, for one file of it.
pub const PILE: u64 = u64::MAX;
/// More than anyone wants to drag at once.
pub const PILE_MOST: usize = 100;

/// What tells one song from another.
pub fn song(t: &smooth_platform::media::Track) -> String {
    format!("{}\n{}", t.title, t.artist)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), start: d.at(0), end: d.add(2).at(0), all_day: true, ..Default::default() }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].start, v[0].end), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn pill_event_priority_works() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 26);
        st.now = d.at(13 * 60); // 13:00
        let all_day = Event { title: "National Day".into(), start: d.at(0), end: d.add(1).at(0), all_day: true, ..Default::default() };
        let later = Event { title: "Web Class".into(), start: d.at(18 * 60), end: d.at(19 * 60 + 30), ..Default::default() };
        let ongoing = Event { title: "Standup".into(), start: d.at(12 * 60 + 45), end: d.at(13 * 60 + 15), ..Default::default() };

        // 1. All-day only -> AllDayToday
        st.events = vec![all_day.clone()];
        let (e, k) = st.pill_event().unwrap();
        assert_eq!((e.title.as_str(), k), ("National Day", PillEventKind::AllDayToday));

        // 2. Upcoming later today beats all-day
        st.events = vec![all_day.clone(), later.clone()];
        let (e, k) = st.pill_event().unwrap();
        assert_eq!((e.title.as_str(), k), ("Web Class", PillEventKind::NextToday));

        // 3. Ongoing right now beats upcoming and all-day
        st.events = vec![all_day, later, ongoing];
        let (e, k) = st.pill_event().unwrap();
        assert_eq!((e.title.as_str(), k), ("Standup", PillEventKind::Ongoing));

        // 4. Nothing today -> None (falls back to greeting)
        st.events.clear();
        assert!(st.pill_event().is_none());
    }
}
