//! What programs and the calendar have to say, and answering them.
use super::*;
use smooth_core::alerts::{self, Bundle, Soon};

/// How long something stays at least when others wait.
const SHORT: Duration = Duration::from_millis(3000);
const SNOOZE: Duration = Duration::from_secs(5 * 60);

/// Something for the pill that has not been shown yet.
pub struct Pending {
    note: notify::Note,
    to: To,
    /// Also when it is quiet.
    always: bool,
}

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
                self.st.notes.extend(self.st.reminders.iter().map(|r| r.0.clone()));
                self.st.notes.sort_by_key(|n| std::cmp::Reverse(n.at));
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                // What was read on the phone or in the program itself is no news any more.
                let there = |id: u32| id == 0 || self.st.notes.iter().any(|n| n.id == id);
                self.line.keep(there);
                self.lost.retain(|l| there(l.0));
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
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                return;
            }
        }
        if self.st.cfg.alerts.in_pill {
            self.tell(n, To::Sender, false);
        }
    }
    /// Show it, or let it wait for those before it. `always`: also when it is quiet, and before the others.
    fn tell(&mut self, n: notify::Note, to: To, always: bool) {
        if self.quiet() && !always {
            return self.missed_one(n.id, n.app);
        }
        let (now, secs) = (Instant::now(), Duration::from_secs(self.st.cfg.alerts.seconds as u64));
        let (id, who) = (n.id, self.st.who(&n));
        // Behind an answer that is being written nobody would see it.
        let answering = self.panel() == Some(&What::Reply);
        let crowd = !self.line.is_empty();
        if let Some(t) = self.st.toast.as_mut().filter(|t| t.until > now) {
            if t.who == who && !answering {
                t.ids.push(id);
                (t.note, t.to) = (n, to);
                // Somebody who writes without end does not keep the others waiting.
                t.until = if crowd { (now + secs).min(t.since + 2 * secs).max(t.until) } else { now + secs };
                self.dirty |= topic::NOTES;
                return;
            }
            // Long enough to be read, now that others wait. A reminder keeps its time.
            if !self.st.reminders.iter().any(|r| r.0.id == t.note.id) {
                t.until = t.until.min(now.max(t.since + SHORT));
            }
            self.dirty |= topic::PILL;
        } else if !answering {
            return self.show_toast(Bundle { who, last: Pending { note: n, to, always }, ids: vec![id] });
        }
        let app = n.app.clone();
        let p = Pending { note: n, to, always };
        if always {
            self.line.first(Bundle { who, last: p, ids: vec![id] });
        } else if !self.line.push(who, id, p) {
            self.missed_one(id, app);
        }
    }
    /// Only what stands in the list can be looked up later.
    fn missed_one(&mut self, id: u32, app: String) {
        if id != 0 {
            self.lost.push((id, app));
        }
    }
    /// They were deleted, so they need not be shown any more.
    pub fn unline(&mut self, which: impl Fn(u32) -> bool) {
        self.line.keep(|id| !which(id));
        self.lost.retain(|l| !which(l.0));
    }
    fn show_toast(&mut self, b: Bundle<Pending>) {
        let Bundle { who, last: Pending { note, to, always }, ids } = b;
        let secs = (self.st.cfg.alerts.seconds as u64).max(if always { 10 } else { 0 });
        self.st.toast = Some(Toast { who, ids, ..Toast::new(note, secs, to) });
        self.dirty |= topic::NOTES | topic::PILL;
    }
    /// What the pill showed has been seen: the next one, or in the end how many were missed.
    pub fn next_toast(&mut self) {
        self.st.toast = None;
        self.dirty |= topic::NOTES | topic::PILL;
        if self.panel() == Some(&What::Reply) {
            return;
        }
        while let Some(b) = self.line.pop() {
            if b.last.always || !self.quiet() {
                return self.show_toast(b);
            }
            self.lost.extend(b.ids.into_iter().map(|id| (id, b.last.note.app.clone())));
        }
        if self.quiet() || self.lost.is_empty() {
            return;
        }
        let there: Vec<(u32, String)> = std::mem::take(&mut self.lost).into_iter().filter(|l| self.st.notes.iter().any(|n| n.id == l.0)).collect();
        if let [(id, _)] = there[..] {
            if let Some(n) = self.st.notes.iter().find(|n| n.id == id).cloned() {
                self.tell(n, To::Sender, false);
            }
        } else if there.len() > 1 {
            let by = alerts::tally(&there.iter().map(|l| l.1.clone()).collect::<Vec<_>>());
            let mut body = by.iter().take(3).map(|(app, n)| format!("{app} {n}")).collect::<Vec<_>>().join(", ");
            if by.len() > 3 {
                body += ", …";
            }
            self.say(&tr("{} you missed").replace("{}", &there.len().to_string()), &body);
            if let Some(t) = &mut self.st.toast {
                t.to = To::Notes;
                t.until += Duration::from_secs(4);
            }
        }
    }
    /// Nothing is on the pill, but somebody waits: it has become quiet no longer, or an answer has been written.
    pub(super) fn toast_waits(&mut self) {
        let now = Instant::now();
        // Whoever looks at the list misses nothing.
        if self.panel() == Some(&What::Widget(Island::Notifications)) || self.panel() == Some(&What::Home) && self.st.tab == Tab::Notes {
            self.lost.clear();
        }
        let waits = !self.line.is_empty() || !self.lost.is_empty() && !self.quiet();
        if waits && self.panel() != Some(&What::Reply) && self.st.toast.as_ref().is_none_or(|t| t.until <= now) {
            self.next_toast();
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
        let waiting = !self.line.is_empty();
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
        // Whoever was speaking goes on afterwards.
        let cut = |t: &Toast| t.note.id != 0 && t.until > Instant::now() && t.since.elapsed() < SHORT;
        if let Some(t) = self.st.toast.take().filter(cut) {
            self.line.first(Bundle { who: t.who, ids: t.ids, last: Pending { note: t.note, to: t.to, always: true } });
        }
        self.st.toast = Some(Toast::new(n, self.st.cfg.alerts.seconds as u64, To::Sender));
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    pub(super) fn check_event_alerts(&mut self) {
        let now = self.st.now;
        let before = self.checked.replace(now).unwrap_or(now);
        if !self.st.cfg.home.event_alerts {
            return;
        }
        self.alerted_events.retain(|(_, start, _)| *start >= now - 86_400);
        let theirs = self
            .st
            .events
            .iter()
            .filter(|e| !e.all_day)
            .filter_map(|e| Some((alerts::soon(e.start, now)?, Plan { title: e.title.clone(), start: e.start, place: e.place.clone(), link: e.link.clone(), own: false })));
        let ours = self.st.own.iter().filter(|e| smooth_core::date::minutes(e.start) > 0);
        let ours = ours.filter_map(|e| Some((alerts::soon(e.start, now)?, Plan { title: e.title.clone(), start: e.start, place: String::new(), link: String::new(), own: true })));
        let due: Vec<(Soon, Plan)> = theirs.chain(ours).collect();
        for (when, plan) in due {
            let new = self.alerted_events.insert((plan.title.clone(), plan.start, !matches!(when, Soon::In(_))));
            // Late is only what began while the computer slept, not what was just written down or fetched.
            if new && (!matches!(when, Soon::Ago(_)) || plan.start >= before) {
                self.remind(plan);
            }
        }
    }
    /// Say it now, and keep it in the list until it has been seen to.
    fn remind(&mut self, plan: Plan) {
        let when = match (plan.start - self.st.now, alerts::soon(plan.start, self.st.now)) {
            (_, Some(Soon::Now)) => tr("Starting now").to_string(),
            (_, Some(Soon::In(m))) => tr("Starts in {} min").replace("{}", &m.to_string()),
            (left, _) if left > 0 => tr("Starts in {} min").replace("{}", &((left + 59) / 60).to_string()),
            (left, _) => tr("Started {} min ago").replace("{}", &(-left / 60).to_string()),
        };
        // One place in the list for one appointment.
        let old: Vec<u32> = self.st.reminders.iter().filter(|r| r.1 == plan).map(|r| r.0.id).collect();
        old.into_iter().for_each(|id| self.forget_reminder(id));
        self.reminded = self.reminded.wrapping_add(1) % (DRAWN_FROM - REMIND_FROM);
        let n = notify::Note {
            id: REMIND_FROM + self.reminded,
            app: tr("Calendar").into(),
            aumid: String::new(),
            title: plan.title.clone(),
            body: if plan.place.is_empty() { when } else { format!("{when} · {}", plan.place) },
            at: util::now(),
            face: None,
            picture: None,
            actions: vec![],
            link: (!plan.link.is_empty()).then(|| plan.link.clone()),
            reply: None,
            launch: None,
        };
        let own = plan.own;
        if own || !self.quiet() {
            crate::uia::announce(self, &format!("{} {}", n.title, n.body));
        }
        self.st.notes.insert(0, n.clone());
        self.st.reminders.push((n.clone(), plan));
        while self.st.reminders.len() > 30 {
            let oldest = self.st.reminders[0].0.id;
            self.forget_reminder(oldest);
        }
        self.dirty |= topic::NOTES;
        let to = if n.link.is_some() { To::Sender } else { To::Home };
        self.tell(n, to, own);
    }
    pub fn forget_reminder(&mut self, id: u32) {
        self.st.reminders.retain(|r| r.0.id != id);
        self.st.notes.retain(|n| n.id != id);
    }
    pub fn snooze(&mut self, id: u32) {
        let Some((_, plan)) = self.st.reminders.iter().find(|r| r.0.id == id).cloned() else { return };
        self.dismiss(id);
        self.snoozed.push((Instant::now() + SNOOZE, plan));
        self.wake_snoozed();
        self.dirty |= topic::NOTES;
    }
    /// Remind of those whose time has come, and wait for the next.
    pub(super) fn wake_snoozed(&mut self) {
        let now = Instant::now();
        let (due, wait) = std::mem::take(&mut self.snoozed).into_iter().partition(|s: &(Instant, Plan)| s.0 <= now);
        self.snoozed = wait;
        let due: Vec<(Instant, Plan)> = due;
        due.into_iter().for_each(|s| self.remind(s.1));
        if let Some(t) = self.snoozed.iter().map(|s| s.0).min() {
            self.cancel(Tick::Snooze);
            self.at(Tick::Snooze, t);
        }
    }
}
