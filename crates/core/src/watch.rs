//! What the system itself has to say on the island, and what is not worth saying.
use std::collections::{HashMap, HashSet};

/// Apps that begin to listen or to film. One that stops and starts again all the time is told once.
#[derive(Default)]
pub struct Users {
    /// When each was last seen in use, in seconds.
    seen: HashMap<String, i64>,
}
impl Users {
    const QUIET: i64 = 60;
    /// `now` are all that use it at that second. The one to tell of, if any.
    pub fn tell(&mut self, now: &[String], at: i64, was: &[String]) -> Option<String> {
        // Those that were in use until this moment.
        for w in was {
            self.seen.insert(w.clone(), at);
        }
        let new = now.iter().find(|n| self.seen.get(*n).is_none_or(|t| at - t > Self::QUIET)).cloned();
        for n in now {
            self.seen.insert(n.clone(), at);
        }
        self.seen.retain(|_, t| at - *t <= Self::QUIET);
        new
    }
}

/// Windows that do not answer. A short pause is no trouble, and each is told once until it answers again.
#[derive(Default)]
pub struct Stuck {
    looks: HashMap<isize, u32>,
    told: HashSet<isize>,
}
impl Stuck {
    const LOOKS: u32 = 2;
    /// `hung` are all that do not answer at this look. The one to tell of, if any.
    pub fn look(&mut self, hung: &[isize]) -> Option<isize> {
        self.looks.retain(|h, _| hung.contains(h));
        self.told.retain(|h| hung.contains(h));
        for h in hung {
            *self.looks.entry(*h).or_default() += 1;
        }
        let new = hung.iter().copied().find(|h| self.looks[h] >= Self::LOOKS && !self.told.contains(h));
        self.told.extend(new);
        new
    }
}

/// The microphones that are to be silenced when all go off, and those that may speak when they come back.
/// Those the user had silenced one by one stay silent.
#[derive(Default)]
pub struct Hush {
    ours: HashSet<String>,
    known: HashSet<String>,
}
impl Hush {
    pub fn off(&mut self, all: &[(String, bool)]) -> Vec<String> {
        let loud: Vec<String> = all.iter().filter(|m| !m.1).map(|m| m.0.clone()).collect();
        self.ours.extend(loud.iter().cloned());
        loud
    }
    /// `main`: those Windows gives to apps, for when nobody remembers who silenced what.
    pub fn on(&mut self, all: &[(String, bool)], main: &[String]) -> Vec<String> {
        let mine: Vec<String> = all.iter().filter(|m| m.1 && self.ours.contains(&m.0)).map(|m| m.0.clone()).collect();
        self.ours.clear();
        if mine.is_empty() {
            return all.iter().filter(|m| m.1 && main.contains(&m.0)).map(|m| m.0.clone()).collect();
        }
        mine
    }
    /// One that is plugged in while all are off goes off too. One switched on by hand, elsewhere, stays on.
    pub fn plugged(&mut self, all: &[(String, bool)]) -> Vec<String> {
        let off = !self.ours.is_empty();
        let new: Vec<String> = all.iter().filter(|m| off && !m.1 && !self.known.contains(&m.0)).map(|m| m.0.clone()).collect();
        self.known = all.iter().map(|m| m.0.clone()).collect();
        // Those switched on by hand are no longer ours. When none is left, neither is the silence.
        self.ours.retain(|o| all.iter().all(|m| m.0 != *o || m.1));
        self.ours.extend(new.iter().cloned());
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }
    fn m(v: &[(&str, bool)]) -> Vec<(String, bool)> {
        v.iter().map(|(s, b)| (s.to_string(), *b)).collect()
    }

    #[test]
    fn tells_who_begins_to_listen_once() {
        let mut u = Users::default();
        assert_eq!(u.tell(&s(&["zoom"]), 100, &[]), Some("zoom".into()));
        assert_eq!(u.tell(&s(&["zoom", "obs"]), 105, &s(&["zoom"])), Some("obs".into()));
        assert_eq!(u.tell(&s(&["zoom"]), 110, &s(&["zoom", "obs"])), None);
    }
    #[test]
    fn stopping_and_starting_is_not_told_each_time() {
        let mut u = Users::default();
        assert!(u.tell(&s(&["a"]), 0, &[]).is_some());
        // An hour later it stops, and starts again at once.
        assert_eq!(u.tell(&[], 3600, &s(&["a"])), None);
        assert_eq!(u.tell(&s(&["a"]), 3610, &[]), None);
        assert_eq!(u.tell(&[], 3620, &s(&["a"])), None);
        assert!(u.tell(&s(&["a"]), 3700, &[]).is_some());
    }
    #[test]
    fn a_short_pause_is_no_trouble() {
        let mut k = Stuck::default();
        assert_eq!(k.look(&[7]), None);
        assert_eq!(k.look(&[]), None);
        assert_eq!(k.look(&[7]), None);
        assert_eq!(k.look(&[7]), Some(7));
        // Told once, until it answers again.
        assert_eq!(k.look(&[7]), None);
        assert_eq!(k.look(&[7, 8]), None);
        assert_eq!(k.look(&[7, 8]), Some(8));
        k.look(&[]);
        k.look(&[7]);
        assert_eq!(k.look(&[7]), Some(7));
    }
    #[test]
    fn what_was_silent_before_stays_silent() {
        let mut h = Hush::default();
        assert_eq!(h.off(&m(&[("lap", true), ("desk", false)])), s(&["desk"]));
        assert_eq!(h.on(&m(&[("lap", true), ("desk", true)]), &s(&["lap"])), s(&["desk"]));
        // After a new start nobody knows: only what Windows gives to apps.
        assert_eq!(h.on(&m(&[("lap", true), ("desk", true)]), &s(&["lap"])), s(&["lap"]));
    }
    #[test]
    fn a_new_microphone_joins_the_silence() {
        let mut h = Hush::default();
        assert!(h.plugged(&m(&[("lap", false)])).is_empty());
        h.off(&m(&[("lap", false)]));
        assert_eq!(h.plugged(&m(&[("lap", true), ("head", false)])), s(&["head"]));
        assert_eq!(h.on(&m(&[("lap", true), ("head", true)]), &[]).len(), 2);
        assert!(h.plugged(&m(&[("lap", false), ("head", false), ("usb", false)])).is_empty());
    }
    #[test]
    fn switched_on_by_hand_ends_the_silence() {
        let mut h = Hush::default();
        h.plugged(&m(&[("lap", false)]));
        h.off(&m(&[("lap", false)]));
        h.plugged(&m(&[("lap", true)]));
        assert!(h.plugged(&m(&[("lap", false)])).is_empty());
        assert!(h.plugged(&m(&[("lap", false), ("head", false)])).is_empty());
    }
}
