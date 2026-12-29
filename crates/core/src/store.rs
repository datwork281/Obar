//! Things the user keeps: to-dos, own events, screen time. Plain JSON files, written atomically.
use crate::date::Date;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

/// The text of a file, or `None` if there is no such file. What the program cannot read it would
/// replace with the next save, so a file that is busy is tried again, and one that is not proper
/// text is copied to `.bad` first.
pub fn read(path: &Path) -> Option<String> {
    let b = read_bytes(path)?;
    if let Some(b) = b.strip_prefix(&[0xff, 0xfe]) {
        // What Notepad calls Unicode.
        return Some(String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()));
    }
    let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b);
    if std::str::from_utf8(b).is_err() {
        let _ = std::fs::copy(path, path.with_extension("bad"));
    }
    Some(String::from_utf8_lossy(b).into_owned())
}
pub fn read_bytes(path: &Path) -> Option<Vec<u8>> {
    for wait in [0, 50, 150, 400, 900] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        match std::fs::read(path) {
            Ok(b) => return Some(b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(_) => {}
        }
    }
    if std::fs::rename(path, path.with_extension("bad")).is_err() {
        // Somebody still holds it. What is in it must not be written over with what we begin with instead.
        UNREAD.lock().unwrap().insert(path.to_path_buf());
    }
    None
}
/// Files that are there but could not be read.
static UNREAD: std::sync::Mutex<std::collections::BTreeSet<std::path::PathBuf>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

/// Reads a file, or gives the default. A file that makes no sense is kept as `.bad`.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Some(text) = read(path) else { return T::default() };
    serde_json::from_str(&text).unwrap_or_else(|_| {
        let _ = std::fs::rename(path, path.with_extension("bad"));
        T::default()
    })
}

/// A list in which one damaged entry does not cost the others. If there is one, the file is kept as `.bad` too.
pub fn load_list<T: DeserializeOwned>(path: &Path) -> Vec<T> {
    let all: Vec<serde_json::Value> = load(path);
    let n = all.len();
    let good: Vec<T> = all.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
    if good.len() < n {
        let _ = std::fs::copy(path, path.with_extension("bad"));
    }
    good
}
/// The same for a list inside of something.
pub fn good_ones<'de, T: DeserializeOwned, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Vec::<serde_json::Value>::deserialize(d)?.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    write_atomic(path, serde_json::to_string_pretty(value)?.as_bytes())
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if UNREAD.lock().unwrap().contains(path) {
        match std::fs::rename(path, path.with_extension("bad")) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => drop(UNREAD.lock().unwrap().remove(path)),
        }
    }
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    // Or a power cut could leave the new name with nothing behind it.
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

/// A timer that outlives a restart of the program.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptTimer {
    pub total: i64,
    /// Milliseconds that were left when it was written down.
    pub left: i64,
    /// That moment, in seconds since 1970.
    pub at: i64,
    pub paused: bool,
    pub focus: bool,
}
impl KeptTimer {
    /// Milliseconds left now, if it still runs.
    pub fn now(&self, utc: i64) -> Option<i64> {
        let gone = if self.paused { 0 } else { (utc - self.at).max(0) * 1000 };
        Some(self.left - gone).filter(|l| self.total > 0 && *l > 0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Todo {
    pub text: String,
    pub done: bool,
    pub day: Date,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnEvent {
    pub title: String,
    pub start: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScreenTime {
    /// Day → app → seconds.
    pub days: BTreeMap<String, BTreeMap<String, i64>>,
}

impl ScreenTime {
    pub fn add(&mut self, day: Date, app: &str, secs: i64) {
        *self.days.entry(day.key()).or_default().entry(app.to_string()).or_default() += secs;
        let oldest = day.add(-60).key();
        self.days.retain(|k, _| *k >= oldest);
    }
    pub fn total(&self, day: Date) -> i64 {
        self.days.get(&day.key()).map_or(0, |d| d.values().sum())
    }
    pub fn top(&self, day: Date, n: usize) -> Vec<(String, i64)> {
        let mut v: Vec<_> = self.days.get(&day.key()).into_iter().flatten().map(|(a, s)| (a.clone(), *s)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }
    /// Most-used app ids over the last 7 days (including today), ordered by usage.
    pub fn recent_apps(&self, today: Date, n: usize) -> Vec<String> {
        let mut totals: BTreeMap<String, i64> = BTreeMap::new();
        for offset in 0..7 {
            let key = today.add(-offset).key();
            if let Some(day_map) = self.days.get(&key) {
                for (app, secs) in day_map {
                    *totals.entry(app.clone()).or_default() += *secs;
                }
            }
        }
        let mut v: Vec<_> = totals.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.into_iter().take(n).map(|(a, _)| a).collect()
    }
}

/// Hourly network byte totals (UTC hour bucket -> `(down_bytes, up_bytes)`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NetUsage {
    pub hours: BTreeMap<i64, (u64, u64)>,
}

impl NetUsage {
    pub fn add(&mut self, utc: i64, down: u64, up: u64) {
        if down == 0 && up == 0 {
            return;
        }
        let bucket = utc.div_euclid(3600);
        let e = self.hours.entry(bucket).or_default();
        e.0 = e.0.saturating_add(down);
        e.1 = e.1.saturating_add(up);
        let cutoff = bucket - 48;
        self.hours.retain(|k, _| *k >= cutoff);
    }
    pub fn last_24h(&self, utc: i64) -> (u64, u64) {
        let cur = utc.div_euclid(3600);
        let from = cur - 23;
        self.hours.range(from..=cur).fold((0u64, 0u64), |acc, (_, &(d, u))| (acc.0.saturating_add(d), acc.1.saturating_add(u)))
    }
    pub fn today(&self, local_now: i64, utc_now: i64) -> (u64, u64) {
        let since_midnight = local_now.rem_euclid(crate::date::DAY);
        let start_utc = utc_now - since_midnight;
        let from = start_utc.div_euclid(3600);
        let cur = utc_now.div_euclid(3600);
        self.hours.range(from..=cur).fold((0u64, 0u64), |acc, (_, &(d, u))| (acc.0.saturating_add(d), acc.1.saturating_add(u)))
    }
}

/// Smooth is removed and the settings stay: what nobody would miss goes, copies of what is elsewhere and notes of the program to itself.
pub fn forget(dir: &Path) {
    for f in ["claude.json", "crash.txt", "update.json", "timer.json", "weather.json", "spotify.bin"] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    let _ = std::fs::remove_dir_all(dir.join("calendars"));
    // Only goes if nothing is left in it.
    let _ = std::fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_damaged_entry_costs_only_itself() {
        let dir = std::env::temp_dir().join(format!("smooth-list-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("todos.json");
        std::fs::write(&p, r#"[{"title":"a","start":1},{"title":7},{"title":"b","start":2}]"#).unwrap();
        let v: Vec<OwnEvent> = load_list(&p);
        assert_eq!(v.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert!(p.with_extension("bad").exists());
        let s: crate::stash::Stash = serde_json::from_str(r#"{"items":[{"id":1,"at":1,"pinned":false,"kind":{"Text":"x"}},{"id":2,"kind":"?"}],"next":2}"#).unwrap();
        assert_eq!(s.items.len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_timer_goes_on() {
        let t = KeptTimer { total: 600, left: 90_000, at: 1000, paused: false, focus: true };
        assert_eq!((t.now(1002), t.now(990), t.now(1090)), (Some(88_000), Some(90_000), None));
        assert_eq!(KeptTimer { paused: true, ..t }.now(5000), Some(90_000));
        assert_eq!(KeptTimer::default().now(0), None);
    }
    #[test]
    fn forgets_only_what_is_not_the_users() {
        let dir = std::env::temp_dir().join(format!("smooth-forget-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("calendars")).unwrap();
        for f in ["claude.json", "crash.txt", "update.json", "calendars/a.ics", "config.toml", "todos.json"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        forget(&dir);
        let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["config.toml", "todos.json"]);
        left.iter().for_each(|f| std::fs::remove_file(dir.join(f)).unwrap());
        forget(&dir);
        assert!(!dir.exists(), "an empty folder is of no use to anyone");
    }
    #[test]
    fn broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-test-{}.json", std::process::id()));
        std::fs::write(&p, "{oops").unwrap();
        let v: Vec<Todo> = load(&p);
        assert!(v.is_empty() && p.with_extension("bad").exists());
        save(&p, &vec![Todo { text: "x".into(), done: true, day: Date::new(2026, 1, 2) }]).unwrap();
        assert_eq!(load::<Vec<Todo>>(&p).len(), 1);
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(p.with_extension("bad"));
    }
    #[test]
    fn reads_what_editors_write() {
        let p = std::env::temp_dir().join(format!("smooth-read-{}.txt", std::process::id()));
        let bad = p.with_extension("bad");
        assert_eq!(read(&p), None);
        for (bytes, text, kept) in [(&b"\xef\xbb\xbf\xc5\xbb"[..], "Ż", false), (b"\xff\xfe\x7b\x01a\0", "Ża", false), (b"a = \xaf", "a = \u{fffd}", true)] {
            std::fs::write(&p, bytes).unwrap();
            assert_eq!((read(&p).as_deref(), bad.exists()), (Some(text), kept));
        }
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&bad);
    }
    #[test]
    fn screen_time() {
        let mut s = ScreenTime::default();
        let d = Date::new(2026, 12, 24);
        s.add(d.add(-100), "Old", 5);
        s.add(d, "Edge", 60);
        s.add(d, "Notepad", 90);
        s.add(d, "Edge", 60);
        assert_eq!((s.total(d), s.top(d, 1)), (210, vec![("Edge".into(), 120)]));
        assert_eq!(s.recent_apps(d, 2), vec!["Edge", "Notepad"]);
        assert_eq!(s.days.len(), 1);
    }
    #[test]
    fn net_usage_tracks_today_and_24h() {
        let mut n = NetUsage::default();
        let utc = 1_782_300_000i64;
        n.add(utc - 30 * 3600, 999, 999);
        n.add(utc - 5 * 3600, 1000, 500);
        n.add(utc, 2000, 1000);
        assert_eq!(n.last_24h(utc), (3000, 1500));
        // If local time is 2h past midnight, only current bucket is today.
        let local = (utc / crate::date::DAY) * crate::date::DAY + 7200;
        assert_eq!(n.today(local, utc), (2000, 1000));
    }
}
