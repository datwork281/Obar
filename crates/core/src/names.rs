//! The names of all files on a disk, kept small enough to hold in memory and to look through at every key.
//!
//! An entry knows its own name and the entry it lies in. Whoever lies in something always comes after it, so one pass
//! from the front is enough to know which folders fit, and nothing can go round in circles.
use crate::search::fold;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::RwLock;

const FOLDER: u8 = 1;
/// Belongs to an installed program: found, but after what people made themselves.
const DULL: u8 = 2;
/// More than anybody has. Beyond it the list stops growing instead of eating the memory.
const MOST: usize = 6_000_000;
const MAGIC: &[u8; 8] = b"obnames1";

#[derive(Clone, Copy, Debug, PartialEq)]
struct Item {
    parent: u32,
    at: u32,
    /// Seconds since 1970 when it was last written to.
    time: u32,
    len: u16,
    kind: u8,
}

/// One disk, or one folder on the way into the list of a disk.
#[derive(Debug, Default)]
pub struct Names {
    text: Vec<u8>,
    items: Vec<Item>,
    /// The folders by their path, which is only kept as a number.
    folders: HashMap<u64, u32>,
    /// How many were added since the list was made. What is gone stays in it, so after many it is made anew.
    pub added: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub path: String,
    pub name: String,
    pub folder: bool,
    pub time: u32,
    pub rank: i32,
}

/// What nobody looks for: the insides of Windows and of programs, and what tools keep for themselves.
pub fn noise(name: &str, at_root: bool) -> bool {
    const ANYWHERE: [&str; 5] = ["system volume information", "appdata", "node_modules", ".git", "__pycache__"];
    const ROOT: [&str; 6] = ["windows", "windows.old", "recovery", "perflogs", "config.msi", "msocache"];
    let is = |of: &[&str]| of.iter().any(|n| name.eq_ignore_ascii_case(n));
    name.starts_with('$') || is(&ANYWHERE) || at_root && is(&ROOT)
}
fn dull(name: &str, at_root: bool) -> bool {
    at_root && ["program files", "program files (x86)", "programdata"].iter().any(|n| name.eq_ignore_ascii_case(n))
}
/// The same for a whole path, as others give it.
pub fn noisy(path: &str) -> bool {
    let mut parts = path.split('\\').filter(|p| !p.is_empty());
    parts.next();
    parts.enumerate().any(|(i, p)| noise(p, i == 0))
}
pub fn is_dull(path: &str) -> bool {
    path.split('\\').filter(|p| !p.is_empty()).nth(1).is_some_and(|p| dull(p, true))
}

fn mix(above: u64, name: &str) -> u64 {
    let mut h = above ^ 0xcbf2_9ce4_8422_2325;
    for c in name.chars().flat_map(char::to_lowercase) {
        h = (h ^ c as u64).wrapping_mul(0x0100_0000_01b3);
    }
    h.rotate_left(17).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// What is asked for: words of the name, and folders it lies in, `downloads\report`.
#[derive(Clone, Debug, PartialEq)]
pub struct Query {
    above: Vec<Vec<String>>,
    words: Vec<String>,
    whole: String,
}
impl Query {
    pub fn new(q: &str) -> Option<Query> {
        let low: String = q.trim().chars().map(fold).collect();
        let words = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        let mut parts: Vec<&str> = low.split('\\').collect();
        let last = parts.pop()?;
        let q = Query { above: parts.into_iter().map(words).filter(|w| !w.is_empty()).collect(), words: words(last), whole: words(last).join(" ") };
        (!q.words.is_empty() || !q.above.is_empty()).then_some(q)
    }
    pub fn folders(&self) -> impl Iterator<Item = &str> {
        self.above.iter().flatten().map(String::as_str)
    }
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.words.iter().map(String::as_str)
    }
    /// Does a file at this path fit?
    pub fn fits(&self, path: &str) -> bool {
        let mut parts: Vec<&str> = path.split('\\').collect();
        let name = parts.pop().unwrap_or_default();
        let mut met = 0;
        let mut low = String::new();
        for p in parts {
            met += (met < self.above.len() && holds(p.as_bytes(), &self.above[met], &mut low)) as usize;
        }
        met == self.above.len() && holds(name.as_bytes(), &self.words, &mut low)
    }
    /// How well the name fits, and how fresh the file is. What was changed today comes before what fits a little better.
    pub fn rank(&self, name: &str, time: u32, now: i64, dull: bool) -> i32 {
        let low: String = name.chars().map(fold).collect();
        let stem = low.rsplit_once('.').map_or(low.as_str(), |s| s.0);
        let fit = if self.words.is_empty() {
            0
        } else if low == self.whole || stem == self.whole {
            40
        } else if low.starts_with(&self.whole) {
            30
        } else if self.words.iter().all(|w| starts_a_word(&low, w)) {
            20
        } else {
            10
        };
        const DAY: i64 = 86_400;
        let fresh = match now - time as i64 {
            a if a < DAY => 14,
            a if a < 7 * DAY => 10,
            a if a < 31 * DAY => 6,
            a if a < 365 * DAY => 3,
            _ => 0,
        };
        fit + fresh - if dull { 25 } else { 0 }
    }
}
fn starts_a_word(low: &str, w: &str) -> bool {
    low.match_indices(w).any(|(i, _)| low[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric()))
}
/// Is every one of these somewhere in the name? `low` is only there to be used again.
fn holds(name: &[u8], words: &[String], low: &mut String) -> bool {
    if name.is_ascii() {
        return words.iter().all(|w| within(name, w.as_bytes()));
    }
    low.clear();
    low.extend(String::from_utf8_lossy(name).chars().map(fold));
    words.iter().all(|w| low.contains(w.as_str()))
}
/// `w` is in small letters already.
fn within(name: &[u8], w: &[u8]) -> bool {
    let Some(&first) = w.first() else { return true };
    let Some(last) = name.len().checked_sub(w.len()) else { return false };
    (0..=last).any(|i| name[i].to_ascii_lowercase() == first && name[i..i + w.len()].iter().zip(w).all(|(a, b)| a.to_ascii_lowercase() == *b))
}

impl Names {
    /// An empty list for `D:`, or for one folder.
    pub fn of(root: &str) -> Names {
        let mut n = Names::default();
        n.push(0, root, FOLDER, 0);
        n.folders.insert(mix(0, root), 0);
        n
    }
    /// Without the root.
    pub fn len(&self) -> usize {
        self.items.len().saturating_sub(1)
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn push(&mut self, parent: u32, name: &str, kind: u8, time: u32) -> Option<u32> {
        let name = name.as_bytes();
        if self.items.len() >= MOST || self.text.len() + name.len() > u32::MAX as usize || name.len() > u16::MAX as usize {
            return None;
        }
        self.items.push(Item { parent, at: self.text.len() as u32, time, len: name.len() as u16, kind });
        self.text.extend_from_slice(name);
        Some(self.items.len() as u32 - 1)
    }
    fn name(&self, i: &Item) -> &[u8] {
        &self.text[i.at as usize..i.at as usize + i.len as usize]
    }
    fn path(&self, mut i: u32) -> String {
        let mut parts = vec![];
        loop {
            let it = &self.items[i as usize];
            parts.push(String::from_utf8_lossy(self.name(it)));
            if it.parent == i {
                break;
            }
            i = it.parent;
        }
        parts.reverse();
        parts.join("\\")
    }
    /// The folder at a path below the root, and the number it goes by.
    fn folder(&self, below: &[&str]) -> Option<u32> {
        let root = String::from_utf8_lossy(self.name(self.items.first()?)).into_owned();
        self.folders.get(&below.iter().fold(mix(0, &root), |h, p| mix(h, p))).copied()
    }
    /// Everything in `dir`, which is entry `into`. `go` says between two folders whether to go on.
    fn walk(&mut self, dir: &Path, into: u32, above: u64, top: bool, go: &dyn Fn() -> bool) -> bool {
        let mut todo = vec![(dir.to_path_buf(), into, above, top)];
        while let Some((dir, parent, above, top)) = todo.pop() {
            if !go() {
                return false;
            }
            // Others' folders cannot be read, and that is how it should be.
            let Ok(read) = std::fs::read_dir(&dir) else { continue };
            let dull_above = self.items[parent as usize].kind & DULL;
            for e in read.flatten() {
                let name = e.file_name();
                let name = name.to_string_lossy();
                let Ok(kind) = e.file_type() else { continue };
                if noise(&name, top) {
                    continue;
                }
                let meta = e.metadata().ok();
                let bits = if kind.is_dir() { FOLDER } else { 0 } | dull_above | if dull(&name, top) { DULL } else { 0 };
                let Some(i) = self.push(parent, &name, bits, meta.as_ref().map_or(0, written)) else { return true };
                // A link to a folder is a name like any other; behind it are things that are somewhere else already.
                if kind.is_dir() {
                    let h = mix(above, &name);
                    self.folders.insert(h, i);
                    if !meta.as_ref().is_some_and(only_online) {
                        todo.push((e.path(), i, h, false));
                    }
                }
            }
        }
        true
    }
    /// Look through a whole disk. `None` when `go` said to stop.
    pub fn read(root: &str, dir: &Path, go: &dyn Fn() -> bool) -> Option<Names> {
        let mut n = Names::of(root);
        n.walk(dir, 0, mix(0, root), true, go).then(|| {
            n.items.shrink_to_fit();
            n.text.shrink_to_fit();
            n
        })
    }
    /// Take in a folder that was read by itself. Its root is the folder.
    fn graft(&mut self, parent: u32, above: u64, part: Names) {
        let base = self.items.len() as u32;
        let below = self.items[parent as usize].kind & DULL;
        let mut hashes: Vec<u64> = Vec::with_capacity(part.items.len());
        for (i, it) in part.items.iter().enumerate() {
            let name = String::from_utf8_lossy(part.name(it));
            let (to, h) = if i == 0 { (parent, above) } else { (base + it.parent, hashes[it.parent as usize]) };
            let Some(at) = self.push(to, &name, it.kind | below, it.time) else { return };
            let h = if it.kind & FOLDER != 0 { mix(h, &name) } else { 0 };
            hashes.push(h);
            if h != 0 {
                self.folders.insert(h, at);
            }
        }
        self.added += part.items.len();
    }
    /// Something appeared or changed its name: `rel` is its path below `root`. The list is only held for a moment.
    pub fn came(list: &RwLock<Names>, root: &Path, rel: &str, go: &dyn Fn() -> bool) {
        let parts: Vec<&str> = rel.split('\\').filter(|p| !p.is_empty()).collect();
        let Some((name, dirs)) = parts.split_last() else { return };
        if parts.iter().enumerate().any(|(i, p)| noise(p, i == 0)) {
            return;
        }
        let place = |n: &Names| n.folder(dirs).map(|i| (i, dirs.iter().fold(mix(0, &String::from_utf8_lossy(n.name(&n.items[0]))), |h, p| mix(h, p))));
        let Some((parent, above)) = list.read().ok().and_then(|n| place(&n)) else { return };
        let full = parts.iter().fold(root.to_path_buf(), |p, s| p.join(s));
        // Most of what comes is gone again by now.
        let Ok(meta) = std::fs::symlink_metadata(&full) else { return };
        let top = dirs.is_empty();
        if !meta.is_dir() {
            if let Ok(mut n) = list.write() {
                let below = n.items[parent as usize].kind & DULL;
                n.push(parent, name, below, written(&meta));
                n.added += 1;
            }
            return;
        }
        let mut part = Names::of(name);
        part.items[0].time = written(&meta);
        part.items[0].kind |= if dull(name, top) { DULL } else { 0 };
        if !only_online(&meta) && !part.walk(&full, 0, 0, false, go) {
            return;
        }
        if let Ok(mut n) = list.write() {
            n.graft(parent, above, part);
        }
    }

    /// The best ones, best first. They may be gone by now.
    pub fn find(&self, q: &Query, now: i64, max: usize) -> Vec<Found> {
        // How many of the folders asked for were met on the way to each entry.
        let mut met: Vec<u8> = vec![];
        if !q.above.is_empty() {
            let mut low = String::new();
            met = vec![0; self.items.len()];
            for (i, it) in self.items.iter().enumerate() {
                if it.kind & FOLDER != 0 {
                    let m = if i == 0 { 0 } else { met[it.parent as usize] };
                    met[i] = m + (q.above.get(m as usize).is_some_and(|w| holds(self.name(it), w, &mut low))) as u8;
                }
            }
        }
        let need = q.above.len();
        let look = |from: usize, items: &[Item]| {
            let mut low = String::new();
            let mut best: Vec<(i32, u32, u32)> = vec![];
            for (i, it) in items.iter().enumerate() {
                let i = (from + i) as u32;
                if i == 0 || need > 0 && (met[it.parent as usize] as usize) < need || !holds(self.name(it), &q.words, &mut low) {
                    continue;
                }
                let name = String::from_utf8_lossy(self.name(it));
                best.push((q.rank(&name, it.time, now, it.kind & DULL != 0), it.time, i));
                if best.len() > max * 8 + 64 {
                    best.sort_unstable_by(|a, b| b.cmp(a));
                    best.truncate(max);
                }
            }
            best
        };
        let each = (self.items.len() / std::thread::available_parallelism().map_or(1, |n| n.get().min(4))).max(20_000);
        let mut best: Vec<_> = std::thread::scope(|s| {
            let all: Vec<_> = self.items.chunks(each).enumerate().map(|(n, c)| (n * each, c)).collect();
            let look = &look;
            let others: Vec<_> = all.iter().skip(1).map(|&(from, c)| s.spawn(move || look(from, c))).collect();
            let mut v = all.first().map(|&(from, c)| look(from, c)).unwrap_or_default();
            v.extend(others.into_iter().filter_map(|t| t.join().ok()).flatten());
            v
        });
        best.sort_unstable_by(|a, b| b.cmp(a));
        let mut out: Vec<Found> = vec![];
        let mut seen = std::collections::HashSet::new();
        for (rank, time, i) in best {
            if out.len() >= max {
                break;
            }
            let path = self.path(i);
            // One that came back is in here twice.
            if seen.insert(path.to_lowercase()) {
                let it = &self.items[i as usize];
                out.push(Found { name: String::from_utf8_lossy(self.name(it)).into_owned(), path, folder: it.kind & FOLDER != 0, time, rank });
            }
        }
        out
    }

    pub fn save(&self, to: &Path) -> std::io::Result<()> {
        let part = to.with_extension("part");
        let mut f = std::io::BufWriter::new(std::fs::File::create(&part)?);
        f.write_all(MAGIC)?;
        f.write_all(&(self.items.len() as u32).to_le_bytes())?;
        f.write_all(&(self.text.len() as u32).to_le_bytes())?;
        for i in &self.items {
            for n in [i.parent, i.at, i.time] {
                f.write_all(&n.to_le_bytes())?;
            }
            f.write_all(&i.len.to_le_bytes())?;
            f.write_all(&[i.kind])?;
        }
        f.write_all(&self.text)?;
        f.flush()?;
        drop(f);
        std::fs::rename(part, to)
    }
    /// `None` for a file that is not whole or not for this disk; the list is then made anew.
    pub fn load(from: &Path, root: &str) -> Option<Names> {
        let mut b = vec![];
        std::fs::File::open(from).ok()?.read_to_end(&mut b).ok()?;
        const EACH: usize = 15;
        let rest = b.strip_prefix(MAGIC)?;
        let word = |b: &[u8], at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
        let (count, text) = (word(rest, 0)? as usize, word(rest, 4)? as usize);
        let rest = &rest[8..];
        if count == 0 || count > MOST || rest.len() != count * EACH + text {
            return None;
        }
        let (table, text) = rest.split_at(count * EACH);
        let mut n = Names { text: text.to_vec(), items: Vec::with_capacity(count), ..Default::default() };
        let mut hashes = vec![0u64; count];
        for (i, r) in table.as_chunks::<EACH>().0.iter().enumerate() {
            let it = Item { parent: word(r, 0)?, at: word(r, 4)?, time: word(r, 8)?, len: u16::from_le_bytes([r[12], r[13]]), kind: r[14] };
            let above = it.parent as usize;
            let whole = it.at as usize + it.len as usize <= text.len();
            if !whole || i > 0 && (above >= i || n.items[above].kind & FOLDER == 0) || i == 0 && above != 0 {
                return None;
            }
            if it.kind & FOLDER != 0 {
                let h = mix(if i == 0 { 0 } else { hashes[above] }, &String::from_utf8_lossy(n.name(&it)));
                hashes[i] = h;
                n.folders.insert(h, i as u32);
            }
            n.items.push(it);
        }
        (n.name(&n.items[0]) == root.as_bytes()).then_some(n)
    }
}

pub fn written(m: &std::fs::Metadata) -> u32 {
    m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs().min(u32::MAX as u64) as u32)
}
/// A folder of a cloud whose contents are not on this computer. Looking inside would fetch them.
#[cfg(windows)]
fn only_online(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const RECALL_ON_OPEN: u32 = 0x4_0000;
    m.file_attributes() & RECALL_ON_OPEN != 0
}
#[cfg(not(windows))]
fn only_online(_: &std::fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_800_000_000;
    fn tree(name: &str, files: &[&str]) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("obar-names-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for f in files {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        }
        d
    }
    fn names(n: &Names, q: &str) -> Vec<String> {
        n.find(&Query::new(q).unwrap(), NOW, 20).into_iter().map(|f| f.path).collect()
    }

    #[test]
    fn finds_by_words_accents_and_folders() {
        let d = tree("find", &["Downloads/Báo cáo quý 3.docx", "Work/bao cao cu.txt", "Windows/bao cao.dll", "Work/node_modules/bao cao.js", "Users/a/AppData/bao cao.db", "Work/Deep/ảnh.png"]);
        let n = Names::read("D:", &d, &|| true).unwrap();
        let mut both = names(&n, "BAO cao");
        both.sort();
        assert_eq!(both, [r"D:\Downloads\Báo cáo quý 3.docx", r"D:\Work\bao cao cu.txt"]);
        assert_eq!(names(&n, r"down\báo"), [r"D:\Downloads\Báo cáo quý 3.docx"]);
        assert_eq!(names(&n, r"work\deep\"), [r"D:\Work\Deep\ảnh.png"]);
        assert_eq!(names(&n, r"work\anh"), [r"D:\Work\Deep\ảnh.png"]);
        assert!(names(&n, r"deep\work\anh").is_empty() && names(&n, "nope").is_empty());
        for (q, p) in [(r"down\báo", r"D:\Downloads\Báo cáo.docx"), ("cao bao", r"D:\x\Báo cáo.docx")] {
            assert!(Query::new(q).unwrap().fits(p));
        }
        assert!(!Query::new(r"up\báo").unwrap().fits(r"D:\Downloads\Báo cáo.docx"));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn keeps_and_reads_again() {
        let d = tree("keep", &["a/one.txt", "a/b/two.txt", "đ/ba.txt"]);
        let n = Names::read("D:", &d, &|| true).unwrap();
        let f = d.join("list.bin");
        n.save(&f).unwrap();
        let m = Names::load(&f, "D:").unwrap();
        assert_eq!((m.len(), &m.items, &m.text, &m.folders), (n.len(), &n.items, &n.text, &n.folders));
        assert!(Names::load(&f, "E:").is_none());
        let whole = std::fs::read(&f).unwrap();
        for cut in 0..whole.len() {
            std::fs::write(&f, &whole[..cut]).unwrap();
            assert!(Names::load(&f, "D:").is_none(), "{cut}");
        }
        // Whatever stands in it, nothing breaks.
        for at in 0..whole.len() {
            for bit in [1u8, 0x80, 0xff] {
                let mut bad = whole.clone();
                bad[at] ^= bit;
                std::fs::write(&f, &bad).unwrap();
                if let Some(n) = Names::load(&f, "D:") {
                    n.find(&Query::new("t").unwrap(), NOW, 9);
                    n.find(&Query::new(r"a\").unwrap(), NOW, 9);
                }
            }
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn follows_what_comes() {
        let d = tree("come", &["a/one.txt"]);
        let n = RwLock::new(Names::read("D:", &d, &|| true).unwrap());
        for f in ["a/new.txt", "c/d/deep.txt", "AppData/no.txt"] {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), "").unwrap();
        }
        for rel in [r"a\new.txt", "c", r"c\d", r"c\d\deep.txt", r"AppData\no.txt", r"a\gone.txt", r"nowhere\x.txt", ""] {
            Names::came(&n, &d, rel, &|| true);
        }
        let n = n.read().unwrap();
        assert_eq!(names(&n, "new"), [r"D:\a\new.txt"]);
        // It came with its folder and by itself, and is there once.
        assert_eq!(names(&n, "deep"), [r"D:\c\d\deep.txt"]);
        assert_eq!(names(&n, r"c\deep"), [r"D:\c\d\deep.txt"]);
        assert!(names(&n, "no.txt").is_empty() && names(&n, "gone").is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn stops_when_told() {
        let d = tree("stop", &["a/one.txt"]);
        assert!(Names::read("D:", &d, &|| false).is_none());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn fresh_and_own_things_first() {
        let q = Query::new("plan").unwrap();
        let old = (NOW - 900 * 86_400) as u32;
        let new = (NOW - 60) as u32;
        assert!(q.rank("plan.txt", old, NOW, false) > q.rank("my plan.txt", old, NOW, false));
        assert!(q.rank("my plan.txt", new, NOW, false) > q.rank("planning.txt", old, NOW, false));
        assert!(q.rank("explanation.txt", old, NOW, false) > q.rank("planning.txt", old, NOW, true));
        assert!(noisy(r"C:\Users\me\AppData\x") && noisy(r"C:\Windows\x") && !noisy(r"C:\Work\Windows\x") && is_dull(r"C:\Program Files\x"));
    }
    /// cargo test --release -p smooth-core names::tests::how_fast -- --ignored --nocapture
    #[test]
    #[ignore]
    fn how_fast() {
        let mut n = Names::of("D:");
        for d in 0..20_000u32 {
            let i = n.push(0, &format!("folder number {d}"), FOLDER, d).unwrap();
            for f in 0..49 {
                n.push(i, &format!("Some document {f} of {d}.txt"), 0, d * f);
            }
        }
        for q in ["document 7 of 19999", "zzz", "txt", r"number\some 12"] {
            let t = std::time::Instant::now();
            let k = n.find(&Query::new(q).unwrap(), NOW, 40).len();
            println!("{q}: {k} in {:?}, {} names, {} MB", t.elapsed(), n.len(), (n.text.capacity() + n.items.capacity() * size_of::<Item>()) >> 20);
        }
    }
}
