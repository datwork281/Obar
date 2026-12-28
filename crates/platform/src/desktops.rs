//! Virtual desktops. Windows has no open way to list or change them, but it notes them in the registry,
//! and listens to its own shortcuts.
use crate::keys::shortcut;
use crate::util::{reg_bytes, reg_text};
use crate::Post;
use smooth_core::desktops::{self, Desktops};
use windows::core::HSTRING;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";

pub fn read() -> Desktops {
    let get = |name| reg_bytes(HKEY_CURRENT_USER, KEY, name).unwrap_or_default();
    desktops::read(&get("VirtualDesktopIDs"), &get("CurrentVirtualDesktop"), |id| reg_text(HKEY_CURRENT_USER, &format!(r"{KEY}\Desktops\{id}"), "Name").filter(|n| !n.is_empty()))
}
/// Reports them now, and again whenever something about them has changed. Sleeps in between.
pub fn watch(post: Post<Desktops>) {
    crate::util::thread("desktops", move || {
        let mut last = read();
        post(last.clone());
        loop {
            let mut key = HKEY::default();
            if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(KEY), None, KEY_NOTIFY | KEY_READ, &mut key) }.is_err() {
                // Nobody has used one yet.
                std::thread::sleep(std::time::Duration::from_secs(20));
                continue;
            }
            while unsafe { RegNotifyChangeKeyValue(key, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, None, false) }.is_ok() {
                let now = read();
                if now != last {
                    last = now.clone();
                    post(now);
                }
            }
            unsafe {
                let _ = RegCloseKey(key);
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}

/// So many to the right, or to the left.
pub fn go(way: i32) {
    if way != 0 {
        shortcut(&[VK_LWIN, VK_LCONTROL], if way > 0 { VK_RIGHT } else { VK_LEFT }, way.unsigned_abs());
    }
}
pub fn add() {
    shortcut(&[VK_LWIN, VK_LCONTROL], VK_D, 1);
}
/// The one that is seen. Its windows move next door.
pub fn close() {
    shortcut(&[VK_LWIN, VK_LCONTROL], VK_F4, 1);
}
/// All windows and desktops at once.
pub fn overview() {
    shortcut(&[VK_LWIN], VK_TAB, 1);
}
