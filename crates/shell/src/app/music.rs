//! What plays: the song, its words, and what moves with it.
use super::*;

impl App {
    /// Another song, or the same in another state.
    pub(super) fn track(&mut self, t: Option<media::Track>) {
        let st = &mut self.st;
        let new = t.as_ref().and_then(|t| t.cover.clone());
        match new {
            Some(p) => {
                if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                    st.aura = Some(crate::views::stage::light(&p));
                }
            }
            None => (st.cover, st.aura) = (None, None),
        }
        st.track = t;
        // A song that starts comes out for a moment, then the pill goes back.
        if let Some(t) = st.track.as_ref().filter(|t| t.playing && !t.title.is_empty() && t.title != st.announced) {
            st.announced = t.title.clone();
            st.song_until = Some(Instant::now() + Duration::from_secs(5));
            self.dirty |= topic::VIEW;
        }
        self.dirty |= topic::MEDIA;
        self.lyrics_for_track();
    }
    /// The words that were asked for.
    pub(super) fn lyrics(&mut self, song: String, duration: f64, lines: Option<Vec<smooth_core::lyrics::Line>>) {
        let st = &mut self.st;
        // An answer about a song that is over is of no use.
        if st.lyrics.as_ref().is_some_and(|l| l.0 == song) && st.lyrics_length == duration {
            st.lyrics_asked = false;
            // No answer at all, as with no network: ask again at the next chance.
            st.lyrics = lines.map(|l| (song, l));
            self.dirty |= topic::MEDIA | topic::LYRICS | topic::STAGE;
            self.later(Tick::Lyrics, 0);
        }
    }
    /// How loud the music is right now.
    pub(super) fn levels(&mut self, v: [f32; os::audio::BANDS]) {
        let st = &mut self.st;
        let playing = st.track.as_ref().is_some_and(|t| t.playing);
        let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
        st.levels = v;
        let flat = v == [0.0; os::audio::BANDS];
        for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
            s.levels(&v, Duration::from_millis(60));
        }
    }
    /// Ask for the words of a new song.
    pub(super) fn lyrics_for_track(&mut self) {
        if !self.st.cfg.may(Net::Lyrics) {
            return;
        }
        let (Some(t), Some(wanted)) = (&self.st.track, self.st.wanted()) else {
            // It may have been wanted until now.
            if self.st.lyrics.take().is_some() {
                self.dirty |= topic::MEDIA | topic::LYRICS | topic::STAGE;
            }
            return;
        };
        let song = crate::state::song(t);
        let found = self.st.lyrics.as_ref().is_some_and(|l| !l.1.is_empty());
        if self.st.lyrics.as_ref().is_some_and(|l| l.0 == song) && (found || (t.duration - self.st.lyrics_length).abs() < 1.5) {
            if !self.waiting(Tick::Lyrics) {
                self.after(Tick::Lyrics, 0);
            }
            return;
        }
        let (searches, duration) = (smooth_core::lyrics::asks(&wanted), t.duration);
        self.st.lyrics = Some((song.clone(), vec![]));
        (self.st.lyrics_asked, self.st.lyrics_length) = (true, duration);
        let link = self.link.clone();
        util::thread("lyrics", move || {
            let (mut lines, mut answered) = (vec![], false);
            for (url, within) in searches {
                if let Ok(json) = smooth_platform::web::get(&url) {
                    answered = true;
                    lines = smooth_core::lyrics::pick(&json, duration, within);
                    if !lines.is_empty() {
                        break;
                    }
                }
            }
            link.send(Msg::Lyrics(song, duration, answered.then_some(lines)));
        });
    }
    /// Listen to the player for as long as something moves with its music.
    pub(super) fn dance(&mut self) {
        let dance = self.visible && !self.game && self.st.track.as_ref().is_some_and(|t| t.playing) && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
            }
        }
    }
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
}
