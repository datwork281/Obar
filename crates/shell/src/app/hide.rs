//! When the bar and the pill are there: what covers a screen, where the pointer is, and what is worth coming out for.
use super::*;
use smooth_core::appear::{Says, There};

impl App {
    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        self.crowded.clear();
        let mut watch = false;
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            if self.st.cfg.bar.edge == Edge::Top || self.st.cfg.bar.pill_top() {
                let there = s.pill_place(&self.st);
                let windows: Vec<isize> = self.st.wins.iter().filter(|w| !w.minimized && wins::reaches(w.hwnd, s.m.id, there)).map(|w| w.hwnd).collect();
                if windows.is_empty() {
                    self.beneath.remove(&s.m.id);
                } else {
                    // Until the first answer it is better not to be in the way.
                    if self.beneath.get(&s.m.id).is_none_or(|u| u.0) {
                        self.crowded.push(s.m.id);
                    }
                    let _ = self.to.under.send(under::Ask { screen: s.m.id, place: there, windows });
                    // Tabs come and go without anyone telling, so look again as long as it makes a difference.
                    watch |= self.news(false, false, false) || self.st.cfg.bar.hide != Hide::Always;
                }
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        if watch && self.visible {
            self.after(Tick::Look, 1000);
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = smooth_core::appear::is_game(&exe, &self.st.cfg.games.exes) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let game = smooth_core::appear::step_aside(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        if game != self.game {
            self.game = game;
            if game {
                self.close(false);
                self.take_keys();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy =
                self.walk == Some(m) || self.shown.panel.is_some() || self.shown.folder.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        if let Some(m) = self.revealed_pill {
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near_top(s));
            if near {
                self.after(Tick::Look, 200);
            } else {
                self.revealed_pill = None;
            }
        }
        if let Some((m, t)) = self.tuck {
            let now = Instant::now();
            let there = self.screens.iter().any(|s| s.m.id == m && self.at_top(s));
            if t.holds(now, there) {
                self.at(Tick::Look, t.until().max(now + Duration::from_millis(200)));
            } else {
                self.tuck = None;
            }
        }
        self.covered = covered;
        // The settings stay open next to other windows, but not on top of a video.
        if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && wins::fullscreen(front) == Some(p.monitor)) {
            self.close(false);
        }
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id) || self.game && self.covered.is_empty();
            self.screens[n].keep_off(&self.st, full);
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            let crowded = self.crowded.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side.bar() && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id) || self.shown.folder.as_ref().is_some_and(|p| p.monitor == id);
            let apart = self.st.cfg.bar.pill_top();
            // What belongs to the pill at the top does not need the bar at the bottom.
            let of_pill =
                apart && self.shown.panel.as_ref().is_some_and(|p| p.monitor == id && p.what != What::Start && (p.what == What::Pile || crate::overlay::panel_owner(&p.what) == Some(Island::Pill)));
            let menu_of_pill = apart && self.shown.menu.as_ref().is_some_and(|p| p.monitor == id && p.from.y < crate::layout::STRIP);
            // The settings stand by their button.
            let settings = self.shown.panel.as_ref().is_some_and(|p| p.monitor == id && matches!(p.what, What::Settings(_)));
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let tucked = self.tuck.is_some_and(|t| t.0 == id);
            let pointed = !tucked && (s.side == Side::Pill || apart && s.side.shows(Island::Pill)) && matches!(self.hover, Some((w, Slot::Bar(i), _)) if i.of_pill() && w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot && !of_pill || panel.is_none() && menu && !menu_of_pill || settings,
                middle: panel == Some(true) || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full, crowded, tucked),
                apart,
                shy: crowded,
                pill: of_pill || menu_of_pill || self.revealed_pill == Some(id),
            });
            // Where the island would be in the way of something it leaves a line, to be found again.
            let known = self.beneath.get(&id).is_some_and(|u| u.0);
            let line = apart && crowded && known && !full && !self.game && !side.shows(Island::Pill) && (!away || self.news(false, false, tucked));
            self.screens[n].line(&self.st, self.motion, crowded, line, side);
            let s = &self.screens[n];
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 200);
            }
        }
    }
    /// Bring the pill out where the pointer is at the top edge.
    pub fn call_pill(&mut self) {
        if let Some(s) = self.screens.iter().find(|s| !s.side.shows(Island::Pill) && !self.covered.contains(&s.m.id) && self.at_top(s)) {
            self.revealed_pill = Some(s.m.id);
            self.look_around();
        }
    }
    /// Whether the pill of screen `n` can be pushed away: only where it comes and goes by itself.
    pub fn can_tuck(&self, n: usize) -> bool {
        let id = self.screens[n].m.id;
        self.st.cfg.bar.pill_top()
            && (self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id) || self.crowded(id))
            && self.shown.menu.is_none()
            && self.shown.panel.as_ref().is_none_or(|p| in_the_middle(&p.what))
    }
    /// The pill was pulled up. What it was showing has been seen, and for a moment the pointer does not call it.
    pub fn tuck_pill(&mut self, n: usize) {
        self.tuck = Some((self.screens[n].m.id, Tuck::new(Instant::now())));
        self.revealed_pill = None;
        self.hushed = self.st.track.as_ref().map(song);
        for t in [Tick::RevealPill, Tick::Expand, Tick::Collapse] {
            self.cancel(t);
        }
        self.line.clear();
        let st = &mut self.st;
        st.island_open = false;
        (st.toast, st.code, st.word) = (None, None, None);
        (st.song_until, st.job_until, st.volume_until, st.brightness_until) = (None, None, None, None);
        st.tried.1 = true;
        self.dirty |= topic::VIEW | topic::PILL | topic::NOTES;
        self.look_around();
    }
    pub fn crowded(&self, monitor: isize) -> bool {
        self.crowded.contains(&monitor)
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    /// A crowded top is only covered for what is brief or was asked for, not for as long as music plays.
    /// Pushed away, it stays there for everything but what is new.
    pub(super) fn news(&self, full: bool, crowded: bool, tucked: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let on = |t: Option<Instant>| t.is_some_and(|t| t > now);
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let hushed = self.hushed.is_some() && self.hushed == st.track.as_ref().map(song);
        let says = Says {
            keys: on(st.volume_until) || on(st.layout_until),
            brief: st.hauling
                || on(st.pile_until)
                || on(st.shot.map(|s| s.until))
                || st.song_news()
                || on(st.job_until)
                || on(st.word.as_ref().map(|w| w.until))
                || on(st.toast.as_ref().map(|t| t.until))
                || code,
            words: st.cfg.bar.lyrics_stay && !hushed && st.sung().is_some() && st.pill() == Pill::Media,
        };
        says.worth(st.cfg.island.stay, There { full, crowded, tucked })
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    pub(super) fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    /// How far the pointer is from the top and from the middle, if it is on that screen.
    pub(super) fn off_top(&self, s: &Overlay) -> Option<(f32, f32)> {
        let (x, y) = self.pointer();
        (self.st.cfg.bar.pill_top() && util::monitor_at(x, y) == s.m.id).then(|| ((y - s.m.y) as f32 / s.scale, ((x - s.m.x) as f32 - s.m.w as f32 / 2.0).abs() / s.scale))
    }
    /// At the part of the top edge that calls the pill.
    pub fn at_top(&self, s: &Overlay) -> bool {
        let half = if self.crowded.contains(&s.m.id) { crate::overlay::LINE_CALL } else { crate::overlay::TOP_CALL };
        self.off_top(s).is_some_and(|(y, x)| y <= if s.has_line() { 7.0 } else { 4.0 } && x <= half)
    }
    /// Close enough for the pill to stay, open or not.
    pub(super) fn near_top(&self, s: &Overlay) -> bool {
        let r = s.island(Island::Pill).unwrap_or_default();
        let call = if self.crowded.contains(&s.m.id) { crate::overlay::LINE_CALL } else { crate::overlay::TOP_CALL };
        let bottom = crate::layout::MARGIN + r.h.max(crate::views::bar::pill_rest(&self.st));
        // What hangs beside the pill has to be reached as well.
        let (deep, wide) = smooth_core::tuck::reach(r.w, bottom, call, self.st.split() || !self.st.pile.is_empty());
        self.off_top(s).is_some_and(|(y, x)| y < deep && x < wide)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    pub(super) fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }
}
