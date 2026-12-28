// Ported from Lucent (https://github.com/Ayoub-Yone/Lucent-Obsidian), Copyright (c) 2026 Ayoub-Yone,
// used under the MIT License; see NOTICE.md. Changed to stand on its own.
//! How a window goes to the bar and comes back. The whole window is one DWM thumbnail in a short-lived overlay on
//! top, composited by DWM on the GPU (no pixel copy, live content). Windows' own animation is turned off for that
//! window meanwhile (`DWMWA_TRANSITIONS_FORCEDISABLED`, restored afterwards).

use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use std::sync::LazyLock as Lazy;
use windows::core::{w, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmFlush, DwmGetWindowAttribute, DwmRegisterThumbnail, DwmSetWindowAttribute, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_TRANSITIONS_FORCEDISABLED,
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetWindowPlacement, GetWindowRect, IsIconic, PeekMessageW, RegisterClassW, 
    ShowWindow, TranslateMessage, HTTRANSPARENT, MSG, PM_REMOVE, SW_SHOWNOACTIVATE, WINDOWPLACEMENT, WM_NCHITTEST, WNDCLASSW, WPF_RESTORETOMAXIMIZED,
    WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

/// How long a window is on its way, in milliseconds.
static LENGTH_MS: AtomicU32 = AtomicU32::new(350);
/// Freeze frame after a restore: held while the app presents its first frames, then faded out.
const HOLD: Duration = Duration::from_millis(100);
const FADE: Duration = Duration::from_millis(120);
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    /// Smaller about its middle, and fading.
    Pop,
    /// A little toward the bar, and fading.
    Glide,
}

static STYLE: AtomicU8 = AtomicU8::new(0);

fn style() -> Style {
    match STYLE.load(Ordering::Relaxed) {
        1 => Style::Glide,
        _ => Style::Pop,
    }
}
fn length(restoring: bool) -> u64 {
    let ms = LENGTH_MS.load(Ordering::Relaxed) as u64;
    // Coming back takes a touch longer.
    if restoring {
        ms * 108 / 100
    } else {
        ms
    }
}

/// Screen rectangle in physical pixels, as floats for the animation maths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rf {
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
}

impl Rf {
    pub fn from_rect(r: RECT) -> Self {
        Rf { l: r.left as f32, t: r.top as f32, r: r.right as f32, b: r.bottom as f32 }
    }
}

/// Zero velocity and acceleration at both ends.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (x * (6.0 * x - 15.0) + 10.0)
}

/// Where the window is at `p` (0 = as it is, 1 = gone) and how much of it is seen. Eased on `p²`: it leaves gently
/// and lands softly.
fn layout(style: Style, win: Rf, icon: Rf, p: f32) -> (Rf, u8) {
    let q = p * p;
    let (cx, cy, w, h) = ((win.l + win.r) / 2.0, (win.t + win.b) / 2.0, win.r - win.l, win.b - win.t);
    let at = match style {
        Style::Pop => {
            let s = 1.0 - 0.08 * q;
            Rf { l: cx - 0.5 * w * s, t: cy - 0.5 * h * s, r: cx + 0.5 * w * s, b: cy + 0.5 * h * s }
        }
        Style::Glide => {
            let toward = if (icon.t + icon.b) / 2.0 >= cy { 1.0 } else { -1.0 };
            let dy = toward * 0.18 * h * q;
            Rf { t: win.t + dy, b: win.b + dy, ..win }
        }
    };
    (at, (255.0 * (1.0 - q)).round() as u8)
}

static BUSY: Lazy<Mutex<HashSet<isize>>> = Lazy::new(|| Mutex::new(HashSet::new()));

/// Minimize `hwnd` into `icon` (screen px). Returns at once; the animation runs on its own thread.
pub fn minimize(hwnd: HWND, icon: RECT) {
    if cut_short(hwnd) {
        return minimize_window(hwnd);
    }
    let style = style();
    let Some(win) = visible_bounds(hwnd) else {
        return minimize_window(hwnd);
    };
    note_place(hwnd);
    spawn(hwnd, move |h| {
        set_transitions(h, false);
        let Some(overlay) = Overlay::new(h, win, Rf::from_rect(icon), style) else {
            minimize_window(h);
            set_transitions(h, true);
            return;
        };
        overlay.frame(0.0);
        overlay.show();
        minimize_window(h);
        // An elevated window gets a posted command: it minimizes a few ms later.
        if wait_iconic(h) {
            overlay.run(h, length(false), false);
        }
        set_transitions(h, true);
    });
}

/// Windows whose animation has been overtaken: something else is wanted of them by now.
static CUT: Lazy<Mutex<HashSet<isize>>> = Lazy::new(|| Mutex::new(HashSet::new()));

/// If `hwnd` is on its way, end that at once, for the next thing to be done without an animation.
fn cut_short(hwnd: HWND) -> bool {
    let key = hwnd.0 as isize;
    let busy = BUSY.lock().contains(&key);
    if busy {
        CUT.lock().insert(key);
    }
    busy
}
/// Is there still a window to show the animation of? It may be closed at any moment.
fn goes_on(hwnd: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IsWindow, IsWindowVisible};
    let there = unsafe { IsWindow(Some(hwnd)).as_bool() && IsWindowVisible(hwnd).as_bool() && (IsIconic(hwnd).as_bool() || !crate::wins::cloaked(hwnd)) };
    there && !CUT.lock().contains(&(hwnd.0 as isize))
}

/// Waits up to 500 ms for `hwnd` to be minimized. False on timeout.
fn wait_iconic(hwnd: HWND) -> bool {
    let deadline = Instant::now() + Duration::from_millis(500);
    while unsafe { !IsIconic(hwnd).as_bool() } {
        if Instant::now() > deadline || !goes_on(hwnd) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    true
}

// Both also reach the windows of programs that run as administrator.
fn minimize_window(hwnd: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SC_MINIMIZE, SW_MINIMIZE, WM_SYSCOMMAND};
    unsafe {
        let _ = ShowWindow(hwnd, SW_MINIMIZE);
        if !IsIconic(hwnd).as_bool() {
            let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
        }
    }
}
fn restore_window(hwnd: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{SwitchToThisWindow, SW_RESTORE};
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        if IsIconic(hwnd).as_bool() {
            SwitchToThisWindow(hwnd, true);
        }
    }
}

/// Restore `hwnd` out of `icon`, then focus it with `focus`.
pub fn restore(hwnd: HWND, icon: RECT, focus: fn(HWND)) {
    if cut_short(hwnd) {
        restore_window(hwnd);
        return focus(hwnd);
    }
    let style = style();
    let Some(win) = noted_place(hwnd).map(|p| p.at).or_else(|| restored_bounds(hwnd)) else {
        restore_window(hwnd);
        return focus(hwnd);
    };
    spawn(hwnd, move |h| {
        set_transitions(h, false); // refused for elevated windows, which Windows does not animate here
        let Some(overlay) = Overlay::new(h, win, Rf::from_rect(icon), style) else {
            restore_window(h);
            focus(h);
            set_transitions(h, true);
            return;
        };
        overlay.frame(1.0);
        overlay.show();
        if !overlay.run(h, length(true), true) {
            set_transitions(h, true);
            return;
        }
        // Hand-off. The overlay is live: once restored, many apps (Chromium, UWP, flip-model) present
        // nothing for a few frames, and the overlay would go empty with them. So the
        // landed frame is frozen into a still picture, the window is restored under it, and the
        // picture fades out once the app has had time to present.
        let freeze = Freeze::capture(&win);
        drop(overlay);
        restore_window(h);
        focus(h);
        if let Some(freeze) = freeze {
            freeze.hold_and_fade(HOLD, FADE, &|| goes_on(h) && unmoved(h, win));
        }
        set_transitions(h, true);
    });
}

// ---------------------------------------------------------------------------------------------
// Where windows are
// ---------------------------------------------------------------------------------------------

/// The apps on the bar of each screen: where a window goes that has no icon of its own there yet.
static HOMES: Lazy<Mutex<Vec<(isize, RECT)>>> = Lazy::new(|| Mutex::new(Vec::new()));

pub fn set_homes(homes: Vec<(isize, RECT)>) {
    *HOMES.lock() = homes;
}
fn home_of(h: HWND) -> Option<RECT> {
    use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
    let monitor = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize };
    let homes = HOMES.lock();
    homes.iter().find(|x| x.0 == monitor).or(homes.first()).map(|x| x.1)
}

/// Where a window was seen last, exactly: its visible frame, that frame within the whole window, and how it was
/// placed. Once it is minimized all this can only be guessed, and a guess that is off by a few pixels looks as if the
/// window changed its size at the end of its way.
#[derive(Clone, Copy)]
struct Place {
    at: Rf,
    frame: (f32, f32, f32, f32),
    placed: Option<([i32; 4], bool)>,
}
/// Where the window is when it is neither minimized nor maximized, and whether it is (or comes back) maximized.
fn placement(hwnd: HWND) -> Option<([i32; 4], bool)> {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowPlacement, IsIconic, SW_SHOWMAXIMIZED, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED};
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe { GetWindowPlacement(hwnd, &mut p).ok()? };
    let large = if unsafe { IsIconic(hwnd).as_bool() } { p.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0 } else { p.showCmd == SW_SHOWMAXIMIZED.0 as u32 };
    let r = p.rcNormalPosition;
    Some(([r.left, r.top, r.right, r.bottom], large))
}

/// Not placed anew between the two.
fn same_placing(then: Option<([i32; 4], bool)>, now: Option<([i32; 4], bool)>) -> bool {
    // Some windows only tell the place far off the screen where minimized ones are parked. That says nothing new.
    now.is_none_or(|(r, _)| r[0] <= -30_000 && r[1] <= -30_000) || then == now
}
static PLACES: Lazy<Mutex<Vec<(isize, Place)>>> = Lazy::new(|| Mutex::new(Vec::new()));

fn note_place(h: HWND) {
    let (Some(at), Some(frame)) = (visible_bounds(h), source_frame(h)) else { return };
    let place = Place { at, frame, placed: placement(h) };
    let mut all = PLACES.lock();
    all.retain(|(k, _)| *k != h.0 as isize);
    all.push((h.0 as isize, place));
    if all.len() > 200 {
        all.remove(0);
    }
}
/// The place of a minimized window, if it has not been placed anew since it was noted.
fn noted_place(h: HWND) -> Option<Place> {
    let place = PLACES.lock().iter().find(|(k, _)| *k == h.0 as isize)?.1;
    same_placing(place.placed, placement(h)).then_some(place)
}
/// The invisible border around a window that can be resized, on each side but the top.
fn border(h: HWND) -> f32 {
    use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows::Win32::UI::WindowsAndMessaging::{SM_CXPADDEDBORDER, SM_CXSIZEFRAME};
    unsafe {
        let dpi = GetDpiForWindow(h).max(96);
        // One line of it is drawn.
        (GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) - 1).max(0) as f32
    }
}

/// Is it still where the picture of it was taken? To a pixel or two.
fn near(a: Rf, b: Rf) -> bool {
    [a.l - b.l, a.t - b.t, a.r - b.r, a.b - b.b].iter().all(|d| d.abs() <= 2.0)
}
/// Not moved or resized since. Nothing is known of a minimized one, which is as expected.
fn unmoved(h: HWND, at: Rf) -> bool {
    visible_bounds(h).is_none_or(|now| near(now, at))
}
/// Note where a window is once it has settled, so that a program minimizing itself comes back to the right place too.
pub fn warm(h: isize) {
    if !ON.load(Ordering::SeqCst) || held_back() {
        return;
    }
    crate::util::thread("flight-place", move || {
        std::thread::sleep(Duration::from_millis(700));
        let w = HWND(h as *mut core::ffi::c_void);
        if crate::wins::foreground() != h || crate::wins::hung(h) || held_back() || BUSY.lock().contains(&h) {
            return;
        }
        note_place(w);
    });
}

/// False when it could not be started.
fn spawn(hwnd: HWND, job: impl FnOnce(HWND) + Send + 'static) -> bool {
    let key = hwnd.0 as isize;
    if !BUSY.lock().insert(key) {
        return false; // on its way already: a double click is ignored
    }
    let run = move || {
        // Frames must not wait behind the bar's own work.
        unsafe {
            use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        }
        // Also when the job panics, or the window would never be animated again.
        struct Done(isize);
        impl Drop for Done {
            fn drop(&mut self) {
                CUT.lock().remove(&self.0);
                BUSY.lock().remove(&self.0);
            }
        }
        let _done = Done(key);
        job(HWND(key as *mut core::ffi::c_void));
    };
    if std::thread::Builder::new().name("flight".into()).spawn(run).is_err() {
        BUSY.lock().remove(&key);
        return false;
    }
    true
}

/// Turns Windows' own minimize / restore transition off (`false`) or back on for `hwnd`. Never
/// sleeps: it is re-enabled once the animation has finished.
/// False when Windows refuses (an elevated window, from this non-elevated process).
fn set_transitions(hwnd: HWND, enabled: bool) -> bool {
    let v = BOOL::from(!enabled);
    unsafe { DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, &v as *const BOOL as _, size_of::<BOOL>() as u32) }.is_ok()
}

/// Visible frame (no invisible resize borders) of a shown window.
fn visible_bounds(hwnd: HWND) -> Option<Rf> {
    visible_rect(hwnd).map(Rf::from_rect)
}
pub(crate) fn visible_rect(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        if IsIconic(hwnd).as_bool() {
            return None;
        }
        DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as _, size_of::<RECT>() as u32).ok()?;
    }
    sane(Rf::from_rect(r)).map(|_| r)
}

/// Where a minimized window comes back: its restore rectangle, or its monitor's work area if it was maximized.
fn restored_bounds(hwnd: HWND) -> Option<Rf> {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe {
        GetWindowPlacement(hwnd, &mut wp).ok()?;
        let normal = wp.rcNormalPosition; // workspace coordinates
        let mon = MonitorFromRect(&normal, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return None;
        }
        if wp.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0 {
            return sane(Rf::from_rect(mi.rcWork));
        }
        let (dx, dy) = ((mi.rcWork.left - mi.rcMonitor.left) as f32, (mi.rcWork.top - mi.rcMonitor.top) as f32);
        let r = Rf::from_rect(normal);
        let b = border(hwnd);
        sane(Rf { l: r.l + dx + b, t: r.t + dy, r: r.r + dx - b, b: r.b + dy - b })
    }
}

fn sane(r: Rf) -> Option<Rf> {
    (r.r - r.l >= 40.0 && r.b - r.t >= 40.0 && r.r - r.l < 20_000.0 && r.b - r.t < 20_000.0).then_some(r)
}

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// Registers the click-through overlay class once (the overlay and the frozen picture share it).
fn register_class() -> bool {
    static CLASS: Lazy<bool> = Lazy::new(|| unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(overlay_proc), hInstance: instance.into(), lpszClassName: w!("ObarFlight"), ..Default::default() }) != 0
    });
    *CLASS
}

struct Overlay {
    hwnd: HWND,
    thumb: isize,
    origin: (f32, f32),
    win: Rf,
    icon: Rf,
    style: Style,
    /// Source size in thumbnail coordinates (the source window's rect, borders included).
    src_frame: (f32, f32, f32, f32),
}

/// Visible frame of a shown window inside its thumbnail source (the window rect, invisible borders
/// included): (x, y, w, h). None while minimized, where that rect is meaningless.
fn source_frame(source: HWND) -> Option<(f32, f32, f32, f32)> {
    let mut wr = RECT::default();
    let mut fr = RECT::default();
    unsafe {
        if IsIconic(source).as_bool() {
            return None;
        }
        GetWindowRect(source, &mut wr).ok()?;
        DwmGetWindowAttribute(source, DWMWA_EXTENDED_FRAME_BOUNDS, &mut fr as *mut RECT as _, size_of::<RECT>() as u32).ok()?;
    }
    Some(((fr.left - wr.left) as f32, (fr.top - wr.top) as f32, (fr.right - fr.left) as f32, (fr.bottom - fr.top) as f32))
}

impl Overlay {
    fn new(source: HWND, win: Rf, icon: Rf, style: Style) -> Option<Self> {
        if !register_class() {
            return None;
        }
        // Only as large as the way it goes: other programs get no clicks through it.
        let end = layout(style, win, icon, 1.0).0;
        let (l, t) = (win.l.min(end.l).floor(), win.t.min(end.t).floor());
        let (r, b) = (win.r.max(end.r).ceil(), win.b.max(end.b).ceil());
        let frame = source_frame(source).or_else(|| noted_place(source).map(|p| p.frame)).unwrap_or_else(|| (border(source), 0.0, win.r - win.l, win.b - win.t));
        unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP,
                w!("ObarFlight"),
                w!(""),
                WS_POPUP,
                l as i32,
                t as i32,
                (r - l) as i32,
                (b - t) as i32,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()?;
            let Ok(thumb) = DwmRegisterThumbnail(hwnd, source) else {
                let _ = DestroyWindow(hwnd);
                return None;
            };
            Some(Overlay { hwnd, thumb, origin: (l, t), win, icon, style, src_frame: frame })
        }
    }

    fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            let _ = DwmFlush();
        }
    }

    fn frame(&self, p: f32) {
        let (fx, fy, fw, fh) = self.src_frame;
        let (ox, oy) = self.origin;
        let (at, alpha) = layout(self.style, self.win, self.icon, p);
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: RECT { left: (at.l - ox).round() as i32, top: (at.t - oy).round() as i32, right: (at.r - ox).round() as i32, bottom: (at.b - oy).round() as i32 },
            rcSource: RECT { left: fx as i32, top: fy.round() as i32, right: (fx + fw) as i32, bottom: (fy + fh).round() as i32 },
            opacity: alpha,
            fVisible: true.into(),
            fSourceClientAreaOnly: false.into(),
        };
        unsafe {
            let _ = DwmUpdateThumbnailProperties(self.thumb, &props);
        }
    }

    /// Runs the animation to its end, vsynced on DWM (`reverse`: icon -> window).
    fn run(&self, of: HWND, ms: u64, reverse: bool) -> bool {
        run_frames(|| goes_on(of), ms, reverse, |p| self.frame(p))
    }
}

/// Calls `draw(p)` once per DWM frame until the animation ends (`reverse`: p runs 1 -> 0).
/// False when it was not finished, because `on` said so.
fn run_frames(on: impl Fn() -> bool, ms: u64, reverse: bool, draw: impl Fn(f32)) -> bool {
    {
        let start = Instant::now();
        let total = Duration::from_millis(ms);
        let mut last_cost = Duration::from_millis(2);
        loop {
            if !on() {
                return false;
            }
            // Sample the animation at the vblank this frame will actually be shown on: the first one
            // after the updates are sent (last frame's cost + margin), not the moment the loop woke
            // up; that drifts by a few ms per frame and reads as micro-stutter.
            let lead = last_cost + Duration::from_micros(500);
            let shown_at = next_vblank(lead).map_or_else(|| start.elapsed(), |at| at.saturating_duration_since(start));
            let k = (shown_at.as_secs_f32() / total.as_secs_f32()).min(1.0);
            let t = Instant::now();
            draw(if reverse { 1.0 - k } else { k });
            let cost = t.elapsed();
            // Decaying peak, not the last cost: one cheap frame after a heavy one aimed at a vblank the next
            // heavy frame missed, so the sampled time jumped back and forth (read as lag).
            last_cost = cost.max(last_cost.mul_f32(0.85));
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(16));
                }
            }
            if k >= 1.0 {
                return true;
            }
        }
    }
}

fn timing() -> Option<windows::Win32::Graphics::Dwm::DWM_TIMING_INFO> {
    use windows::Win32::Graphics::Dwm::{DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
    let mut info = DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut info) }.ok().map(|_| info)
}

/// The first vblank at least `lead` from now, as an `Instant` (DWM reports QPC ticks).
fn next_vblank(lead: Duration) -> Option<Instant> {
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    let info = timing()?;
    let (mut now, mut freq) = (0i64, 0i64);
    unsafe {
        QueryPerformanceCounter(&mut now).ok()?;
        QueryPerformanceFrequency(&mut freq).ok()?;
    }
    let period = info.qpcRefreshPeriod as i64;
    if freq <= 0 || period <= 0 {
        return None;
    }
    let ready = now + (lead.as_nanos() as i128 * freq as i128 / 1_000_000_000) as i64;
    let mut vblank = info.qpcVBlank as i64;
    while vblank <= ready {
        vblank += period;
    }
    Some(Instant::now() + Duration::from_nanos(((vblank - now) as i128 * 1_000_000_000 / freq as i128) as u64))
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.thumb);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Title-bar minimize button
// ---------------------------------------------------------------------------------------------

/// The icon on the bar of every window there, in screen px.
static ICONS: Lazy<Mutex<std::collections::HashMap<isize, RECT>>> = Lazy::new(|| Mutex::new(std::collections::HashMap::new()));
/// Window whose minimize button is being pressed (set on button down, checked on button up).
static PRESSED: Lazy<Mutex<Option<isize>>> = Lazy::new(|| Mutex::new(None));

/// How sure the hook is that a press is on a minimize button.
#[derive(Clone, Copy, PartialEq, Debug)]
enum MinButton {
    /// The window said so (`HTMINBUTTON`): the overlay can go up before the app even minimizes.
    Reported,
    /// The window draws its own buttons and answers "client" (Windows Terminal, Task Manager,
    /// Electron apps): the press is in the usual minimize slot, so only a real minimize counts.
    Slot,
}

/// Could `(x, y)` be the minimize button of a window that draws its own caption buttons (answers "client")?
/// Any press in the top 40 px over the right-hand button group (four 46 px buttons at 100 %), except the
/// outermost 46 px (close). Button sizes vary (Riot Client: ~36 px, minimize second from the right), and a
/// wrong guess costs nothing: the animation only runs if the window really goes iconic within 500 ms.
fn in_min_slot(frame: RECT, x: i32, y: i32, scale: f32) -> bool {
    let px = |v: f32| (v * scale).round() as i32;
    y >= frame.top && y < frame.top + px(40.0) && x >= frame.right - px(4.0 * 46.0) && x < frame.right - px(46.0)
}

pub fn set_icon_rects(rects: impl IntoIterator<Item = (isize, RECT)>) {
    *ICONS.lock() = rects.into_iter().collect();
}

/// `WM_NCHITTEST` answer for a click on a window's own minimize button.
const HTMINBUTTON: usize = 8;

/// Hook thread id: 0 = no hook, `HOOK_STARTING` = spawned, not running yet.
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
const HOOK_STARTING: u32 = u32::MAX;

/// Low-level mouse hook on its own thread: a click on a listed window's minimize button turns
/// Windows' transition off for that window *before* the app gets the click, so that this one replaces it.
/// The hook only reads: every event is passed on unchanged, and it never blocks (`try_lock`, a 25 ms
/// abort-if-hung hit test, and only for presses near a listed window's top-right corner).
/// It exists only while the animation is on. Idempotent.
fn set_title_bar_hook(enabled: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
    if !enabled {
        let tid = HOOK_THREAD.swap(0, Ordering::SeqCst);
        if tid != 0 && tid != HOOK_STARTING {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        *PRESSED.lock() = None;
        return;
    }
    if HOOK_THREAD.compare_exchange(0, HOOK_STARTING, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return;
    }
    let spawned = std::thread::Builder::new().name("minbutton".into()).spawn(|| unsafe {
        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, SetWindowsHookExW, UnhookWindowsHookEx, PM_NOREMOVE, WH_MOUSE_LL, WM_USER};
        // A message queue must exist before anyone can post WM_QUIT to this thread.
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
        let tid = GetCurrentThreadId();
        if HOOK_THREAD.compare_exchange(HOOK_STARTING, tid, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return; // turned off before it started
        }
        let instance = GetModuleHandleW(None).unwrap_or_default();
        if let Ok(hook) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), Some(instance.into()), 0) {
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = UnhookWindowsHookEx(hook);
        }
        let _ = HOOK_THREAD.compare_exchange(tid, 0, Ordering::SeqCst, Ordering::SeqCst);
    });
    if spawned.is_err() {
        HOOK_THREAD.store(0, Ordering::SeqCst);
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, HC_ACTION, MSLLHOOKSTRUCT, WM_LBUTTONDOWN, WM_LBUTTONUP};
    if code == HC_ACTION as i32 && (wp.0 as u32 == WM_LBUTTONDOWN || wp.0 as u32 == WM_LBUTTONUP) {
        let info = unsafe { &*(lp.0 as *const MSLLHOOKSTRUCT) };
        let target = min_button_under(info.pt);
        if wp.0 as u32 == WM_LBUTTONDOWN {
            *PRESSED.lock() = target.map(|(h, _, _)| h.0 as isize);
        } else if let Some(pressed) = PRESSED.lock().take() {
            // A real click: pressed and released on the same window's minimize button.
            if let Some((hwnd, icon, kind)) = target.filter(|(h, _, _)| h.0 as isize == pressed) {
                on_minimize_click(hwnd, icon, kind);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

/// The listed top-level window whose minimize button is under `pt`, with its icon on the bar.
fn min_button_under(pt: windows::Win32::Foundation::POINT) -> Option<(HWND, RECT, MinButton)> {
    use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, SendMessageTimeoutW, WindowFromPoint, GA_ROOT, SMTO_ABORTIFHUNG, WM_NCHITTEST};
    // The bar is behind a full-screen app: nothing goes there (the overlay would draw over the game).
    // A hidden bar keeps its resting icon rects: the window lands where the bar comes back.
    if held_back() {
        return None;
    }
    unsafe {
        let under = WindowFromPoint(pt);
        let root = GetAncestor(under, GA_ROOT);
        let known = ICONS.try_lock()?.get(&(root.0 as isize)).copied();
        let icon = match known {
            Some(r) => r,
            // So new that the bar has not drawn its icon yet.
            None if crate::wins::on_taskbar(root) => home_of(root)?,
            None => return None,
        };
        // Caption buttons sit in the top-right corner: skip the hit test for every other click.
        let mut frame = RECT::default();
        DwmGetWindowAttribute(root, DWMWA_EXTENDED_FRAME_BOUNDS, &mut frame as *mut RECT as _, size_of::<RECT>() as u32).ok()?;
        if pt.y - frame.top > 96 || frame.right - pt.x > 480 {
            return None;
        }
        let xy = ((pt.y as u16 as u32) << 16 | pt.x as u16 as u32) as isize;
        let hit = |h: HWND| {
            let mut out = 0usize;
            let sent = SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), LPARAM(xy), SMTO_ABORTIFHUNG, 25, Some(&mut out));
            sent.0 != 0 && out == HTMINBUTTON
        };
        // The window right under the cursor first: WinUI / UWP title bars answer from a child window.
        if (under != root && hit(under)) || hit(root) {
            return Some((root, icon, MinButton::Reported));
        }
        let scale = windows::Win32::UI::HiDpi::GetDpiForWindow(root).max(96) as f32 / 96.0;
        in_min_slot(frame, pt.x, pt.y, scale).then_some((root, icon, MinButton::Slot))
    }
}

/// Called from the hook, before the app sees the button release: transition off now (synchronous),
/// and the animation starts once the window is minimized. If it is not minimized within 500 ms (the app
/// cancelled, or a `Slot` guess was wrong), the transition is turned back on and nothing else happens.
fn on_minimize_click(hwnd: HWND, icon: RECT, kind: MinButton) {
    let Some(win) = visible_bounds(hwnd) else { return };
    note_place(hwnd);
    let style = style();
    set_transitions(hwnd, false); // refused for elevated windows, which Windows does not animate here
    spawn(hwnd, move |h| {
        let Some(overlay) = Overlay::new(h, win, Rf::from_rect(icon), style) else {
            set_transitions(h, true);
            return;
        };
        // A reported button: the overlay goes up at once as an exact live copy, so the window never
        // leaves a gap. A slot guess: only once it is really minimized (the overlay is not
        // click-through for other apps, and a wrong guess must not eat the next clicks).
        if kind == MinButton::Reported {
            overlay.frame(0.0);
            overlay.show();
        }
        if !wait_iconic(h) {
            set_transitions(h, true);
            return;
        }
        if kind == MinButton::Slot {
            overlay.frame(0.0);
            overlay.show();
        }
        overlay.run(h, length(false), false);
        set_transitions(h, true);
    });
}

/// A still picture of a screen rectangle in a click-through, top-most layered window: bridges the
/// frames between the last frame and the restored app's first present.
struct Freeze {
    hwnd: HWND,
}

impl Freeze {
    fn capture(area: &Rf) -> Option<Self> {
        use windows::Win32::Foundation::{POINT, SIZE};
        use windows::Win32::Graphics::Gdi::{
            BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject, AC_SRC_OVER, BLENDFUNCTION, CAPTUREBLT, SRCCOPY,
        };
        use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA, WS_EX_LAYERED};
        let (l, t) = (area.l.round() as i32, area.t.round() as i32);
        let (w, h) = ((area.r - area.l).round() as i32, (area.b - area.t).round() as i32);
        if w <= 0 || h <= 0 {
            return None;
        }
        unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            // Same class as the overlay (registered by Overlay::new, which always runs first).
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                w!("ObarFlight"),
                w!(""),
                WS_POPUP,
                l,
                t,
                w,
                h,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()?;
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(mem, bmp.into());
            // The composed screen there is the landed overlay: the window's last picture where it returns.
            let copied = BitBlt(mem, 0, 0, w, h, Some(screen), l, t, SRCCOPY | CAPTUREBLT).is_ok();
            // Constant alpha only (AlphaFormat 0): BitBlt leaves the alpha channel at 0.
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 0 };
            let shown = copied
                && UpdateLayeredWindow(hwnd, Some(screen), Some(&POINT { x: l, y: t }), Some(&SIZE { cx: w, cy: h }), Some(mem), Some(&POINT::default()), Default::default(), Some(&blend), ULW_ALPHA)
                    .is_ok();
            SelectObject(mem, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            if !shown {
                let _ = DestroyWindow(hwnd);
                return None;
            }
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = DwmFlush();
            Some(Freeze { hwnd })
        }
    }

    fn hold_and_fade(&self, hold: Duration, fade: Duration, on: &dyn Fn() -> bool) {
        use windows::Win32::Graphics::Gdi::{AC_SRC_OVER, BLENDFUNCTION};
        use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};
        let start = Instant::now();
        while start.elapsed() < hold + fade && on() {
            let k = start.elapsed().saturating_sub(hold).as_secs_f32() / fade.as_secs_f32();
            let alpha = (255.0 * (1.0 - smooth(k))).round() as u8;
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: 0 };
            unsafe {
                let _ = UpdateLayeredWindow(self.hwnd, None, None, None, None, None, Default::default(), Some(&blend), ULW_ALPHA);
                if DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(16));
                }
            }
        }
    }
}

impl Drop for Freeze {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// A lock that does not care whether a thread died with it.
struct Mutex<T>(std::sync::Mutex<T>);
impl<T> Mutex<T> {
    fn new(v: T) -> Self {
        Self(std::sync::Mutex::new(v))
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn try_lock(&self) -> Option<std::sync::MutexGuard<'_, T>> {
        self.0.try_lock().ok()
    }
}

static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static HELD_BACK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn held_back() -> bool {
    HELD_BACK.load(Ordering::SeqCst)
}

/// Which animation windows get, if any, and whether a full-screen program must not see it.
pub fn configure(style: Option<Style>, ms: u32, full_screen: bool) {
    if let Some(s) = style {
        STYLE.store(s as u8, Ordering::Relaxed);
        LENGTH_MS.store(ms, Ordering::Relaxed);
    }
    HELD_BACK.store(full_screen, Ordering::SeqCst);
    if ON.swap(style.is_some(), Ordering::SeqCst) != style.is_some() {
        set_title_bar_hook(style.is_some());
    }
}
/// Where this window goes to and comes from, if it is to be animated now.
pub fn icon_of(hwnd: HWND) -> Option<RECT> {
    if !ON.load(Ordering::SeqCst) || held_back() {
        return None;
    }
    let known = ICONS.lock().get(&(hwnd.0 as isize)).copied();
    known.or_else(|| home_of(hwnd))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_leaves_from_where_it_is_and_only_a_little() {
        let win = Rf { l: 100.0, t: 100.0, r: 900.0, b: 700.0 };
        let icon = Rf { l: 480.0, t: 1040.0, r: 520.0, b: 1080.0 };
        for style in [Style::Pop, Style::Glide] {
            assert_eq!(layout(style, win, icon, 0.0), (win, 255));
            assert_eq!(layout(style, win, icon, 1.0).1, 0);
        }
        let up = Rf { l: 480.0, t: 0.0, r: 520.0, b: 40.0 };
        assert!(layout(Style::Glide, win, icon, 1.0).0.t > win.t);
        assert!(layout(Style::Glide, win, up, 1.0).0.t < win.t);
    }
}

#[cfg(test)]
mod place_tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowPlacement, SW_MINIMIZE, SW_RESTORE, WS_OVERLAPPEDWINDOW, WS_VISIBLE};

    /// Whatever the compositor makes of it: the window goes, comes back and is free for the next time.
    #[test]
    fn a_window_goes_and_comes_back() {
        // Of a thread that answers, like that of any program.
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let h = CreateWindowExW(Default::default(), w!("Static"), w!("x"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 300, 200, 500, 400, None, None, None, None).unwrap();
            tell.send(h.0 as isize).unwrap();
            let mut m = MSG::default();
            let until = Instant::now() + Duration::from_secs(20);
            while Instant::now() < until {
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        let h = HWND(told.recv().unwrap() as _);
        let wait = |is: &dyn Fn() -> bool| {
            let until = Instant::now() + Duration::from_secs(4);
            while !is() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            is()
        };
        let (iconic, free) = (|| unsafe { IsIconic(h).as_bool() }, || !BUSY.lock().contains(&(h.0 as isize)));
        let icon = RECT { left: 600, top: 700, right: 640, bottom: 740 };
        LENGTH_MS.store(80, Ordering::Relaxed);
        for style in [Style::Pop, Style::Glide] {
            STYLE.store(style as u8, Ordering::Relaxed);
            let at = visible_bounds(h);
            minimize(h, icon);
            assert!(wait(&iconic) && wait(&free));
            restore(h, icon, |_| {});
            assert!(wait(&|| !iconic()) && wait(&free));
            assert_eq!(visible_bounds(h), at);
            // In a hurry: each one ends the one before.
            for _ in 0..6 {
                minimize(h, icon);
                std::thread::sleep(Duration::from_millis(15));
                restore(h, icon, |_| {});
                std::thread::sleep(Duration::from_millis(15));
            }
            assert!(wait(&free) && CUT.lock().is_empty());
            restore_window(h);
            assert!(wait(&|| !iconic()));
        }
    }
    #[test]
    fn a_window_comes_back_exactly_where_it_was() {
        unsafe {
            let h = CreateWindowExW(Default::default(), w!("Static"), w!("x"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 120, 90, 640, 480, None, None, None, None).unwrap();
            let (at, frame) = (visible_bounds(h).unwrap(), source_frame(h).unwrap());
            note_place(h);
            let _ = ShowWindow(h, SW_MINIMIZE);
            let kept = noted_place(h).unwrap();
            assert_eq!((kept.at, kept.frame), (at, frame));
            // Placed anew while it was minimized: what was noted no longer holds.
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            GetWindowPlacement(h, &mut p).unwrap();
            p.rcNormalPosition.right += 100;
            SetWindowPlacement(h, &p).unwrap();
            assert!(noted_place(h).is_none());
            let _ = ShowWindow(h, SW_RESTORE);
            assert!(border(h) >= 0.0);
            let _ = DestroyWindow(h);
        }
    }
}
