//! What the system has to say on the pill: who listens, a drive that came, a program that does not answer.
use super::*;
use crate::state::{Said, Word};
use smooth_platform::drives::{self, Drive, Gone};

impl App {
    /// Put it on the pill. `asked`: the user wants to see it, so it takes the place of anything.
    fn word(&mut self, said: Said, secs: u64, asked: bool) {
        let now = Instant::now();
        let waits = |w: &Word| w.until > now && matches!(w.said, Said::Stuck { .. } | Said::Drive(_, DriveStage::Going));
        if !asked && self.st.word.as_ref().is_some_and(waits) {
            return;
        }
        // A notification in front of it takes nothing from its time.
        let from = self.st.toast.as_ref().map_or(now, |t| t.until.max(now));
        self.st.word = Some(Word { said, until: from + Duration::from_secs(secs) });
        self.dirty |= topic::PILL;
    }
    /// Its time is up, unless the pointer is on it.
    pub(super) fn word_expires(&mut self) {
        let now = Instant::now();
        if self.st.word.as_ref().is_some_and(|w| w.until <= now) {
            let on_it = matches!(self.hover, Some((_, Slot::Bar(Island::Pill), _))) && !self.run.hands_off;
            match &mut self.st.word {
                Some(w) if on_it => w.until = now + Duration::from_millis(1500),
                w => *w = None,
            }
        }
    }
    pub(super) fn in_use(&mut self, v: os::privacy::InUse) {
        let was = std::mem::replace(&mut self.st.in_use, v.clone());
        let at = util::now();
        let films = self.films.tell(&v.camera, at, &was.camera);
        let hears = self.hears.tell(&v.microphone, at, &was.microphone);
        self.dirty |= topic::PRIVACY;
        if self.st.cfg.island.privacy {
            let secs = self.st.cfg.alerts.seconds as u64;
            // A call uses both; the microphone is the one that can be switched off here.
            if let Some(app) = hears {
                self.word(Said::Mic(Some(app)), secs, false);
            } else if let Some(app) = films {
                self.word(Said::Camera(app), secs, false);
            }
        }
    }
    pub(super) fn microphones(&mut self, m: audio::Mic) {
        if std::mem::replace(&mut self.st.mic, m) != m {
            self.dirty |= topic::PRIVACY | topic::PILL;
        }
    }
    pub(crate) fn mic_off(&mut self, off: bool) {
        if !self.run.hands_off {
            let _ = self.to.mic.send(Some(off));
        }
        let app = match self.st.word.take() {
            Some(Word { said: Said::Mic(a), .. }) => a,
            _ => None,
        };
        self.word(Said::Mic(app), 3, true);
    }

    pub(super) fn look_for_drives(&mut self) {
        let post = self.link.post(Msg::Drives);
        util::thread("drives", move || post(drives::list()));
    }
    pub(super) fn drives(&mut self, now: Vec<Drive>) {
        let was = self.st.drives.replace(now.clone());
        if let Some(Word { said: Said::Drive(d, stage), .. }) = &self.st.word {
            // Pulled out: nothing is left to open.
            if matches!(stage, DriveStage::Here | DriveStage::Kept(_)) && !now.iter().any(|n| n.letter == d.letter) {
                self.st.word = None;
                self.dirty |= topic::PILL;
            }
        }
        // Those that were there first are no news.
        let Some(was) = was else { return };
        if let Some(d) = now.into_iter().find(|n| !was.iter().any(|w| w.letter == n.letter)).filter(|_| self.st.cfg.island.drives) {
            self.word(Said::Drive(d, DriveStage::Here), 10, false);
        }
    }
    pub(crate) fn eject(&mut self, letter: char) {
        let Some(d) = self.st.drives.iter().flatten().find(|d| d.letter == letter && d.ejects).cloned() else { return };
        if self.run.hands_off || matches!(&self.st.word, Some(Word { said: Said::Drive(_, DriveStage::Going), .. })) {
            return;
        }
        // The answer comes long before that.
        self.word(Said::Drive(d, DriveStage::Going), 60, true);
        let post = self.link.post(|(l, g)| Msg::Ejected(l, g));
        util::thread("eject", move || post((letter, drives::eject(letter))));
    }
    pub(super) fn ejected(&mut self, letter: char, how: Gone) {
        let d = match &self.st.word {
            Some(Word { said: Said::Drive(d, _), .. }) if d.letter == letter => d.clone(),
            _ => Drive { letter, ..Default::default() },
        };
        self.word(Said::Drive(d, if how == Gone::Safe { DriveStage::Safe } else { DriveStage::Kept(how) }), if how == Gone::Safe { 5 } else { 10 }, true);
        self.look_for_drives();
    }

    /// Every few seconds; asking a window whether it answers does not wait for it.
    pub(super) fn look_for_stuck(&mut self) {
        let hung: Vec<isize> = self.st.wins.iter().filter(|w| w.pid != std::process::id() && !wins::is_shell(w.pid) && wins::hung_of(w.hwnd, w.pid)).map(|w| w.hwnd).collect();
        if let Some(Word { said: Said::Stuck { win, pid, .. }, .. }) = &self.st.word {
            if !wins::hung_of(*win, *pid) {
                // It answers again, or has gone.
                self.st.word = None;
                self.dirty |= topic::PILL;
            }
        }
        if let Some(h) = self.stuck.look(&hung) {
            if let Some(w) = self.st.wins.iter().find(|w| w.hwnd == h) {
                let app = self.st.owner.get(&h).cloned().unwrap_or_else(|| w.exe.clone());
                self.word(Said::Stuck { win: h, pid: w.pid, app, sure: false }, 30, false);
            }
        }
    }
    pub(crate) fn word_done(&mut self) {
        self.st.word = None;
        self.dirty |= topic::PILL;
    }
    /// The first time it asks, the second time it does it.
    pub(crate) fn end_stuck(&mut self) {
        let Some(Word { said: Said::Stuck { win, pid, app, sure }, .. }) = self.st.word.clone() else { return };
        if !sure {
            return self.word(Said::Stuck { win, pid, app, sure: true }, 30, true);
        }
        self.word_done();
        let name = self.st.app_name(&app);
        if !wins::hung_of(win, pid) {
            // It has come back while the user was deciding.
            self.say(&tr("{} answers again").replace("{}", &name), "");
        } else if !wins::end_task(pid) {
            self.say(tr("Windows did not allow it"), &name);
        }
    }
}
