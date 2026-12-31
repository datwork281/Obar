//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, panel_owner, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use crate::win;
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, rect, Rect};
use smooth_platform::jump::To as JumpTo;
use smooth_platform::{apps, audio, clipboard, desktops, layouts, marks, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn show_desktop(&mut self) {
        self.close(false);
        if !taskbar::toggle_desktop() {
            self.say(tr("Show desktop"), tr("That did not work"));
        }
    }
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu && !matches!(a, Act::Keep(..)) {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(false);
                }
                if matches!(m, Menu::FolderPop(_) | Menu::SuitePop(_)) {
                    self.open_folder(What::Menu(m), at.monitor, at.from);
                } else {
                    self.open_menu_from(What::Menu(m), at.monitor, rect(at.x, at.y, 0.0, 0.0));
                }
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (self.st.cfg.bar.floating_panels && panel_owner(&w).is_some() || matches!(w, What::Widget(smooth_core::config::Island::Apps))).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),

            // As on the taskbar: Shift opens another window, Ctrl and Shift one with more rights.
            Act::App(id) if win::held(windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT) => self.launch(id, win::held(windows::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL)),
            Act::App(id) => self.app(&id, at.monitor),
            Act::Jump(id, to) => match to {
                JumpTo::Run(program, args, dir) => {
                    self.expect();
                    self.close(false);
                    self.starts(&id);
                    util::thread("jump", move || {
                        smooth_platform::jump::go(&program, &args, &dir);
                    });
                }
                JumpTo::File(path) if apps::opens_files(&id) && !std::path::Path::new(&path).is_dir() => self.open_with(id, vec![path]),
                JumpTo::File(path) => self.act(Act::Url(path), at),
            },
            Act::Terminal(admin) => {
                self.expect();
                self.close(false);
                util::thread("terminal", move || {
                    // Not every Windows 11 still has the new one.
                    let new = std::env::var_os("LOCALAPPDATA").is_some_and(|d| std::fs::symlink_metadata(std::path::Path::new(&d).join(r"Microsoft\WindowsApps\wt.exe")).is_ok());
                    util::run(if new { "wt.exe" } else { "powershell.exe" }, "", admin);
                });
            }
            Act::Keep(app, path) => self.set(move |c| c.bar.toggle_kept(&app, &path)),
            Act::TaskView => self.desktops(desktops::overview),
            Act::Desktop(to) => {
                let way = self.st.desktops.way(to);
                self.desktops(move || desktops::go(way));
            }
            Act::DesktopNew => self.desktops(desktops::add),
            Act::DesktopClose => self.desktops(desktops::close),
            Act::Thumb(h, id) => {
                marks::press(h, id);
                if self.st.buttons.get(&h).is_some_and(|b| b.iter().any(|b| b.0.id == id && b.0.closes)) {
                    self.close(false);
                }
            }
            Act::Arrange(h, how) => {
                self.close(false);
                match how {
                    Arrange::Minimize => wins::minimize(h),
                    Arrange::Maximize => {
                        wins::activate(h);
                        wins::maximize(h);
                    }
                    // One that was away comes back as it was.
                    Arrange::Restore if wins::looks(h).minimized => wins::activate(h),
                    Arrange::Restore => {
                        wins::activate(h);
                        wins::unmaximize(h);
                    }
                    Arrange::OnTop(on) => wins::keep_on_top(h, on),
                    Arrange::NextScreen => util::thread("move", move || wins::next_screen(h)),
                }
            }
            Act::RunBox => {
                self.close(false);
                util::thread("run", || {
                    taskbar::run_dialog();
                });
            }
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.iter().any(|p| crate::views::start::same_app(&self.st, p, &id)) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| !crate::views::start::same_app(&self.st, p, &id));
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| !crate::views::start::same_app(&self.st, p, &id));
                if on {
                    v.push(id.clone());
                    self.set(|c| c.bar.start_pins = Some(v));
                } else {
                    // Unpinning from Start also removes the app from any Start folder (pruning empty folders).
                    let match_indices: Vec<usize> =
                        self.st.cfg.bar.start_folders.iter().enumerate().filter(|(_, f)| f.apps.iter().any(|a| crate::views::start::same_app(&self.st, a, &id))).map(|(i, _)| i).collect();
                    let cur_pop = self.st.popup_folder;
                    let mut close_pop = false;
                    self.set(|c| {
                        c.bar.start_pins = Some(v);
                        for &fi in match_indices.iter().rev() {
                            if let Some(f) = c.bar.start_folders.get_mut(fi) {
                                f.apps.retain(|a| !a.eq_ignore_ascii_case(&id));
                                if f.apps.is_empty() {
                                    c.bar.start_folders.remove(fi);
                                    if cur_pop == Some(fi) {
                                        close_pop = true;
                                    }
                                }
                            }
                        }
                    });
                    if close_pop {
                        self.close_folder();
                    }
                }
            }
            Act::StartFolderRenameStart(idx) => {
                let Some(name) = self.st.cfg.bar.start_folders.get(idx).map(|f| f.name.clone()) else { return };
                self.st.start_folder_renaming = Some(idx);
                let mut tb = TextBox::default();
                tb.insert(&name);
                tb.select_all();
                self.st.drafts.insert(Field::StartFolderRename, tb);
                if !matches!(self.shown.folder.as_ref().map(|p| &p.what), Some(What::Menu(Menu::FolderPop(i))) if *i == idx) {
                    self.open_folder(What::Menu(Menu::FolderPop(idx)), at.monitor, at.from);
                }
                self.set_field(Some(Field::StartFolderRename));
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::StartFolderMove(idx, delta) => {
                let len = self.st.cfg.bar.start_folders.len();
                if idx < len && len > 1 {
                    let target = (idx as isize + delta as isize).clamp(0, len as isize - 1) as usize;
                    if target != idx {
                        if self.st.popup_folder == Some(idx) {
                            self.st.popup_folder = Some(target);
                            if let Some(p) = &mut self.shown.folder {
                                p.what = What::Menu(Menu::FolderPop(target));
                            }
                        }
                        self.set(move |c| {
                            smooth_core::start_layout::move_folder(&mut c.bar.start_folders, idx, target);
                        });
                    }
                }
            }
            Act::StartFolderDelete(idx) => {
                if self.st.start_folder_renaming == Some(idx) {
                    self.st.start_folder_renaming = None;
                }
                if self.st.popup_folder == Some(idx) {
                    self.close_folder();
                } else if let Some(cur) = self.st.popup_folder.filter(|c| *c > idx) {
                    self.st.popup_folder = Some(cur - 1);
                    if let Some(p) = &mut self.shown.folder {
                        p.what = What::Menu(Menu::FolderPop(cur - 1));
                    }
                }
                let base = self.st.pins().to_vec();
                self.set(|c| {
                    smooth_core::start_layout::dissolve(&mut c.bar.start_folders, c.bar.start_pins.get_or_insert(base), idx);
                });
            }
            Act::StartFolderAddApp(idx, id) => {
                self.set(move |c| {
                    smooth_core::start_layout::add_app(&mut c.bar.start_folders, idx, &id);
                });
            }
            Act::StartFolderRemoveApp(idx, id) => {
                let mut pruned = false;
                let base = self.st.pins().to_vec();
                self.set(|c| {
                    pruned = smooth_core::start_layout::take_out(&mut c.bar.start_folders, c.bar.start_pins.get_or_insert(base), idx, &id);
                });
                if pruned {
                    self.close_folder();
                }
            }
            Act::ChooseStartLayout => {
                jobs::choose_start_layout(&self.link);
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Button(h) if win::held(windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT) => {
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.launch(id, win::held(windows::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL));
                }
            }
            Act::Button(h) => {
                let away = self.st.wins.iter().any(|w| w.hwnd == h && w.minimized);
                self.close(false);
                if self.st.active == h && !away {
                    wins::minimize(h);
                } else {
                    wins::activate(h);
                }
            }
            Act::Window(h) => {
                self.peek(None);
                self.close(false);
                wins::activate(h);
            }
            Act::CloseWindow(h) if self.panel() == Some(&What::Switcher) => self.close_switch_window(h),
            Act::ShowDesktop => self.show_desktop(),
            Act::CloseWindow(h) => {
                wins::close(h);
                self.st.wins.retain(|x| x.hwnd != h);
                self.st.switch.retain(|x| *x != h);
                self.switch_all.retain(|x| *x != h);
                self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                self.dirty |= topic::ALL;
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                if let (media::Cmd::Seek(to), Some(t)) = (c, &mut self.st.track) {
                    (t.position, t.at) = (to, Instant::now());
                    self.st.looking_until = None;
                    self.dirty |= topic::MEDIA;
                }
                let _ = self.to.media.send(c);
            }
            Act::PileDrop(which) => {
                match which {
                    Some(i) if i < self.st.pile.len() => drop(self.st.pile.remove(i)),
                    Some(_) => {}
                    None => self.st.pile.clear(),
                }
                self.pile_changed();
            }
            Act::PileCopy => self.copy_pile(),
            Act::LyricShift(by) => {
                let Some(song) = self.st.track.as_ref().map(crate::state::song) else { return };
                let ms = by.map_or(0, |by| self.st.shifts.get(&song) + by);
                self.st.shifts.set(&song, ms);
                let _ = smooth_core::store::save(&crate::app::file("lyrics.json"), &self.st.shifts);
                self.dirty |= topic::STAGE;
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerMore(secs) => {
                if let Some(t) = &mut self.st.timer {
                    t.add(secs);
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.drop_open = false;
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => self.delete_copied(Some(id)),
            Act::StashClear => self.delete_copied(None),
            Act::Undo => self.undo(),
            Act::ResetPage(part) => self.reset_page(part),
            Act::StashCategory(id, cat) => {
                self.st.stash.set_category(id, cat);
                self.forget_pictures(vec![]);
            }
            Act::ClipCategoryFilter(cat) => {
                self.set_field(Some(Field::Clips));
                self.st.clip_cat = cat;
                self.first_clip();
            }
            Act::ClipCategoryAddStart => {
                self.st.clip_cat_adding = true;
                self.st.drafts.insert(Field::ClipCategory, TextBox::default());
                self.set_field(Some(Field::ClipCategory));
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::ClipCategoryDelete(name) => {
                if self.st.clip_cat.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(&name)) {
                    self.st.clip_cat = None;
                }
                self.st.stash.remove_category(&name);
                self.forget_pictures(vec![]);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                    if t.done {
                        self.st.todo_show_done = true;
                    }
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => self.delete_todo(i),
            Act::Letters => {
                self.st.letters = !self.st.letters;
                self.st.jump = self.st.letters.then_some(0.0);
                self.dirty |= topic::VIEW | topic::APPS;
            }
            Act::Letter(l) => {
                self.st.letters = false;
                self.st.jump = crate::views::start::letter_at(&self.st, l);
                self.st.letter = Some(l);
                self.dirty |= topic::VIEW | topic::APPS;
            }
            Act::NoteReply(id) => {
                let shown = self.st.toast.as_ref().is_some_and(|t| t.note.id == id);
                let listed = self.st.notes.iter().find(|n| n.id == id && n.reply.is_some()).cloned();
                if shown || listed.is_some() {
                    match listed.filter(|_| !shown) {
                        Some(n) => {
                            let back = self.panel().filter(|w| matches!(w, What::Home | What::Widget(_))).cloned();
                            let from = self.keyboard().from;
                            self.reply_to(n, back, at.monitor, from);
                        }
                        None => self.offer_reply(at.monitor, at.from),
                    }
                    // Who presses the button wants to type, without having to click the field as well.
                    if let Some(h) = self.screen(at.monitor).map(|s| s.input) {
                        self.keep_open(h);
                        self.set_field(Some(Field::Reply));
                    }
                }
            }
            Act::NoteOpen(id) if self.st.reminders.iter().any(|r| r.0.id == id && r.0.link.is_none()) => {
                self.dismiss(id);
                self.st.tab = Tab::Calendar;
                self.act(Act::Open(What::Home), at);
            }
            Act::NoteOpen(id) => {
                // It is one conversation, so all of it has been seen.
                for i in self.with_it(id).into_iter().filter(|i| *i != id) {
                    self.dismiss(i);
                }
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).or(self.st.answer.as_ref().map(|a| &a.note)).filter(|n| n.id == id).cloned();
                let drawn = self.st.drawn.get(&id).map(|d| d.hwnd);
                if let Some(notify::Note { link: None, launch: Some(args), aumid, .. }) = note.as_ref().filter(|_| drawn.is_none() && !self.run.hands_off) {
                    // Only its program knows what it is about. It forgets that along with the notification, so that one goes later.
                    let app = self.st.sender(note.as_ref().unwrap());
                    self.expect();
                    self.close(false);
                    self.st.notes.retain(|n| n.id != id);
                    if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
                        self.next_toast();
                    }
                    self.dirty |= topic::NOTES;
                    wins::let_forward();
                    return jobs::click(&self.link, id, app, aumid.clone(), args.clone());
                }
                self.dismiss(id);
                // The program knows which conversation it was about, as long as its window is there.
                if let Some(h) = drawn {
                    self.expect();
                    smooth_platform::popups::press(h);
                }
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteSelect(id) => {
                if self.st.selected_note == id {
                    self.st.selected_note = None;
                } else {
                    self.st.selected_note = id;
                }
                self.dirty |= topic::NOTES | topic::VIEW;
            }
            Act::NoteDismiss(id) => {
                if self.st.selected_note == Some(id) {
                    self.st.selected_note = None;
                }
                if self.panel().is_some_and(|p| *p != What::Reply) {
                    self.delete_notes(|n| n == id);
                } else {
                    self.dismiss(id);
                }
            }
            Act::NoteSender(who) => {
                self.st.open_sender = if self.st.open_sender.as_ref() == Some(&who) { None } else { Some(who) };
                self.dirty |= topic::NOTES | topic::VIEW;
            }
            Act::ToastDismiss => {
                let Some(ids) = self.st.toast.as_ref().map(|t| t.ids.clone()) else { return };
                if self.panel().is_some_and(|p| *p != What::Reply) {
                    self.delete_notes(|n| ids.contains(&n));
                } else {
                    ids.into_iter().for_each(|id| self.dismiss(id));
                }
            }
            Act::Notes => self.open_notes(at),
            Act::Snooze(id) => self.snooze(id),
            Act::NotesClear => {
                self.delete_notes(|_| true);
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.run.hands_off || clipboard::write_secret(self.link_host(), &c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::MicOff(off) => self.mic_off(off),
            Act::OpenDrive(l) => {
                self.word_done();
                self.act(Act::Url(format!("{l}:\\")), at);
            }
            Act::Eject(l) => self.eject(l),
            Act::EndStuck => self.end_stuck(),
            Act::WordDone => self.word_done(),
            Act::Day(d) => {
                self.st.day = d;
                self.st.selected_event = None;
                self.dirty |= topic::VIEW;
            }
            Act::Month(on) => {
                (self.st.month, self.st.selected_event) = (Some(on), None);
                self.dirty |= topic::VIEW;
            }
            Act::EventSelect(ev) => {
                if self.st.selected_event == ev {
                    self.st.selected_event = None;
                } else {
                    self.st.selected_event = ev;
                }
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::Hibernate => util::session::hibernate(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::BluetoothLink(to, on) => {
                self.st.net.silent = None;
                self.st.net.turning = Some(to.clone());
                let _ = self.to.net.send(net::Cmd::Link(to, on));
                self.dirty |= topic::NET;
            }
            Act::NightLight(on) => {
                if util::set_night_light(on) {
                    self.st.night = Some(on);
                    self.dirty |= topic::VIEW;
                } else {
                    self.act(Act::Url("ms-settings:nightlight".into()), at);
                }
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                self.st.mode = Some(m);
                let _ = self.to.power.send(power::Pick::Mode(m));
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                self.st.plans.iter_mut().for_each(|p| p.active = p.id == id);
                let _ = self.to.power.send(power::Pick::Plan(id));
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),
            Act::Keyboard(id) => {
                // A panel that made room for the menu has already forgotten whose keyboard it was.
                if let Some(h) = [self.before(), self.st.active].into_iter().find(|h| wins::exists(*h)) {
                    wins::front(h);
                    layouts::choose(h, id);
                }
                self.later(Tick::Keyboard, 120);
            }

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.opened(&u);
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&smooth_platform::vault::lend(&u));
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&smooth_platform::vault::lend(&p)));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    // The text of a picture can be a whole page.
                    let short: String = t.chars().take(120).collect();
                    self.say(tr("Copied"), &short);
                }
            }
            Act::City(name) => {
                self.st.drafts.insert(Field::City, TextBox::default());
                self.set_field(None);
                self.set(|c| c.general.cities.push(name.into()));
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                util::thread("start-task", move || crate::install::start_task(on));
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::TodoToggleDoneFilter => {
                self.st.todo_show_done ^= true;
                self.dirty |= topic::VIEW | topic::LISTS;
            }
            Act::TodoSelect(key) => {
                if self.st.selected_todo == key {
                    self.st.selected_todo = None;
                } else {
                    self.st.selected_todo = key;
                }
                self.dirty |= topic::VIEW | topic::LISTS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::EmptyRecycleBin => {
                self.close(false);
                util::thread("recycle", || {
                    util::empty_recycle_bin();
                });
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    pub fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    /// Windows does it, once our panels are out of its way.
    pub fn desktops(&mut self, what: impl FnOnce() + Send + 'static) {
        self.close(false);
        util::thread("desktops", what);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    /// Files were dropped on an app: it opens them.
    pub fn open_with(&mut self, id: String, files: Vec<String>) {
        self.expect();
        self.close(false);
        self.starts(&id);
        let exe = self.st.wins.iter().find(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.exe.clone()).unwrap_or_default();
        let (link, name) = (self.link.clone(), self.st.app_name(&id));
        util::thread("open", move || {
            if !apps::open_with(&id, &exe, &files) {
                link.send(jobs::Msg::NotOpened(name));
            }
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    /// The program was told of the click. If it did nothing, at least its window comes forward.
    pub fn clicked(&mut self, id: u32, app: &str, heard: bool) {
        self.dismiss(id);
        let front = wins::foreground();
        if !heard || self.st.owner.get(&front).is_none_or(|o| o != app) {
            self.show(app);
        }
    }
    pub fn dismiss(&mut self, id: u32) {
        if self.panel() == Some(&What::Reply) && self.st.answer.as_ref().is_some_and(|a| a.note.id == id) {
            self.close(false);
        }
        if id >= crate::app::DRAWN_FROM {
            self.forget_drawn(id);
        } else if id >= crate::app::REMIND_FROM {
            self.forget_reminder(id);
        } else if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if id != 0 {
            self.unline(|i| i == id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.next_toast();
        }
        self.dirty |= topic::NOTES;
    }
    /// All that the sender on the pill has said; only this one if it is not on the pill.
    fn with_it(&self, id: u32) -> Vec<u32> {
        self.st.toast.as_ref().filter(|t| t.note.id == id).map_or(vec![id], |t| t.ids.clone())
    }
    fn open_notes(&mut self, at: At) {
        if self.st.toast.as_ref().is_some_and(|t| t.to == To::Notes) {
            self.next_toast();
        }
        let w = if self.st.cfg.bar.order.contains(&Island::Notifications) {
            What::Widget(Island::Notifications)
        } else {
            self.st.tab = Tab::Notes;
            What::Home
        };
        self.act(Act::Open(w), at);
    }
    /// What we can do with a program in the background ourselves.
    pub fn tray_own_menu(&self, t: &tray::Icon) -> Menu {
        let pid = tray::owner_pid(t);
        Menu::Tray((pid != 0 && !wins::is_shell(pid)).then_some(pid), t.pin_key.clone())
    }
    pub fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            if !t.answers() {
                return self.silent_icon(&t, at, c);
            }
            let point = |x: f32, y: f32| (screen.m.x + (x * screen.scale).round() as i32, screen.m.y + (y * screen.scale).round() as i32);
            let (x, y) = point(at.x, at.y);
            let ((left, top), (right, bottom)) = (point(at.from.x, at.from.y), point(at.from.right(), at.from.bottom()));
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            if !tray::click(&t, c, x, y, RECT { left, top, right, bottom }) {
                self.silent_icon(&t, at, c);
            }
        }
    }
    /// Its program has not said how to tell it, or Windows does not let us. What can be done without it: bring it forward,
    /// or our own menu.
    fn silent_icon(&mut self, t: &tray::Icon, at: At, c: tray::Click) {
        let app = self.st.tray_app(t).filter(|a| a.1).map(|a| a.0.id.clone());
        match (c, app) {
            (tray::Click::Double | tray::Click::Middle, _) => {}
            (tray::Click::Left, Some(id)) => self.app(&id, at.monitor),
            _ => self.act(Act::Open(What::Menu(self.tray_own_menu(t))), at),
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    pub fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// A file that was found and is opened now comes first the next time.
    fn opened(&mut self, path: &str) {
        let found = |h: &Hit| h.late && matches!(&h.act, Act::Url(u) if u == path);
        if self.st.cfg.search.often && self.panel() == Some(&What::Start) {
            if let Some(h) = self.st.results.iter().find(|h| found(h)) {
                self.st.used.open(path, h.kind == tr("Folder"), util::now());
                self.unsaved.opened = true;
                self.after(Tick::Save, 400);
            }
        }
    }
    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips | Field::Options => {}
            Field::Reply => {
                let Some(a) = self.st.answer.as_mut().filter(|a| a.stage != Sending::Going && !text.is_empty()) else { return };
                let Some(to) = a.note.reply.clone() else { return };
                a.stage = Sending::Going;
                let (id, aumid) = (a.note.id, a.note.aumid.clone());
                self.dirty |= topic::NOTES;
                if !self.run.hands_off {
                    crate::jobs::answer(&self.link, id, aumid, to, text);
                }
            }
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        let start = day.at(m.unwrap_or(0));
                        self.st.own.push(OwnEvent { title: e.title, start });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::City => {
                if let Some(c) = smooth_core::clocks::find(&text, 1).first() {
                    clear(self);
                    self.set_field(None);
                    self.set(|cfg| cfg.general.cities.push(c.name.into()));
                }
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Name | Field::Accent | Field::Words | Field::Github => self.set_field(None),
            Field::ClipNote => {
                self.save_selected_clip_note();
                self.set_field(Some(Field::Clips));
            }
            Field::ClipCategory => {
                if let Some(cat) = self.st.stash.add_category(&text) {
                    if let Some(&id) = self.st.clips.get(self.st.selected) {
                        self.st.stash.set_category(id, Some(cat));
                    }
                    self.forget_pictures(vec![]);
                }
                clear(self);
                self.st.clip_cat_adding = false;
                self.set_field(Some(Field::Clips));
                self.dirty |= topic::VIEW;
            }
            Field::StartFolder => {
                if !text.is_empty() {
                    let name = text.clone();
                    self.set(|c| {
                        smooth_core::start_layout::add_folder(&mut c.bar.start_folders, &name);
                    });
                }
                clear(self);
                self.st.start_folder_adding = false;
                self.set_field(Some(Field::Search));
                self.dirty |= topic::VIEW;
            }
            Field::StartFolderRename => {
                if let Some(idx) = self.st.start_folder_renaming.take() {
                    let name = text.clone();
                    if !name.is_empty() {
                        self.set(move |c| {
                            smooth_core::start_layout::rename_folder(&mut c.bar.start_folders, idx, &name);
                        });
                    }
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
        }
    }
    fn save_selected_clip_note(&mut self) {
        let Some(&id) = self.st.clips.get(self.st.selected) else { return };
        let note = self.st.draft(Field::ClipNote).trim().to_string();
        let next = (!note.is_empty()).then_some(note);
        if self.st.stash.get(id).map(|i| &i.note) != Some(&next) {
            self.st.stash.set_note(id, next);
            self.unsaved.stash = true;
            self.after(Tick::Save, 500);
            self.dirty |= topic::LISTS | topic::VIEW;
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Words => self.set(|c| c.island.words = t),
            Field::Accent => {
                let t = format!("#{}", t.trim().trim_start_matches('#').to_lowercase());
                if t.len() == 7 && smooth_core::color::Color::parse(&t).is_some() {
                    self.set(|c| c.look.accent = t);
                }
            }
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            Field::ClipNote => self.save_selected_clip_note(),
            Field::ClipCategory => {
                self.st.clip_cat_adding = false;
            }
            Field::StartFolderRename => {
                if let Some(idx) = self.st.start_folder_renaming.take() {
                    if !t.is_empty() {
                        let name = t.clone();
                        self.set(move |c| {
                            smooth_core::start_layout::rename_folder(&mut c.bar.start_folders, idx, &name);
                        });
                    }
                }
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
