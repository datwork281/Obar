//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;
use smooth_platform::jump::To;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
    /// A button at the end of the line.
    side: Option<(char, &'static str, Act)>,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false, side: None });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true, side: None });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            let glyph = |to: &To| match to {
                To::Run(..) => g::RIGHT,
                To::File(p) if std::path::Path::new(p).extension().is_none() => g::FOLDER,
                To::File(_) => g::FILE,
            };
            let line = |title: &str, to: &To, kept: bool| {
                let mut l = i(glyph(to), title, Act::Jump(id.clone(), to.clone()));
                if let (Some(l), To::File(p)) = (&mut l, to) {
                    let (mark, word) = if kept { (g::UNPIN, tr("Unpin")) } else { (g::PIN, tr("Keep in this menu")) };
                    l.side = Some((mark, word, Act::Keep(id.clone(), p.clone())));
                }
                l
            };
            let kept: &[String] = st.cfg.bar.kept.get(id).map_or(&[], |k| k);
            let all: &[_] = st.jumps.as_ref().filter(|j| j.0 == *id).map_or(&[], |j| &j.1);
            let (run, files): (Vec<_>, Vec<_>) = all.iter().partition(|j| matches!(j.to, To::Run(..)));
            let is_kept = |to: &To| matches!(to, To::File(p) if kept.iter().any(|k| k.eq_ignore_ascii_case(p)));
            // What can be done, what is kept, then what was opened.
            let groups: [Vec<_>; 3] = [
                run.iter().map(|j| line(&j.title, &j.to, false)).collect(),
                kept.iter().map(|p| line(&std::path::Path::new(p).file_name().map_or(p.clone(), |n| n.to_string_lossy().into_owned()), &To::File(p.clone()), true)).collect(),
                files.iter().filter(|j| !is_kept(&j.to)).map(|j| line(&j.title, &j.to, false)).collect(),
            ];
            for g in groups.into_iter().filter(|g| !g.is_empty()) {
                v.extend(g);
                v.push(None);
            }
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if let Some(idx) = st.open_start_folder().filter(|idx| st.cfg.bar.start_folders.get(*idx).is_some_and(|f| f.apps.iter().any(|a| a == id))) {
                v.push(i(g::CLOSE, tr("Remove from folder"), Act::StartFolderRemoveApp(idx, id.clone())));
            } else if !st.cfg.bar.start_folders.is_empty() {
                v.push(None);
                for (idx, f) in st.cfg.bar.start_folders.iter().enumerate().take(8) {
                    if !f.apps.iter().any(|a| a == id) {
                        v.push(i(g::FOLDER, &format!("{} {}", tr("Add to"), f.name), Act::StartFolderAddApp(idx, id.clone())));
                    }
                }
            }
            let apart = |on: bool, key: String| -> Act {
                Act::Set(std::rc::Rc::new(move |c| {
                    c.search.apart.retain(|x| *x != key);
                    if on {
                        c.search.apart.push(key.clone());
                    }
                }))
            };
            let list = crate::views::start::listing(st);
            let sorted = &list.sorted;
            let own = st.apps.iter().position(|a| a.id == *id);
            // The way to remove it is below already, if Windows knows one.
            let more: Vec<_> = own.map_or(&[][..], |i| sorted.extras_of(i)).iter().map(|i| &st.apps[*i]).filter(|a| gone.is_empty() || !smooth_core::families::removes(&a.name)).take(8).collect();
            if !more.is_empty() {
                v.push(None);
                for a in more {
                    let mut l = i(if smooth_core::families::removes(&a.name) { g::DELETE } else { g::FILE }, &a.name, Act::Launch(a.id.clone()));
                    if let Some(l) = &mut l {
                        l.side = Some((g::UP, tr("Show in the list"), apart(true, a.id.clone())));
                    }
                    v.push(l);
                }
            }
            if st.cfg.search.apart.contains(id) {
                v.push(None);
                v.push(i(g::FOLDER, tr("Put back with its program"), apart(false, id.clone())));
            } else if own.is_some_and(|i| sorted.rows.iter().any(|r| matches!(r, smooth_core::families::Row::Suite(_, v) if v.contains(&i)))) {
                v.push(None);
                v.push(i(g::UP, tr("Show in the list"), apart(true, id.clone())));
            } else if let Some(suite) = st.app(id).map(|a| crate::views::start::suite_key(&a.folder)).filter(|k| st.cfg.search.apart.contains(k)) {
                v.push(None);
                v.push(i(g::FOLDER, tr("Put back in one tile"), apart(false, suite)));
            }
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::StartFolder(idx) => {
            let mut v = vec![i(g::FOLDER, tr("Open"), Act::Open(What::Menu(Menu::FolderPop(*idx)))), i(g::EDIT, tr("Rename folder"), Act::StartFolderRenameStart(*idx))];
            let len = st.cfg.bar.start_folders.len();
            if len > 1 {
                v.push(None);
                if *idx > 0 {
                    v.push(i(g::PREV, tr("Move left"), Act::StartFolderMove(*idx, -1)));
                }
                if *idx + 1 < len {
                    v.push(i(g::NEXT, tr("Move right"), Act::StartFolderMove(*idx, 1)));
                }
            }
            v.push(None);
            v.push(bad(g::DELETE, tr("Delete folder"), Act::StartFolderDelete(*idx)));
            v
        }
        Menu::StartSuite(name) => {
            let key = crate::views::start::suite_key(name);
            vec![
                i(g::FOLDER, tr("Open"), Act::Open(What::Menu(Menu::SuitePop(name.clone())))),
                i(
                    g::APPS,
                    tr("Show each app in the list"),
                    Act::Set(std::rc::Rc::new(move |c| {
                        if !c.search.apart.contains(&key) {
                            c.search.apart.push(key.clone());
                        }
                    })),
                ),
            ]
        }
        Menu::FolderPop(_) | Menu::SuitePop(_) => vec![],
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false, side: None };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Clock | Menu::Corner => {
            let url = |glyph, label: &str, to: &str| i(glyph, label, Act::Url(to.into()));
            let mut v = if *m == Menu::Clock {
                vec![url(g::CLOCK, tr("Adjust date and time"), "ms-settings:dateandtime"), url(g::BELL, tr("Notification settings"), "ms-settings:notifications")]
            } else {
                vec![
                    i(g::VOLUME[3], tr("Volume mixer"), Act::Open(What::Quick(Quick::Sound))),
                    url(g::VOLUME[1], tr("Sound settings"), "ms-settings:sound"),
                    url(g::NETWORK, tr("Network settings"), "ms-settings:network"),
                ]
            };
            if *m == Menu::Corner && st.battery.is_some() {
                v.push(url(g::POWER, tr("Power settings"), "ms-settings:powersleep"));
            }
            v.push(None);
            v.extend(items(st, monitor, &Menu::Bar));
            v
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Obar"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(g::TASK_VIEW, tr("Task View"), Act::TaskView),
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
            ]);
            if st.mic.there {
                v.push(if st.mic.off { i(g::MIC, tr("Turn the microphone on"), Act::MicOff(false)) } else { i(g::MIC_OFF, tr("Turn the microphone off"), Act::MicOff(true)) });
            }
            let drives = st.drives.iter().flatten().filter(|d| d.ejects);
            v.extend(drives.map(|d| i(g::EJECT, &tr("Eject {}").replace("{}", &super::system::drive_name(d)), Act::Eject(d.letter))));
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.extend([i(g::CLOSE, tr("Quit"), Act::Quit)]);
            v
        }
        Menu::Window(h) => {
            let is = smooth_platform::wins::looks(*h);
            let to = |glyph, label: &str, a| i(glyph, label, Act::Arrange(*h, a));
            let mut v = vec![];
            if is.minimized || is.maximized {
                v.push(to(g::RESTORE, tr("Restore"), Arrange::Restore));
            }
            if is.can_maximize && !is.maximized {
                v.push(to(g::MAXIMIZE, tr("Maximize"), Arrange::Maximize));
            }
            if is.can_minimize && !is.minimized {
                v.push(to(g::MINIMIZE, tr("Minimize"), Arrange::Minimize));
            }
            v.push(None);
            v.push(to(if is.on_top { g::CHECK } else { g::PIN }, tr("Always on top"), Arrange::OnTop(!is.on_top)));
            if smooth_platform::util::monitors().len() > 1 {
                v.push(to(g::SCREEN, tr("Move to the next screen"), Arrange::NextScreen));
            }
            v.push(None);
            v.push(bad(g::CLOSE, tr("Close"), Act::CloseWindow(*h)));
            if v[0].is_none() {
                v.remove(0);
            }
            v
        }
        Menu::Desktops => {
            let d = &st.desktops;
            let mut v = vec![];
            if d.names.len() > 1 {
                v.extend((0..d.names.len()).map(|n| i(if n == d.at { g::CHECK } else { NONE }, &st.desktop_name(n), Act::Desktop(n))));
                v.push(None);
            }
            v.push(i(g::ADD, tr("New desktop"), Act::DesktopNew));
            if d.names.len() > 1 {
                v.push(i(g::CLOSE, tr("Close this desktop"), Act::DesktopClose));
            }
            v.push(i(g::TASK_VIEW, tr("Task View"), Act::TaskView));
            v
        }
        Menu::System => {
            let url = |glyph, label: &str, to: &str| i(glyph, label, Act::Url(to.into()));
            vec![
                url(g::APPS, tr("Installed apps"), "ms-settings:appsfeatures"),
                url(g::INFO, tr("About this PC"), "ms-settings:about"),
                url(g::CPU, tr("Device Manager"), "devmgmt.msc"),
                url(g::DISK, tr("Disk Management"), "diskmgmt.msc"),
                url(g::NETWORK, tr("Network settings"), "ms-settings:network"),
                None,
                i(g::CODE, tr("Terminal"), Act::Terminal(false)),
                i(g::SHIELD, tr("Terminal (administrator)"), Act::Terminal(true)),
                url(g::SPEED, tr("Task Manager"), "taskmgr.exe"),
                None,
                url(g::FOLDER, tr("File Explorer"), "explorer.exe"),
                i(g::RIGHT, tr("Run…"), Act::RunBox),
                url(g::SETTINGS, tr("Windows Settings"), "ms-settings:"),
                None,
                i(g::POWER, tr("Power…"), Act::Open(What::Menu(Menu::Power))),
            ]
        }
        Menu::Keyboard => st.keyboards.iter().map(|k| i(if k.id == st.keyboard { g::CHECK } else { g::KEYBOARD }, &k.name, Act::Keyboard(k.id))).collect(),
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::HIBERNATE, tr("Hibernate"), Act::Session(Session::Hibernate)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let pin = st.tray_pin(key);
            let (glyph, label) = if pin.is_some() { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(pin.unwrap_or(key).to_owned()))];
            if let Some(t) = st.tray.iter().find(|t| t.available() && t.pin_key == *key && !t.answers()) {
                if let Some((a, _)) = st.tray_app(t) {
                    rows.insert(0, i(g::WINDOW, &tr("Open {}").replace("{}", &a.name), Act::App(a.id.clone())));
                }
                rows.push(i(g::INFO, tr("Restart it for its own menu"), Act::None));
            }
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::RecycleBin => vec![i(g::FOLDER, tr("Open"), Act::Url("shell:RecycleBinFolder".into())), None, bad(g::DELETE, tr("Empty Recycle Bin"), Act::EmptyRecycleBin)],
        Menu::ClipCategory(name) => vec![bad(g::DELETE, tr("Delete category"), Act::ClipCategoryDelete(name.clone()))],
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Pin") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend(x.read().map(|t| i(g::TEXT, tr("Copy the text in it"), Act::Copy(t.into()))));
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if !st.stash.categories.is_empty() {
                if x.category.is_some() {
                    v.push(i(g::CLOSE, tr("Clear category"), Act::StashCategory(*id, None)));
                }
                for cat in st.stash.categories.iter().take(6) {
                    if x.category.as_deref().is_none_or(|c| !c.eq_ignore_ascii_case(cat)) {
                        v.push(i(g::FOLDER, cat, Act::StashCategory(*id, Some(cat.clone()))));
                    }
                }
                v.push(None);
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

const POP_PAD: f32 = 22.0;
const POP_HEAD: f32 = 44.0;
const POP_TILE_W: f32 = 96.0;
const POP_TILE_H: f32 = 104.0;

fn pop_cols(st: &State) -> usize {
    st.cfg.search.folder_popup_cols.clamp(3, 6) as usize
}
fn pop_apps(st: &State, m: &Menu) -> Vec<String> {
    match m {
        Menu::FolderPop(idx) => st.cfg.bar.start_folders.get(*idx).map_or_else(Vec::new, |f| f.apps.clone()),
        Menu::SuitePop(name) => crate::views::start::suite(st, name),
        _ => vec![],
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    if matches!(m, Menu::FolderPop(_) | Menu::SuitePop(_)) {
        let cols = pop_cols(st);
        let apps = pop_apps(st, m);
        let rows = apps.len().div_ceil(cols).clamp(1, 4);
        let w = (cols as f32 * POP_TILE_W + POP_PAD * 2.0).min(ctx.w - 32.0);
        let h = (POP_PAD + POP_HEAD + 18.0 + rows as f32 * POP_TILE_H + POP_PAD).min((ctx.h - 64.0).min(540.0));
        return (w, h);
    }
    let v = items(st, ctx.monitor, m);
    let w = v
        .iter()
        .flatten()
        .map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 } + if i.side.is_some() { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let (st, c) = (ui.st, ui.c);
    if matches!(m, Menu::FolderPop(_) | Menu::SuitePop(_)) {
        let full = ui.p.area();
        // Pure, serene Windows 11-style folder popup: no clutter buttons, no divider lines —
        // just a centered bold title (click directly to rename inline!) floating cleanly over the app grid.
        ui.p.fill_gradient(rect(full.x, full.y, full.w, POP_PAD + POP_HEAD + 14.0), 26.0, &[(0.0, c.accent.alpha(0.07)), (1.0, c.accent.alpha(0.0))], false);
        let mut a = full.inset(POP_PAD, POP_PAD);
        let head = a.cut_top(POP_HEAD);
        let (glyph, title, folder_idx) = match m {
            Menu::FolderPop(idx) => {
                let name = st.cfg.bar.start_folders.get(*idx).map_or_else(String::new, |f| f.name.clone());
                (g::FOLDER, name, Some(*idx))
            }
            Menu::SuitePop(name) => (g::FOLDER, name.clone(), None),
            _ => unreachable!(),
        };
        let apps = pop_apps(st, m);

        if folder_idx.is_some_and(|i| st.start_folder_renaming == Some(i)) {
            let fw = (head.w * 0.72).clamp(180.0, 280.0);
            ui.field(head.center(fw, 36.0), Field::StartFolderRename, tr("Folder name"), None, 15.5);
        } else {
            let tw = (ui.p.measure(&title, 19.0, 600) + 28.0).clamp(96.0, head.w);
            let title_r = head.center(tw, 36.0);
            if let Some(idx) = folder_idx {
                let s = ui.spot(title_r, tr("Rename folder"), 12.0, Act::StartFolderRenameStart(idx));
                s.tip = Some(tr("Rename folder").into());
            }
            ui.center(&title, title_r, 19.0, 600, c.text);
        }

        a.cut_top(12.0);
        if apps.is_empty() {
            ui.empty(a, glyph, tr("Right-click an app to add it to this folder"), "");
        } else {
            let cols = pop_cols(st);
            let total = apps.len().div_ceil(cols).max(1) as f32 * POP_TILE_H;
            ui.out.body = Some((a, total));
        }
        return;
    }
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        if let Some((glyph, word, act)) = i.side {
            // Above the line itself, so it gets the click.
            let b = q.cut_right(24.0).center(26.0, 26.0);
            ui.p.icon(glyph, b, 12.0, c.faint);
            ui.spot(b, &format!("{word}: {}", i.label), 9.0, act).tip = Some(word.into());
        }
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}

pub fn body(ui: &mut Ui, m: &Menu) {
    if !matches!(m, Menu::FolderPop(_) | Menu::SuitePop(_)) {
        return;
    }
    let st = ui.st;
    let apps = pop_apps(st, m);
    let cols = pop_cols(st);
    let draggable = matches!(m, Menu::FolderPop(_));
    let mut a = ui.p.area();
    for row in apps.chunks(cols) {
        for (id, r) in row.iter().zip(a.cut_top(POP_TILE_H).columns(cols, 0.0)) {
            crate::views::start::draw_popup_tile(ui, r, id, draggable);
        }
    }
}
