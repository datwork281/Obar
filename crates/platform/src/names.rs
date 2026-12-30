//! The names of the files on all fixed disks, read once in the background and kept up to date while the program runs.
//! It takes no rights beyond those of the user: what the user may not see is not in here either.
use crate::files::Hit;
use crate::util::{data_dir, thread};
use smooth_core::names::{written, Names, Query};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

struct Disk {
    letter: char,
    /// `C:`, or a folder that stands in for a whole disk in a test. Without a stroke at the end.
    root: String,
    names: RwLock<Names>,
    ready: AtomicBool,
    /// What appeared since somebody last looked.
    news: Mutex<Vec<String>>,
    /// Too much happened at once to be told one by one.
    missed: AtomicBool,
    /// The folder that is watched, while it is.
    watch: Mutex<Option<isize>>,
}
/// Counts up when it starts or stops: threads of an earlier turn see that they are no longer wanted.
static TURN: AtomicU64 = AtomicU64::new(0);
static DISKS: Mutex<Option<Vec<Arc<Disk>>>> = Mutex::new(None);

fn disks() -> Vec<Arc<Disk>> {
    DISKS.lock().map(|d| d.clone().unwrap_or_default()).unwrap_or_default()
}
fn file(letter: char) -> PathBuf {
    data_dir().join(format!("names-{letter}.bin"))
}

/// Start or stop. After stopping nothing of it is left, neither in memory nor on the disk.
pub fn run(on: bool) {
    on_these(on, || crate::stats::fixed().into_iter().map(|l| format!("{l}:")).collect())
}
fn on_these(on: bool, roots: impl FnOnce() -> Vec<String>) {
    let Ok(mut d) = DISKS.lock() else { return };
    if on == d.is_some() {
        return;
    }
    let turn = TURN.fetch_add(1, SeqCst) + 1;
    if !on {
        for disk in d.take().unwrap_or_default() {
            if let Ok(w) = disk.watch.lock() {
                if let Some(h) = *w {
                    unsafe { _ = CancelIoEx(HANDLE(h as _), None) };
                }
            }
        }
        thread("names", move || {
            for l in 'A'..='Z' {
                if TURN.load(SeqCst) == turn {
                    let _ = std::fs::remove_file(file(l));
                }
            }
        });
        return;
    }
    let all: Vec<_> = roots()
        .into_iter()
        .filter_map(|root| {
            let letter = root.chars().next()?;
            let names = RwLock::new(Names::of(&root));
            Some(Arc::new(Disk { letter, root, names, ready: AtomicBool::new(false), news: Default::default(), missed: AtomicBool::new(false), watch: Mutex::new(None) }))
        })
        .collect();
    *d = Some(all.clone());
    drop(d);
    thread("names", move || keep(all, turn));
}

/// How many names are known, and whether all disks have been read. Does not wait for anybody.
pub fn known() -> (usize, bool) {
    let d = disks();
    let ready = |d: &Arc<Disk>| d.ready.load(SeqCst);
    (d.iter().filter(|d| ready(d)).filter_map(|d| d.names.try_read().ok().map(|n| n.len())).sum(), !d.is_empty() && d.iter().all(ready))
}
/// The best ones on the disks that have been read. Only what is still there.
pub fn find(q: &Query, max: usize) -> Vec<Hit> {
    let now = crate::util::now();
    let mut v: Vec<_> = disks().iter().filter(|d| d.ready.load(SeqCst)).filter_map(|d| d.names.read().ok().map(|n| n.find(q, now, max * 5))).flatten().collect();
    v.sort_by_key(|f| std::cmp::Reverse((f.rank, f.time)));
    check(q, v.into_iter().map(|f| (f.path, f.rank)), now, max)
}
/// Leave out what is gone, and look at how fresh the rest really is.
pub(crate) fn check(q: &Query, found: impl Iterator<Item = (String, i32)>, now: i64, max: usize) -> Vec<Hit> {
    let mut v: Vec<(i32, u32, Hit)> = found
        .filter_map(|(path, _)| {
            let m = std::fs::symlink_metadata(&path).ok()?;
            let name = path.rsplit('\\').next().unwrap_or_default().to_string();
            Some((q.rank(&name, written(&m), now, smooth_core::names::is_dull(&path)), written(&m), Hit { name, folder: m.is_dir(), often: false, path }))
        })
        // One more than are shown, because the order can still change.
        .take(max * 2)
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse((x.0, x.1)));
    v.into_iter().take(max).map(|x| x.2).collect()
}

/// Read everything out of the way of others: slowly, and only when the disk has nothing better to do.
fn keep(all: Vec<Arc<Disk>>, turn: u64) {
    let wanted = move || TURN.load(SeqCst) == turn;
    for d in &all {
        if let Some(n) = Names::load(&file(d.letter), &d.root) {
            put(d, n);
        }
    }
    unsafe { _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
    // Signing in is busy enough.
    let wait = if all.iter().all(|d| d.ready.load(SeqCst)) { 45 } else { 8 };
    if !rest(wait, &wanted) {
        return;
    }
    for d in &all {
        // A disk that can be unplugged is not held on to: Windows would not let it go.
        if !unplugs(d.letter) {
            let d = d.clone();
            thread("watch", move || watch(&d, &wanted));
        }
    }
    // Listening comes before reading, or what is made in between is never heard of.
    let listens = |d: &Arc<Disk>| unplugs(d.letter) || d.missed.load(SeqCst) || d.watch.lock().is_ok_and(|w| w.is_some());
    for _ in 0..60 {
        if all.iter().all(listens) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(50));
    let read = |d: &Disk| {
        // Without somebody listening there will be more to miss.
        d.missed.store(!unplugs(d.letter) && d.watch.lock().is_ok_and(|w| w.is_none()), SeqCst);
        if let Some(n) = Names::read(&d.root, Path::new(&format!("{}\\", d.root)), &wanted) {
            if wanted() {
                let _ = n.save(&file(d.letter));
                put(d, n);
            }
        }
    };
    all.iter().for_each(|d| read(d));
    let mut since = Instant::now();
    while rest(2, &wanted) {
        for d in &all {
            let news = d.news.lock().map(|mut n| std::mem::take(&mut *n)).unwrap_or_default();
            let root = format!("{}\\", d.root);
            for rel in news {
                Names::came(&d.names, Path::new(&root), &rel, &wanted);
            }
        }
        // Not again and again on a disk that is always busy.
        if since.elapsed() > Duration::from_secs(4 * 3600) {
            since = Instant::now();
            for d in &all {
                if d.missed.load(SeqCst) || d.names.read().is_ok_and(|n| n.added > 100_000) {
                    read(d);
                }
            }
        }
    }
}
fn put(d: &Disk, n: Names) {
    if let Ok(mut now) = d.names.write() {
        *now = n;
        d.ready.store(true, SeqCst);
    }
}
fn rest(secs: u64, wanted: &dyn Fn() -> bool) -> bool {
    for _ in 0..secs * 2 {
        if !wanted() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    wanted()
}

/// Is the disk behind a cable? Asking takes no rights.
pub(crate) fn unplugs(letter: char) -> bool {
    unsafe {
        let Ok(h) = CreateFileW(&HSTRING::from(format!(r"\\.\{letter}:")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return false };
        let ask = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, ..Default::default() };
        // Room for the names of the maker that follow it.
        let mut b = [0u64; 128];
        let ok = DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&ask as *const _ as _), size_of_val(&ask) as u32, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, None, None).is_ok();
        let _ = CloseHandle(h);
        const USB: i32 = 7;
        const FIREWIRE: i32 = 4;
        ok && [USB, FIREWIRE].contains(&(*(b.as_ptr() as *const STORAGE_DEVICE_DESCRIPTOR)).BusType.0)
    }
}

/// Write down what appears on a disk until nobody wants to know any more.
fn watch(d: &Disk, wanted: &dyn Fn() -> bool) {
    unsafe {
        let root = HSTRING::from(format!("{}\\", d.root));
        let Ok(h) = CreateFileW(&root, FILE_LIST_DIRECTORY.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None) else {
            d.missed.store(true, SeqCst);
            return;
        };
        if let Ok(mut w) = d.watch.lock() {
            *w = Some(h.0 as isize);
        }
        // In numbers of four bytes, which is how the entries are aligned.
        let mut b = vec![0u32; 64 * 1024];
        while wanted() {
            let mut n = 0;
            if ReadDirectoryChangesW(h, b.as_mut_ptr() as _, (b.len() * 4) as u32, true, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME, Some(&mut n), None, None).is_err() {
                break;
            }
            // Nothing written means that there was more than fits.
            if n == 0 {
                d.missed.store(true, SeqCst);
                continue;
            }
            let bytes = std::slice::from_raw_parts(b.as_ptr() as *const u8, (n as usize).min(b.len() * 4));
            let came = news(bytes);
            if let Ok(mut v) = d.news.lock() {
                if v.len() + came.len() > 50_000 {
                    d.missed.store(true, SeqCst);
                } else {
                    v.extend(came);
                }
            }
        }
        if wanted() {
            d.missed.store(true, SeqCst);
        }
        if let Ok(mut w) = d.watch.lock() {
            *w = None;
            let _ = CloseHandle(h);
        }
    }
}
/// The paths that are new in what Windows reports: things made, and things that got another name.
fn news(b: &[u8]) -> Vec<String> {
    let word = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize);
    let mut at = 0;
    let mut out = vec![];
    while let (Some(next), Some(what), Some(len)) = (word(at), word(at + 4), word(at + 8)) {
        if [FILE_ACTION_ADDED.0 as usize, FILE_ACTION_RENAMED_NEW_NAME.0 as usize].contains(&what) {
            let Some(name) = b.get(at + 12..at + 12 + len) else { break };
            let name = String::from_utf16_lossy(&name.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>());
            // Here already, because programs write into these all the time.
            if !smooth_core::names::noisy(&format!("X:\\{name}")) {
                out.push(name);
            }
        }
        if next == 0 {
            break;
        }
        at += next;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_windows_reports() {
        let mut b = vec![];
        let all = [(1u32, r"a\Tết.txt"), (2, "gone.txt"), (4, "old.txt"), (5, "new.txt"), (1, r"Users\me\AppData\x.tmp")];
        for (i, (what, name)) in all.iter().enumerate() {
            let w: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let size = (12 + w.len()).next_multiple_of(4);
            b.extend(if i + 1 < all.len() { size as u32 } else { 0 }.to_le_bytes());
            b.extend(what.to_le_bytes());
            b.extend((w.len() as u32).to_le_bytes());
            b.extend(&w);
            b.resize(b.len().next_multiple_of(4), 0);
        }
        assert_eq!(news(&b), [r"a\Tết.txt", "new.txt"]);
        for cut in 0..b.len() {
            news(&b[..cut]);
        }
    }
    /// From the start to the end. A folder stands in for the disk: how long a whole one takes depends on the computer.
    #[test]
    fn reads_follows_and_forgets() {
        from_start_to_end(|place| place.to_string_lossy().into_owned());
    }
    #[test]
    #[ignore = "reads the whole disk of the user"]
    fn reads_follows_and_forgets_a_whole_disk() {
        from_start_to_end(|place| place.to_string_lossy()[..2].to_string());
    }
    fn from_start_to_end(root: impl Fn(&Path) -> String) {
        let place = PathBuf::from(std::env::var("USERPROFILE").unwrap()).join("obar names test");
        let _ = std::fs::remove_dir_all(&place);
        std::fs::create_dir_all(place.join("Hồ sơ")).unwrap();
        std::fs::create_dir_all(data_dir()).unwrap();
        std::fs::write(place.join("Hồ sơ").join("đơn xin việc.txt"), "x").unwrap();
        let letter = place.to_string_lossy().chars().next().unwrap();
        let _ = std::fs::remove_file(file(letter));
        // In a folder of the user: at the top of the disk only an administrator may make files.
        let later = place.join("đơn xin nghỉ.txt");
        on_these(true, || vec![root(&place)]);
        let until = |what: &dyn Fn() -> bool, secs| {
            (0..secs * 10).any(|_| {
                what() || {
                    std::thread::sleep(Duration::from_millis(100));
                    false
                }
            })
        };
        let ask = |q: &str| find(&Query::new(q).unwrap(), 9).into_iter().map(|h| h.name).collect::<Vec<_>>();
        assert!(until(&|| known().1, 60));
        assert_eq!(ask("don xin"), ["đơn xin việc.txt"]);
        assert_eq!(ask(r"ho so\viec"), ["đơn xin việc.txt"]);
        std::fs::write(&later, "x").unwrap();
        assert!(until(&|| ask("don xin").len() == 2, 15), "{:?}", ask("don xin"));
        std::fs::remove_file(place.join("Hồ sơ").join("đơn xin việc.txt")).unwrap();
        assert_eq!(ask("don xin"), ["đơn xin nghỉ.txt"]);
        assert!(file(letter).exists());
        std::fs::remove_file(later).unwrap();
        on_these(false, Vec::new);
        assert!(until(&|| !file(letter).exists(), 10) && ask("don xin").is_empty() && known() == (0, false));
        std::fs::remove_dir_all(place).unwrap();
    }
    #[test]
    fn watches_a_folder() {
        // The same calls, on a disk that is there in every test.
        let letter = std::env::temp_dir().to_string_lossy().chars().next().unwrap();
        let d = Arc::new(Disk {
            letter,
            root: format!("{letter}:"),
            names: RwLock::new(Names::of("X:")),
            ready: AtomicBool::new(true),
            news: Default::default(),
            missed: AtomicBool::new(false),
            watch: Mutex::new(None),
        });
        let on = Arc::new(AtomicBool::new(true));
        let (d2, on2) = (d.clone(), on.clone());
        let t = std::thread::spawn(move || watch(&d2, &|| on2.load(SeqCst)));
        std::thread::sleep(Duration::from_millis(400));
        assert!(d.watch.lock().unwrap().is_some());
        let _ = unplugs(letter);
        // Stopping gets through although nothing happens on the disk.
        on.store(false, SeqCst);
        for _ in 0..40 {
            if let Some(h) = *d.watch.lock().unwrap() {
                unsafe { _ = CancelIoEx(HANDLE(h as _), None) };
            }
            std::thread::sleep(Duration::from_millis(50));
            if t.is_finished() {
                break;
            }
        }
        assert!(t.is_finished() && d.watch.lock().unwrap().is_none());
    }
}
