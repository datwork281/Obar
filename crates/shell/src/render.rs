//! Draws any view into a file, without touching the screen: `smooth --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Config, Island};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light] [en|vi] [scale=1.5] [font=inter] [wall=picture.jpg] [accent=#rrggbb]`
/// With an accent the picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_language(args.iter().find(|a| smooth_core::i18n::find(a).is_some()).map_or("en", |a| a.as_str()));
        let gfx = Gfx::new()?;
        gfx.shared.set_locale(smooth_core::i18n::tag());
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        if let Some(f) = val("font").and_then(|v| smooth_core::config::Font::ALL.iter().find(|f| f.name().replace(' ', "").eq_ignore_ascii_case(v))) {
            st.cfg.look.font = *f;
            gfx.shared.set_family(f.family());
        }
        let name = args.first().map_or("bar", |s| s.as_str());
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && smooth_core::i18n::find(a).is_none() && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            gfx.shared.cut();
            let (w, h, px) = paint(&gfx, &st, &list, scale)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        for s in gfx.shared.cut() {
            eprintln!("does not fit: {s}");
        }
        Ok(())
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => return Some(vec![]),
        "bar-labels" => {
            st.cfg.bar.titles = true;
            st.cfg.bar.order.retain(|i| !i.removed());
            st.tasks.truncate(7);
            return Some(vec![]);
        }
        "bar-notifs" => What::Island(Island::Notifications),
        "notifs-toast" => {
            st.toast = st.notes.first().map(|n| Toast::new(n.clone(), 60, To::Sender));
            What::Island(Island::Notifications)
        }
        "home" => {
            st.tab = Tab::Calendar;
            st.cfg.home.timeline = false;
            What::Home
        }
        "month" => {
            st.month = Some(true);
            st.tab = Tab::Calendar;
            st.cfg.general.calendar = smooth_core::config::Calendar::Dual;
            st.cfg.home.timeline = false;
            What::Home
        }
        "todo" => {
            st.tab = Tab::Todo;
            st.todo_show_done = true;
            st.selected_todo = Some("l:0".into());
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        "folder-pop" => What::Menu(Menu::FolderPop(0)),
        "suite-pop" => What::Menu(Menu::SuitePop("Git".into())),
        "start-phone" => {
            st.phone = PhoneState {
                device_name: "Galaxy S23 FE".into(),
                connected: true,
                battery: Some(73),
                bluetooth: true,
                screen_url: Some("ms-phone:remoting".into()),
                screen_thumb: None,
                calls_url: "ms-phone:calling".into(),
                messages_url: "ms-phone:messages".into(),
                photos_url: "ms-phone:photos".into(),
                files_url: "ms-phone:filetransfer".into(),
                open_url: "ms-phone:".into(),
                settings_url: "ms-phone:settings?target=StartMenu".into(),
                recent: vec![
                    PhoneRecent {
                        kind: smooth_core::phone::RecentKind::Message,
                        title: "Mum".into(),
                        sub: "See you at six".into(),
                        tip: String::new(),
                        url: "ms-phone:messages".into(),
                        round: true,
                        thumb: None,
                    },
                    PhoneRecent {
                        kind: smooth_core::phone::RecentKind::Call,
                        title: "Ola".into(),
                        sub: "Mobile · 12:40".into(),
                        tip: String::new(),
                        url: "ms-phone:calling".into(),
                        round: true,
                        thumb: None,
                    },
                    PhoneRecent {
                        kind: smooth_core::phone::RecentKind::Photo,
                        title: "IMG_2041.jpg".into(),
                        sub: "Today".into(),
                        tip: String::new(),
                        url: "ms-phone:photos".into(),
                        round: false,
                        thumb: None,
                    },
                ],
            };
            What::Start
        }
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "search-folder" => {
            st.drafts.insert(Field::Search, TextBox::new("tải xuống"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "tải xuống");
            What::Start
        }
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find_in(st.draft(Field::Clips), st.sort, st.clip_cat.as_deref());
            st.selected = st.newest();
            let note = st.clips.get(st.selected).and_then(|id| st.stash.get(*id)).and_then(|i| i.note.as_deref()).unwrap_or("");
            st.drafts.insert(Field::ClipNote, TextBox::new(note));
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "changes" => {
            st.update = Update { release: Some(smooth_core::release::history(smooth_core::i18n::tag().starts_with("vi"))), ..Default::default() };
            What::Update
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "windows" => What::Windows("Notes".into()),
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "quick-month" => {
            st.selected_event = None;
            What::Quick(Quick::Main)
        }
        "quick-timeline" => {
            st.selected_event = None;
            st.cfg.home.timeline = true;
            What::Quick(Quick::Main)
        }
        "quick-cities" | "bar-seconds" | "settings-cities" | "tip-clock" => {
            (st.selected_event, st.cfg.general.seconds) = (None, true);
            // Two hours ahead, in another zone of half hours, and on the day before.
            st.cfg.general.cities = ["Tokyo", "Mumbai", "Los Angeles"].map(String::from).to_vec();
            st.cities = vec![("Tokyo", 7200), ("Mumbai", -5400), ("Los Angeles", -14 * 3600 - 9 * 3600)];
            match name {
                "bar-seconds" => return Some(vec![]),
                "settings-cities" => {
                    st.cities.truncate(2);
                    st.cfg.general.cities.truncate(2);
                    st.drafts.insert(Field::City, smooth_core::edit::TextBox::new("s"));
                    What::Settings(Page::General)
                }
                "tip-clock" => What::Tip("Thứ Năm, 14 tháng 5, 16:24\nTokyo 18:24 (+2 giờ)\nLos Angeles 17:24 (−23 giờ, hôm qua)".into()),
                _ => What::Quick(Quick::Main),
            }
        }
        "menu-clock" => What::Menu(Menu::Clock),
        "menu-corner" => What::Menu(Menu::Corner),
        "pill-mine" => {
            (st.code, st.timer, st.toast, st.track) = (None, None, None, None);
            let my = &mut st.cfg.island;
            (my.clock, my.date, my.weather, my.battery, my.greeting, my.event) = (true, true, true, true, false, false);
            my.words = "Mỗi ngày một chút".into();
            st.cfg.look.island_black = true;
            What::Island(Island::Pill)
        }
        "pill-lyrics" => {
            (st.code, st.timer, st.toast) = (None, None, None);
            if let Some(t) = &mut st.track {
                (t.playing, t.position, t.at) = (true, 12.0, Instant::now());
            }
            let lines = vec![smooth_core::lyrics::Line { at: 10.5, text: "Câu hát mẫu để thử chữ chạy".into() }, smooth_core::lyrics::Line { at: 15.0, text: "la la".into() }];
            st.lyrics = st.track.as_ref().map(|t| (song(t), lines));
            What::Island(Island::Pill)
        }
        "split" | "split-haul" | "split-open" | "pile" => {
            (st.code, st.toast) = (None, None);
            if let Some(t) = &mut st.track {
                (t.playing, t.position, t.at) = (true, 12.0, Instant::now());
            }
            let words = vec![smooth_core::lyrics::Line { at: 10.5, text: "Câu hát mẫu để thử chữ chạy".into() }];
            st.lyrics = st.track.as_ref().map(|t| (song(t), words));
            st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true });
            st.pile = [r"C:\Windows\win.ini", r"C:\Windows\System32\notepad.exe", r"C:\Windows\System32", r"C:\Users\Ada\Báo cáo tháng 12.docx"].map(String::from).to_vec();
            st.hauling = name == "split-haul";
            st.drop_open = name == "split-open";
            (st.cfg.bar.edge, st.cfg.bar.island_top) = (smooth_core::config::Edge::Bottom, true);
            st.cfg.bar.order = Config::default().bar.order;
            if name != "pile" {
                return Some(vec![]);
            }
            What::Pile
        }
        "toast-drawn" => {
            (st.code, st.track, st.timer) = (None, None, None);
            st.cfg.bar.order.retain(|i| *i != Island::Notifications);
            let mut n = st.notes[0].clone();
            (n.id, n.app, n.title, n.picture) = (crate::app::DRAWN_FROM, "Telegram".into(), "Telegram".into(), Some("drawn".into()));
            // A picture of one can be given. Without, something of its size, to tell the edges by.
            let given = std::env::var("SMOOTH_DRAWN").ok().and_then(|p| os::image::load(&p, 4096).ok());
            let ink = st.palette(&What::Island(Island::Pill)).text;
            let ink = [ink.b, ink.g, ink.r].map(|v| (v * 255.0) as u8);
            let lifted = given.and_then(|p| smooth_core::drawn::telegram(&p.bgra, p.w as usize, p.h as usize, ink));
            let (w, h) = lifted.as_ref().map_or((320, 78), |p| (p.w, p.h));
            // Given ones are twice as large as they were on the screen.
            let size = if lifted.is_some() { (w as f32 / 2.0, h as f32 / 2.0) } else { (w as f32, h as f32) };
            let d = crate::state::Drawing { note: n.clone(), hwnd: 0, size, lifted: lifted.is_some() };
            let px = lifted.map_or_else(
                || {
                    (0..w * h)
                        .flat_map(|i| {
                            if (i % w) < 70 {
                                [0xE0u8, 0x9E, 0x33, 255]
                            } else if i / w % 20 < 6 {
                                [230, 230, 230, 255]
                            } else {
                                [43, 33, 23, 255]
                            }
                        })
                        .collect()
                },
                |p| p.bgra,
            );
            st.icons.borrow_mut().insert(format!("{}drawn", crate::icons::BIG), Some(Bitmap::new(w as u32, h as u32, px)));
            st.drawn.insert(n.id, d);
            st.toast = Some(Toast::new(n, 60, To::Sender));
            What::Island(Island::Pill)
        }
        "timer-open" | "timer-rang" => {
            (st.code, st.toast, st.track) = (None, None, None);
            st.cfg.bar.order.retain(|i| *i != Island::Notifications);
            st.timer = Some(Timer { total: 300, ends: Instant::now(), paused: Some(Duration::from_secs(187)), focus: false });
            st.island_open = true;
            if name == "timer-rang" {
                let mut n = st.notes[0].clone();
                (n.app, n.title, n.body, n.face, n.link) = (smooth_core::APP.into(), tr("Time is up").into(), "5 phút".into(), None, Some(TIMER_NOTE.into()));
                n.aumid.clear();
                st.toast = Some(Toast::new(n, 60, To::Home));
                st.rang_until = Some(Instant::now() + Duration::from_millis(3500));
            }
            What::Island(Island::Pill)
        }
        "stage" | "stage-long" | "stage-none" | "stage-web" => {
            if let Some(t) = &mut st.track {
                (t.playing, t.position, t.at, t.app) = (true, 33.2, Instant::now(), "Spotify".into());
                (t.title, t.artist) = ("Đêm nay ta đi".into(), "Ban nhạc Quả Cam".into());
            }
            let words = [
                "Thành phố lên đèn khi mưa vừa tạnh",
                "Con đường quen bỗng dài hơn mọi ngày",
                "",
                "Ta đi qua những ô cửa còn sáng, nghe tiếng ai cười trong căn bếp nhỏ thơm mùi cam",
                "Đêm nay ta đi",
                "Không cần biết là về đâu",
                "Đêm nay ta đi",
                "Giữ giùm nhau một câu hát",
                "Rồi mai nắng lên",
            ];
            let lines = words.iter().enumerate().map(|(i, w)| smooth_core::lyrics::Line { at: 10.0 + 7.0 * i as f64, text: w.to_string() }).collect();
            if name != "stage-none" {
                st.lyrics = st.track.as_ref().map(|t| (song(t), lines));
            }
            if let Some(c) = &st.cover {
                st.aura = Some(views::stage::light(&c.0));
            }
            let sound = |exe: &str, volume| smooth_platform::audio::Session { exe: exe.into(), volume, muted: false, playing: true };
            st.sound.sessions = vec![sound(r"C:\Apps\Spotify.exe", 0.62), sound(r"C:\Apps\chrome.exe", 0.4)];
            if name == "stage-web" {
                st.track.as_mut().unwrap().app = "Chrome".into();
            }
            if name == "stage-long" {
                st.shifts.set(&st.track.as_ref().map(song).unwrap_or_default(), 750);
                st.track.as_mut().unwrap().position = 41.0;
            }
            What::Stage
        }
        "reply" | "reply-typed" | "reply-failed" => {
            let mut n = st.notes[0].clone();
            n.reply = Some(smooth_core::toast::Reply { field: "r".into(), args: String::new(), hint: String::new(), rest: vec![] });
            let stage = if name == "reply-failed" { Sending::Failed } else { Sending::Rest };
            st.answer = Some(Answer { note: n, stage, back: None });
            if name != "reply" {
                st.drafts.insert(Field::Reply, TextBox::new("Mai gặp nhé, mang theo bản in giúp mình"));
                st.field = Some(Field::Reply);
            }
            What::Reply
        }
        "settings-fonts" => {
            st.drafts.insert(Field::Options, TextBox::new(tr("Typeface")));
            What::Settings(Page::Look)
        }
        "settings-calendars" => {
            st.cfg.feeds.calendars = vec!["https://calendar.google.com/calendar/ical/a/basic.ics".into(), "https://example.com/b.ics".into()];
            st.broken = st.cfg.feeds.calendars[1..].to_vec();
            What::Settings(Page::Feeds)
        }
        "stage-empty" => {
            (st.track, st.cover) = (None, None);
            What::Stage
        }
        "settings-found" => {
            st.drafts.insert(Field::Options, TextBox::new("nhac"));
            What::Settings(Page::General)
        }
        "tray-quick" | "tray-pins" | "tray-bar" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id, None) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            match name {
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray-quick" => {
                    (st.background_asked, st.selected_event) = (true, None);
                    What::Quick(Quick::Main)
                }
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" | "wifi-refreshing" => {
            st.net.scanning = name == "wifi-refreshing";
            What::Quick(Quick::Wifi)
        }
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "quick-wired" => {
            (st.net.wireless, st.net.name) = (false, "Ethernet 2".into());
            What::Quick(Quick::Main)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-desktops" => What::Menu(Menu::Desktops),
        "menu-window" => What::Menu(Menu::Window(61)),
        "menu-system" => What::Menu(Menu::System),
        "menu-keyboard" => What::Menu(Menu::Keyboard),
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-start-extras" => What::Menu(Menu::StartApp("CapCut".into())),
        "menu-suite" => What::Menu(Menu::StartSuite("Git".into())),
        "menu-language" => What::Menu(Menu::Language),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => {
            st.tried.0 = true;
            What::Welcome(2)
        }
        "welcome3" => What::Welcome(3),
        "undo-todo" | "undo-notes" => {
            let mut u = crate::state::Undo::default();
            if name == "undo-todo" {
                st.tab = Tab::Todo;
                u.todos.take(&mut st.todos, 0);
            } else {
                st.tab = Tab::Notes;
                u.notes = vec![st.notes.remove(0)];
            }
            st.undo = Some(u);
            What::Home
        }
        "undo-clips" => {
            let mut u = crate::state::Undo { stash: st.stash.clear(), ..Default::default() };
            u.stash.truncate(14);
            st.clips = st.stash.items.iter().map(|i| i.id).collect();
            st.undo = Some(u);
            What::Clips
        }
        "undo-settings" => {
            st.undo = Some(crate::state::Undo { cfg: Some(Default::default()), ..Default::default() });
            What::Settings(Page::Look)
        }
        // As many apps as a computer in use has, with a letter chosen.
        "start-many" | "start-letter" | "start-drag" => {
            for n in "Acrobat Reader,Audacity,Blender,Camera,Clock,Control Panel,Cursor,DaVinci Resolve,Discord,Docker Desktop,Event Viewer,Excel,File Explorer,Firefox,Get Help,GIMP,GitHub Desktop,HandBrake,Inkscape,Kdenlive,Krita,LibreOffice Writer,Maps,Media Player,Microsoft Edge,Microsoft Store,Notepad++,OBS Studio,Obsidian,OneDrive,OneNote,Outlook,Paint,Photos,Postman,PowerPoint,PowerShell,Python 3.13,Quick Assist,Registry Editor,Remote Desktop Connection,Settings,Snipping Tool,Sticky Notes,Steam,Task Manager,Terminal,Unity Hub,Visual Studio Code,Visual Studio Installer,VLC media player,Windows Security,WinRAR,Word,Xbox,Zalo,Zoom Workplace".split(',') {
                st.apps.push(smooth_platform::apps::App { id: n.into(), name: n.into(), ..Default::default() });
            }
            if name == "start-drag" {
                st.cfg.bar.start_pins = Some(["Discord", "Excel", "Paint", "Photos", "Word"].map(String::from).to_vec());
                (st.dragging_start, st.drag_merge_app) = (Some("Paint".into()), Some("Word".into()));
            }
            if name == "start-letter" {
                st.letter = Some('P');
                st.jump = crate::views::start::letter_at(st, 'P');
            }
            What::Start
        }
        "start-open" => {
            st.cfg.search.quick_open = true;
            What::Start
        }
        _ => match name.split_once('-') {
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => {
                let isl = island(i)?;
                if isl == Island::Notifications {
                    st.selected_note = st.notes.first().map(|n| n.id);
                }
                What::Widget(isl)
            }
            Some(("notes", mode)) => {
                // Two more of the first sender.
                let first = st.notes.first()?.clone();
                for i in 1..3 {
                    st.notes.insert(1, smooth_platform::notify::Note { id: 900 + i, ..first.clone() });
                }
                st.open_sender = (mode == "open").then(|| st.who(&first));
                st.tab = Tab::Notes;
                if mode == "home" {
                    st.cfg.bar.order.retain(|i| *i != Island::Notifications);
                }
                if mode == "home" {
                    What::Home
                } else {
                    What::Widget(Island::Notifications)
                }
            }
            Some(("pill", mode)) => {
                if !mode.ends_with("music") {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                if mode.starts_with("toast") {
                    st.cfg.bar.order.retain(|i| *i != Island::Notifications);
                }
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast::new(n.clone(), 60, To::Sender)),
                    "toast-many" => {
                        st.toast = st.notes.first().map(|n| Toast { ids: vec![1, 2, 3, 4, 5], ..Toast::new(n.clone(), 60, To::Sender) });
                    }
                    "toast-remind" | "toast-missed" => {
                        let remind = mode == "toast-remind";
                        let mut n = st.notes.first()?.clone();
                        (n.id, n.app, n.aumid, n.face, n.picture, n.reply) = (crate::app::REMIND_FROM, tr("Calendar").into(), String::new(), None, None, None);
                        (n.title, n.body) = if remind {
                            ("Họp nhóm thiết kế".into(), tr("Starts in {} min").replace("{}", "10"))
                        } else {
                            (tr("{} you missed").replace("{}", "12"), "Zalo 8, Discord 4".into())
                        };
                        if remind {
                            let plan = Plan { title: n.title.clone(), start: st.now, place: String::new(), link: String::new(), own: true };
                            st.reminders.push((n.clone(), plan));
                        }
                        st.toast = Some(Toast::new(n, 60, To::Home));
                    }
                    "code" => {}
                    "job" | "job-music" => {
                        st.code = None;
                        if let Some((h, _)) = st.owner.iter().next() {
                            st.progress.insert(*h, smooth_core::jump::Progress::Run(0.42));
                        }
                    }
                    "volume" => st.volume_until = Some(soon),
                    "mic" | "mic-off" | "camera" | "usb" | "usb-busy" | "usb-safe" | "stuck" | "stuck-sure" => {
                        let d = os::drives::Drive { letter: 'E', label: "KINGSTON".into(), free: 41_200_000_000, ejects: true };
                        let who = st.owner.iter().next().map(|(h, a)| (*h, a.clone())).unwrap_or_default();
                        st.mic = os::audio::Mic { there: true, off: mode == "mic-off" };
                        st.in_use = os::privacy::InUse { microphone: vec![who.1.clone()], camera: vec![who.1.clone()], location: vec![who.1.clone()] };
                        let said = match mode {
                            "mic" | "mic-off" => Said::Mic(Some(who.1)),
                            "camera" => Said::Camera(who.1),
                            "usb" => Said::Drive(d, DriveStage::Here),
                            "usb-busy" => Said::Drive(d, DriveStage::Kept(os::drives::Gone::Busy)),
                            "usb-safe" => Said::Drive(d, DriveStage::Safe),
                            m => Said::Stuck { win: who.0, pid: 0, app: who.1, sure: m == "stuck-sure" },
                        };
                        st.word = Some(Word { said, until: soon });
                    }
                    "layout" => {
                        st.layout_until = Some(soon);
                        st.keyboards[1].short = "Weekly class".into();
                        st.layout_choice = Some(2);
                    }
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[1].start = st.now + 4 * 3600 + 25 * 60;
                    st.events[1].end = st.events[1].start + 3600;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    st.stash.add_category("Work");
    st.stash.add_category("Code");
    st.stash.add_category("Own");
    if let Some(id) = st.stash.items.first().map(|i| i.id) {
        st.stash.set_category(id, Some("Code".into()));
        st.stash.set_note(id, Some("The Rust book, to begin with".into()));
    }
    if let Some(id) = st.stash.items.get(2).map(|i| i.id) {
        st.stash.set_category(id, Some("Work".into()));
        st.stash.set_note(id, Some("For the meeting tomorrow".into()));
    }
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { label: 0.0, apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&st, &what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("Obar updates itself: the pill tells when there is a new version, one click brings it."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), api: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn glass(p: &mut Painter, pal: Palette, r: Rect, radius: f32, low: bool) {
    for i in (1..=if low { 7 } else { 14 }).rev() {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(if pal.dark { 0.018 } else { 0.007 }));
    }
    p.fill_gradient(r, radius, &[(0.0, pal.tint.0), (1.0, pal.tint.1)], false);
    p.stroke(r, radius, 1.0, pal.rim);
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        ui.c = st.palette(w);
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some(b) = &out.aura {
            // It belongs under what has just been painted, so that is painted once more.
            p.image(b, p.area(), views::radius(st, w, p.area().h), 1.0);
            let mut ui = Ui::new(p, st, ctx);
            ui.c = st.palette(w);
            views::draw(&mut ui, w);
            out = ui.out;
        }
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, &s.draw, s.r);
        }
        if let Some((r, c)) = out.wave {
            let step = r.w / os::audio::BANDS as f32;
            let w = (step * 0.62).round().max(2.0);
            let heights: [f32; os::audio::BANDS] = [0.45, 0.8, 1.0, 0.6, 0.3];
            for (i, h) in heights.into_iter().enumerate() {
                let bh = r.h * h;
                let x = r.x + (i as f32 * step + (step - w) / 2.0).round();
                p.fill(rect(x, r.cy() - bh / 2.0, w, bh), w / 2.0, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            let mut up = 0.0;
            if matches!(w, What::Stage | What::Start) {
                // Only to be asked, not to be seen.
                p.clip(rect(r.x, r.y, 0.0, 0.0));
                p.inner(rect(r.x, r.y, r.w, h), |p| {
                    let mut ui = Ui::new(p, st, ctx);
                    views::body(&mut ui, w);
                    up = ui.out.follow.unwrap_or(0.0).min(h - r.h);
                });
                p.unclip();
            }
            p.inner(rect(r.x, r.y - up, r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                ui.c = st.palette(w);
                views::body(&mut ui, w);
                let o = ui.out;
                for s in &o.sprites {
                    draw_sprite(p, &st.pal, &s.draw, s.r);
                }
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { label: 0.0, apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    let (w, h) = match list.first() {
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            let extra = if *x == What::Start && views::start::show_phone(st, ctx) { views::start::PHONE_GAP + views::start::PHONE_W } else { 0.0 };
            (s.0 + extra + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                for (i, r) in all {
                    let r = if i.of_pill() && st.cfg.bar.pill_top() { r } else { r.offset(0.0, h - ctx.h) };
                    let what = What::Island(i);
                    glass(p, st.palette(&what), r, views::radius(st, &what, r.h), true);
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let with_phone = *x == What::Start && views::start::show_phone(st, ctx);
                let main_w = if with_phone { w - 80.0 - views::start::PHONE_GAP - views::start::PHONE_W } else { w - 80.0 };
                let r = rect(40.0, 40.0, main_w, h - 80.0);
                glass(p, st.palette(x), r, views::radius(st, x, r.h), matches!(x, What::Island(_)));
                view(p, st, ctx, x, r);
                if with_phone {
                    let pr = rect(r.right() + views::start::PHONE_GAP, r.y, views::start::PHONE_W, r.h);
                    glass(p, st.palette(&What::Phone), pr, views::radius(st, &What::Phone, pr.h), false);
                    view(p, st, ctx, &What::Phone, pr);
                }
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Notifications, Island::Disk, Island::ShowDesktop];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, language: "en", accent: None });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    st.downloads_dir = Some(r"C:\Users\Ada\Downloads".into());
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "File Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
        app("Microsoft.VisualStudioCode", "Visual Studio Code", ""),
        app("Docker.DockerForWindows.Settings", "Docker Desktop", ""),
        app("Anysphere.Cursor", "Cursor", ""),
        app("Microsoft.PowerShell_8wekyb3d8bbwe!App", "PowerShell", ""),
        app("com.linear", "Linear", ""),
        app("Claude_demo!Claude", "Claude", ""),
        app("Chrome", "Google Chrome", ""),
        app("Telegram.TelegramDesktop", "Telegram", ""),
        app("com.squirrel.Figma.Figma", "Figma", ""),
        app("Spotify", "Spotify", ""),
        app("steam://rungameid/730", "Counter-Strike 2", ""),
        app("C:\\v2rayN.exe", "v2rayN", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.cfg.bar.start_folders = vec![
        smooth_core::config::StartFolder { name: "Office".into(), apps: vec![ids[1].clone(), ids[2].clone(), ids[3].clone(), ids[6].clone()] },
        smooth_core::config::StartFolder { name: "Develop".into(), apps: vec![ids[4].clone(), ids[5].clone()] },
    ];
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    // A program of several apps, and one with what its setup left next to it.
    for (id, name, folder, target) in [
        ("GitBash", "Git Bash", "Git", ""),
        ("GitGui", "Git GUI", "Git", ""),
        ("GitCmd", "Git CMD", "Git", ""),
        ("CapCut", "CapCut", "CapCut", r"C:\CapCut\CapCut.exe"),
        ("CapCutOff", "Uninstall CapCut", "CapCut", r"C:\CapCut\uninstall.exe"),
        ("CapCutHelp", "CapCut Help", "CapCut", r"C:\CapCut\help.exe"),
    ] {
        st.apps.push(os::apps::App { id: id.into(), name: name.into(), folder: folder.into(), target: target.into(), ..Default::default() });
    }
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    if let [a, b, c, d, ..] = &st.tasks.iter().filter(|t| !t.windows.is_empty()).cloned().collect::<Vec<_>>()[..] {
        use smooth_core::jump::{Badge, Progress};
        st.badges = [(a.id.clone(), Badge::Count(3)), (c.id.clone(), Badge::Count(120)), (d.id.clone(), Badge::Dot)].into();
        st.progress = [(b.windows[0], Progress::Run(0.62)), (d.windows[0], Progress::Paused(0.4))].into();
    }
    st.desktops = smooth_core::desktops::Desktops { names: vec!["Học".into(), String::new(), String::new()], at: 1 };
    let button = |id, name: &str| (os::marks::Button { id, name: name.into(), icon: None, disabled: id == 3, hidden: false, closes: false }, Some(crate::ui::dot_picture()));
    st.buttons.insert(61, vec![button(1, "Tắt micrô"), button(2, "Tắt tiếng"), button(3, "Rời đi")]);
    st.cfg.bar.kept.insert("Notes".into(), vec!["C:\\Bài tập lớn.txt".into()]);
    let jump = |t: &str, to| os::jump::Jump { title: t.into(), to };
    let file = |t: &str| jump(t, os::jump::To::File(format!("C:\\{t}")));
    st.jumps = Some(("Notes".into(), vec![jump("Ghi chú mới", os::jump::To::Run("n.exe".into(), "/new".into(), String::new())), file("Kế hoạch tuần này.txt"), file("Danh sách mua sắm.txt")]));
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery, sound: battery.is_some(), address: n.into() };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        scanning: false,
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
        ..Default::default()
    };
    st.wifi_ask = Some("Library".into());
    let keyboard = |id, short: &str, name: &str| os::layouts::Layout { id, short: short.into(), name: name.into() };
    st.keyboards = vec![keyboard(1, "ENG", "English (United Kingdom)"), keyboard(2, "POL", "Polish (Poland)")];
    st.keyboard = 1;
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats = os::stats::Stats {
        cpu: 0.41,
        mem_used: 27 * GB,
        mem_total: 32 * GB,
        disks: vec![disk('C', "", 296, 953, 0.23), disk('D', "Games", 120, 1862, 0.04)],
        down: 1.4e6,
        up: 9.2e4,
        rx_delta: 0,
        tx_delta: 0,
        link_mbps: 866,
        iface: "Intel Wi-Fi 6E AX211".into(),
    };
    let now_u = os::util::now();
    st.net_usage.add(now_u - 10 * 3600, 1_450_000_000, 180_000_000);
    st.net_usage.add(now_u, 2_120_000_000, 310_000_000);
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        picture: None,
        actions: vec![],
        link: None,
        reply: None,
        launch: None,
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints and review the latest slides together.", 240),
        note(2, "Snipping Tool", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Screenshot copied to clipboard", "Automatically saved to screenshots folder.", 3000),
    ];
    st.notes[0].actions =
        vec![smooth_core::toast::NoteAction { label: "Reply".into(), link: None, dismiss: false }, smooth_core::toast::NoteAction { label: "Dismiss".into(), link: None, dismiss: true }];
    if std::path::Path::new(r"C:\Windows\Web\Screen\img105.jpg").exists() {
        st.notes[1].picture = Some(r"C:\Windows\Web\Screen\img105.jpg".into());
    }
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64, col: Option<&str>, desc: &str, link: &str| Event {
        title: t.into(),
        place: place.into(),
        start: day.add(d).at(m),
        end: day.add(d).at(m + len),
        all_day: false,
        color: col.and_then(smooth_core::color::Color::parse),
        description: desc.into(),
        link: link.into(),
    };
    st.events = vec![
        Event {
            title: "Science Day".into(),
            place: String::new(),
            start: day.at(0),
            end: day.add(1).at(0),
            all_day: true,
            color: smooth_core::color::Color::parse("#5b6cf0"),
            description: "All day".into(),
            link: String::new(),
        },
        ev("Design review", "Google Meet", 0, 960, 60, Some("#039be5"), "Walk through calendar timeline, Start menu tabs, and full event detail card.", "https://meet.google.com/abc-defg-hij"),
        ev("Web design", "Online class", 0, 1080, 90, Some("#7986cb"), "Weekly class", ""),
        ev("Dinner with Ola", "Old Town", 0, 1200, 90, Some("#f4511e"), "", ""),
        ev("Dentist", "", 2, 600, 30, Some("#d50000"), "", ""),
        ev("Release day", "", 4, 540, 60, Some("#33b679"), "", ""),
    ];
    st.selected_event = Some((st.events[1].start, st.events[1].title.clone()));
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30) }];
    st.weather_at = Some(st.now - 12 * 60);
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}
