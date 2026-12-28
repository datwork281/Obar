//! Asking Everything, the search program of voidtools, for those who have it running. It knows all disks already.
use crate::files::Hit;
use smooth_core::names::{noisy, Query};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

// The numbers are from the interface its makers publish for other programs.
const QUERY: usize = 18;
const IS_LOADED: usize = 401;
const PATH: u32 = 0x4;
const NEWEST_FIRST: u32 = 14;
const FOLDER: u32 = 1;
/// Ours, by which the answer is known.
const ANSWER: u32 = 0x4f62_6172;

thread_local!(static HEARD: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) });

fn window() -> Option<HWND> {
    let find = |c: PCWSTR| unsafe { FindWindowW(c, None) }.ok().filter(|h| !h.is_invalid());
    find(w!("EVERYTHING_TASKBAR_NOTIFICATION")).or_else(|| find(w!("EVERYTHING_TASKBAR_NOTIFICATION_(1.5a)")))
}
/// Not with SMTO_BLOCK: it may answer before it is done with the question.
fn send(to: HWND, m: u32, w: usize, l: isize) -> Option<usize> {
    let mut r = 0;
    unsafe { SendMessageTimeoutW(to, m, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, 400, Some(&mut r)) };
    (r != 0).then_some(r)
}
/// `None` when it is not there, still reading, or takes too long.
pub fn find(q: &Query, max: usize) -> Option<Vec<Hit>> {
    let to = window()?;
    send(to, WM_USER, IS_LOADED, 0)?;
    let ask = words(q);
    if ask.is_empty() {
        return None;
    }
    let found = unsafe { ask_for(to, &ask, 300) }?;
    let now = crate::util::now();
    let v: Vec<_> = found.into_iter().filter(|(p, _)| p.contains(":\\") && !noisy(p) && q.fits(p)).map(|(p, _)| (p, 0)).collect();
    // The newest are here, and among them those that fit best come first.
    Some(crate::names::check(q, v.into_iter().take(max * 5), now, max))
}
/// The question in its words. Each in quotes, so that nothing in it means something else.
fn words(q: &Query) -> String {
    let clean = |s: &str| s.replace('"', "");
    let above = q.folders().map(clean).filter(|s| !s.is_empty()).map(|s| format!("path:\"{s}\""));
    above.chain(q.words().map(clean).filter(|s| !s.is_empty()).map(|s| format!("\"{s}\""))).collect::<Vec<_>>().join(" ")
}

unsafe fn ask_for(to: HWND, what: &str, max: u32) -> Option<Vec<(String, bool)>> {
    const CLASS: PCWSTR = w!("ObarAsks");
    let instance = GetModuleHandleW(None).ok()?;
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(hear), hInstance: instance.into(), lpszClassName: CLASS, ..Default::default() });
    });
    let own = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(instance.into()), None).ok()?;
    HEARD.with(|h| *h.borrow_mut() = None);
    let mut b: Vec<u8> = [own.0 as usize as u32, ANSWER, 0, 0, max, PATH, NEWEST_FIRST].iter().flat_map(|n| n.to_le_bytes()).collect();
    b.extend(what.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    let data = COPYDATASTRUCT { dwData: QUERY, cbData: b.len() as u32, lpData: b.as_mut_ptr() as _ };
    let taken = send(to, WM_COPYDATA, own.0 as usize, &data as *const _ as isize).is_some();
    let until = Instant::now() + Duration::from_millis(1200);
    let mut heard = None;
    while taken && heard.is_none() && Instant::now() < until {
        // The answer is sent, not posted, and comes in while this waits.
        MsgWaitForMultipleObjectsEx(None, 50, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&m);
        }
        heard = HEARD.with(|h| h.borrow_mut().take());
    }
    let _ = DestroyWindow(own);
    list(&heard?)
}
unsafe extern "system" fn hear(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_COPYDATA && l.0 != 0 {
        let d = &*(l.0 as *const COPYDATASTRUCT);
        if d.dwData == ANSWER as usize && !d.lpData.is_null() {
            let b = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize).to_vec();
            HEARD.with(|h| *h.borrow_mut() = Some(b));
            return LRESULT(1);
        }
    }
    DefWindowProcW(h, m, w, l)
}
/// Path, and whether it is a folder. `None` for an answer that is not one.
fn list(b: &[u8]) -> Option<Vec<(String, bool)>> {
    let word = |at: usize| Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?));
    let count = word(4)? as usize;
    if word(12)? != PATH || count > b.len() / 8 {
        return None;
    }
    let mut v = vec![];
    for i in 0..count {
        let (kind, at) = (word(20 + i * 8)?, word(24 + i * 8)? as usize);
        let from = at.checked_add(4)?;
        let text = b.get(from..from.checked_add((word(at)? as usize).checked_mul(2)?)?)?;
        v.push((String::from_utf16_lossy(&text.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()), kind & FOLDER != 0));
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn answer(of: &[(&str, u32)]) -> Vec<u8> {
        let mut b: Vec<u8> = [of.len() as u32, of.len() as u32, 0, PATH, NEWEST_FIRST].iter().flat_map(|n| n.to_le_bytes()).collect();
        let mut tail = vec![];
        for (p, kind) in of {
            b.extend(kind.to_le_bytes());
            b.extend(((20 + of.len() * 8 + tail.len()) as u32).to_le_bytes());
            tail.extend((p.encode_utf16().count() as u32).to_le_bytes());
            tail.extend(p.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        }
        b.extend(tail);
        b
    }
    #[test]
    fn reads_an_answer() {
        let b = answer(&[(r"D:\Tết\ảnh.png", 0), (r"D:\Tết", FOLDER)]);
        assert_eq!(list(&b).unwrap(), [(r"D:\Tết\ảnh.png".to_string(), false), (r"D:\Tết".into(), true)]);
        for cut in 0..b.len() {
            list(&b[..cut]);
        }
        for at in 0..b.len() {
            let mut bad = b.clone();
            bad[at] ^= 0xff;
            list(&bad);
        }
    }
    #[test]
    fn asks_in_its_words() {
        assert_eq!(words(&Query::new(r#"Tải về\báo "cáo|!"#).unwrap()), r#"path:"tai" path:"ve" "bao" "cao|!""#);
    }
    /// Somebody who answers as Everything does.
    unsafe extern "system" fn plays(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_USER {
            return LRESULT(1);
        }
        if m == WM_COPYDATA {
            let d = &*(l.0 as *const COPYDATASTRUCT);
            let q = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize);
            let n = |i: usize| u32::from_le_bytes(q[i * 4..i * 4 + 4].try_into().unwrap());
            assert_eq!((d.dwData, n(5), n(6)), (QUERY, PATH, NEWEST_FIRST));
            let mut b = answer(&[(r"C:\one.txt", 0)]);
            let back = COPYDATASTRUCT { dwData: n(1) as usize, cbData: b.len() as u32, lpData: b.as_mut_ptr() as _ };
            SendMessageW(HWND(n(0) as usize as _), WM_COPYDATA, Some(WPARAM(h.0 as usize)), Some(LPARAM(&back as *const _ as isize)));
            return LRESULT(1);
        }
        DefWindowProcW(h, m, w, l)
    }
    #[test]
    fn asks_and_hears() {
        unsafe {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let instance = GetModuleHandleW(None).unwrap();
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plays), hInstance: instance.into(), lpszClassName: w!("ObarPlays"), ..Default::default() });
                let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("ObarPlays"), None, WINDOW_STYLE(0), 0, 0, 0, 0, None, None, Some(instance.into()), None).unwrap();
                tx.send(h.0 as isize).unwrap();
                let mut m = MSG::default();
                while GetMessageW(&mut m, None, 0, 0).as_bool() {
                    DispatchMessageW(&m);
                }
            });
            let to = HWND(rx.recv().unwrap() as _);
            assert_eq!(ask_for(to, "\"one\"", 9).unwrap(), [(r"C:\one.txt".to_string(), false)]);
        }
    }
}
