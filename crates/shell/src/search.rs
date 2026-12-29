//! What typing in Start finds.
use crate::state::*;
use crate::ui::g;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::{calc, quickadd, search, units};

/// Pages of Windows settings people look for, with words they might type.
const PAGES: &[(&str, &str, char)] = &[
    ("Display", "ms-settings:display", g::SCREEN),
    ("Sound", "ms-settings:sound", g::SPEAKER),
    ("Bluetooth and devices", "ms-settings:bluetooth", g::BLUETOOTH),
    ("Wi-Fi", "ms-settings:network-wifi", g::WIFI[4]),
    ("Network and internet", "ms-settings:network", g::NETWORK),
    ("Wallpaper", "ms-settings:personalization-background", g::PICTURE),
    ("Colours", "ms-settings:personalization-colors", g::BRUSH),
    ("Installed apps", "ms-settings:appsfeatures", g::APPS),
    ("Default apps", "ms-settings:defaultapps", g::APPS),
    ("Startup apps", "ms-settings:startupapps", g::APPS),
    ("Windows Update", "ms-settings:windowsupdate", g::RESTART),
    ("Power and sleep", "ms-settings:powersleep", g::POWER),
    ("Storage", "ms-settings:storagesense", g::DISK),
    ("Mouse", "ms-settings:mousetouchpad", g::SETTINGS),
    ("Keyboard", "ms-settings:easeofaccess-keyboard", g::KEYBOARD),
    ("Language and region", "ms-settings:regionlanguage", g::GLOBE),
    ("Date and time", "ms-settings:dateandtime", g::CLOCK),
    ("Printers and scanners", "ms-settings:printers", g::FILE),
    ("Accounts", "ms-settings:yourinfo", g::PERSON),
    ("Privacy and security", "ms-settings:privacy", g::SHIELD),
    ("Windows Security", "windowsdefender:", g::SHIELD),
    ("Night light", "ms-settings:nightlight", g::NIGHT),
    ("Taskbar", "ms-settings:taskbar", g::APPS),
    ("About this PC", "ms-settings:about", g::INFO),
];

fn hit(title: &str, sub: &str, icon: IconRef, kind: &'static str, act: Act, score: i32) -> Hit {
    let part = match kind {
        k if k == tr("App") || k == tr("Game") || k == tr("Open window") => Part::Apps,
        k if k == tr("Folder") || k == tr("File") => Part::Files,
        k if k == tr("Web") => Part::Web,
        _ => Part::Rest,
    };
    Hit { part, late: false, title: title.into(), sub: sub.into(), icon, act, kind, more: vec![], score }
}
/// What pressing Enter does.
pub fn verb(st: &State, h: &Hit) -> String {
    let web = tr("Search with {}").replace("{}", st.cfg.search.engine.name());
    match (&h.act, h.kind) {
        (Act::Launch(_), _) => tr("Open the app").into(),
        (Act::Window(_), _) => tr("Go to the window").into(),
        (Act::Copy(_), _) => tr("Copy the result").into(),
        (_, k) if k == tr("Folder") => tr("Open the folder").into(),
        (Act::Url(u), k) if k == tr("File") && u.starts_with("search-ms:") => tr("Search in Explorer").into(),
        (_, k) if k == tr("File") => tr("Open the file").into(),
        (_, k) if k == tr("Web") && h.sub.is_empty() => h.title.clone(),
        (_, k) if k == tr("Web") && h.sub == web => web,
        (_, k) if k == tr("Web") => tr("Open the website").into(),
        (_, k) if k == tr("Command") => tr("Run").into(),
        _ => tr("Open").into(),
    }
}

pub fn app_hit(st: &State, id: &str, score: i32) -> Hit {
    let key = st.cfg.bar.icons.get(id).cloned().unwrap_or(id.into());
    let game = id.starts_with("steam:");
    let mut h = hit(&st.app_name(id), "", IconRef::App(key), if game { tr("Game") } else { tr("App") }, Act::Launch(id.into()), score);
    h.more = with_app(st, id).concat();
    h
}
/// Where the program of an app is.
pub fn place(st: &State, id: &str) -> Option<(char, &'static str, Act)> {
    let a = st.app(id);
    let act = match a {
        // A pinned program goes by its path.
        None if id.contains(":\\") => Act::Reveal(id.into()),
        Some(a) if a.target.contains(":\\") => Act::Reveal(a.target.clone()),
        Some(a) if !a.place.is_empty() => Act::Url(a.place.clone()),
        _ => return None,
    };
    Some((g::FOLDER, tr("Open file location"), act))
}
/// What else can be done with an app: to run it, to have it at hand, to be rid of it.
pub fn with_app(st: &State, id: &str) -> [Vec<(char, &'static str, Act)>; 3] {
    let mut run = vec![];
    if !id.starts_with("steam:") {
        run.push((g::SHIELD, tr("Run as administrator"), Act::Admin(id.into())));
    }
    run.extend(place(st, id));
    if let Some((family, _)) = id.split_once('!') {
        run.push((g::SETTINGS, tr("App settings"), Act::Url(format!("ms-settings:appsfeatures-app?{family}"))));
    }
    let mut v = vec![];
    let bar = st.pins().iter().any(|p| crate::views::start::same_app(st, p, id)) || st.tasks.iter().any(|t| t.pinned && crate::views::start::same_app(st, &t.id, id));
    v.push(if bar { (g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.into())) } else { (g::PIN, tr("Pin to the bar"), Act::Pin(id.into())) });
    let start = crate::views::start::in_start(st, id);
    v.push(if start { (g::UNPIN, tr("Unpin from Start"), Act::StartPin(id.into(), false)) } else { (g::PIN, tr("Pin to Start"), Act::StartPin(id.into(), true)) });
    let gone = match st.app(id).map_or(&Remove::No, |a| &a.remove) {
        Remove::No => vec![],
        // Steam asks by itself, and the list of Windows has a button of its own.
        Remove::Steam(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Uninstall(id.into()))],
        Remove::List => vec![(g::DELETE, tr("Uninstall…"), Act::Url("ms-settings:appsfeatures".into()))],
        Remove::Package(_) | Remove::Entry(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Open(What::Menu(Menu::Uninstall(id.into()))))],
    };
    [run, v, gone]
}
/// After something was pinned or unpinned, with the results still on the screen.
pub fn pins_changed(st: &mut State) {
    let more: Vec<_> = st.results.iter().map(|h| if let Act::Launch(id) = &h.act { Some(with_app(st, id).concat()) } else { None }).collect();
    for (h, more) in st.results.iter_mut().zip(more) {
        h.more = more.unwrap_or(std::mem::take(&mut h.more));
    }
}
pub fn file_hit(q: &str, f: &smooth_platform::files::Hit) -> Hit {
    let dir = std::path::Path::new(&f.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mut h = hit(&f.name, &dir, IconRef::File(f.path.clone()), if f.folder { tr("Folder") } else { tr("File") }, Act::Url(f.path.clone()), 60);
    h.more = vec![(g::FOLDER, tr("Show in folder"), Act::Reveal(f.path.clone())), (g::COPY, tr("Copy the path"), Act::Copy(f.path.clone()))];
    h.late = true;
    // Only one that begins with what was typed is surely meant, or one that was opened before. The others stand below,
    // out of the way of Enter. A folder in front of the name says that a file is wanted.
    let name = q.rsplit('\\').next().unwrap_or(q);
    h.score = match search::begins(name, &f.name) || name.len() < q.len() {
        _ if search::asks(q) => 35,
        true if f.often => 780,
        _ if f.often => 590,
        true => 640,
        false => 35,
    };
    h
}
/// The files have come. What was chosen by then stays chosen.
pub fn add_files(results: &mut Vec<Hit>, selected: &mut usize, q: &str, found: &[smooth_platform::files::Hit]) {
    let chosen = results.get(*selected).filter(|_| *selected > 0).map(|h| (h.title.clone(), h.sub.clone()));
    results.retain(|h| !h.late);
    // They come in their order, best first, and stay in it.
    let mut last = i32::MAX;
    let in_order = |mut h: Hit| {
        h.score = h.score.min(last - 1);
        last = h.score;
        h
    };
    let new =
        found.iter().map(|f| file_hit(q, f)).map(in_order).filter(|n| !results.iter().any(|h| matches!((&h.act, &n.act), (Act::Url(a), Act::Url(b)) if a.eq_ignore_ascii_case(b)))).collect::<Vec<_>>();
    results.extend(new);
    sort(results);
    *selected = chosen.and_then(|c| results.iter().position(|h| h.title == c.0 && h.sub == c.1)).unwrap_or(0);
}

/// The place that was typed, and what is in the folder above it that begins like its last part.
fn places(q: &str, v: &mut Vec<Hit>) {
    for (i, name) in search::variables(q).into_iter().take(4).enumerate() {
        if let Ok(p) = std::env::var(name) {
            v.push(hit(&format!("%{}%", name.to_lowercase()), &p, IconRef::Glyph(g::FOLDER), tr("Folder"), Act::Url(p.clone()), 1090 - i as i32));
        }
    }
    if let Some((at, name, s)) = search::folder(q) {
        let to = search::as_path(at, |n| std::env::var(n).ok()).unwrap_or(at.into());
        // An app of the very same name comes first.
        v.push(hit(tr(name), tr("Open in Explorer"), IconRef::Glyph(g::FOLDER), tr("Folder"), Act::Url(to), s - 5));
    }
    let Some(p) = search::as_path(q, |n| std::env::var(n).ok()) else { return };
    let open = |title: &str, sub: &str, icon: IconRef, kind, path: &str, score| {
        let mut h = hit(title, sub, icon, kind, Act::Url(path.into()), score);
        h.more = vec![(g::COPY, tr("Copy the path"), Act::Copy(path.into()))];
        h
    };
    // Asking a computer on the network could take long, and this runs on every key.
    if p.starts_with("shell:") || p.starts_with("\\\\") {
        v.push(open(&p, tr("Open in Explorer"), IconRef::Glyph(g::FOLDER), tr("Folder"), &p, 1100));
        return;
    }
    let path = std::path::Path::new(&p);
    if let Ok(m) = path.metadata() {
        v.push(open(&p, tr("Open in Explorer"), IconRef::File(p.clone()), if m.is_dir() { tr("Folder") } else { tr("File") }, &p, 1100));
    }
    let (dir, start) = match (p.ends_with('\\'), p.rsplit_once('\\')) {
        (true, _) => (p.clone(), String::new()),
        (false, Some((d, s))) => (format!("{d}\\"), s.to_lowercase()),
        _ => return,
    };
    let Ok(read) = std::fs::read_dir(&dir) else { return };
    let mut found: Vec<(bool, String)> = read
        .flatten()
        .take(2000)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let low = name.to_lowercase();
            (low.starts_with(&start) && low != start).then(|| (!e.path().is_dir(), name))
        })
        .collect();
    // Folders first, as Explorer shows them.
    found.sort_by_key(|(file, name)| (*file, name.to_lowercase()));
    for (i, (file, name)) in found.into_iter().take(8).enumerate() {
        let full = format!("{dir}{name}");
        v.push(open(&name, &dir, IconRef::File(full.clone()), if file { tr("File") } else { tr("Folder") }, &full, 1050 - i as i32));
    }
}
/// `regedit`, `services.msc`, `appwiz.cpl`: what people type into Run.
fn tool(q: &str, v: &mut Vec<Hit>) {
    if !q.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) || q.len() < 3 {
        return;
    }
    let low = q.to_ascii_lowercase();
    let typed = [".msc", ".cpl", ".exe"].iter().any(|e| low.ends_with(e));
    let name = if typed { low } else { format!("{low}.exe") };
    let root = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default());
    let Some(at) = [root.join("System32").join(&name), root.join(&name)].into_iter().find(|p| p.is_file()) else { return };
    let at = at.to_string_lossy().into_owned();
    v.push(hit(q, &at, IconRef::File(at.clone()), tr("Command"), Act::Url(at.clone()), if search::is_tool(q) { 930 } else { 30 }));
}

/// Everything that can be answered at once. Files arrive later, from `file_hit`.
pub fn results(st: &State, query: &str) -> Vec<Hit> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let mut v = vec![];
    if let Some(x) = calc::eval(q, smooth_platform::util::decimal_comma()) {
        let s = calc::show(x);
        v.push(hit(&s, q, IconRef::Glyph(g::CALC), tr("Result"), Act::Copy(s.replace(' ', "")), 1000));
    }
    if let Some((x, unit)) = units::convert(q, smooth_platform::util::decimal_comma()) {
        let s = calc::show(x);
        v.push(hit(&format!("{s} {unit}"), q, IconRef::Glyph(g::CALC), tr("Result"), Act::Copy(s), 1000));
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    if let Some(s) = quickadd::timer(q) {
        v.push(hit(&format!("{} {}", tr("Timer"), smooth_core::i18n::exact(s)), "", IconRef::Glyph(g::TIMER), tr("Command"), Act::Timer(s), 990));
    }
    if let Some((name, url)) = search::shortcut(q) {
        v.push(hit(&format!("{}: {}", name, words[1..].join(" ")), "", IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url), 950));
    }
    let now = smooth_platform::util::now();
    for a in &st.apps {
        if let Some(s) = search::score(q, &a.name) {
            // Something already open or pinned is more likely to be meant.
            let known = st.tasks.iter().any(|t| t.id == a.id) as i32 * 25;
            let often = if st.cfg.search.often { st.launched.favour(&a.id, now) } else { 0 };
            // Only the very same name is a better answer than habit.
            v.push(app_hit(st, &a.id, if s >= 990 { s + known + often } else { (s + known + often).min(985) }));
        }
    }
    let commands: [(&'static str, char, Act); 14] = [
        ("Settings", g::SETTINGS, Act::Open(What::Settings(Page::General))),
        ("Lock", g::LOCK, Act::Session(Session::Lock)),
        ("Sleep", g::MOON, Act::Session(Session::Sleep)),
        ("Restart", g::RESTART, Act::Session(Session::Restart)),
        ("Shut down", g::POWER, Act::Session(Session::ShutDown)),
        ("Sign out", g::SIGN_OUT, Act::Session(Session::SignOut)),
        ("Focus", g::FOCUS, Act::Focus),
        ("Quick settings", g::SETTINGS, Act::Open(What::Quick(Quick::Main))),
        ("Screenshot", g::PICTURE, Act::Url("ms-screenclip:".into())),
        ("Clipboard", g::STASH, Act::Open(What::Clips)),
        ("Music stage", g::MIC, Act::Open(What::Stage)),
        ("Colour picker", g::PICKER, Act::ColorPicker),
        ("Task Manager", g::SPEED, Act::Url("taskmgr.exe".into())),
        ("Weather", g::SUN, Act::Open(What::Weather)),
    ];
    for (name, glyph, act) in commands {
        if name == "Weather" && st.weather.is_none() {
            continue;
        }
        if let Some(s) = search::score(q, tr(name)).max(search::score(q, name)) {
            v.push(hit(tr(name), smooth_core::APP, IconRef::Glyph(glyph), tr("Command"), act, s - 30));
        }
    }
    for (name, url, glyph) in PAGES {
        if let Some(s) = search::score(q, tr(name)).max(search::score(q, name)) {
            v.push(hit(tr(name), tr("Windows settings"), IconRef::Glyph(*glyph), tr("Settings"), Act::Url(url.to_string()), s - 45));
        }
    }
    for w in &st.wins {
        if q.chars().count() >= 3 {
            if let Some(s) = search::score(q, &w.title).filter(|s| *s > 100) {
                let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
                v.push(hit(&w.title, &st.app_name(&id), IconRef::App(id), tr("Open window"), Act::Window(w.hwnd), s - 70));
            }
        }
    }
    if let Some(u) = search::as_url(q) {
        v.push(hit(q, tr("Open in the browser"), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(u), 940));
    }
    places(q, &mut v);
    tool(q, &mut v);
    if search::as_path(q, |n| std::env::var(n).ok()).is_none() {
        v.push(hit(q, tr("Search in Explorer"), IconRef::Glyph(g::FOLDER), tr("File"), Act::Url(format!("search-ms:query={}", search::encode(q))), 39));
    }
    let e = st.cfg.search.engine;
    v.push(hit(q, &tr("Search with {}").replace("{}", e.name()), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(e.url(q)), if search::asks(q) { 995 } else { web_score(q, &v) }));
    sort(&mut v);
    v
}
/// Several words that nothing on this computer fits well are meant for the web.
fn web_score(q: &str, v: &[Hit]) -> i32 {
    let words = q.split_whitespace().count() as i32;
    let best = v.iter().map(|h| h.score).max().unwrap_or(0);
    if words >= 2 && best < 450 * words.min(2) {
        best + 1
    } else {
        40
    }
}
/// How many rows of each part are shown, if others want room as well.
fn share(p: Part) -> usize {
    match p {
        Part::Apps | Part::Files => 3,
        Part::Rest => 2,
        Part::Web => 1,
    }
}
/// The best one comes first. Below it the parts follow each other, each with its best, those with the better ones first.
pub fn sort(v: &mut Vec<Hit>) {
    v.sort_by(|a, b| b.score.cmp(&a.score).then(a.title.len().cmp(&b.title.len())));
    if v.len() < 2 {
        return;
    }
    let rest = v.split_off(1);
    let mut taken = [0usize; 4];
    let (mut shown, mut spare): (Vec<Hit>, Vec<Hit>) = (vec![], vec![]);
    for h in rest {
        let n = &mut taken[h.part as usize];
        *n += 1;
        if *n <= share(h.part) { &mut shown } else { &mut spare }.push(h);
    }
    let room = (crate::views::start::ROWS - 1).saturating_sub(shown.len());
    let more = spare.split_off(room.min(spare.len()));
    shown.extend(spare);
    // The web last, unless it is what was meant.
    let mut order: Vec<Part> = vec![];
    for h in shown.iter().filter(|h| h.part != Part::Web) {
        if !order.contains(&h.part) {
            order.push(h.part);
        }
    }
    order.push(Part::Web);
    let over = shown.len().saturating_sub(crate::views::start::ROWS - 1);
    for _ in 0..over {
        // Too many parts: the longest of them gives way.
        let count = |p: Part| shown.iter().filter(|h| h.part == p).count();
        let long = *order.iter().max_by_key(|p| count(**p)).unwrap();
        if let Some(i) = shown.iter().rposition(|h| h.part == long) {
            shown.remove(i);
        }
    }
    for p in order {
        let (of, others): (Vec<_>, Vec<_>) = shown.into_iter().partition(|h| h.part == p);
        v.extend(of);
        shown = others;
    }
    v.extend(more);
}
/// Recompute search results after the app list changed, keeping file hits that arrived earlier.
pub fn refresh(st: &State, query: &str, previous: &[Hit]) -> Vec<Hit> {
    let mut v = results(st, query);
    if !v.is_empty() {
        let new: Vec<Hit> = previous.iter().filter(|h| h.late && !v.iter().any(|n| n.title == h.title && n.sub == h.sub)).cloned().collect();
        v.extend(new);
        sort(&mut v);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.apps = ["Notepad", "Notion", "Steam", "Calculator"].iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        st
    }
    #[test]
    fn the_obvious_answer_comes_first() {
        let st = state();
        let first = |q: &str| results(&st, q)[0].title.clone();
        assert_eq!(first("notep"), "Notepad");
        assert_eq!(first("2+2*3"), "8");
        assert_eq!(first("timer 10"), "Timer 10m");
        assert_eq!(first("yt lofi beats"), "YouTube: lofi beats");
        assert_eq!(first("rust-lang.org"), "rust-lang.org");
        assert_eq!(first("shut"), "Shut down");
        assert_eq!(first("how tall is the eiffel tower"), "how tall is the eiffel tower");
        assert!(results(&st, "  ").is_empty());
    }
    #[test]
    fn habit_decides_between_apps() {
        let mut st = state();
        let first = |st: &State, q: &str| results(st, q)[0].title.clone();
        assert_eq!((first(&st, "not"), first(&st, "ntoion")), ("Notion".into(), "Notion".into()));
        for _ in 0..5 {
            st.launched.open("notepad", false, smooth_platform::util::now());
        }
        assert_eq!((first(&st, "not"), first(&st, "notion")), ("Notepad".into(), "Notion".into()));
        st.cfg.search.often = false;
        assert_eq!(first(&st, "not"), "Notion");
    }
    #[test]
    fn an_app_can_be_found_and_removed() {
        let mut st = state();
        let what = |st: &State, id: &str| with_app(st, id).concat().iter().map(|m| m.1).collect::<Vec<_>>();
        let (at, off) = ("Open file location", "Uninstall…");
        assert!(![at, off].iter().any(|t| what(&st, "notepad").contains(t)));
        (st.apps[0].target, st.apps[0].remove) = (r"C:\Notes\n.exe".into(), Remove::Entry(Default::default()));
        assert!([at, off].iter().all(|t| what(&st, "notepad").contains(t)));
        // Nothing goes without a question.
        assert!(with_app(&st, "notepad")[2].iter().all(|m| matches!(&m.2, Act::Open(What::Menu(Menu::Uninstall(id))) if id == "notepad")));
        (st.apps[1].id, st.apps[1].place) = ("Notion_x!App".into(), r"C:\Apps\Notion".into());
        assert!([at, "App settings"].iter().all(|t| what(&st, "Notion_x!App").contains(t)));
        assert!(what(&st, r"D:\tool.exe").contains(&at));
    }
    /// Reads the sources, so that no text of the interface is forgotten.
    #[test]
    fn everything_has_a_translation() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for f in std::fs::read_dir(dir).unwrap().flatten() {
                if f.path().is_dir() {
                    walk(&f.path(), out);
                } else if f.path().extension().is_some_and(|e| e == "rs") {
                    let s = std::fs::read_to_string(f.path()).unwrap();
                    out.extend(s.split("tr(\"").skip(1).filter_map(|t| Some(t[..t.find("\")")?].to_string())));
                }
            }
        }
        let mut all: Vec<String> = PAGES.iter().map(|p| p.0.to_string()).collect();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        all.retain(|t| !t.contains("\").skip"));
        assert!(all.len() > 300);
        let missing: Vec<_> = all.iter().filter(|t| !smooth_core::i18n::known(t)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
    #[test]
    fn a_path_opens_in_explorer() {
        let st = state();
        let v = results(&st, "%SystemRoot%");
        let root = std::env::var("SystemRoot").unwrap();
        assert!(matches!(&v[0].act, Act::Url(u) if u.eq_ignore_ascii_case(&root)), "{}", v[0].title);
        let v = results(&st, r"%SystemRoot%\Sys");
        assert!(v[0].title.to_lowercase().starts_with("sys"), "{}", v[0].title);
        assert!(results(&st, "regedit").iter().any(|h| matches!(&h.act, Act::Url(u) if u.to_lowercase().ends_with("regedit.exe"))));
    }
    #[test]
    fn files_stay_in_their_order() {
        let st = state();
        let file = |n: &str, often| smooth_platform::files::Hit { name: n.into(), path: format!(r"C:\d\{n}"), folder: false, often };
        let mut v = results(&st, "plan");
        let mut at = 0;
        // One that is used often comes first even if its name only has the word somewhere, and a longer name keeps its place.
        add_files(&mut v, &mut at, "plan", &[file("my plan.txt", true), file("planning for the summer.txt", false), file("plan.txt", false)]);
        let names: Vec<_> = v.iter().filter(|h| h.late).map(|h| h.title.as_str()).collect();
        assert_eq!(names, ["my plan.txt", "planning for the summer.txt", "plan.txt"]);
        let mut v = results(&st, r"down\plan");
        add_files(&mut v, &mut at, r"down\plan", &[file("my plan.txt", false)]);
        assert_eq!(v[0].title, "my plan.txt");
    }
    #[test]
    fn files_that_come_late_take_nothing_away() {
        let st = state();
        let file = |n: &str| smooth_platform::files::Hit { name: n.into(), path: format!(r"C:\d\{n}"), folder: false, often: false };
        // The folder that was typed used to go when the index of Windows answered.
        let mut v = results(&st, "%SystemRoot%");
        let (first, mut at) = (v[0].title.clone(), 0);
        add_files(&mut v, &mut at, "%SystemRoot%", &[file("a.txt")]);
        assert_eq!((&v[0].title, at), (&first, 0));
        assert_eq!(verb(&st, &v[0]), "Open the folder");
        // One that only contains the word is no reason to leave the web.
        let mut v = results(&st, "eiffel tower");
        add_files(&mut v, &mut at, "eiffel tower", &[file("my eiffel tower.txt")]);
        assert!(v[0].part == Part::Web && v.iter().any(|h| h.late));
        let mut v = results(&st, "invoice");
        at = 1;
        let chosen = v[1].title.clone();
        add_files(&mut v, &mut at, "invoice", &[file("invoice may.pdf")]);
        assert!(v[0].late && v[at].title == chosen);
    }
    #[test]
    fn it_knows_what_is_meant() {
        let st = state();
        let first = |q: &str| {
            let v = results(&st, q);
            verb(&st, &v[0])
        };
        for (q, v) in [
            ("appdata", "Open the folder"),
            ("tải xuống", "Open the folder"),
            ("notep", "Open the app"),
            ("rust-lang.org", "Open the website"),
            ("cách nấu phở", "Search with Google"),
            ("rust list comprehension", "Search with Google"),
            ("2+2", "Copy the result"),
        ] {
            assert_eq!(first(q), v, "{q}");
        }
        // Parts stay together, and the web is always there.
        let v = results(&st, "s");
        let parts: Vec<Part> = v.iter().take(crate::views::start::ROWS).skip(1).map(|h| h.part).collect();
        let mut seen = vec![];
        for p in parts {
            if seen.last() != Some(&p) {
                assert!(!seen.contains(&p), "{seen:?}");
                seen.push(p);
            }
        }
        assert_eq!(seen.last(), Some(&Part::Web));
    }
    #[test]
    fn the_web_is_always_an_option() {
        assert!(results(&state(), "zzzz").iter().any(|h| matches!(&h.act, Act::Url(u) if u.contains("zzzz"))));
    }
    #[test]
    fn refresh_drops_uninstalled_apps_and_keeps_files() {
        let mut st = state();
        let mut prev = results(&st, "notep");
        prev.push(file_hit("not", &smooth_platform::files::Hit { name: "notes.txt".into(), path: r"C:\notes.txt".into(), folder: false, often: false }));
        st.apps.retain(|a| a.id != "notepad");
        let after = refresh(&st, "notep", &prev);
        assert!(!after.iter().any(|h| matches!(&h.act, Act::Launch(id) if id == "notepad")));
        assert!(after.iter().any(|h| matches!(&h.icon, IconRef::File(p) if p == r"C:\notes.txt")));
    }
}
