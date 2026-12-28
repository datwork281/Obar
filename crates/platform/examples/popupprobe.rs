use smooth_platform::{image, popups, wins};
use std::sync::Arc;
use std::time::Duration;
fn main() {
    popups::set(true, true);
    popups::start(Arc::new(|p: popups::Popup| {
        println!("GOT {} {:?} {:?} message={}", p.exe, p.picture, p.size, p.message);
        println!("png {:?}", p.picture.as_ref().map(|x| image::save_png(std::path::Path::new("popup.png"), x)));
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(900));
            let h = windows::Win32::Foundation::HWND(p.hwnd as _);
            let g = unsafe { windows::Win32::Graphics::Gdi::CreateRectRgn(0, 0, 0, 0) };
            println!("region {:?} (1 = nothing to be seen)", unsafe { windows::Win32::Graphics::Gdi::GetWindowRgn(h, g) });
            println!("press {}", popups::press(p.hwnd));
        });
    }));
    wins::watch(Arc::new(|_| {}));
    std::thread::sleep(Duration::from_millis(700));
    let mut c = std::process::Command::new(std::env::args().nth(1).unwrap()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(6000));
    println!("{:?}", c.try_wait());
    let _ = c.kill();
}
