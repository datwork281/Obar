//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use smooth_core::i18n::tr;
use smooth_core::store::write_atomic;
use smooth_core::APP;
use smooth_platform::{apps, taskbar, util};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Obar";

/// The names this program had before, the latest first.
const OLD: [&str; 3] = ["Orla", "Orangebar", "Smooth"];

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

pub fn autostart() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some()
}
/// The command in the list of Windows. With `--startup` a second start says nothing.
fn start_line() -> String {
    format!("\"{}\" --startup", exe().display())
}
/// Windows holds back what is in its list of startup programs for a while after signing in. A task of
/// the scheduler starts at once, and with normal priority. The list stays the switch: the task's
/// copy leaves again when autostart is off.
fn task_name() -> String {
    task_name_of(APP)
}
fn task_name_of(app: &str) -> String {
    format!("{app} ({})", std::env::var("USERNAME").unwrap_or_default().replace(['\\', '/'], " "))
}
fn task_note() -> PathBuf {
    util::data_dir().join("start-task.txt")
}
fn schtasks(args: &[&str]) -> bool {
    let tool = folder("SystemRoot", r"System32\schtasks.exe");
    Command::new(tool).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).status().is_ok_and(|s| s.success())
}
fn task_xml(user: &str, exe: &str, dir: &str) -> String {
    let x = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (user, exe, dir) = (x(user), x(exe), x(dir));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>false</AllowHardTerminate>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>--startup</Arguments><WorkingDirectory>{dir}</WorkingDirectory></Exec></Actions>
</Task>
"#
    )
}
/// Make or remove that task. Waits for the tool of Windows, so not for the interface.
pub fn start_task(on: bool) {
    let name = task_name();
    let _ = std::fs::remove_file(task_note());
    if !on {
        schtasks(&["/Delete", "/TN", &name, "/F"]);
        return;
    }
    let user = format!("{}\\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
    let me = exe();
    let dir = me.parent().map(|p| p.display().to_string()).unwrap_or_default();
    let xml = util::data_dir().join("start-task.xml");
    let bytes: Vec<u8> = std::iter::once(0xfeff).chain(task_xml(&user, &me.display().to_string(), &dir).encode_utf16()).flat_map(u16::to_le_bytes).collect();
    if std::fs::write(&xml, bytes).is_ok() && schtasks(&["/Create", "/TN", &name, "/XML", &xml.to_string_lossy(), "/F"]) {
        let _ = std::fs::write(task_note(), me.display().to_string());
    }
    let _ = std::fs::remove_file(xml);
}
/// Autostart set up by an earlier version or by the setup program has no task yet.
pub fn start_early() {
    let me = exe().display().to_string();
    let listed = util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some_and(|l| l.to_lowercase().contains(&me.to_lowercase()));
    if listed && autostart() && std::fs::read_to_string(task_note()).ok().as_deref() != Some(me.as_str()) {
        util::thread("start-task", || {
            let _ = set_autostart(true);
            start_task(true);
        });
    }
}
pub fn set_autostart(on: bool) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        // Not both of them.
        for old in OLD {
            util::reg_delete(HKEY_CURRENT_USER, RUN, old);
        }
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &start_line())
    } else {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        Ok(())
    }
}

/// Switch off Windows' own window animation, or put it back. A note is kept only if it was us who switched it
/// off, so that somebody who had it off before still has it off afterwards.
pub fn native_motion(off: bool) {
    // Two changes at once must not cross.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock();
    motion_with(off, &util::data_dir().join("native-motion.txt"), util::min_animate(), util::set_min_animate);
}
fn motion_with(off: bool, note: &Path, now: Option<bool>, set: impl FnOnce(bool) -> bool) {
    if off {
        if now == Some(true) && std::fs::write(note, "1").is_ok() && !set(false) {
            let _ = std::fs::remove_file(note);
        }
    } else if note.exists() && set(true) {
        let _ = std::fs::remove_file(note);
    }
}
fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\Obar")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Obar.lnk")
}

/// This program had other names before. End a copy under one of them, or there would be two bars, and start from
/// its settings and lists. They are copied, so they are still there for the old program.
pub fn take_over() {
    if std::env::var_os("SMOOTH_HOME").is_some() {
        return;
    }
    let new = util::data_dir();
    let found: Vec<PathBuf> = OLD.iter().map(|n| folder("LOCALAPPDATA", n)).filter(|d| d.is_dir()).collect();
    for old in &found {
        if let Some(pid) = crate::win::call_at(&HSTRING::from(old.as_os_str()), Call::Quit) {
            crate::guard::ended(pid, Duration::from_secs(10));
        }
    }
    let Some(old) = found.first().filter(|_| !new.exists()) else { return };
    // Under another name until it is complete.
    let part = new.with_extension("part");
    let _ = std::fs::remove_dir_all(&part);
    if copy_data(old, &part).is_ok() {
        let _ = std::fs::rename(&part, &new);
    }
}

/// An installed copy under another name would start along with this one. What it wrote into Windows is taken out;
/// its settings stay where they are.
fn remove_old(name: &str, file: &str) {
    let dir = folder("LOCALAPPDATA", "Programs").join(name);
    let exe = dir.join(file);
    if std::env::var_os("SMOOTH_HOME").is_some() || !exe.exists() || stop(&exe).is_err() {
        return;
    }
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, name);
    schtasks(&["/Delete", "/TN", &task_name_of(name), "/F"]);
    let link = format!("{name}.lnk");
    let _ = std::fs::remove_file(folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs").join(&link));
    if let Some(d) = util::desktop_dir() {
        let _ = std::fs::remove_file(PathBuf::from(d).join(&link));
    }
    util::reg_delete_tree(HKEY_CURRENT_USER, &format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{name}"));
    crate::update::clean_beside(&exe);
    for f in [file, "LICENSE.txt", "NOTICE.txt"] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    let _ = std::fs::remove_dir(dir);
}
fn copy_data(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (name, kind) = (e.file_name(), e.file_type()?);
        // These say how the other program left things, not what the user wants.
        if ["taskbar.txt", "crash.txt", "update.json"].iter().any(|n| name == *n) {
            continue;
        }
        if kind.is_dir() {
            copy_data(&e.path(), &to.join(name))?;
        } else if kind.is_file() {
            std::fs::copy(e.path(), to.join(name))?;
        }
    }
    Ok(())
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    call(Call::Quit);
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // It does not answer. The taskbar is given back here, as nobody else will.
    util::end_processes_of(file);
    taskbar::restore();
    for _ in 0..30 {
        std::thread::sleep(Duration::from_millis(100));
        if std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
    }
    Err(wrong(tr("Obar is still running")))
}

/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), home().join("obar.exe"));
    take_over();
    if from != to {
        stop(&to)?;
        std::fs::create_dir_all(home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
    }
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", APP),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    // Whoever had the old one start with Windows gets the same from this one.
    for old in OLD {
        if util::reg_text(HKEY_CURRENT_USER, RUN, old).is_some() {
            util::reg_delete(HKEY_CURRENT_USER, RUN, old);
            util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{path}\" --startup"))?;
        }
    }
    // Both can start by themselves, so both are taken out.
    remove_old("Orangebar", "orangebar.exe");
    remove_old("Orla", "orla.exe");
    if from != to {
        // From now on Windows starts the installed copy, not the downloaded one.
        if util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() {
            util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{path}\" --startup"))?;
        }
        Command::new(&to).spawn().map_err(wrong)?;
    }
    Ok(())
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = home().join("obar.exe");
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove Obar from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    let to = home().join("obar.exe");
    call(Call::Quit);
    std::thread::sleep(Duration::from_millis(1500));
    taskbar::restore();
    if claude_undo().is_ok() {
        // Both were only there to give the status line back.
        for f in [earlier_line(), before_us(&claude_settings())] {
            let _ = std::fs::remove_file(f);
        }
    }
    let _ = agy_undo();
    set_autostart(false)?;
    start_task(false);
    native_motion(false);
    let _ = std::fs::remove_file(shortcut());
    // What the setup program puts next to it.
    if let Some(d) = util::desktop_dir() {
        let _ = std::fs::remove_file(PathBuf::from(d).join("Obar.lnk"));
    }
    for f in ["LICENSE.txt", "NOTICE.txt"] {
        let _ = std::fs::remove_file(home().join(f));
    }
    crate::update::clean_beside(&to);
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    // A folder chosen by a variable may hold more than our files.
    let ours = std::env::var_os("SMOOTH_HOME").is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    } else if ours {
        smooth_core::store::forget(&util::data_dir());
    }
    ask(tr("Obar has been removed."), MB_OK | MB_ICONINFORMATION);
    if exe() == to {
        // A running program cannot delete itself, so a command does it a moment later:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), home().display());
        Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(home());
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("SMOOTH_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("Obar"), MB_OK | MB_ICONERROR);
    }
}

// Earlier versions showed the limits of AI programs, and to know them were the status line of two of them.

/// Undo what is left of features that are gone: those status lines, and the sign-in to Google.
pub fn clear_out() {
    let _ = (claude_undo(), agy_undo());
    for f in ["claude.json", "antigravity.json", "google.bin", "spotify.bin"] {
        let _ = std::fs::remove_file(util::data_dir().join(f));
    }
    let stash = util::data_dir().join("stash");
    smooth_platform::vault::take_back(&stash, std::time::Duration::ZERO);
    smooth_platform::vault::seal_old(&stash);
}

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// How the settings of Claude Code were before Smooth first changed them.
fn before_us(settings: &Path) -> PathBuf {
    settings.with_extension("json.before-smooth")
}
/// The status line the user had before, which keeps working.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.txt")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
/// Give the user their own status line back.
fn claude_undo() -> Result<(), String> {
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_settings(m)
}

const AGY_FLAG: &str = "--agy-statusline";

fn agy_settings() -> PathBuf {
    folder("USERPROFILE", r".gemini\antigravity-cli").join("settings.json")
}
fn agy_earlier_line() -> PathBuf {
    util::data_dir().join("agy-line.txt")
}
fn read_agy_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = agy_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_agy_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&agy_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn agy_undo() -> Result<(), String> {
    let mut m = read_agy_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(AGY_FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(agy_earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_agy_settings(m)
}

#[cfg(test)]
mod tests {
    use super::motion_with;

    #[test]
    fn native_motion_goes_back_only_if_we_took_it() {
        let note = std::env::temp_dir().join(format!("obar-motion-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&note);
        let on = std::cell::Cell::new(true);
        let go = |off: bool| {
            motion_with(off, &note, Some(on.get()), |v| {
                on.set(v);
                true
            })
        };
        go(true);
        go(true);
        assert!(!on.get() && note.exists());
        go(false);
        assert!(on.get() && !note.exists());
        // Off before we came: stays off.
        on.set(false);
        go(true);
        go(false);
        assert!(!on.get());
        // Refused: no note that would turn it on later.
        motion_with(true, &note, Some(true), |_| false);
        assert!(!note.exists());
    }
}
