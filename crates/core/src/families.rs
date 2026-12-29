//! What belongs together in Start. Setup programs leave a shortcut to remove the program, manuals and web links next
//! to it, and in a list by letter these end up far from it. They go into the menu of their app instead, and a
//! program that comes as several apps becomes one tile that opens.

/// One line of the app list of Windows.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a> {
    pub name: &'a str,
    /// Its folder in the Start menu, if it is in one.
    pub folder: &'a str,
    pub target: &'a str,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// By its place in the list.
    App(usize),
    Suite(String, Vec<usize>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sorted {
    pub rows: Vec<Row>,
    /// An app and what goes with it.
    pub extras: Vec<(usize, Vec<usize>)>,
}
impl Sorted {
    pub fn extras_of(&self, app: usize) -> &[usize] {
        self.extras.iter().find(|e| e.0 == app).map_or(&[], |e| &e.1)
    }
}

/// The words that tell what is no program of its own. In lower case, and longer ones before those they begin with.
const REMOVES: &[&str] = &["uninstaller", "uninstall", "deinstall", "gỡ cài đặt", "remove"];
const TELLS: &[&str] = &[
    "release notes",
    "what's new",
    "read me",
    "readme",
    "user guide",
    "user manual",
    "users manual",
    "quick start guide",
    "getting started",
    "documentation",
    "manuals",
    "manual",
    "module docs",
    "help file",
    "help",
    "faqs",
    "faq",
    "license agreement",
    "license",
    "changelog",
    "on the web",
    "web site",
    "website",
    "homepage",
    "home page",
    "support center",
    "online support",
    "trợ giúp",
    "hướng dẫn",
    "trang chủ",
];

fn flat(s: &str) -> String {
    s.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '+' || c == '#')).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").to_lowercase()
}
/// `word` as whole words in `s`; what is left without it.
fn without(s: &str, word: &str) -> Option<String> {
    let at = format!(" {s} ").find(&format!(" {word} "))?;
    Some(format!("{} {}", s[..at].trim(), s.get(at + word.len()..).unwrap_or("").trim()).trim().to_string())
}
pub fn removes(name: &str) -> bool {
    let n = flat(name);
    REMOVES.iter().any(|w| without(&n, w).is_some())
}
/// If the name is that of an extra: what it is an extra of, as far as the name says so.
fn extra(name: &str) -> Option<String> {
    let n = flat(name);
    let rest = REMOVES.iter().chain(TELLS).find_map(|w| without(&n, w))?;
    let rest = ["for ", "of ", "about ", "the "].iter().fold(rest, |r, w| r.strip_prefix(w).map(str::to_string).unwrap_or(r));
    Some([" for", " of", " the"].iter().fold(rest, |r, w| r.strip_suffix(w).map(str::to_string).unwrap_or(r)))
}
fn dir(target: &str) -> String {
    target.to_lowercase().rsplit_once('\\').map(|x| x.0.to_string()).unwrap_or_default()
}
/// Not `7-Zip File Manager` from `7`, but `Foo` and `Foo 2.1`.
fn about(rest: &str, app: &str) -> bool {
    let app = flat(app);
    !rest.is_empty() && rest.chars().count() >= 2 && (rest == app || format!("{app} ").starts_with(&format!("{rest} ")) || format!("{rest} ").starts_with(&format!("{app} ")))
}

/// `apart`: whether something is to stand in the list by itself, asked with the place of an app or the name of a suite.
pub fn sort(all: &[Entry<'_>], apart: impl Fn(Result<usize, &str>) -> bool) -> Sorted {
    // `Revo Uninstaller` in a folder of that name is the program itself.
    let itself = |e: &Entry<'_>| flat(e.name) == flat(e.folder);
    let rests: Vec<Option<String>> = all.iter().enumerate().map(|(i, e)| extra(e.name).filter(|_| !itself(e) && !apart(Ok(i)))).collect();
    let real = |i: &usize| rests[*i].is_none();
    let mut out = Sorted::default();
    let mut placed = vec![false; all.len()];
    for (i, rest) in rests.iter().enumerate() {
        let Some(rest) = rest else { continue };
        let e = all[i];
        let same_folder = |j: &usize| !e.folder.is_empty() && all[*j].folder.eq_ignore_ascii_case(e.folder);
        let d = dir(e.target);
        let same_dir = |j: &usize| d.matches('\\').count() >= 2 && dir(all[*j].target) == d;
        // The best sign first: next to it and called like it. A folder without such a name says enough for one that
        // could only be about its neighbours.
        let near: Vec<usize> = (0..all.len()).filter(real).filter(|j| same_folder(j) || same_dir(j)).collect();
        let named = |v: &mut dyn Iterator<Item = usize>| v.filter(|j| about(rest, all[*j].name)).max_by_key(|j| (flat(all[*j].name) == *rest, std::cmp::Reverse(all[*j].name.len())));
        let app = named(&mut near.iter().copied()).or_else(|| named(&mut (0..all.len()).filter(real))).or_else(|| near.iter().copied().min_by_key(|j| all[*j].name.len()));
        if let Some(j) = app {
            placed[i] = true;
            match out.extras.iter_mut().find(|x| x.0 == j) {
                Some(x) => x.1.push(i),
                None => out.extras.push((j, vec![i])),
            }
        }
    }
    for (i, e) in all.iter().enumerate() {
        if placed[i] {
            continue;
        }
        if !e.folder.is_empty() && !apart(Ok(i)) && !apart(Err(e.folder)) {
            let team: Vec<usize> = (i..all.len()).filter(|j| !placed[*j] && !apart(Ok(*j)) && all[*j].folder.eq_ignore_ascii_case(e.folder)).collect();
            if team.len() > 1 {
                team.iter().for_each(|j| placed[*j] = true);
                out.rows.push(Row::Suite(e.folder.to_string(), team));
                continue;
            }
        }
        placed[i] = true;
        out.rows.push(Row::App(i));
    }
    out
}

/// One line of tiles in a list where the groups follow each other without a break.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// The group that begins in a column.
    pub heads: Vec<(usize, usize)>,
    /// Group and place in it, column by column.
    pub cells: Vec<(usize, usize)>,
}
/// Lay groups of these sizes out in lines of `across` tiles, one right after the other.
pub fn flow(sizes: &[usize], across: usize) -> Vec<Line> {
    let mut out: Vec<Line> = vec![];
    for (g, n) in sizes.iter().enumerate() {
        for i in 0..*n {
            if out.last().is_none_or(|l| l.cells.len() >= across.max(1)) {
                out.push(Line::default());
            }
            let line = out.last_mut().unwrap();
            if i == 0 {
                line.heads.push((line.cells.len(), g));
            }
            line.cells.push((g, i));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e<'a>(name: &'a str, folder: &'a str, target: &'a str) -> Entry<'a> {
        Entry { name, folder, target }
    }
    fn names(all: &[Entry<'_>], s: &Sorted) -> Vec<String> {
        s.rows
            .iter()
            .map(|r| match r {
                Row::App(i) => all[*i].name.to_string(),
                Row::Suite(n, v) => format!("{n}: {}", v.iter().map(|i| all[*i].name).collect::<Vec<_>>().join(", ")),
            })
            .collect()
    }

    #[test]
    fn groups_follow_each_other() {
        let l = flow(&[2, 1, 0, 4], 3);
        assert_eq!(l.len(), 3);
        assert_eq!(l[0], Line { heads: vec![(0, 0), (2, 1)], cells: vec![(0, 0), (0, 1), (1, 0)] });
        assert_eq!(l[1], Line { heads: vec![(0, 3)], cells: vec![(3, 0), (3, 1), (3, 2)] });
        assert_eq!(l[2], Line { heads: vec![], cells: vec![(3, 3)] });
        assert!(flow(&[], 8).is_empty() && flow(&[0], 8).is_empty());
        assert_eq!(flow(&[2], 0).len(), 2);
    }
    #[test]
    fn extras_go_to_their_app() {
        let all = [
            e("CapCut", "CapCut", r"C:\Users\d\AppData\Local\CapCut\Apps\CapCut.exe"),
            e("Notepad", "", r"C:\Windows\notepad.exe"),
            e("Uninstall CapCut", "CapCut", r"C:\Users\d\AppData\Local\CapCut\Apps\uninstall.exe"),
            e("7-Zip File Manager", "7-Zip", r"C:\Program Files\7-Zip\7zFM.exe"),
            e("7-Zip Help", "7-Zip", r"C:\Program Files\7-Zip\7-zip.chm"),
            e("Remove Foo", "", r"C:\Foo\unins000.exe"),
            e("Foo 2.1", "", r"C:\Foo\foo.exe"),
        ];
        let s = sort(&all, |_| false);
        assert_eq!(names(&all, &s), ["CapCut", "Notepad", "7-Zip File Manager", "Foo 2.1"]);
        assert_eq!((s.extras_of(0), s.extras_of(3), s.extras_of(6)), (&[2][..], &[4][..], &[5][..]));
        assert!(removes("Uninstall CapCut") && removes("Gỡ cài đặt CapCut") && !removes("CapCut"));
    }
    #[test]
    fn nothing_gets_lost() {
        // Programs whose very purpose sounds like an extra, and leftovers of something that is gone.
        let all = [
            e("Revo Uninstaller", "Revo Uninstaller", r"C:\Revo\r.exe"),
            e("Uninstall Revo Uninstaller", "Revo Uninstaller", r"C:\Revo\u.exe"),
            e("Get Help", "", ""),
            e("Uninstall Gone", "", ""),
            e("HelpNDoc", "", ""),
        ];
        let s = sort(&all, |_| false);
        let shown = names(&all, &s);
        assert!(shown.contains(&"Get Help".into()) && shown.contains(&"Uninstall Gone".into()) && shown.contains(&"HelpNDoc".into()), "{shown:?}");
        let count = s.rows.iter().map(|r| if let Row::Suite(_, v) = r { v.len() } else { 1 }).sum::<usize>() + s.extras.iter().map(|x| x.1.len()).sum::<usize>();
        assert_eq!(count, all.len());
        assert!(shown.contains(&"Revo Uninstaller".into()) && s.extras_of(0) == [1], "{shown:?}");
    }
    #[test]
    fn several_apps_become_a_suite_and_can_be_taken_apart() {
        let all = [e("Git Bash", "Git", ""), e("Git CMD", "Git", ""), e("Git GUI", "Git", ""), e("Git Release Notes", "Git", ""), e("Zalo", "Zalo", "")];
        let s = sort(&all, |_| false);
        assert_eq!(names(&all, &s), ["Git: Git Bash, Git CMD, Git GUI", "Zalo"]);
        assert_eq!(s.extras.len(), 1);
        assert_eq!(names(&all, &sort(&all, |x| x == Err("Git"))), ["Git Bash", "Git CMD", "Git GUI", "Zalo"]);
        assert_eq!(names(&all, &sort(&all, |x| x == Ok(1))), ["Git: Git Bash, Git GUI", "Git CMD", "Zalo"]);
        assert_eq!(names(&all, &sort(&all, |x| x == Ok(3))), ["Git: Git Bash, Git CMD, Git GUI", "Git Release Notes", "Zalo"]);
    }
}
