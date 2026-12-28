//! What lies under the island: something that is clicked, or an empty part of a title bar. Windows asks its windows
//! the same question whenever the pointer moves (`WM_NCHITTEST`), so every program knows how to answer it.
use crate::util::hwnd;
use crate::Post;
use std::sync::mpsc::{channel, Sender};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Ask {
    pub screen: isize,
    /// `left, top, right, bottom` on the desktop.
    pub place: (i32, i32, i32, i32),
    /// Those that reach into it, from the front.
    pub windows: Vec<isize>,
}

/// Answers whether anything of use would be covered. On a thread of its own, since a program may take its time.
pub fn start(post: Post<(isize, bool)>) -> Sender<Ask> {
    let (to, asked) = channel::<Ask>();
    crate::util::thread("under", move || {
        while let Ok(a) = asked.recv() {
            let mut last = vec![a];
            // Of several questions about one screen only the newest still matters.
            for a in asked.try_iter() {
                last.retain(|x| x.screen != a.screen);
                last.push(a);
            }
            for a in last {
                let any = points(a.place).any(|p| covers(p, &a.windows));
                post((a.screen, any));
            }
        }
    });
    to
}

/// Spread over the place, a little inside of it.
fn points((l, t, r, b): (i32, i32, i32, i32)) -> impl Iterator<Item = (i32, i32)> {
    let (w, h) = ((r - l) as f32, (b - t) as f32);
    [0.35, 0.65].into_iter().flat_map(move |y| [0.5, 0.04, 0.96, 0.2, 0.8, 0.35, 0.65].into_iter().map(move |x| (l + (w * x) as i32, t + (h * y) as i32)))
}

fn covers(p: (i32, i32), windows: &[isize]) -> bool {
    let at = |h: &&isize| {
        let mut r = RECT::default();
        let ok = unsafe { DwmGetWindowAttribute(hwnd(**h), DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_ok() };
        ok && p.0 >= r.left && p.0 < r.right && p.1 >= r.top && p.1 < r.bottom
    };
    windows.iter().find(at).is_some_and(|h| used(answer(hwnd(*h), p)))
}

/// `None`: it did not answer in time, or may not be asked.
fn answer(root: HWND, p: (i32, i32)) -> Option<i32> {
    let xy = LPARAM(((p.1 as u16 as u32) << 16 | p.0 as u16 as u32) as isize);
    let ask = |h: HWND| unsafe {
        let mut out = 0usize;
        let sent = SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), xy, SMTO_ABORTIFHUNG | SMTO_BLOCK, 60, Some(&mut out));
        (sent.0 != 0).then_some(out as i32)
    };
    // The one the pointer would be over: newer programs have the empty part of their title bar in a window inside.
    let mut chain = vec![root];
    while chain.len() < 12 {
        let h = *chain.last().unwrap();
        let mut q = POINT { x: p.0, y: p.1 };
        let child = unsafe {
            if !ScreenToClient(h, &mut q).as_bool() {
                break;
            }
            ChildWindowFromPointEx(h, q, CWP_SKIPINVISIBLE | CWP_SKIPDISABLED | CWP_SKIPTRANSPARENT)
        };
        if child.is_invalid() || child == h {
            break;
        }
        chain.push(child);
    }
    // One that lets the pointer through leaves the answer to the one around it.
    chain.into_iter().rev().map(ask).find(|a| *a != Some(HTTRANSPARENT)).flatten()
}

/// Is that a place where people click? Without an answer it is better not to be in the way.
fn used(answer: Option<i32>) -> bool {
    let free = [HTCAPTION, HTBORDER, HTTOP, HTTOPLEFT, HTTOPRIGHT, HTLEFT, HTRIGHT, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT];
    !answer.is_some_and(|a| free.contains(&(a as u32)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;

    #[test]
    fn only_empty_title_bars_are_free() {
        assert!(!used(Some(HTCAPTION as i32)) && !used(Some(HTTOP as i32)));
        assert!(used(Some(HTCLIENT as i32)) && used(Some(HTMINBUTTON as i32)) && used(Some(HTMENU as i32)) && used(None));
        let all: Vec<_> = points((100, 0, 300, 40)).collect();
        assert!(all.len() == 14 && all.iter().all(|p| (100..300).contains(&p.0) && (0..40).contains(&p.1)));
    }

    /// Like a browser: the left half of the top is tabs, the right half is empty.
    unsafe extern "system" fn tabs(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_NCHITTEST {
            let (x, y) = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
            return LRESULT(if y >= 140 || x < 400 { HTCLIENT } else { HTCAPTION } as isize);
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    #[test]
    fn a_window_with_tabs_is_asked() {
        unsafe {
            let class = w!("ObarTabs");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(tabs), hInstance: GetModuleHandleW(None).unwrap().into(), lpszClassName: class, ..Default::default() });
            let h = CreateWindowExW(Default::default(), class, w!(""), WS_POPUP | WS_VISIBLE, 100, 100, 600, 300, None, None, None, None).unwrap();
            assert_eq!(answer(h, (200, 120)), Some(HTCLIENT as i32));
            assert_eq!(answer(h, (600, 120)), Some(HTCAPTION as i32));
            let list = [h.0 as isize];
            assert!(covers((200, 120), &list) && !covers((600, 120), &list) && covers((600, 200), &list));
            assert!(!covers((50, 50), &list));
            let _ = DestroyWindow(h);
        }
    }
}
