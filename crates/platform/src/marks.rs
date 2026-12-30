//! What programs tell the taskbar about their windows: how far they have come, and a small picture for the corner of
//! their icon. Windows sends that to a window of Explorer that the first taskbar names. Ours names this one, which
//! listens and passes everything on, so Explorer knows it as well when it gets its taskbar back.
//! Microsoft does not document the numbers; they are the ones ManagedShell (Apache-2.0) uses.
use crate::image::{self, Pixels};
use crate::util::{hwnd, id};
use crate::Post;
use smooth_core::jump::Progress;
use smooth_core::thumbs::{self, Thumb};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT};
use windows::Win32::UI::Controls::{ImageList_Destroy, ImageList_GetIcon, ImageList_GetImageCount, ImageList_Read, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::*;

pub enum Mark {
    Progress(Progress),
    /// Gone when there is none.
    Picture(Option<Pixels>),
    /// All the buttons under the picture of the window.
    Buttons(Vec<Button>),
}
#[derive(Clone)]
pub struct Button {
    pub id: u32,
    pub name: String,
    pub icon: Option<Arc<Pixels>>,
    pub disabled: bool,
    pub hidden: bool,
    /// The picture is no longer needed once it was pressed.
    pub closes: bool,
}
/// Which window, and what it says.
pub struct Said(pub isize, pub Mark);

const AMOUNT: u32 = WM_USER + 64;
const STATE: u32 = WM_USER + 65;
const PICTURE: u32 = WM_USER + 79;
const BUTTONS: u32 = WM_USER + 76;
const CHANGED: u32 = WM_USER + 77;
const PICTURES: u32 = WM_USER + 78;
/// The first and the last of what programs send.
const ALL: std::ops::RangeInclusive<u32> = WM_USER + 50..=WM_USER + 90;

/// What a window has under its picture.
#[derive(Default)]
struct Own {
    list: Vec<Thumb>,
    /// Those that came with a button, by its number.
    icons: HashMap<u32, Arc<Pixels>>,
    /// Those that came as a list for all of them.
    pictures: Vec<Option<Arc<Pixels>>>,
}
type Known = HashMap<isize, Own>;
type Ear = (Post<Said>, HashMap<isize, Progress>);
thread_local!(static THUMBS: RefCell<Known> = RefCell::default());
thread_local!(static EAR: RefCell<Option<Ear>> = const { RefCell::new(None) });
/// The window of Explorer behind ours.
static REAL: AtomicIsize = AtomicIsize::new(0);

/// `None` when nothing has changed that anybody could see.
fn hear(known: &mut HashMap<isize, Progress>, m: u32, h: isize, l: isize) -> Option<Progress> {
    let was = known.get(&h).copied().unwrap_or_default();
    let now = if m == AMOUNT { was.amount(l as usize) } else { was.state(l as usize) };
    if now == Progress::None {
        return known.remove(&h).map(|_| now);
    }
    (!was.same(now)).then(|| {
        known.insert(h, now);
        now
    })
}

/// A copy of what a program shares, as long as it can be read at all and is no longer than `most`.
unsafe fn shared(h: isize, l: isize, most: usize) -> Option<Vec<u8>> {
    unsafe {
        let sh = crate::tray::sh_shared()?;
        let from = crate::wins::pid(hwnd(h));
        // For our own process Windows takes the number as an address in our memory. We never send any, so it is not from us.
        if from == std::process::id() && !cfg!(test) {
            return None;
        }
        let at = (sh.lock)(l as *mut _, from);
        if at.is_null() {
            return None;
        }
        let mut m = MEMORY_BASIC_INFORMATION::default();
        let known = VirtualQuery(Some(at), &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) != 0 && m.State == MEM_COMMIT;
        let len = if known { (m.BaseAddress as usize + m.RegionSize).saturating_sub(at as usize).min(most) } else { 0 };
        let mut bytes = vec![0u8; len];
        // In the test it is our own memory, and the copy may lie within what is read.
        std::ptr::copy(at as *const u8, bytes.as_mut_ptr(), len);
        let _ = (sh.unlock)(at);
        Some(bytes)
    }
}
/// The first list that nobody could read is written down, to learn from it. It holds nothing but words on buttons.
fn puzzled(m: u32, l: isize, bytes: Option<&[u8]>) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let hex: String = bytes.unwrap_or_default().iter().take(1400).map(|b| format!("{b:02x}")).collect();
        let _ = std::fs::write(crate::util::data_dir().join("taskbar-buttons.txt"), format!("message {} value {l:x} read {}\n{hex}\n", m - WM_USER, bytes.is_some()));
    });
}
fn buttons(m: u32, h: isize, l: isize) -> Option<Vec<Button>> {
    let bytes = unsafe { shared(h, l, 8192) };
    let Some(new) = bytes.as_deref().and_then(thumbs::read) else {
        puzzled(m, l, bytes.as_deref());
        return None;
    };
    THUMBS.with_borrow_mut(|all| {
        // Windows that are gone take theirs along.
        all.retain(|w, _| alive(*w));
        let own = all.entry(h).or_default();
        let list = &mut own.list;
        if m == BUTTONS || list.is_empty() {
            list.clone_from(&new);
        } else {
            thumbs::update(list, &new);
        }
        for t in new.iter().filter(|t| t.icon != 0) {
            // Now: the program may throw the icon away as soon as it has its answer.
            if let Some(p) = image::from_hicon(HICON(t.icon as usize as _)) {
                own.icons.insert(t.id, Arc::new(p));
            }
        }
        Some(own.buttons())
    })
}
impl Own {
    fn buttons(&self) -> Vec<Button> {
        let icon = |t: &Thumb| match t.bitmap {
            Some(n) => self.pictures.get(n as usize)?.clone(),
            None => self.icons.get(&t.id).cloned(),
        };
        // One without an icon and without words has nothing to show.
        let empty = |t: &Thumb| t.flags & 8 != 0 || t.tip.is_empty() && t.icon == 0 && t.bitmap.is_none();
        self.list.iter().map(|t| Button { id: t.id, name: t.tip.clone(), icon: icon(t), disabled: t.flags & (1 | 16) != 0, hidden: empty(t), closes: t.flags & 2 != 0 }).collect()
    }
}
/// The pictures for all buttons of a window. They may come before the buttons or after them.
fn pictures(h: isize, l: isize) -> Option<Vec<Button>> {
    const MOST: usize = 4 << 20;
    let bytes = unsafe { shared(h, l, MOST) }?;
    let new = unsafe { from_list(thumbs::pictures(&bytes)?) };
    THUMBS.with_borrow_mut(|all| {
        all.retain(|w, _| alive(*w));
        let own = all.entry(h).or_default();
        own.pictures = new;
        (!own.list.is_empty()).then(|| own.buttons())
    })
}
unsafe fn from_list(bytes: &[u8]) -> Vec<Option<Arc<Pixels>>> {
    unsafe {
        let Some(s) = SHCreateMemStream(Some(bytes)) else { return vec![] };
        let list = ImageList_Read(&s);
        if list.is_invalid() {
            return vec![];
        }
        let picture = |i| {
            let icon = ImageList_GetIcon(list, i, ILD_TRANSPARENT);
            let p = image::from_hicon(icon).map(Arc::new);
            let _ = DestroyIcon(icon);
            p
        };
        let all = (0..ImageList_GetImageCount(list).min(64)).map(picture).collect();
        let _ = ImageList_Destroy(Some(list));
        all
    }
}
/// Tell the program that one of its buttons was pressed.
pub fn press(h: isize, id: u32) {
    const CLICKED: usize = 0x1800;
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd(h), Some(&mut pid));
        // It may want to come forward.
        let _ = AllowSetForegroundWindow(pid);
        let _ = PostMessageW(Some(hwnd(h)), WM_COMMAND, WPARAM(id as usize & 0xffff | CLICKED << 16), LPARAM(0));
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let what = match m {
        AMOUNT | STATE => EAR.with_borrow_mut(|e| hear(&mut e.as_mut()?.1, m, w.0 as isize, l.0)).map(Mark::Progress),
        // Now: the program may throw the icon away as soon as it has its answer.
        PICTURE => Some(Mark::Picture((l.0 != 0).then(|| image::from_hicon(HICON(l.0 as _))).flatten())),
        BUTTONS | CHANGED => buttons(m, w.0 as isize, l.0).map(Mark::Buttons),
        PICTURES => pictures(w.0 as isize, l.0).map(Mark::Buttons),
        _ => None,
    };
    if let Some(what) = what {
        let post = EAR.with_borrow(|e| e.as_ref().map(|e| e.0.clone()));
        if let Some(p) = post {
            p(Said(w.0 as isize, what));
        }
    }
    unsafe {
        if m < WM_USER {
            return DefWindowProcW(h, m, w, l);
        }
        let real = REAL.load(Relaxed);
        if real == 0 {
            return LRESULT(0);
        }
        if !InSendMessage().as_bool() {
            let _ = PostMessageW(Some(hwnd(real)), m, w, l);
            return LRESULT(0);
        }
        let mut out = 0usize;
        SendMessageTimeoutW(hwnd(real), m, w, l, SMTO_ABORTIFHUNG, 500, Some(&mut out));
        LRESULT(out as isize)
    }
}

/// Explorer has a new window for its tasks whenever it starts again.
pub fn behind(real: HWND) {
    REAL.store(id(real), Relaxed);
}
/// The window to name instead. Lives on the thread that asks for it.
pub fn open(post: Post<Said>) -> Option<HWND> {
    unsafe {
        let hi = GetModuleHandleW(None).ok()?;
        let name = w!("ObarTasks");
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: name, ..Default::default() };
        RegisterClassW(&wc);
        EAR.set(Some((post, HashMap::new())));
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, name, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None).ok()?;
        for m in ALL {
            let _ = ChangeWindowMessageFilterEx(h, m, MSGFLT_ALLOW, None);
        }
        Some(h)
    }
}
pub fn close(h: HWND) {
    unsafe {
        let _ = DestroyWindow(h);
    }
    EAR.set(None);
}
/// Programs say it all again when their button is new. Explorer does the same after it has started again.
pub fn ask(windows: &[isize]) {
    unsafe {
        let new = RegisterWindowMessageW(w!("TaskbarButtonCreated"));
        for w in windows {
            let _ = PostMessageW(Some(hwnd(*w)), new, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn alive(h: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(h))).as_bool() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn progress_and_pictures_arrive_and_go_on() {
        unsafe extern "system" fn count(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            if m >= WM_USER {
                return LRESULT(7);
            }
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        let got: Arc<Mutex<Vec<String>>> = Default::default();
        let to = got.clone();
        let post: Post<Said> = Arc::new(move |Said(h, m)| {
            to.lock().unwrap().push(match m {
                Mark::Progress(p) => format!("{h} {p:?}"),
                Mark::Picture(p) => format!("{h} picture {}", p.is_some()),
                Mark::Buttons(b) => format!("{h} buttons {}", b.iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(" ")),
            })
        });
        let h = open(post).unwrap();
        unsafe {
            let hi = GetModuleHandleW(None).unwrap();
            let wc = WNDCLASSW { lpfnWndProc: Some(count), hInstance: hi.into(), lpszClassName: w!("ObarTestTasks"), ..Default::default() };
            RegisterClassW(&wc);
            let real = CreateWindowExW(WS_EX_TOOLWINDOW, w!("ObarTestTasks"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None).unwrap();
            behind(real);
            let send = |m, w: usize, l: isize| SendMessageW(h, m, Some(WPARAM(w)), Some(LPARAM(l))).0;
            send(AMOUNT, 5, 32767);
            send(AMOUNT, 5, 32800);
            send(STATE, 5, 8);
            send(STATE, 5, 0);
            send(STATE, 5, 0);
            send(PICTURE, 6, LoadIconW(None, IDI_WARNING).unwrap().0 as isize);
            send(PICTURE, 6, 0);
            // Buttons come through memory that both can see. `real` stands for the window of the program.
            // As long as what is read, so that nothing else of ours stands behind it.
            let mut one = vec![0u8; 8192];
            one[0] = 1;
            one[8..12].copy_from_slice(&14u32.to_le_bytes());
            one[12..16].copy_from_slice(&41u32.to_le_bytes());
            one[24..32].copy_from_slice(&(LoadIconW(None, IDI_WARNING).unwrap().0 as u64).to_le_bytes());
            for (i, u) in "Tắt micrô".encode_utf16().enumerate() {
                one[32 + i * 2..34 + i * 2].copy_from_slice(&u.to_le_bytes());
            }
            let memory = crate::tray::share(&one, std::process::id()).unwrap();
            send(BUTTONS, id(real) as usize, memory);
            behind(HWND::default());
            let _ = DestroyWindow(real);
        }
        close(h);
        let got = got.lock().unwrap();
        assert_eq!(got[..5], ["5 Run(0.5)", "5 Paused(0.5)", "5 None", "6 picture true", "6 picture false"]);
        assert!(got[5].ends_with("buttons Tắt micrô"), "{got:?}");
    }
}
