//! Icons of programs that say nothing. Explorer has them, but no way to read its list; it does answer the question where one
//! certain icon is. Which there may be is written in the registry, with name and picture.
use super::Icon;
use crate::image;
use crate::util::{hwnd, id, process_path, reg_bytes, reg_keys, reg_text, reg_u32, text};
use smooth_core::background::{guid, is_program};
use std::collections::HashMap;
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const NOTED: &str = r"Control Panel\NotifyIconSettings";

/// Does Explorer have this icon? Those that their program hides count, too.
pub(super) fn there(window: isize, uid: u32, guid: u128) -> bool {
    let mut i = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, ..Default::default() };
    if guid != 0 {
        i.guidItem = GUID::from_u128(u128::from_be_bytes(turn(guid.to_le_bytes())));
    } else {
        (i.hWnd, i.uID) = (hwnd(window), uid);
    }
    unsafe { Shell_NotifyIconGetRect(&i) }.is_ok()
}
/// From the order in memory to the one it is written in.
fn turn(mut b: [u8; 16]) -> [u8; 16] {
    b[..4].reverse();
    b[4..6].reverse();
    b[6..8].reverse();
    b
}

/// Does Explorer answer at all? Volume, network, battery and notifications are its own.
pub(super) fn awake() -> bool {
    (0x7820_AE73..=0x7820_AE76u32).any(|n| guid(&format!("{{{n:08X}-23E3-4229-82C1-E41CB67D5B9C}}")).is_some_and(|g| there(0, 0, g)))
}
/// Windows that hear what is said to all.
pub(super) fn tops() -> Vec<isize> {
    let mut all: Vec<isize> = vec![];
    unsafe extern "system" fn one(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<isize>)).push(id(h)) };
        true.into()
    }
    unsafe {
        let _ = EnumWindows(Some(one), LPARAM(&mut all as *mut _ as isize));
    }
    all
}
/// Every window with its process, those that only take messages included: icons often belong to one of them.
fn windows() -> HashMap<u32, Vec<isize>> {
    let mut all = tops();
    unsafe {
        let mut last = None;
        // Windows come and go meanwhile, so it must not go on for ever.
        for _ in 0..5000 {
            let Ok(h) = FindWindowExW(Some(HWND_MESSAGE), last, None, None) else { break };
            all.push(id(h));
            last = Some(h);
        }
    }
    let mut by: HashMap<u32, Vec<isize>> = HashMap::new();
    for h in all {
        by.entry(super::window_pid(h)).or_default().push(h);
    }
    by.remove(&0);
    by
}

/// The names of all programs. Windows tells those also of programs that belong to the system, whose folder it keeps to itself.
fn names() -> HashMap<u32, String> {
    let mut out = HashMap::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            out.insert(e.th32ProcessID, text(&e.szExeFile));
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    out
}
/// The noted place as a path.
fn place(noted: &str) -> Option<String> {
    let Some((folder, rest)) = noted.strip_prefix('{').and_then(|s| s.split_once('}')) else { return Some(noted.to_owned()) };
    let folder = guid(&format!("{{{folder}}}"))?;
    unsafe {
        let p = SHGetKnownFolderPath(&GUID::from_u128(u128::from_be_bytes(turn(folder.to_le_bytes()))), KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        Some(s? + rest)
    }
}

/// How often a program was looked through for an icon under another number than the noted one.
static TRIED: Mutex<Option<HashMap<u32, u8>>> = Mutex::new(None);
/// Something about its icons has changed: it is worth another look.
pub(super) fn forget(process: u32) {
    TRIED.lock().unwrap().get_or_insert_default().remove(&process);
}
/// Numbers can be anything, but programs that count begin at the bottom. The last one is the one that is meant.
fn counted(process: u32, windows: &[isize]) -> Option<(isize, u32)> {
    let mut tried = TRIED.lock().unwrap();
    let n = tried.get_or_insert_default().entry(process).or_default();
    if *n >= 3 {
        return None;
    }
    *n += 1;
    drop(tried);
    let mut of = windows.to_vec();
    // Those made for it come first.
    of.sort_by_key(|h| !made_for(*h));
    of.truncate(40);
    of.into_iter().find_map(|h| (0..=16).rev().find(|u| there(h, *u, 0)).map(|u| (h, u)))
}
fn made_for(h: isize) -> bool {
    let class = crate::wins::class(hwnd(h)).to_lowercase();
    ["tray", "notif"].iter().any(|w| class.contains(w))
}

/// What Explorer shows and Windows has noted down. Takes a moment. `known`: programs whose icon is known already.
pub(super) fn all(known: &[u32]) -> Vec<Icon> {
    let by = windows();
    let own = std::process::id();
    let names = names();
    let programs: Vec<(u32, Option<String>)> = by.keys().filter(|p| **p != own && !crate::wins::is_shell(**p)).map(|p| (*p, process_path(*p))).collect();
    let is = |noted: &str, process: u32, path: &Option<String>| match path {
        Some(path) => is_program(noted, path),
        None => names.get(&process).is_some_and(|n| noted.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case(n))),
    };
    let mut out: Vec<Icon> = vec![];
    for key in reg_keys(HKEY_CURRENT_USER, NOTED) {
        let key = format!("{NOTED}\\{key}");
        let Some(noted) = reg_text(HKEY_CURRENT_USER, &key, "ExecutablePath") else { continue };
        let running: Vec<_> = programs.iter().filter(|(p, path)| is(&noted, *p, path)).collect();
        if running.is_empty() {
            continue;
        }
        let named = reg_text(HKEY_CURRENT_USER, &key, "IconGuid").and_then(|g| guid(&g)).unwrap_or(0);
        let uid = reg_u32(HKEY_CURRENT_USER, &key, "UID").unwrap_or(0);
        if out.iter().any(|i| i.guid == named && i.uid == uid && running.iter().any(|(p, _)| *p == i.found)) {
            continue;
        }
        let found = if named != 0 {
            // Whose window it is stays unknown; the likeliest is one made for it.
            there(0, 0, named).then(|| {
                let of: Vec<isize> = running.iter().flat_map(|(p, _)| by[p].iter().copied()).collect();
                of.iter().find(|h| made_for(**h)).or(of.first()).map(|h| (*h, uid))
            })
        } else {
            Some(running.iter().flat_map(|(p, _)| by[p].iter().copied()).find(|h| there(*h, uid, 0)).map(|h| (h, uid)).or_else(|| {
                let unknown = running.iter().filter(|(p, _)| !known.contains(p) && !out.iter().any(|o: &Icon| o.found == *p));
                unknown.into_iter().find_map(|(p, _)| counted(*p, &by[p]))
            }))
        };
        let Some((window, uid)) = found.flatten() else { continue };
        let process = super::window_pid(window);
        let Some((_, path)) = running.iter().find(|r| r.0 == process) else { continue };
        let Some(path) = path.clone().or_else(|| place(&noted)) else { continue };
        let picture = reg_bytes(HKEY_CURRENT_USER, &key, "IconSnapshot").and_then(|b| image::decode(&b, 64).ok()).or_else(|| drawn(&path));
        let mut i =
            Icon { hwnd: window, uid, guid: named, tip: reg_text(HKEY_CURRENT_USER, &key, "InitialTooltip").unwrap_or_default(), image: picture.map(Into::into), found: process, ..Default::default() };
        i.of(&path, named != 0);
        if named == 0 && process_path(process).is_none() {
            // The name it gets when it speaks for itself.
            i.pin_key = super::class_key(window, uid);
        }
        out.push(i);
    }
    out
}
/// The picture of the program itself.
pub(super) fn drawn(path: &str) -> Option<image::Pixels> {
    let own = if path.is_empty() { None } else { crate::apps::icon(path, 32) };
    // Better a plain one than a program nobody sees.
    own.or_else(|| unsafe { LoadIconW(None, IDI_APPLICATION).ok().and_then(image::from_hicon) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_guid_goes_back_the_way_it_came() {
        let g = GUID::from_u128(0x699E423D_73DA_42BA_B94E_881FF8672467);
        let v = guid("{699E423D-73DA-42BA-B94E-881FF8672467}").unwrap();
        assert_eq!(GUID::from_u128(u128::from_be_bytes(turn(v.to_le_bytes()))), g);
    }
}
