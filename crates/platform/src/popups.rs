//! Notifications that programs draw themselves instead of handing them to Windows: small windows in a corner of the
//! screen. Telegram does so unless told otherwise. What they say is only there as a picture, so a picture is passed on.
use crate::image::Pixels;
use crate::util::{file_stem, hwnd, id, process_path};
use crate::wins::{class, cloaked, foreground, pid};
use crate::Post;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug)]
pub struct Popup {
    pub hwnd: isize,
    pub exe: String,
    /// None if it would not be pictured.
    pub picture: Option<Pixels>,
    /// In device-independent pixels.
    pub size: (f32, f32),
    /// From a program for messages, so that is what it is about.
    pub message: bool,
    /// The same window as before, which has something else in it by now.
    pub again: bool,
}

/// Pass them on at all?
static WATCH: AtomicBool = AtomicBool::new(false);
/// Keep those of known programs out of sight, as ours are there instead?
static HIDE: AtomicBool = AtomicBool::new(false);
static POST: Mutex<Option<Post<Popup>>> = Mutex::new(None);
/// Those that are being looked at.
static BUSY: Mutex<Option<HashSet<isize>>> = Mutex::new(None);
/// On a window while it is out of sight, so that it can be found should this program end just then.
const MARK: PCWSTR = w!("ObarPopup");

pub fn start(post: Post<Popup>) {
    if let Ok(mut p) = POST.lock() {
        *p = Some(post);
    }
}
pub fn set(watch: bool, hide: bool) {
    WATCH.store(watch, Relaxed);
    HIDE.store(watch && hide, Relaxed);
}

/// Programs that are known to draw their own, by the start of their file's name. Only their windows are ever hidden:
/// with others, a small window in a corner may as well be a video somebody is watching.
const MESSENGERS: [&str; 17] =
    ["telegram", "ayugram", "kotatogram", "64gram", "nekogram", "materialgram", "forkgram", "unigram", "zalo", "viber", "wechat", "weixin", "line", "kakaotalk", "skype", "signal", "messenger"];
fn messenger(exe: &str) -> bool {
    let name = file_stem(exe).to_lowercase();
    MESSENGERS.iter().any(|m| if *m == "line" { name == "line" } else { name.starts_with(m) })
}
/// Parts of Windows with small windows of their own.
fn of_windows(exe: &str) -> bool {
    let exe = exe.to_lowercase();
    exe.is_empty() || exe.contains("\\windows\\") || exe.contains("\\steamapps\\")
}

/// Is it as large as a notification, and where they are: near the left or the right edge, towards a corner?
fn placed(r: RECT, work: RECT, scale: f32) -> bool {
    let dip = |v: i32| v as f32 / scale;
    let (w, h) = (dip(r.right - r.left), dip(r.bottom - r.top));
    if !(200.0..=520.0).contains(&w) || !(48.0..=260.0).contains(&h) {
        return false;
    }
    let inside = r.left >= work.left - 2 && r.right <= work.right + 2 && r.top >= work.top - 2 && r.bottom <= work.bottom + 2;
    let side = dip((r.left - work.left).min(work.right - r.right)) <= 40.0;
    let tall = (work.bottom - work.top).max(1);
    let middle = ((r.top + r.bottom) / 2 - work.top) as f32 / tall as f32;
    inside && side && !(0.45..=0.55).contains(&middle)
}
fn bounds(h: HWND) -> Option<(RECT, RECT, f32)> {
    let mut r = RECT::default();
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        GetWindowRect(h, &mut r).ok()?;
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool().then_some(())?;
        // The whole screen: the place of a taskbar that hides may or may not be taken off.
        Some((r, m.rcMonitor, GetDpiForWindow(h).max(96) as f32 / 96.0))
    }
}
fn there(h: HWND) -> bool {
    unsafe { IsWindow(Some(h)).as_bool() && IsWindowVisible(h).as_bool() }
}

/// A window was shown. Called for every one there is, so whatever is quickly ruled out comes first.
pub(crate) fn shown(h: HWND) {
    if !WATCH.load(Relaxed) {
        return;
    }
    let ex = unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32;
    if ex & WS_EX_TOPMOST.0 == 0 || unsafe { GetAncestor(h, GA_ROOT) } != h {
        return;
    }
    // Not something that a program puts into the list of windows.
    let style = unsafe { GetWindowLongW(h, GWL_STYLE) } as u32;
    if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0 && style & WS_CAPTION.0 == WS_CAPTION.0 {
        return;
    }
    let class = class(h);
    if matches!(class.as_str(), "#32768" | "tooltips_class32" | "SysShadow" | "IME" | "Xaml_WindowedPopupClass") || class.contains("ToolTip") || class.contains("PopupDropShadow") {
        return;
    }
    let key = id(h);
    if BUSY.lock().is_ok_and(|mut b| b.get_or_insert_default().insert(key)) {
        crate::util::thread("popup", move || {
            look(hwnd(key));
            if let Ok(mut b) = BUSY.lock() {
                b.get_or_insert_default().remove(&key);
            }
        });
    }
}

/// See what it is, pass its picture on, and keep it out of sight for as long as it is there.
fn look(h: HWND) {
    let process = pid(h);
    let exe = process_path(process).unwrap_or_default();
    let message = messenger(&exe);
    // What a program shows while somebody works with it is an answer to that: a menu, a list, a tip. Telegram also
    // tells of other chats then, and its notifications have a size that nothing else of it has.
    if of_windows(&exe)
        || pid(hwnd(foreground())) == process && !(message && bounds(h).is_some_and(|(r, _, _)| smooth_core::drawn::is_telegram((r.right - r.left) as usize, (r.bottom - r.top).max(0) as usize)))
    {
        return;
    }
    let post = POST.lock().ok().and_then(|p| p.clone());
    let Some(post) = post.filter(|_| WATCH.load(Relaxed)) else { return };
    let start = Instant::now();
    let mut sent: Option<Pixels> = None;
    let mut last: Option<Pixels> = None;
    let mut hidden = false;
    // Known programs only slide or fade in what is finished. So the first good look is enough to take it over, before
    // much of it was to be seen. Others are watched until nothing changes any more.
    let look_for = Duration::from_millis(if message { 1500 } else { 900 });
    while start.elapsed() < look_for && there(h) {
        std::thread::sleep(Duration::from_millis(if message && !hidden { 10 } else { 50 }));
        let Some((r, screen, scale)) = bounds(h) else { return };
        if !placed(r, screen, scale) || cloaked(h) {
            last = None;
            continue;
        }
        if !message && at_pointer(r, scale) {
            return;
        }
        // Off the screen if it cannot be had from the window, but not while it is still fading in.
        let screen_ok = !hidden && start.elapsed() > Duration::from_millis(350);
        let Some(p) = crate::shot::print(h, screen_ok).filter(|p| smooth_core::drawn::painted(&p.bgra)) else { continue };
        let is = |o: &Option<Pixels>| o.as_ref().is_some_and(|l| l.w == p.w && l.h == p.h && l.bgra == p.bgra);
        let size = (p.w as f32 / scale, p.h as f32 / scale);
        if message {
            // While it fades in the picture may be as faint as it is. The same twice, or no fading, and it is good.
            if sent.is_none() && !is(&last) && !solid(h) {
                last = Some(p);
                continue;
            }
            if !is(&sent) {
                post(Popup { hwnd: id(h), exe: exe.clone(), picture: Some(p.clone()), size, message, again: sent.is_some() });
                sent = Some(p);
            }
            if HIDE.load(Relaxed) && !hidden {
                cover(h, true);
                hidden = true;
            }
        } else if is(&last) {
            post(Popup { hwnd: id(h), exe, picture: Some(p), size, message, again: false });
            return;
        } else {
            last = Some(p);
        }
    }
    if !message {
        // Never at rest, but there: the last look will do.
        if let (Some(p), Some((_, _, scale)), true) = (last, bounds(h), there(h)) {
            let size = (p.w as f32 / scale, p.h as f32 / scale);
            post(Popup { hwnd: id(h), exe, picture: Some(p), size, message, again: false });
        }
        return;
    }
    if sent.is_none() {
        // No picture to be had. That there is a message is said all the same, once and not in two places.
        if !there(h) || !bounds(h).is_some_and(|(r, screen, scale)| placed(r, screen, scale)) || cloaked(h) {
            return;
        }
        post(Popup { hwnd: id(h), exe, picture: None, size: (0.0, 0.0), message, again: false });
    }
    while there(h) {
        let want = HIDE.load(Relaxed);
        // The program may have given it a shape of its own meanwhile, and with that brought it back.
        if want != hidden || want && !covered(h) {
            cover(h, want);
            hidden = want;
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    // Some programs show the same window again the next time.
    if hidden {
        cover(h, false);
    }
}
fn solid(h: HWND) -> bool {
    unsafe {
        if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 == 0 {
            return true;
        }
        let (mut alpha, mut flags) = (0u8, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
        GetLayeredWindowAttributes(h, None, Some(&mut alpha), Some(&mut flags)).is_ok() && (flags.0 & LWA_ALPHA.0 == 0 || alpha > 250)
    }
}
fn covered(h: HWND) -> bool {
    unsafe {
        let g = CreateRectRgn(0, 0, 0, 0);
        let kind = GetWindowRgn(h, g);
        let _ = DeleteObject(g.into());
        kind == NULLREGION
    }
}
/// Something that opened where the pointer is was most likely called by it.
fn at_pointer(r: RECT, scale: f32) -> bool {
    let (x, y) = crate::util::cursor();
    let near = (60.0 * scale) as i32;
    x >= r.left - near && x <= r.right + near && y >= r.top - near && y <= r.bottom + near
}
/// Leave nothing of it to be seen, or all. Its opacity is not touched: the program itself changes that all the time.
fn cover(h: HWND, on: bool) {
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            return;
        }
        if on {
            let _ = SetPropW(h, MARK, Some(HANDLE(1 as _)));
            let none = CreateRectRgn(0, 0, 0, 0);
            // From here on the region belongs to the window, unless it was refused.
            if SetWindowRgn(h, Some(none), true) == 0 {
                let _ = DeleteObject(none.into());
                let _ = RemovePropW(h, MARK);
            }
        } else {
            let _ = SetWindowRgn(h, None, true);
            let _ = RemovePropW(h, MARK);
        }
    }
}
/// Bring back what a copy that ended has left out of sight.
pub fn give_back() {
    unsafe extern "system" fn one(h: HWND, _: LPARAM) -> BOOL {
        if unsafe { !GetPropW(h, MARK).is_invalid() } {
            cover(h, false);
        }
        true.into()
    }
    let _ = unsafe { EnumWindows(Some(one), LPARAM(0)) };
}
/// Click on it, for the program to open what it is about. `false` when it is gone.
pub fn press(h: isize) -> bool {
    let w = hwnd(h);
    let mut r = RECT::default();
    unsafe {
        if !there(w) || GetClientRect(w, &mut r).is_err() {
            return false;
        }
        crate::wins::let_forward();
        // In the middle: a button to close or to answer is at the edges.
        let at = LPARAM(((r.bottom / 2) << 16 | (r.right / 2) & 0xFFFF) as isize);
        let _ = PostMessageW(Some(w), WM_MOUSEMOVE, WPARAM(0), at);
        PostMessageW(Some(w), WM_LBUTTONDOWN, WPARAM(1), at).is_ok() && PostMessageW(Some(w), WM_LBUTTONUP, WPARAM(0), at).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_small_windows_near_a_corner_count() {
        let screen = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let at = |x: i32, y: i32, w: i32, h: i32| placed(RECT { left: x, top: y, right: x + w, bottom: y + h }, screen, 1.0);
        // Telegram, bottom right, and a second one above it.
        assert!(at(1594, 996, 320, 78));
        assert!(at(1594, 912, 320, 78));
        // Top right and bottom left.
        assert!(at(1590, 10, 320, 100) && at(10, 960, 320, 100));
        // The button that hides all of them, a dialog in the middle, a large window, one still outside.
        assert!(!at(1594, 960, 320, 36));
        assert!(!at(800, 500, 320, 100));
        assert!(!at(1400, 600, 500, 460));
        assert!(!at(1900, 990, 320, 78));
        // The same at 150 %.
        assert!(placed(RECT { left: 1431, top: 954, right: 1911, bottom: 1071 }, screen, 1.5));
    }
    #[test]
    fn messengers_are_known_by_their_file() {
        assert!(messenger(r"C:\Users\a\AppData\Roaming\Telegram Desktop\Telegram.exe"));
        assert!(messenger(r"C:\Users\a\AppData\Local\Programs\Zalo\Zalo.exe"));
        assert!(messenger(r"C:\LINE\bin\LINE.exe") && !messenger(r"C:\x\LineageOS.exe"));
        assert!(!messenger(r"C:\Program Files\Google\Chrome\Application\chrome.exe"));
        assert!(of_windows(r"C:\Windows\explorer.exe") && of_windows("") && !of_windows(r"C:\x\Telegram.exe"));
    }
    /// A window of our own stands in for one of a program: painted, passed on as a picture, hidden and shown again.
    #[test]
    fn a_window_can_be_covered_and_brought_back() {
        unsafe {
            let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("Static"), w!("x"), WS_POPUP | WS_VISIBLE, 100, 100, 320, 80, None, None, None, None).unwrap();
            let visible = || !covered(h);
            assert!(visible());
            cover(h, true);
            assert!(!visible() && !GetPropW(h, MARK).is_invalid());
            give_back();
            assert!(visible() && GetPropW(h, MARK).is_invalid());
            assert!(press(id(h)));
            let _ = DestroyWindow(h);
            assert!(!press(id(h)));
        }
    }
}
