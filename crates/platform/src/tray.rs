//! Notification-area icons. Programs send them to whatever window is called `Shell_TrayWnd`;
//! this one stands in front of Explorer's, keeps a copy, and passes every message on.
use crate::image::{self, Pixels};
use crate::util::{hwnd, id, text};
use crate::Post;
use smooth_core::background::{hex, unhex, Kept};
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[path = "tray_find.rs"]
mod find;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Icon {
    pub hwnd: isize,
    pub uid: u32,
    guid: u128,
    /// Window handles, list positions and tooltips can all change during a session.
    pub pin_key: String,
    pub tip: String,
    pub image: Option<std::sync::Arc<Pixels>>,
    pub hidden: bool,
    callback: u32,
    version: u32,
    /// The program it belongs to, and what that calls itself. Empty if Windows does not say.
    pub program: String,
    pub name: String,
    /// The process of an icon we only know from Explorer; 0 for one the program told us about.
    found: u32,
    /// Its program has put another one in its place and forgotten to take this one away.
    stale: bool,
}

impl Icon {
    /// Can the program be told about a click?
    pub fn answers(&self) -> bool {
        self.callback != 0
    }
    fn of(&mut self, path: &str, by_guid: bool) {
        self.pin_key = if by_guid { format!("guid:{:032x}", self.guid) } else { format!("app:{}:{}", crate::util::file_stem(path).to_lowercase(), self.uid) };
        (self.program, self.name) = (path.to_owned(), crate::wins::describe(path));
    }
    fn alive(&self) -> bool {
        // The window of one found by its GUID is only the likeliest.
        crate::wins::exists(self.hwnd) || self.found != 0 && self.guid != 0 && crate::util::process_path(self.found).is_some_and(|p| p == self.program)
    }
    /// What has to be known again after a restart, without what changes all the time.
    fn mark(&self) -> Mark {
        (self.hwnd, self.uid, self.guid, self.callback, self.version, self.hidden, self.image.is_some())
    }
    fn keep(&self) -> Kept {
        let process = window_pid(self.hwnd);
        Kept {
            window: self.hwnd as i64,
            uid: self.uid,
            guid: if self.guid != 0 { format!("{:032x}", self.guid) } else { String::new() },
            callback: self.callback,
            version: self.version,
            hidden: self.hidden,
            key: self.pin_key.clone(),
            name: self.name.clone(),
            tip: self.tip.clone(),
            process,
            born: born(process),
            picture: self.image.as_ref().and_then(|p| image::png(p).ok()).map(|b| hex(&b)).unwrap_or_default(),
        }
    }
    fn back(k: &Kept) -> Option<Icon> {
        let window = k.window as isize;
        let process = window_pid(window);
        if !k.lives((process != 0).then(|| (process, born(process)))) {
            return None;
        }
        Some(Icon {
            hwnd: window,
            uid: k.uid,
            guid: u128::from_str_radix(&k.guid, 16).unwrap_or(0),
            pin_key: k.key.clone(),
            tip: k.tip.clone(),
            image: unhex(&k.picture).filter(|b| !b.is_empty()).and_then(|b| image::decode(&b, 0).ok()).map(Into::into),
            hidden: k.hidden,
            callback: k.callback,
            version: k.version,
            program: crate::util::process_path(process).unwrap_or_default(),
            name: k.name.clone(),
            found: 0,
            stale: false,
        })
    }
    pub fn available(&self) -> bool {
        !self.hidden && !self.stale && !self.of_windows() && self.image.is_some()
    }

    /// Volume, network, battery and notifications, which Windows itself puts there.
    pub fn of_windows(&self) -> bool {
        (0x7820_AE73..=0x7820_AE76).contains(&(self.guid as u32))
    }

    fn matches(&self, guid: u128, hwnd: isize, uid: u32) -> bool {
        if guid != 0 {
            self.guid == guid
        } else {
            self.hwnd == hwnd && self.uid == uid
        }
    }
}

fn class_key(window: isize, uid: u32) -> String {
    format!("class:{}:{uid}", crate::wins::class(hwnd(window)))
}
/// 0 for programs of the system, which do not let us ask. The number and the window have to do for them.
fn born(process: u32) -> u64 {
    crate::util::process_born(process).unwrap_or(0)
}

type Mark = (isize, u32, u128, u32, u32, bool, bool);

fn new_icon(r: &Request, by_guid: bool) -> Icon {
    let mut i = Icon { hwnd: r.hwnd, uid: r.uid, guid: if by_guid { r.guid } else { 0 }, ..Default::default() };
    if let Some(path) = crate::util::process_path(window_pid(r.hwnd)) {
        i.of(&path, by_guid);
    } else if by_guid {
        i.pin_key = format!("guid:{:032x}", r.guid);
    } else {
        // A higher-integrity process may not allow a query for its executable.
        i.pin_key = class_key(r.hwnd, r.uid);
    }
    i
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Icons(Vec<Icon>),
    /// An old-style balloon: icon owner, title, text.
    Balloon {
        hwnd: isize,
        title: String,
        body: String,
    },
    /// What to give to `start` the next time.
    Keep(Vec<Kept>),
}

/// One request to add, change or remove an icon, as it travels between processes.
#[derive(Debug, PartialEq)]
struct Request {
    what: u32,
    hwnd: isize,
    uid: u32,
    flags: u32,
    callback: u32,
    hicon: isize,
    tip: String,
    state: u32,
    mask: u32,
    info: String,
    version: u32,
    title: String,
    guid: u128,
}
fn parse(b: &[u8]) -> Option<Request> {
    let u = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let s = |at: usize, n: usize| b.get(at..at + n * 2).map(|x| text(&x.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())).unwrap_or_default();
    if u(0)? != 0x3475_3423 {
        return None;
    }
    const N: usize = 8;
    Some(Request {
        what: u(4)?,
        // Handles travel as 32 bits and are sign-extended.
        hwnd: u(N + 4)? as i32 as isize,
        uid: u(N + 8)?,
        flags: u(N + 12)?,
        callback: u(N + 16)?,
        hicon: u(N + 20)? as i32 as isize,
        tip: s(N + 24, 128),
        state: u(N + 280).unwrap_or(0),
        mask: u(N + 284).unwrap_or(0),
        info: s(N + 288, 256),
        version: u(N + 800).unwrap_or(0),
        title: s(N + 804, 64),
        guid: b.get(N + 936..N + 952).map_or(0, |x| u128::from_le_bytes(x.try_into().unwrap())),
    })
}

/// The icon clicked last and its place on screen.
struct Clicked {
    hwnd: isize,
    uid: u32,
    guid: u128,
    place: RECT,
}
static CLICKED: Mutex<Option<Clicked>> = Mutex::new(None);

/// A program asks where its icon is (`Shell_NotifyIconGetRect`), often to put a menu there. It asks
/// twice, for the corner and for the size. Explorer would name a place on its hidden taskbar.
/// Only the icon clicked last is known. Questions about others still go to Explorer.
fn whereabouts(b: &[u8], clicked: &Clicked) -> Option<isize> {
    let u = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    if u(0)? != 0x3475_3423 {
        return None;
    }
    let guid = u128::from_le_bytes(b.get(24..40)?.try_into().unwrap());
    let same = if guid != 0 { guid == clicked.guid } else { (u(16)? as i32 as isize, u(20)?) == (clicked.hwnd, clicked.uid) };
    let (x, y) = match u(4)? {
        1 => (clicked.place.left, clicked.place.top),
        2 => (clicked.place.right - clicked.place.left, clicked.place.bottom - clicked.place.top),
        _ => return None,
    };
    same.then_some(((y as i16 as i32) << 16 | x as u16 as i32) as isize)
}

const ADD: u32 = 0;
const MODIFY: u32 = 1;
const DELETE: u32 = 2;
const SETVERSION: u32 = 4;

/// The same picture? One that was kept in a file comes back with colours a little off where it is see-through.
fn alike(a: &Option<std::sync::Arc<Pixels>>, b: &Option<std::sync::Arc<Pixels>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a.w, a.h) == (b.w, b.h) && a.bgra.iter().zip(&b.bgra).all(|(x, y)| x.abs_diff(*y) <= 4),
        _ => false,
    }
}
/// Some programs, such as Intel Graphics Software, add an icon with a new number each time they hear of a new taskbar and
/// leave the old one behind. Icons of one window that look and read the same are one; only the last is alive.
/// `spoke`: the icon its program has just said something about.
fn settle(list: &mut [Icon], spoke: Option<usize>) {
    for i in 0..list.len() {
        let a = &list[i];
        if a.guid != 0 {
            continue;
        }
        let stale = if a.found != 0 {
            // The number noted in Windows is an old one, too.
            list.iter().any(|b| b.found == 0 && b.answers() && b.guid == 0 && b.hwnd == a.hwnd)
        } else {
            let same = |b: &Icon| b.found == 0 && b.guid == 0 && !b.hidden && (b.hwnd, b.callback) == (a.hwnd, a.callback) && b.tip == a.tip && alike(&b.image, &a.image);
            let replaced = a.answers() && !a.tip.is_empty() && a.image.is_some() && list[i + 1..].iter().any(same);
            replaced || a.stale && spoke != Some(i)
        };
        list[i].stale = stale;
    }
}

/// Apply a request. Returns whether the list changed, or `None` if there was no such icon.
fn apply(list: &mut Vec<Icon>, r: &Request, image: impl Fn(isize) -> Option<Pixels>, removed: impl FnOnce(Icon)) -> Option<bool> {
    let by_guid = r.flags & NIF_GUID.0 != 0 && r.guid != 0;
    let guid = if by_guid { r.guid } else { 0 };
    let at = list.iter().position(|i| i.matches(guid, r.hwnd, r.uid));
    match r.what {
        DELETE => at.map(|i| {
            let gone = list.remove(i);
            if gone.guid == 0 && !gone.stale {
                // The one before it was not the forgotten one after all.
                if let Some(o) = list.iter_mut().rev().find(|o| o.stale && o.found == 0 && o.hwnd == gone.hwnd && o.tip == gone.tip) {
                    o.stale = false;
                }
            }
            removed(gone);
            true
        }),
        SETVERSION => at.map(|i| {
            list[i].version = r.version;
            false
        }),
        ADD | MODIFY => {
            if r.what == MODIFY && at.is_none() {
                return None;
            }
            let i = at.unwrap_or_else(|| {
                list.push(new_icon(r, by_guid));
                list.len() - 1
            });
            let before = list[i].clone();
            let o = &mut list[i];
            // A program that names its icon by GUID may leave its window out of later requests.
            // Keep the one we know, or the icon is taken for dead and removed.
            if r.hwnd != 0 {
                // Now that it speaks for itself, its window is known.
                (o.hwnd, o.uid, o.found) = (r.hwnd, r.uid, 0);
            }
            if r.flags & NIF_MESSAGE.0 != 0 {
                o.callback = r.callback;
            }
            if r.flags & NIF_TIP.0 != 0 {
                o.tip = r.tip.clone();
            }
            if r.flags & NIF_ICON.0 != 0 {
                if let Some(p) = image(r.hicon) {
                    if o.image.as_deref() != Some(&p) {
                        o.image = Some(p.into());
                    }
                }
            }
            if r.flags & NIF_STATE.0 != 0 && r.mask & NIS_HIDDEN.0 != 0 {
                o.hidden = r.state & NIS_HIDDEN.0 != 0;
            }
            settle(list, Some(i));
            Some(before != list[i] || at.is_none())
        }
        _ => Some(false),
    }
}

/// On TaskbarCreated some programs (e.g. Proton VPN) delete their icon before adding it
/// again. The delete can come to us and the add go to Explorer's new window.
#[derive(Default)]
struct Restart {
    bar: isize,
    wait: u8,
    removed: Vec<Removed>,
}
struct Removed {
    guid: u128,
    hwnd: isize,
    uid: u32,
    pid: u32,
}
impl Restart {
    fn remember(&mut self, i: &Icon, owner: impl Fn(isize) -> u32) {
        // A delete can precede the first tick of a restart. Ignore ordinary deletes
        // while the taskbar from the last tick is still alive.
        if !i.available() || (self.wait == 0 && owner(self.bar) != 0) {
            return;
        }
        let pid = owner(i.hwnd);
        if pid != 0 && pid != std::process::id() {
            self.removed.push(Removed { guid: i.guid, hwnd: i.hwnd, uid: i.uid, pid });
        }
    }

    /// Once the new taskbar has settled, ask only owners whose icons never came back.
    fn tick(&mut self, bar: isize, in_front: bool, icons: &[Icon], pid: impl Fn(isize) -> u32) -> Vec<isize> {
        if bar != self.bar {
            self.bar = bar;
            self.wait = 2;
            return vec![];
        }
        if self.wait == 0 {
            self.removed.clear();
            return vec![];
        }
        self.wait -= 1;
        if self.wait > 0 {
            return vec![];
        }
        let mut ask = vec![];
        for r in self.removed.drain(..) {
            if bar == 0 || !in_front || icons.iter().any(|i| i.matches(r.guid, r.hwnd, r.uid)) {
                continue;
            }
            if !ask.contains(&r.hwnd) && pid(r.hwnd) == r.pid {
                ask.push(r.hwnd);
            }
        }
        ask
    }
}

/// Icons go to whichever bar is in front at that moment. Explorer pushes its own there now and then, above all while
/// it is being hidden, and what was sent meanwhile never reached us. So programs are asked once more afterwards.
#[derive(Default)]
struct Front {
    /// Looks since the start.
    looks: u32,
    /// Explorer has been in front since the last time somebody was asked.
    behind: bool,
    /// Looks in a row that found us in front.
    calm: u8,
    asked: u8,
    /// Windows with an icon we were never told about, and those that have been asked for it.
    strangers: Vec<isize>,
    known: Vec<isize>,
}
impl Front {
    /// Looks at the start come quickly.
    const EARLY: u32 = 60;
    /// Is it time to ask everybody again?
    fn look(&mut self, in_front: bool) -> bool {
        self.looks = self.looks.saturating_add(1);
        if !in_front {
            (self.behind, self.calm) = (true, 0);
            return false;
        }
        self.calm = self.calm.saturating_add(1);
        // Later on everybody is only disturbed for those who say something themselves.
        let again = self.behind && self.calm >= 3 && self.asked < 3 && self.looks <= Self::EARLY * 2;
        if again {
            (self.behind, self.asked) = (false, self.asked + 1);
        }
        again
    }
    /// A program changes an icon that only Explorer has.
    fn stranger(&mut self, h: isize) {
        if h != 0 && !self.known.contains(&h) && self.known.len() < 200 {
            self.known.push(h);
            self.strangers.push(h);
        }
    }
}

struct Host {
    icons: Vec<Icon>,
    post: Post<Event>,
    restart: Restart,
    front: Front,
    /// What was given out to be kept.
    kept: Vec<Mark>,
    search: Search,
}
impl Host {
    /// Icons from Explorer, for programs that have told us nothing, and pictures for those that sent none.
    fn take_in(&mut self, found: Vec<Icon>) -> bool {
        let mut new = false;
        for f in found {
            match self.icons.iter_mut().find(|i| i.matches(f.guid, f.hwnd, f.uid) || i.matches(0, f.hwnd, f.uid)) {
                Some(i) if i.image.is_none() && f.image.is_some() => (i.image, new) = (f.image, true),
                Some(_) => {}
                None if f.found != 0 => {
                    self.icons.push(f);
                    new = true;
                }
                None => {}
            }
        }
        settle(&mut self.icons, None);
        new
    }
}

/// When to look at what Explorer has. Programs get the time to answer first.
#[derive(Default)]
struct Search {
    ticks: u32,
    /// Somebody has turned up whom we do not know, or an icon without a picture.
    soon: Option<u32>,
    blank: Vec<(isize, u32)>,
}
impl Search {
    const AT: [u32; 3] = [2, 6, 20];
    /// Every two seconds. `odd`: icons without a picture.
    fn tick(&mut self, stranger: bool, odd: impl Iterator<Item = (isize, u32)>) -> bool {
        self.ticks = self.ticks.saturating_add(1);
        let mut wanted = stranger;
        for i in odd {
            // Once for each. Whoever has none in its program either gets none.
            if !self.blank.contains(&i) && self.blank.len() < 200 {
                self.blank.push(i);
                wanted = true;
            }
        }
        if wanted {
            self.soon = Some(self.ticks + 2);
        }
        let now = Self::AT.contains(&self.ticks) || self.soon.is_some_and(|t| self.ticks >= t);
        if now {
            self.soon = None;
        }
        now
    }
}
static FOUND: Mutex<Vec<Icon>> = Mutex::new(vec![]);
static SEARCHING: AtomicBool = AtomicBool::new(false);

/// Asks Explorer hundreds of questions, so not here. The next look at the clock takes in what came of it.
fn search(blank: Vec<Icon>) {
    if SEARCHING.swap(true, Relaxed) {
        return;
    }
    crate::util::thread("tray-find", move || {
        let mut all = find::all();
        // After those: they may have a better picture.
        all.extend(blank.into_iter().filter(|b| !b.program.is_empty()).map(|b| Icon { image: find::drawn(&b.program).map(Into::into), found: 0, ..b }));
        *FOUND.lock().unwrap() = all;
        SEARCHING.store(false, Relaxed);
    });
}
thread_local!(static HOST: RefCell<Option<Host>> = const { RefCell::new(None) });
static WINDOW: AtomicIsize = AtomicIsize::new(0);

fn explorer() -> Option<HWND> {
    crate::taskbar::explorer_bars().into_iter().next()
}
/// Explorer sends this to whichever window is called `Shell_TrayWnd` while it starts its taskbar.
/// Forwarded with `SendMessage`, Explorer runs the startup inside our synchronous send and
/// aborts; posted, Explorer handles it in its own loop, as it expects.
const START_TASKBAR: u32 = 0x574;
fn forward(m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(h) = explorer() else { return LRESULT(0) };
    if m == START_TASKBAR {
        let _ = unsafe { PostMessageW(Some(h), m, w, l) };
        return LRESULT(0);
    }
    let mut out = 0usize;
    unsafe {
        SendMessageTimeoutW(h, m, w, l, SMTO_ABORTIFHUNG | SMTO_NOTIMEOUTIFNOTHUNG, 1500, Some(&mut out));
    }
    LRESULT(out as isize)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarDataV2 {
    size: u32,
    hwnd: u32,
    callback: u32,
    edge: u32,
    rect: RECT,
    param: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarMsg {
    data: AppBarDataV2,
    message: u32,
    _pad0: u32,
    shared: i64,
    source_pid: u32,
    _pad1: u32,
}

type FarProc = unsafe extern "system" fn() -> isize;
pub(crate) type ShAllocSharedFn = unsafe extern "system" fn(*const c_void, u32, u32) -> *mut c_void;
pub(crate) type ShLockSharedFn = unsafe extern "system" fn(*mut c_void, u32) -> *mut c_void;
pub(crate) type ShUnlockSharedFn = unsafe extern "system" fn(*mut c_void) -> BOOL;
pub(crate) type ShFreeSharedFn = unsafe extern "system" fn(*mut c_void, u32) -> BOOL;

pub(crate) struct ShShared {
    alloc: ShAllocSharedFn,
    pub(crate) lock: ShLockSharedFn,
    pub(crate) unlock: ShUnlockSharedFn,
    free: ShFreeSharedFn,
}

pub(crate) fn sh_shared() -> Option<&'static ShShared> {
    static API: OnceLock<Option<ShShared>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let m = LoadLibraryExW(w!("shlwapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let alloc = std::mem::transmute::<FarProc, ShAllocSharedFn>(GetProcAddress(m, s!("SHAllocShared"))?);
        let lock = std::mem::transmute::<FarProc, ShLockSharedFn>(GetProcAddress(m, s!("SHLockShared"))?);
        let unlock = std::mem::transmute::<FarProc, ShUnlockSharedFn>(GetProcAddress(m, s!("SHUnlockShared"))?);
        let free = std::mem::transmute::<FarProc, ShFreeSharedFn>(GetProcAddress(m, s!("SHFreeShared"))?);
        Some(ShShared { alloc, lock, unlock, free })
    })
    .as_ref()
}

#[cfg(test)]
pub(crate) fn share(b: &[u8], pid: u32) -> Option<isize> {
    unsafe { Some((sh_shared()?.alloc)(b.as_ptr() as *const _, b.len() as u32, pid) as isize).filter(|h| *h != 0) }
}
fn appbar_needs_remarshal(cb_data: u32, msg: &AppBarMsg) -> bool {
    cb_data as usize == size_of::<AppBarMsg>() && msg.data.size as usize == size_of::<AppBarDataV2>() && msg.shared != 0 && msg.source_pid != 0
}

/// `SHAppBarMessage` allocates its shared `APPBARDATA` block for whichever process owns the
/// topmost `Shell_TrayWnd` (us). Re-allocate it for Explorer's process before forwarding so
/// in-process, elevated, and third-party AppBar calls (`ABM_QUERYPOS`, `ABM_SETPOS`, etc.) all
/// succeed and receive Explorer's updated rectangle back.
unsafe fn forward_appbar(w: WPARAM, c: &COPYDATASTRUCT) -> LRESULT {
    let raw = || forward(WM_COPYDATA, w, LPARAM(c as *const _ as isize));
    if c.lpData.is_null() || c.cbData as usize != size_of::<AppBarMsg>() {
        return raw();
    }
    let mut msg = unsafe { std::ptr::read_unaligned(c.lpData as *const AppBarMsg) };
    if !appbar_needs_remarshal(c.cbData, &msg) {
        return raw();
    }
    let (Some(eh), Some(sh)) = (explorer(), sh_shared()) else {
        return raw();
    };
    let mut explorer_pid = 0u32;
    unsafe { GetWindowThreadProcessId(eh, Some(&mut explorer_pid)) };
    if explorer_pid == 0 {
        return raw();
    }
    let old = unsafe { (sh.lock)(msg.shared as *mut c_void, msg.source_pid) };
    if old.is_null() {
        return raw();
    }
    let new_h = unsafe { (sh.alloc)(old, size_of::<AppBarDataV2>() as u32, explorer_pid) };
    if new_h.is_null() {
        unsafe {
            let _ = (sh.unlock)(old);
        }
        return raw();
    }
    msg.shared = new_h as isize as i64;
    msg.source_pid = explorer_pid;
    let fwd = COPYDATASTRUCT { dwData: c.dwData, cbData: size_of::<AppBarMsg>() as u32, lpData: &mut msg as *mut _ as *mut c_void };
    let mut out = 0usize;
    let sent = unsafe { SendMessageTimeoutW(eh, WM_COPYDATA, w, LPARAM(&fwd as *const _ as isize), SMTO_ABORTIFHUNG | SMTO_NOTIMEOUTIFNOTHUNG, 1500, Some(&mut out)) };
    if sent.0 != 0 {
        let back = unsafe { (sh.lock)(new_h, explorer_pid) };
        if !back.is_null() {
            unsafe {
                std::ptr::copy_nonoverlapping(back as *const u8, old as *mut u8, size_of::<AppBarDataV2>());
                let _ = (sh.unlock)(back);
            }
        }
    }
    unsafe {
        let _ = (sh.free)(new_h, explorer_pid);
        let _ = (sh.unlock)(old);
    }
    LRESULT(out as isize)
}

/// Programs look on the first taskbar for the window that keeps the list of tasks. Without it `ITaskbarList` refuses to
/// work at all, which some programs do not survive. Explorer still has one, and a new one whenever it starts again.
unsafe fn lend_tasks(h: HWND) -> isize {
    const NAME: PCWSTR = w!("TaskbandHWND");
    unsafe {
        let bar = explorer();
        let mut real = bar.map(|e| GetPropW(e, NAME)).unwrap_or_default();
        if let Some(ours) = TASKS.get().filter(|_| !real.is_invalid()) {
            // Ours listens, and passes everything on.
            crate::marks::behind(HWND(real.0));
            real = HANDLE(ours.0);
        }
        if real != GetPropW(h, NAME) {
            let _ = if real.is_invalid() { RemovePropW(h, NAME).map(|_| ()) } else { SetPropW(h, NAME, Some(real)) };
        }
        bar.map_or(0, id)
    }
}

thread_local!(static TASKS: std::cell::Cell<Option<HWND>> = const { std::cell::Cell::new(None) });

const RAISE: usize = 1;
/// The same for the first moments, when most is going on.
const QUICK: usize = 2;
/// Goes with our own word that there is a new taskbar, which is no news to ourselves. Nobody else looks at it.
pub const OURS: usize = 0x4F42;

/// Let every program send its icons again.
fn ask_all() {
    unsafe {
        let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(OURS), LPARAM(0));
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_COPYDATA => {
                let c = &*(l.0 as *const COPYDATASTRUCT);
                if c.dwData == 3 && !c.lpData.is_null() {
                    let bytes = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                    if let Some(at) = CLICKED.lock().unwrap().as_ref().and_then(|i| whereabouts(bytes, i)) {
                        return LRESULT(at);
                    }
                }
                let through = if c.dwData == 0 { forward_appbar(w, c) } else { forward(m, w, l) };
                if c.dwData != 1 || c.lpData.is_null() {
                    return through;
                }
                let bytes = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                let Some(r) = parse(bytes) else { return through };
                let mut ok = through;
                let mut events = vec![];
                HOST.with_borrow_mut(|host| {
                    let Some(host) = host else { return };
                    match apply(&mut host.icons, &r, |i| image::from_hicon(HICON(i as _)), |i| host.restart.remember(&i, window_pid)) {
                        Some(changed) => {
                            ok = LRESULT(1);
                            if changed {
                                events.push((host.post.clone(), Event::Icons(host.icons.clone())));
                            }
                        }
                        None => {
                            if r.what == MODIFY && through.0 != 0 {
                                host.front.stranger(r.hwnd);
                            }
                            ok = LRESULT(0);
                        }
                    }
                    if r.what <= MODIFY && r.flags & NIF_INFO.0 != 0 && !r.info.is_empty() {
                        events.push((host.post.clone(), Event::Balloon { hwnd: r.hwnd, title: r.title.clone(), body: r.info.clone() }));
                    }
                });
                for (p, e) in events {
                    p(e);
                }
                ok
            }
            WM_TIMER => {
                // Explorer raises its own window now and then; whoever is in front gets the icons.
                let mut first = FindWindowW(w!("Shell_TrayWnd"), None).ok();
                let held = first == Some(h);
                if first.is_some_and(|f| f != h) {
                    let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                    first = FindWindowW(w!("Shell_TrayWnd"), None).ok();
                }
                let (again, quick) = HOST.with_borrow_mut(|host| host.as_mut().map_or((false, false), |host| (host.front.look(held), host.front.looks < Front::EARLY)));
                if again {
                    ask_all();
                }
                if w.0 == QUICK {
                    if !quick {
                        let _ = KillTimer(Some(h), QUICK);
                    }
                    return LRESULT(0);
                }
                let bar = lend_tasks(h);
                let (mut ask, mut keep) = (vec![], None::<(Post<Event>, Vec<Kept>)>);
                let dead = HOST.with_borrow_mut(|host| {
                    let host = host.as_mut()?;
                    let n = host.icons.len();
                    host.icons.retain(Icon::alive);
                    let news = host.take_in(std::mem::take(&mut *FOUND.lock().unwrap()));
                    if bar != 0 && bar != host.restart.bar {
                        // A new Explorer pushes to the front just as it did at the start.
                        let known = std::mem::take(&mut host.front.known);
                        host.front = Front { behind: true, known, ..Default::default() };
                        host.search = Search::default();
                        SetTimer(Some(h), QUICK, 200, None);
                    }
                    ask = host.restart.tick(bar, first == Some(h), &host.icons, window_pid);
                    let blank = |i: &&Icon| i.image.is_none() && !i.hidden;
                    if host.search.tick(!host.front.strangers.is_empty(), host.icons.iter().filter(blank).map(|i| (i.hwnd, i.uid))) {
                        search(host.icons.iter().filter(blank).cloned().collect());
                    }
                    let marks: Vec<Mark> = host.icons.iter().filter(|i| i.found == 0 && !i.stale).map(Icon::mark).collect();
                    if marks != host.kept {
                        host.kept = marks;
                        keep = Some((host.post.clone(), host.icons.iter().filter(|i| i.found == 0 && !i.stale).map(Icon::keep).collect()));
                    }
                    if first == Some(h) {
                        ask.append(&mut host.front.strangers);
                    }
                    (news || n != host.icons.len()).then(|| (host.post.clone(), host.icons.clone()))
                });
                if let Some((p, i)) = dead {
                    p(Event::Icons(i));
                }
                if let Some((p, k)) = keep {
                    p(Event::Keep(k));
                }
                for owner in ask {
                    let _ = PostMessageW(Some(hwnd(owner)), RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(h);
                LRESULT(0)
            }
            WM_DESTROY => {
                let _ = RemovePropW(h, w!("TaskbandHWND"));
                if let Some(t) = TASKS.take() {
                    crate::marks::close(t);
                }
                PostQuitMessage(0);
                LRESULT(0)
            }
            // Everything else that programs ask of the taskbar goes to the real one.
            _ if m >= WM_USER => forward(m, w, l),
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// Start collecting icons. Programs are asked to send theirs again. `kept`: what was known the last time.
pub fn start(kept: Vec<Kept>, post: Post<Event>, said: Post<crate::marks::Said>) {
    if WINDOW.load(Relaxed) != 0 {
        return;
    }
    crate::util::thread("tray", move || unsafe {
        let Ok(hi) = GetModuleHandleW(None) else { return };
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() };
        RegisterClassW(&wc);
        HOST.set(Some(Host { icons: vec![], post, restart: Restart::default(), front: Front::default(), kept: vec![], search: Search::default() }));
        let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None) else { return };
        // Programs look for the notification area inside.
        let _ = CreateWindowExW(Default::default(), w!("Static"), None, WS_CHILD, 0, 0, 0, 0, Some(h), None, Some(hi.into()), None);
        // Programs running as administrator are allowed to talk to us, and so are the ones below.
        let _ = ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, None);
        TASKS.set(crate::marks::open(said));
        let bar = lend_tasks(h);
        // It may have been taken away while we were not there. Explorer knows, but says nothing about hidden ones.
        let back: Vec<Icon> = kept.iter().filter_map(Icon::back).filter(|i| bar == 0 || i.hidden || find::there(i.hwnd, i.uid, i.guid)).collect();
        let told = HOST.with_borrow_mut(|host| {
            let host = host.as_mut()?;
            host.restart.bar = bar;
            host.icons = back;
            settle(&mut host.icons, None);
            (!host.icons.is_empty()).then(|| (host.post.clone(), host.icons.clone()))
        });
        if let Some((p, i)) = told {
            p(Event::Icons(i));
        }
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        WINDOW.store(id(h), Relaxed);
        SetTimer(Some(h), RAISE, 2000, None);
        SetTimer(Some(h), QUICK, 200, None);
        ask_all();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
        WINDOW.store(0, Relaxed);
        let _ = UnregisterClassW(w!("Shell_TrayWnd"), Some(hi.into()));
    });
}
pub fn stop() {
    let h = WINDOW.load(Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        for _ in 0..100 {
            if WINDOW.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    Left,
    /// The second click; the first was already sent.
    Double,
    Right,
    Middle,
}

/// Tell the icon's owner it was clicked at a point on screen. `place`: where the icon itself is.
pub fn click(i: &Icon, c: Click, x: i32, y: i32, place: RECT) {
    unsafe {
        if i.callback == 0 || !IsWindow(Some(hwnd(i.hwnd))).as_bool() {
            return;
        }
        *CLICKED.lock().unwrap() = Some(Clicked { hwnd: i.hwnd, uid: i.uid, guid: i.guid, place });
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd(i.hwnd), Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        let modern = i.version >= 4;
        let send = |msg: u32| {
            let (w, l) = if modern { (((y as u16 as usize) << 16) | x as u16 as usize, ((i.uid << 16) | msg) as isize) } else { (i.uid as usize, msg as isize) };
            let _ = SendNotifyMessageW(hwnd(i.hwnd), i.callback, WPARAM(w), LPARAM(l));
        };
        send(WM_MOUSEMOVE);
        match c {
            Click::Left => {
                send(WM_LBUTTONDOWN);
                send(WM_LBUTTONUP);
                if i.version >= 3 {
                    send(NIN_SELECT);
                }
            }
            Click::Double => {
                send(WM_LBUTTONDBLCLK);
                send(WM_LBUTTONUP);
            }
            Click::Right => {
                send(WM_RBUTTONDOWN);
                send(WM_RBUTTONUP);
                if i.version >= 3 {
                    send(WM_CONTEXTMENU);
                }
            }
            Click::Middle => {
                send(WM_MBUTTONDOWN);
                send(WM_MBUTTONUP);
            }
        }
    }
}
fn window_pid(w: isize) -> u32 {
    crate::wins::pid(hwnd(w))
}
pub fn owner_pid(i: &Icon) -> u32 {
    if i.found != 0 {
        return i.found;
    }
    window_pid(i.hwnd)
}
/// The icons Explorer shows of programs that run, whoever they told about it. Takes a moment.
pub fn in_explorer() -> Vec<Icon> {
    find::all()
}
pub fn double_click_time() -> std::time::Duration {
    std::time::Duration::from_millis(unsafe { GetDoubleClickTime() } as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wire(what: u32, uid: u32, flags: u32, tip: &str) -> Vec<u8> {
        let mut b = vec![0u8; 8 + 956];
        let mut put = |at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(0, 0x3475_3423);
        put(4, what);
        put(8 + 4, 0xFFFF_FF00);
        put(8 + 8, uid);
        put(8 + 12, flags);
        put(8 + 16, 1234);
        for (i, u) in tip.encode_utf16().enumerate() {
            b[8 + 24 + i * 2..][..2].copy_from_slice(&u.to_le_bytes());
        }
        b
    }
    #[test]
    fn life_of_an_icon() {
        let mut l = vec![];
        let go = |l: &mut Vec<Icon>, b: Vec<u8>| apply(l, &parse(&b).unwrap(), |_| None, drop);
        assert_eq!(go(&mut l, wire(MODIFY, 7, 5, "x")), None, "changing an unknown icon fails");
        assert_eq!(go(&mut l, wire(ADD, 7, 5, "Zażółć")), Some(true));
        assert_eq!((l[0].tip.as_str(), l[0].hwnd, l[0].callback), ("Zażółć", -256, 1234));
        assert_eq!(go(&mut l, wire(MODIFY, 7, 4, "Zażółć")), Some(false), "same tip, nothing to redraw");
        assert_eq!(go(&mut l, wire(DELETE, 7, 0, "")), Some(true));
        assert!(l.is_empty());
    }
    #[test]
    fn an_icon_left_behind_by_its_program_is_not_shown() {
        // As Intel Graphics Software does: 1, then 2 without taking 1 away, then 3, 3 away, 4.
        let picture = |_| Some(Pixels { w: 1, h: 1, bgra: vec![9; 4] });
        let mut l = vec![];
        let go = |l: &mut Vec<Icon>, what, uid, tip: &str| apply(l, &parse(&wire(what, uid, NIF_MESSAGE.0 | NIF_ICON.0 | NIF_TIP.0, tip)).unwrap(), picture, drop);
        let seen = |l: &[Icon]| l.iter().filter(|i| i.available()).map(|i| i.uid).collect::<Vec<_>>();
        go(&mut l, ADD, 1, "Intel");
        go(&mut l, ADD, 2, "Intel");
        assert_eq!(seen(&l), [2]);
        go(&mut l, ADD, 3, "Intel");
        go(&mut l, DELETE, 3, "");
        assert_eq!(seen(&l), [2], "one is always left");
        go(&mut l, ADD, 4, "Intel");
        assert_eq!(seen(&l), [4]);
        // What it says later is about the last one, and does not bring the others back.
        assert_eq!(go(&mut l, MODIFY, 4, "Intel: update"), Some(true));
        assert_eq!(seen(&l), [4]);
        // Several that differ belong together, as those of a program that shows temperatures.
        go(&mut l, ADD, 5, "41 °C");
        assert_eq!(seen(&l), [4, 5]);
        // One that was taken for forgotten and speaks again is there after all.
        go(&mut l, MODIFY, 1, "Another");
        assert_eq!(seen(&l), [1, 4, 5]);
        // The number Windows has noted down is no second icon.
        let mut host = Host { icons: l, post: std::sync::Arc::new(|_| {}), restart: Default::default(), front: Default::default(), kept: vec![], search: Default::default() };
        host.take_in(vec![Icon { hwnd: -256, uid: 9, found: 5, image: picture(0).map(Into::into), ..Default::default() }]);
        assert_eq!(seen(&host.icons), [1, 4, 5]);
    }
    #[test]
    fn a_picture_is_known_again_after_it_was_kept() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        // Every strength of see-through, with colours that do not come out even.
        let bgra: Vec<u8> = (0..=255u32).flat_map(|a| [(a * 37 / 100) as u8, (a * 201 / 255) as u8, (a * 3 / 7) as u8, a as u8]).collect();
        let p = Pixels { w: 16, h: 16, bgra };
        let back = image::decode(&image::png(&p).unwrap(), 0).unwrap();
        let some = |p: &Pixels| Some(std::sync::Arc::new(p.clone()));
        assert!(alike(&some(&p), &some(&back)));
        let mut other = p.clone();
        other.bgra[1020] ^= 0x40;
        assert!(!alike(&some(&p), &some(&other)) && !alike(&some(&p), &None) && !alike(&None, &None));
    }
    #[test]
    fn looks_again_only_when_something_is_new() {
        let mut s = Search::default();
        let none = std::iter::empty::<(isize, u32)>;
        let at: Vec<u32> = (1..=100).filter(|_| s.tick(false, none())).collect();
        assert_eq!(at, Search::AT);
        // An icon without a picture stays one: it is looked for once.
        let blank = || std::iter::once((5, 1));
        assert_eq!((0..100).filter(|_| s.tick(false, blank())).count(), 1);
        assert_eq!([s.tick(true, none()), s.tick(false, none()), s.tick(false, none())], [false, false, true]);
    }
    #[test]
    fn what_explorer_has_fills_the_gaps() {
        let picture = || Some(std::sync::Arc::new(Pixels { w: 1, h: 1, bgra: vec![9; 4] }));
        let mut host = Host { icons: vec![], post: std::sync::Arc::new(|_| {}), restart: Default::default(), front: Default::default(), kept: vec![], search: Default::default() };
        host.icons = vec![Icon { hwnd: 1, uid: 1, callback: 7, ..Default::default() }, Icon { hwnd: 2, guid: 5, tip: "own".into(), image: picture(), callback: 7, ..Default::default() }];
        let found = |hwnd, uid, guid| Icon { hwnd, uid, guid, image: picture(), found: 9, ..Default::default() };
        assert!(host.take_in(vec![found(1, 1, 0), found(8, 0, 5), found(3, 4, 0)]));
        assert_eq!(host.icons.len(), 3, "known ones do not come twice, whatever window was guessed");
        assert!(host.icons[0].image.is_some() && host.icons[0].answers() && host.icons[1].tip == "own");
        assert!(host.icons[2].available() && !host.icons[2].answers());
        assert!(!host.take_in(vec![found(1, 1, 0), found(3, 4, 0)]));
        // A picture for an icon that has gone meanwhile brings nothing back.
        assert!(!host.take_in(vec![Icon { found: 0, ..found(6, 6, 0) }]));
        // As soon as the program speaks, it is an icon like any other.
        let mut b = wire(MODIFY, 4, NIF_MESSAGE.0, "");
        b[8 + 4..8 + 8].copy_from_slice(&3u32.to_le_bytes());
        assert_eq!(apply(&mut host.icons, &parse(&b).unwrap(), |_| None, drop), Some(true));
        assert!(host.icons[2].answers() && host.icons[2].found == 0);
    }
    /// As Proton VPN does it: the window comes with the icon and is left out afterwards.
    #[test]
    fn an_icon_named_by_guid_keeps_its_window() {
        let named = |what: u32, window: u32, state: u32| {
            let mut b = wire(what, 0, NIF_GUID.0 | NIF_STATE.0, "");
            let mut put = |at: usize, v: u32| b[8 + at..][..4].copy_from_slice(&v.to_le_bytes());
            put(4, window);
            put(280, state);
            put(284, NIS_HIDDEN.0);
            put(936, 0x5048_7227);
            b
        };
        let mut l = vec![];
        let go = |l: &mut Vec<Icon>, b: Vec<u8>| apply(l, &parse(&b).unwrap(), |_| None, drop);
        assert_eq!(go(&mut l, named(ADD, 67296, NIS_HIDDEN.0)), Some(true));
        let key = l[0].pin_key.clone();
        assert_eq!(go(&mut l, named(MODIFY, 0, 0)), Some(true), "it comes out of hiding");
        assert_eq!((l.len(), l[0].hwnd, l[0].hidden), (1, 67296, false));
        go(&mut l, named(DELETE, 67296, 0));
        go(&mut l, named(ADD, 72951, 0));
        assert_eq!(l[0].pin_key, key);
    }
    #[test]
    fn everybody_is_asked_again_after_explorer_was_in_front() {
        let mut f = Front::default();
        assert!(!(0..20).any(|_| f.look(true)), "nothing was lost");
        assert!(!f.look(false));
        assert_eq!([f.look(true), f.look(true), f.look(true), f.look(true)], [false, false, true, false]);
        // It may happen again, but nobody is asked for ever.
        let times = (0..200).filter(|i| f.look(i % 5 != 0)).count();
        assert_eq!(times, 2);
        // Later only the one who says something.
        f.stranger(7);
        f.stranger(7);
        f.stranger(0);
        assert_eq!(f.strangers, [7]);
    }
    /// The whole way: a program sends its icon while another bar is in front, and we have it all the same.
    #[test]
    fn an_icon_sent_to_the_wrong_bar_comes_after_all() {
        static LOOKED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        unsafe extern "system" fn program(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe {
                if m == RegisterWindowMessageW(w!("TaskbarCreated")) {
                    LOOKED.fetch_add(1, Relaxed);
                    let mut b = wire(ADD, 7, 5, "app");
                    b[8 + 4..8 + 8].copy_from_slice(&(id(h) as u32).to_le_bytes());
                    let c = COPYDATASTRUCT { dwData: 1, cbData: b.len() as u32, lpData: b.as_ptr() as *mut c_void };
                    if let Ok(bar) = FindWindowW(w!("Shell_TrayWnd"), None) {
                        SendMessageW(bar, WM_COPYDATA, Some(WPARAM(0)), Some(LPARAM(&c as *const _ as isize)));
                    }
                }
                DefWindowProcW(h, m, w, l)
            }
        }
        unsafe {
            let hi: HINSTANCE = GetModuleHandleW(None).unwrap().into();
            let (tx, rx) = std::sync::mpsc::channel();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(program), hInstance: hi, lpszClassName: w!("SmoothTrayTest"), ..Default::default() });
            let app = CreateWindowExW(Default::default(), w!("SmoothTrayTest"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi), None).unwrap();
            let post: Post<Event> = std::sync::Arc::new(move |e| drop(tx.send(e)));
            let since = std::time::Instant::now();
            let pump = |time: u64| {
                let until = std::time::Instant::now() + std::time::Duration::from_millis(time);
                while std::time::Instant::now() < until {
                    let mut m = MSG::default();
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&m);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            };
            start(vec![], post, std::sync::Arc::new(|_| {}));
            while WINDOW.load(Relaxed) == 0 && since.elapsed().as_secs() < 5 {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            // Another bar gets in front before the program hears that it should send.
            let rival = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("Shell_TrayWnd"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi), None).unwrap();
            let _ = SetWindowPos(rival, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            pump(100);
            pump(3000);
            let got = rx.try_iter().filter(|e| matches!(e, Event::Icons(v) if v.iter().any(|i| i.uid == 7 && i.hwnd == id(app)))).count();
            let asked = LOOKED.load(Relaxed);
            let _ = (DestroyWindow(rival), DestroyWindow(app));
            stop();
            assert!(asked >= 2, "asked {asked}");
            assert!(got >= 1, "asked {asked}");
        }
    }
    #[test]
    fn ask_once_for_an_icon_that_went_to_explorer() {
        let mut restart = Restart { bar: 10, ..Default::default() };
        let owner = |h| if h == 42 { 7 } else { 0 };
        let icon = Icon { hwnd: 42, guid: 123, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() };
        let mut list = vec![icon.clone()];
        let mut delete = parse(&wire(DELETE, 0, NIF_GUID.0, "")).unwrap();
        delete.hwnd = 0;
        delete.guid = 123;
        // The old bar is gone, but we haven't had a timer tick yet.
        assert_eq!(apply(&mut list, &delete, |_| None, |i| restart.remember(&i, owner)), Some(true));
        assert!(list.is_empty());
        assert_eq!(restart.removed.len(), 1);
        assert!(restart.tick(0, true, &list, owner).is_empty());
        assert!(restart.tick(0, true, &list, owner).is_empty());
        assert!(restart.tick(11, false, &list, owner).is_empty());
        restart.remember(&Icon { guid: 456, ..icon }, owner);
        assert!(restart.tick(12, false, &list, owner).is_empty());
        assert!(restart.tick(12, true, &list, owner).is_empty());
        assert_eq!(restart.tick(12, true, &list, owner), [42], "one message even for two icons");
        assert!(restart.tick(12, true, &list, owner).is_empty());
    }
    #[test]
    fn skip_normal_deletes_returned_icons_and_reused_windows() {
        let mut restart = Restart { bar: 10, ..Default::default() };
        let icon = Icon { hwnd: 42, guid: 123, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() };
        restart.remember(&icon, |_| 7);
        assert!(restart.removed.is_empty(), "old taskbar still alive");
        let owner = |h| if h == 10 { 0 } else { 7 };
        restart.remember(&icon, owner);
        restart.remember(&Icon { hwnd: 43, guid: 0, ..icon.clone() }, owner);
        assert_eq!(restart.removed.len(), 2);
        let list = [Icon { hwnd: 44, ..icon }];
        for _ in 0..3 {
            assert!(restart.tick(11, true, &list, |h| if h == 43 { 8 } else { 7 }).is_empty());
        }
        assert!(restart.removed.is_empty());
    }
    #[test]
    fn a_program_learns_where_its_icon_was_clicked() {
        let ask = |what: u32, window: u32, uid: u32, guid: u128| {
            let mut b: Vec<u8> = [0x3475_3423, what, 40, 0, window, uid].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
            b.extend(guid.to_le_bytes());
            b
        };
        // On a screen to the left of the main one.
        let mut i = Clicked { hwnd: -256, uid: 7, guid: 0, place: RECT { left: -300, top: 1030, right: -268, bottom: 1062 } };
        let pair = |v: Option<isize>| v.map(|v| (v as i16, (v >> 16) as i16));
        assert_eq!(pair(whereabouts(&ask(1, 0xFFFF_FF00, 7, 0), &i)), Some((-300, 1030)));
        assert_eq!(pair(whereabouts(&ask(2, 0xFFFF_FF00, 7, 0), &i)), Some((32, 32)), "the size and not the other corner");
        assert_eq!(whereabouts(&ask(1, 0xFFFF_FF00, 8, 0), &i), None, "another icon");
        assert_eq!(whereabouts(&ask(1, 0, 0, 5), &i), None);
        i.guid = 5;
        assert_eq!(pair(whereabouts(&ask(1, 0, 0, 5), &i)), Some((-300, 1030)));
        assert_eq!(whereabouts(&ask(1, 0, 0, 5)[..30], &i), None);
        assert_eq!(whereabouts(&[], &i), None);
    }
    #[test]
    fn rubbish_is_refused() {
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(&[1; 40]), None);
        assert!(parse(&wire(ADD, 1, 0, "a")[..40]).is_some_and(|r| r.tip.is_empty()));
    }
    #[test]
    fn appbar_wire_layout_matches_windows() {
        assert_eq!(size_of::<AppBarDataV2>(), 40);
        assert_eq!(size_of::<AppBarMsg>(), 64);
        assert_eq!(std::mem::offset_of!(AppBarDataV2, rect), 16);
        assert_eq!(std::mem::offset_of!(AppBarMsg, message), 40);
        assert_eq!(std::mem::offset_of!(AppBarMsg, shared), 48);
        assert_eq!(std::mem::offset_of!(AppBarMsg, source_pid), 56);
        let mut msg =
            AppBarMsg { data: AppBarDataV2 { size: 40, hwnd: 1, callback: 0, edge: 3, rect: RECT::default(), param: 0 }, message: ABM_SETPOS, _pad0: 0, shared: 0x1234, source_pid: 42, _pad1: 0 };
        assert!(appbar_needs_remarshal(64, &msg));
        assert!(!appbar_needs_remarshal(32, &msg));
        msg.shared = 0;
        assert!(!appbar_needs_remarshal(64, &msg));
        msg.shared = 0x1234;
        msg.data.size = 48;
        assert!(!appbar_needs_remarshal(64, &msg));
    }
}
