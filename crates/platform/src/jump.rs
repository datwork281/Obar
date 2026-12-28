//! The list an app has on its icon in the taskbar: things to do, and what was opened with it last.
use crate::util::take;
use smooth_core::jump::{file_name, links};
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Jump {
    pub title: String,
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Something the app can do: a program, its arguments, and the folder to start in.
    Run(String, String, String),
    /// A file or a folder.
    File(String),
}

const TASKS: usize = 5;
const FILES: usize = 6;

/// Slow, so not for the interface. Things to do come first.
pub fn list(id: &str) -> Vec<Jump> {
    unsafe {
        // The list of recent files refuses to work on a thread that shares its objects with others.
        let own = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let (mut tasks, opened) = custom(id);
        tasks.truncate(TASKS);
        let mut files = recent(id).unwrap_or_default();
        // Some apps keep their own list instead.
        for o in opened {
            if !files.iter().any(|f| f.title == o.title) {
                files.push(o);
            }
        }
        files.truncate(FILES);
        tasks.append(&mut files);
        if own {
            CoUninitialize();
        }
        tasks
    }
}

/// As many as there is room for, some of each kind.
pub fn fit(all: Vec<Jump>, room: usize) -> Vec<Jump> {
    let (mut tasks, mut files): (Vec<_>, Vec<_>) = all.into_iter().partition(|j| matches!(j.to, To::Run(..)));
    files.truncate(room.saturating_sub(tasks.len()).max(room / 2));
    tasks.truncate(room - files.len());
    tasks.append(&mut files);
    tasks
}

fn custom(id: &str) -> (Vec<Jump>, Vec<Jump>) {
    let read = || {
        let dir = PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Recent\CustomDestinations");
        std::fs::read(dir.join(file_name(id))).ok()
    };
    let bytes = read().unwrap_or_default();
    let (mut tasks, mut other) = (vec![], vec![]);
    // A browser may list a great many pages.
    for (task, link) in links(&bytes).into_iter().take(40) {
        if let Some(j) = unsafe { SHCreateMemStream(Some(link)) }.and_then(|s| unsafe { load(&s) }.ok().flatten()) {
            if task { &mut tasks } else { &mut other }.push(j);
        }
    }
    (tasks, other)
}
unsafe fn load(s: &IStream) -> Result<Option<Jump>> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.cast::<IPersistStream>()?.Load(s)?;
        link(&l)
    }
}
/// `None` for a line between others, and for what only Explorer can start.
unsafe fn link(l: &IShellLinkW) -> Result<Option<Jump>> {
    unsafe {
        let text = |f: &dyn Fn(&mut [u16]) -> Result<()>| {
            let mut b = [0u16; 2048];
            f(&mut b).map(|_| crate::util::text(&b)).unwrap_or_default()
        };
        let path = text(&|b| l.GetPath(b, std::ptr::null_mut(), 0));
        if path.is_empty() {
            return Ok(None);
        }
        let args = text(&|b| l.GetArguments(b));
        let mut title = l.cast::<IPropertyStore>().and_then(|p| p.GetValue(&PKEY_Title)).map(|v| v.to_string()).unwrap_or_default();
        if title.starts_with('@') {
            // The name is in a file of the app, in the language of Windows.
            let from = HSTRING::from(&title);
            title = text(&|b| SHLoadIndirectString(&from, b, None));
        }
        if title.is_empty() {
            title = text(&|b| l.GetDescription(b));
        }
        if title.is_empty() {
            title = std::path::Path::new(&path).file_name().unwrap_or_default().to_string_lossy().into_owned();
        }
        let to = if args.is_empty() && !path.to_lowercase().ends_with(".exe") { To::File(path) } else { To::Run(path, args, text(&|b| l.GetWorkingDirectory(b))) };
        Ok(Some(Jump { title: title.trim().to_string(), to }))
    }
}
/// What Windows itself has noted. Empty when its owner does not want it to.
unsafe fn recent(id: &str) -> Result<Vec<Jump>> {
    unsafe {
        let lists: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
        lists.SetAppID(&HSTRING::from(id))?;
        let kind = if id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) { ADLT_FREQUENT } else { ADLT_RECENT };
        let all: IObjectArray = lists.GetList(kind, FILES as u32)?;
        let mut out = vec![];
        for i in 0..all.GetCount()? {
            let Ok(one) = all.GetAt::<IUnknown>(i) else { continue };
            if let Ok(item) = one.cast::<IShellItem>() {
                let (name, path) = (item.GetDisplayName(SIGDN_NORMALDISPLAY).map(take).unwrap_or_default(), item.GetDisplayName(SIGDN_FILESYSPATH).map(take).unwrap_or_default());
                if !path.is_empty() {
                    out.push(Jump { title: name, to: To::File(path) });
                }
            } else if let Ok(l) = one.cast::<IShellLinkW>() {
                out.extend(link(&l).ok().flatten());
            }
        }
        Ok(out)
    }
}

pub fn go(program: &str, args: &str, dir: &str) -> bool {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(program), &HSTRING::from(args), &HSTRING::from(dir), windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL).0 as isize > 32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

    #[test]
    fn a_list_written_by_an_app_is_read() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            l.SetPath(w!("C:\\windows\\system32\\notepad.exe")).unwrap();
            l.SetArguments(w!("--incognito")).unwrap();
            l.SetDescription(w!("Cửa sổ ẩn danh")).unwrap();
            let s = SHCreateMemStream(None).unwrap();
            l.cast::<IPersistStream>().unwrap().Save(&s, true).unwrap();
            let mut len = 0;
            s.Seek(0, STREAM_SEEK_END, Some(&mut len)).unwrap();
            s.Seek(0, STREAM_SEEK_SET, None).unwrap();
            let mut bytes = vec![0u8; len as usize];
            s.Read(bytes.as_mut_ptr() as _, len as u32, None).ok().unwrap();
            let file = [&[2u8, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0][..], &bytes[4..20], &bytes, &[0xAB, 0xFB, 0xBF, 0xBA]].concat();
            let all = links(&file);
            assert_eq!((all.len(), all[0].0), (1, true));
            let j = load(&SHCreateMemStream(Some(all[0].1)).unwrap()).unwrap().unwrap();
            assert_eq!(j.title, "Cửa sổ ẩn danh");
            assert!(matches!(&j.to, To::Run(p, a, _) if p.to_lowercase().ends_with("notepad.exe") && a == "--incognito"), "{j:?}");
            let _ = l.cast::<IPropertyStore>();
        }
    }
    #[test]
    fn a_small_screen_gets_some_of_each() {
        let j = |to| Jump { title: String::new(), to };
        let all: Vec<_> = (0..5).map(|_| j(To::Run(String::new(), String::new(), String::new()))).chain((0..6).map(|_| j(To::File(String::new())))).collect();
        let count = |room| {
            let v = fit(all.clone(), room);
            (v.iter().filter(|j| matches!(j.to, To::Run(..))).count(), v.iter().filter(|j| matches!(j.to, To::File(_))).count())
        };
        assert_eq!([count(20), count(11), count(7), count(1), count(0)], [(5, 6), (5, 6), (4, 3), (1, 0), (0, 0)]);
    }
    #[test]
    fn nothing_is_known_of_an_app_that_is_not_there() {
        assert!(list("Nobody.HasThisApp").is_empty());
    }
}
