//! Playing a chosen song in Spotify. It has no door for that which is open to everybody, so it is shown the song and its
//! own button is pressed, the way a screen reader would do it.
use crate::util::{hwnd, id, process_path};
use crate::wins;
use smooth_core::songs::{self, Song};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Media::Control::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The main window of Spotify, minimized or not.
fn window() -> Option<isize> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(l.0 as *mut Option<isize>);
            if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
                return true.into();
            }
            if process_path(wins::pid(h)).is_some_and(|p| p.to_lowercase().ends_with("\\spotify.exe")) {
                *out = Some(id(h));
                return false.into();
            }
            true.into()
        }
    }
    let mut out: Option<isize> = None;
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

/// Start Spotify without letting it get in the way.
pub fn start_aside() {
    let front = wins::foreground();
    unsafe {
        ShellExecuteW(None, w!("open"), w!("spotify:"), None, None, SW_SHOWMINNOACTIVE);
    }
    crate::util::thread("aside", move || {
        let since = Instant::now();
        // It opens its window by itself, whatever it was told.
        while since.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(60));
            if let Some(w) = window().filter(|w| !wins::looks(*w).minimized) {
                unsafe {
                    let _ = ShowWindowAsync(hwnd(w), SW_SHOWMINNOACTIVE);
                }
                if wins::foreground() == w {
                    wins::activate(front);
                }
                return;
            }
        }
    });
}

/// What Spotify plays right now.
fn playing(m: &GlobalSystemMediaTransportControlsSessionManager) -> Option<(String, String)> {
    let s = m.GetSessions().ok()?.into_iter().find(|s| s.SourceAppUserModelId().is_ok_and(|n| n.to_string().to_lowercase().contains("spotify")))?;
    if s.GetPlaybackInfo().ok()?.PlaybackStatus().ok()? != GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing {
        return None;
    }
    let p = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    Some((p.Title().ok()?.to_string(), p.Artist().ok()?.to_string()))
}

/// Press the button that plays the song, if the window has it by now.
fn press(a: &IUIAutomation, w: isize, s: &Song) -> Option<()> {
    unsafe {
        let root = a.ElementFromHandle(hwnd(w)).ok()?;
        let buttons = a.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)).ok()?;
        // All names in one go: asking for each would take a call into the other program every time.
        let ask = a.CreateCacheRequest().ok()?;
        ask.AddProperty(UIA_NamePropertyId).ok()?;
        ask.AddPattern(UIA_InvokePatternId).ok()?;
        let all = root.FindAllBuildCache(TreeScope_Descendants, &buttons, &ask).ok()?;
        let all: Vec<IUIAutomationElement> = (0..all.Length().ok()?.min(3000)).filter_map(|i| all.GetElement(i).ok()).collect();
        let names: Vec<String> = all.iter().map(|b| b.CachedName().map(|n| n.to_string()).unwrap_or_default()).collect();
        let b = &all[songs::button(names.iter().map(String::as_str), s)?];
        b.GetCachedPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).ok()?.Invoke().ok()
    }
}

static TURN: AtomicU32 = AtomicU32::new(0);
/// Another song has been chosen. The number says which choice this one is.
pub fn choose() -> u32 {
    TURN.fetch_add(1, SeqCst).wrapping_add(1)
}
/// Is it still the song that is wanted?
pub fn wanted(turn: u32) -> bool {
    TURN.load(SeqCst) == turn
}

/// Spotify brings its window forward to show what it was asked for. While that lasts it is clear as glass and lets
/// clicks through, so that nothing is seen of it.
struct Veil {
    w: isize,
    style: isize,
    /// Put it out of the way again when this is over.
    put_away: bool,
}
impl Veil {
    fn over(w: isize) -> Option<Veil> {
        unsafe {
            let h = hwnd(w);
            let ours = (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) as isize;
            let mut style = GetWindowLongPtrW(h, GWL_EXSTYLE);
            // Both at once are left over from a run that ended in the middle of this. It is not put back like that.
            if style & ours == ours {
                style &= !ours;
            }
            SetWindowLongPtrW(h, GWL_EXSTYLE, style | ours);
            // A program that runs with more rights cannot be touched.
            SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA).ok()?;
            Some(Veil { w, style, put_away: false })
        }
    }
}
impl Drop for Veil {
    fn drop(&mut self) {
        unsafe {
            let h = hwnd(self.w);
            if self.put_away {
                wins::minimize(self.w);
                // Taken off before it is gone, the window would flash.
                let since = Instant::now();
                while !IsIconic(h).as_bool() && since.elapsed() < Duration::from_millis(400) {
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
            if self.style & WS_EX_LAYERED.0 as isize != 0 {
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            }
            SetWindowLongPtrW(h, GWL_EXSTYLE, self.style);
        }
    }
}

/// `true` once the song is to be heard. `number`: what Spotify calls it, if that is known. `turn`: from [`choose`].
/// Takes seconds.
pub fn play(s: &Song, number: Option<&str>, turn: u32) -> bool {
    // One at a time: two would take each other's veil for how the window is meant to look.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock();
    if !wanted(turn) {
        return false;
    }
    let before = window();
    // Somebody who is looking at it goes on looking at it.
    let away = before.is_none_or(|w| wins::looks(w).minimized);
    let front = wins::foreground();
    let Ok(m) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|a| a.join()) else { return false };
    let on = || playing(&m).is_some_and(|(t, a)| songs::same(s, &t, &a));
    let a: Option<IUIAutomation> = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL) }.ok();
    let search = format!("spotify:search:{}", smooth_core::search::encode(&songs::words(s)));
    // A song that is opened by its number starts by itself with most versions. The search always has a button.
    let ways = number.map(|n| (format!("spotify:track:{n}"), 2500)).into_iter().chain([(search, 9000)]);
    // One that has to start first takes its time.
    let more = if before.is_none() { 9000 } else { 0 };
    // Before it is asked for anything, so that it is not seen even once.
    let mut veil = before.filter(|_| away).and_then(Veil::over);
    for (address, time) in ways {
        if !wanted(turn) || !crate::util::open(&address) {
            return false;
        }
        let since = Instant::now();
        let (mut looked, mut pressed): (Option<Instant>, Option<Instant>) = (None, None);
        while since.elapsed() < Duration::from_millis(time + more) {
            std::thread::sleep(Duration::from_millis(15));
            if !wanted(turn) {
                // The next one takes over, and the window stays out of the way meanwhile.
                if let Some(v) = &mut veil {
                    v.put_away = true;
                }
                return false;
            }
            let now = window();
            if away && veil.is_none() {
                veil = now.and_then(Veil::over);
            }
            // Keys that are typed now are not meant for a window nobody sees.
            if veil.is_some() && now.is_some_and(|w| wins::foreground() == w) && front != 0 {
                wins::activate(front);
            }
            if looked.is_some_and(|t| t.elapsed() < Duration::from_millis(150)) {
                continue;
            }
            looked = Some(Instant::now());
            if on() {
                if let Some(v) = &mut veil {
                    v.put_away = true;
                }
                return true;
            }
            // Once is enough, unless nothing comes of it: a second press would stop the song.
            if since.elapsed() > Duration::from_millis(250) && pressed.is_none_or(|t| t.elapsed() > Duration::from_secs(4)) {
                if let (Some(a), Some(w)) = (&a, now) {
                    if press(a, w, s).is_some() {
                        pressed = Some(Instant::now());
                    }
                }
            }
        }
    }
    // The last thing to try is the user, who has to see it for that.
    drop(veil);
    if let Some(w) = window() {
        wins::activate(w);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering::Relaxed;

    #[test]
    fn the_veil_goes_and_comes() {
        unsafe {
            let win = CreateWindowExW(Default::default(), w!("STATIC"), w!("player"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 300, 200, None, None, None, None).unwrap();
            let style = || GetWindowLongPtrW(win, GWL_EXSTYLE);
            let was = style();
            let v = Veil::over(id(win)).unwrap();
            assert_ne!(style() & WS_EX_TRANSPARENT.0 as isize, 0);
            drop(v);
            assert_eq!(style(), was);
            // One that was left veiled comes back clear.
            std::mem::forget(Veil::over(id(win)).unwrap());
            drop(Veil::over(id(win)).unwrap());
            assert_eq!(style() & WS_EX_TRANSPARENT.0 as isize, 0);
            let _ = DestroyWindow(win);
        }
    }

    #[test]
    fn a_later_choice_takes_over() {
        let first = choose();
        assert!(wanted(first));
        let second = choose();
        assert!(!wanted(first) && wanted(second));
    }

    /// A window with buttons of which one is the right one.
    #[test]
    #[ignore = "Wine cannot search through UI Automation; run it on Windows"]
    fn presses_the_right_button() {
        static PRESSED: AtomicU32 = AtomicU32::new(0);
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            if m == WM_COMMAND {
                PRESSED.fetch_add(1 << (4 * (w.0 as u32 & 7)), Relaxed);
            }
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("SmoothSongTest"), ..Default::default() });
            let win = CreateWindowExW(Default::default(), w!("SmoothSongTest"), w!("player"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 300, 200, None, None, None, None).unwrap();
            for (i, name) in ["Play", "More options for Hello by Adele", "Phát Hello của Adele"].into_iter().enumerate() {
                CreateWindowExW(Default::default(), w!("BUTTON"), &HSTRING::from(name), WS_CHILD | WS_VISIBLE, 0, 30 * i as i32, 200, 28, Some(win), Some(HMENU(i as *mut _)), None, None).unwrap();
            }
            let at = id(win);
            let (tx, rx) = std::sync::mpsc::channel();
            crate::util::thread("press", move || {
                let a: Result<IUIAutomation> = CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL);
                let song = Song { title: "Hello".into(), artist: "Adele".into(), ..Default::default() };
                let _ = tx.send(a.ok().and_then(|a| press(&a, at, &song)).is_some());
            });
            let since = Instant::now();
            let mut done = None;
            while done.is_none() && since.elapsed().as_secs() < 20 {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                done = rx.recv_timeout(Duration::from_millis(5)).ok();
            }
            let _ = DestroyWindow(win);
            assert_eq!((done, PRESSED.load(Relaxed)), (Some(true), 0x100));
        }
    }
}
