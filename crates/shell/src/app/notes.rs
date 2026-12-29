//! What programs and the calendar have to say, and answering them.
use super::*;
use smooth_core::alerts::{self, Soon};

impl App {
    pub(super) fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            // Read before they were switched off.
            return;
        }
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::Badges(b) => {
                self.st.badges = b;
                self.dirty |= topic::APPS;
                return;
            }
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                // Windows still has those that can be brought back.
                if let Some(u) = &self.st.undo {
                    self.st.notes.retain(|n| !u.notes.iter().any(|x| x.id == n.id));
                }
                self.st.notes.extend(self.st.drawn.values().map(|d| d.note.clone()));
                self.st.notes.sort_by_key(|n| std::cmp::Reverse(n.at));
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.banners();
        self.dirty |= topic::NOTES;
    }
    /// A program has drawn a notification itself. Its picture becomes one of ours.
    pub(super) fn popup(&mut self, mut p: os::popups::Popup) {
        let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&p.exe)).map_or(p.exe.clone(), |a| a.id.clone());
        let now = util::now();
        if self.st.cfg.alerts.muted.contains(&id) {
            return;
        }
        // What stands in it goes onto our glass, without the frame and the button to close.
        let ink = self.st.palette(&What::Island(Island::Pill)).text;
        let telegram = p.picture.as_ref().and_then(|x| smooth_core::drawn::telegram(&x.bgra, x.w as usize, x.h as usize, [ink.b, ink.g, ink.r].map(|v| (v * 255.0).round() as u8)));
        let lifted = telegram.is_some();
        if let (Some(x), Some(was)) = (telegram, &p.picture) {
            let k = was.w as f32 / p.size.0;
            p.size = (x.w as f32 / k, x.h as f32 / k);
            p.picture = Some(os::image::Pixels { w: x.w as u32, h: x.h as u32, bgra: x.bgra });
        }
        if p.again {
            // Its face may have been late.
            let Some(d) = self.st.drawn.values_mut().rev().find(|d| d.hwnd == p.hwnd) else { return };
            (d.size, d.lifted) = (p.size, lifted);
            if let (Some(path), Some(x)) = (d.note.picture.clone(), p.picture) {
                self.st.icons.borrow_mut().insert(format!("{}{path}", crate::icons::BIG), Some(Bitmap::new(x.w, x.h, x.bgra.clone())));
                util::thread("drawn", move || drop(os::image::save_png(std::path::Path::new(&path), &x)));
                self.dirty |= topic::NOTES;
            }
            return;
        }
        if lifted && !self.st.cfg.alerts.hinted && !self.waiting(Tick::Words) {
            // Once, when there is something to see of it.
            self.after(Tick::Words, 9000);
        }
        // Said through Windows as well: that one has words.
        if self.st.notes.iter().any(|n| n.id < DRAWN_FROM && (n.at - now).abs() <= 3 && self.st.sender(n) == id) {
            return;
        }
        let n = self.st.drawn.last_key_value().map_or(DRAWN_FROM, |(k, _)| k.wrapping_add(1).max(DRAWN_FROM));
        let app = self.st.app_name(&id);
        let body = if p.message { tr("New message") } else { tr("New notification") };
        let path = p.picture.as_ref().map(|_| file(DRAWN).join(format!("{now}-{n}.png")).to_string_lossy().into_owned());
        let note = notify::Note { id: n, title: app.clone(), app, aumid: id, body: body.into(), at: now, face: None, picture: path.clone(), actions: vec![], link: None, reply: None, launch: None };
        if let (Some(path), Some(p)) = (path, p.picture) {
            // Kept on the disk only until it is dismissed, as the pictures in memory are thrown out now and then.
            self.st.icons.borrow_mut().insert(format!("{}{path}", crate::icons::BIG), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
            util::thread("drawn", move || {
                let _ = std::fs::create_dir_all(file(DRAWN));
                let _ = os::image::save_png(std::path::Path::new(&path), &p);
            });
        }
        self.st.drawn.insert(n, crate::state::Drawing { note: note.clone(), hwnd: p.hwnd, size: p.size, lifted });
        while self.st.drawn.len() > 20 {
            let Some(oldest) = self.st.drawn.keys().next().copied() else { break };
            self.forget_drawn(oldest);
        }
        self.st.notes.insert(0, note.clone());
        self.dirty |= topic::NOTES;
        self.toast(note);
    }
    /// It has been seen to.
    pub fn forget_drawn(&mut self, id: u32) {
        if let Some(path) = self.st.drawn.remove(&id).and_then(|d| d.note.picture) {
            self.st.icons.borrow_mut().remove(&format!("{}{path}", crate::icons::BIG));
            let _ = std::fs::remove_file(path);
        }
        self.st.notes.retain(|n| n.id != id);
    }
    /// Do not disturb goes on and off when it is time.
    pub(super) fn quiet_hours(&mut self) {
        let minute = (self.st.now.rem_euclid(86_400) / 60) as u16;
        let mut a = self.st.cfg.alerts.clone();
        if a.by_clock(minute) {
            self.set(|c| c.alerts = a);
        }
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let mut text = format!("{}\n{}", n.title, n.body);
        // These all have the same words.
        if n.id >= DRAWN_FROM {
            text += &n.id.to_string();
        }
        let again = self.said.again(text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                return;
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            // Behind an answer that is being written nobody would see it, so it waits.
            if self.panel() == Some(&What::Reply) && self.st.answer.as_ref().is_some_and(|a| a.note.id != n.id) {
                self.held = Some(n);
                return;
            }
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.dirty |= topic::NOTES;
        }
    }
    /// Say what came while an answer was being written.
    pub(super) fn say_held(&mut self) {
        if self.panel() != Some(&What::Reply) {
            if let Some(n) = self.held.take() {
                self.said = Default::default();
                self.toast(n);
            }
        }
    }
    /// Pointed at, a message can be answered on the spot.
    pub fn offer_reply(&mut self, monitor: isize, from: Rect) {
        let Some(note) = self.st.toast.as_ref().map(|t| t.note.clone()) else { return };
        self.reply_to(note, None, monitor, from);
    }
    /// `back`: the list it was picked from.
    pub fn reply_to(&mut self, note: notify::Note, back: Option<What>, monitor: isize, from: Rect) {
        // What was begun for another message is not sent to this one.
        if self.st.answer.as_ref().is_none_or(|a| a.note.id != note.id) {
            self.st.drafts.insert(Field::Reply, TextBox::default());
            self.st.answer = Some(crate::state::Answer { note, stage: Default::default(), back: None });
        }
        if let Some(a) = &mut self.st.answer {
            a.back = back;
        }
        self.open_soft(What::Reply, monitor, from);
    }
    pub(super) fn answered(&mut self, id: u32, went: Option<bool>) {
        let Some(a) = self.st.answer.as_mut().filter(|a| a.note.id == id) else { return };
        self.dirty |= topic::NOTES;
        if went != Some(true) {
            a.stage = if went.is_some() { crate::state::Sending::Failed } else { crate::state::Sending::Unsure };
            let who = a.note.title.clone();
            if self.panel() != Some(&What::Reply) {
                self.say(if went.is_some() { tr("Your answer did not go out") } else { tr("The program does not say whether it got your answer") }, &who);
            }
            return;
        }
        let (app, back) = (a.note.app.clone(), a.back.take());
        self.st.answer = None;
        self.st.drafts.remove(&Field::Reply);
        let waiting = self.held.as_ref().is_some_and(|n| n.id != id);
        self.dismiss(id);
        if self.panel() == Some(&What::Reply) {
            match back {
                // Whoever goes through the list has more to answer.
                Some(w) if !self.st.notes.is_empty() => self.open(w, None, None),
                _ => self.close(true),
            }
        }
        // A new message says more than that the last answer is on its way.
        if !waiting {
            // Whether it has arrived only the program knows.
            self.say(tr("Handed to the program"), &app);
            if let Some(t) = &mut self.st.toast {
                t.until = Instant::now() + Duration::from_millis(1800);
            }
        }
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note {
            id: 0,
            app: smooth_core::APP.into(),
            aumid: String::new(),
            title: title.into(),
            body: body.into(),
            at: util::now(),
            face: None,
            picture: None,
            actions: vec![],
            link: None,
            reply: None,
            launch: None,
        };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    pub(super) fn check_event_alerts(&mut self) {
        if !self.st.cfg.home.event_alerts || self.quiet() {
            return;
        }
        let now = self.st.now;
        self.alerted_events.retain(|(_, start, _)| *start >= now - 86_400);
        let candidates: Vec<(String, i64, String, String)> = self
            .st
            .events
            .iter()
            .filter(|e| !e.all_day)
            .map(|e| (e.title.clone(), e.start, e.place.clone(), e.link.clone()))
            .chain(self.st.own.iter().filter(|e| smooth_core::date::minutes(e.start) > 0).map(|e| (e.title.clone(), e.start, String::new(), String::new())))
            .collect();
        for (title, start, place, link) in candidates {
            let Some(when) = alerts::soon(start, now) else { continue };
            let label = match when {
                Soon::Now => tr("Starting now").to_string(),
                Soon::In(m) => format!("{} {m} min", tr("Starts in")),
            };
            if self.alerted_events.insert((title.clone(), start, when == Soon::Now)) {
                let body = if place.is_empty() { label } else { format!("{label} · {place}") };
                let has_link = !link.is_empty();
                let n = notify::Note {
                    id: 0,
                    app: tr("Calendar").into(),
                    aumid: String::new(),
                    title: title.clone(),
                    body: body.clone(),
                    at: util::now(),
                    face: None,
                    picture: None,
                    actions: vec![],
                    link: has_link.then_some(link),
                    reply: None,
                    launch: None,
                };
                self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds.max(8) as u64), to: if has_link { To::Sender } else { To::Home } });
                crate::uia::announce(self, &format!("{title} {body}"));
                self.dirty |= topic::NOTES | topic::PILL;
                break;
            }
        }
    }
}
