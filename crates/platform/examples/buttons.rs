//! A program with buttons under its picture, and ours as the taskbar that is to show them.
use smooth_platform::marks;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn window(class: PCWSTR, title: PCWSTR, proc: WNDPROC) -> HWND {
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: proc, lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        CreateWindowExW(WS_EX_APPWINDOW, class, title, WS_OVERLAPPEDWINDOW, 100, 100, 400, 300, None, None, None, None).unwrap()
    }
}
unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_COMMAND {
            println!("app: pressed {} code {:x}", w.0 & 0xffff, w.0 >> 16);
        }
        DefWindowProcW(h, m, w, l)
    }
}
fn pump(ms: u64) {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    let mut m = MSG::default();
    while std::time::Instant::now() < end {
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
fn app() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let h = window(w!("ObarButtons"), w!("Buttons"), Some(plain));
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        pump(500);
        let list: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).unwrap();
        println!("app: init {:?}", list.HrInit());
        let images = ImageList_Create(16, 16, ILC_COLOR32, 4, 0);
        for c in [0xff2020ffu32, 0xff20ff20, 0xffff2020] {
            let mut bits = std::ptr::null_mut();
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: 16, biHeight: 16, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let b = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            std::slice::from_raw_parts_mut(bits as *mut u32, 256).fill(c);
            ImageList_Add(images, b, None);
        }
        println!("app: list {:?}", list.ThumbBarSetImageList(h, images));
        let b: Vec<THUMBBUTTON> = (0..3).map(|i| THUMBBUTTON { dwMask: THB_BITMAP | THB_FLAGS, iId: 40 + i, iBitmap: i, dwFlags: THBF_ENABLED, ..Default::default() }).collect();
        println!("app: add {:?}", list.ThumbBarAddButtons(h, &b));
        pump(300);
        println!("app: update {:?}", list.ThumbBarUpdateButtons(h, &b[1..2]));
        let secs = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
        pump(secs * 1000);
    }
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("app") {
        return app();
    }
    // Ours stands in for the taskbar. On the desktop in use that would take the buttons away from the real one.
    if unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.is_ok() {
        return println!("there is a taskbar here: run this on a desktop of its own");
    }
    let got = std::sync::Arc::new(std::sync::Mutex::new(None));
    let to = got.clone();
    let t = marks::open(std::sync::Arc::new(move |marks::Said(h, m)| {
        if let marks::Mark::Buttons(all) = m {
            for b in &all {
                let picture = b.icon.as_ref().map(|p| (p.w, p.h, format!("{:02x?}", &p.bgra[p.bgra.len() / 2..][..4])));
                println!("taskbar: {} {:?} picture {picture:?} hidden {} disabled {}", b.id, b.name, b.hidden, b.disabled);
            }
            *to.lock().unwrap() = Some((h, all[1].id));
        }
    }))
    .unwrap();
    let tray = window(w!("Shell_TrayWnd"), w!(""), Some(plain));
    unsafe { SetPropW(tray, w!("TaskbandHWND"), Some(HANDLE(t.0))).unwrap() };
    let mut c = std::process::Command::new(std::env::current_exe().unwrap()).args(["app", "2"]).spawn().unwrap();
    pump(2500);
    if let Some((h, id)) = *got.lock().unwrap() {
        println!("taskbar: press {id}");
        marks::press(h, id);
    }
    pump(500);
    let _ = c.wait();
}
