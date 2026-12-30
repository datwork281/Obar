//! When to say something, and when it has been said already.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How an appointment stands to the present.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Soon {
    /// It begins now, or began a moment ago.
    Now,
    /// In so many minutes, the one that has begun counted as a whole one.
    In(i64),
    /// So many minutes ago, while nobody could say it.
    Ago(i64),
}
/// Is it time to speak of what starts then? Both in seconds.
pub fn soon(start: i64, now: i64) -> Option<Soon> {
    match start - now {
        -120..=0 => Some(Soon::Now),
        late @ -3600..=-121 => Some(Soon::Ago(-late / 60)),
        left @ 1..=600 => Some(Soon::In((left + 59) / 60)),
        _ => None,
    }
}

/// The last thing that was said. The same comes twice now and then: from a program and from the phone, or as a balloon that
/// Windows turns into a notification.
#[derive(Debug, Default)]
pub struct Said(Option<(String, Instant)>);
impl Said {
    /// Was this just said? From now on it is what was said last.
    pub fn again(&mut self, text: String, now: Instant) -> bool {
        let again = self.0.as_ref().is_some_and(|(t, at)| *t == text && now.saturating_duration_since(*at) < Duration::from_secs(4));
        self.0 = Some((text, now));
        again
    }
}

/// What one sender said, shown as one: the last of it, and the numbers of all.
#[derive(Clone, Debug, PartialEq)]
pub struct Bundle<T> {
    pub who: String,
    pub last: T,
    pub ids: Vec<u32>,
}
/// Senders that wait until the pill is free, each once.
#[derive(Debug)]
pub struct Line<T>(VecDeque<Bundle<T>>);
impl<T> Default for Line<T> {
    fn default() -> Self {
        Self(VecDeque::new())
    }
}
impl<T> Line<T> {
    /// More than that would keep the pill busy for too long.
    const MOST: usize = 4;
    /// Whether there was room. One who already waits keeps the place.
    pub fn push(&mut self, who: String, id: u32, last: T) -> bool {
        if let Some(b) = self.0.iter_mut().find(|b| b.who == who) {
            b.last = last;
            b.ids.push(id);
            return true;
        }
        let room = self.0.len() < Self::MOST;
        if room {
            self.0.push_back(Bundle { who, last, ids: vec![id] });
        }
        room
    }
    /// This one is next, whoever waits.
    pub fn first(&mut self, b: Bundle<T>) {
        self.0.push_front(b);
    }
    pub fn pop(&mut self) -> Option<Bundle<T>> {
        self.0.pop_front()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    /// Those that were read elsewhere need not be shown. The last one speaks for the others, so without it they go too.
    pub fn keep(&mut self, there: impl Fn(u32) -> bool) {
        self.0.retain_mut(|b| {
            let last = b.ids.last().is_some_and(|i| there(*i));
            b.ids.retain(|i| there(*i));
            last
        });
    }
}

/// A row in the list of notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// The one at this place.
    One(usize),
    /// Opens or closes the rest of the sender whose newest is there, so many of them.
    Rest { first: usize, n: usize, open: bool },
}
/// Those of one sender stand together, where the newest is. `who` are the senders, newest first; `open` is the one whose
/// notifications are all shown.
pub fn rows(who: &[String], open: Option<&str>) -> Vec<Row> {
    let mut at = std::collections::HashMap::<&str, usize>::new();
    let mut groups: Vec<Vec<usize>> = vec![];
    for (i, w) in who.iter().enumerate() {
        let g = *at.entry(w).or_insert(groups.len());
        if g == groups.len() {
            groups.push(vec![]);
        }
        groups[g].push(i);
    }
    let mut out = vec![];
    for g in groups {
        let open = open == Some(who[g[0]].as_str());
        let shown = if open || g.len() == 1 { g.len() } else { 1 };
        out.extend(g[..shown].iter().map(|i| Row::One(*i)));
        if g.len() > 1 {
            out.push(Row::Rest { first: g[0], n: g.len() - 1, open });
        }
    }
    out
}
/// How many came from each app, most first; among equals the one that came first.
pub fn tally(apps: &[String]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    for a in apps {
        match out.iter_mut().find(|o| o.0 == *a) {
            Some(o) => o.1 += 1,
            None => out.push((a.clone(), 1)),
        }
    }
    out.sort_by_key(|o| std::cmp::Reverse(o.1));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }
    #[test]
    fn everybody_gets_a_turn_and_one_sender_only_one() {
        let mut l = Line::default();
        assert!(l.push("lan".into(), 1, "a") && l.push("minh".into(), 2, "b") && l.push("lan".into(), 3, "c"));
        assert_eq!(l.pop(), Some(Bundle { who: "lan".into(), last: "c", ids: vec![1, 3] }));
        assert_eq!(l.pop().unwrap().ids, [2]);
        assert_eq!(l.pop(), None);
    }
    #[test]
    fn a_long_line_takes_no_new_senders() {
        let mut l = Line::default();
        for (i, w) in ["a", "b", "c", "d"].into_iter().enumerate() {
            assert!(l.push(w.into(), i as u32, ()));
        }
        assert!(!l.push("e".into(), 9, ()));
        assert!(l.push("d".into(), 10, ()));
        l.first(Bundle { who: "x".into(), last: (), ids: vec![11] });
        assert_eq!(l.pop().unwrap().who, "x");
    }
    #[test]
    fn what_was_read_elsewhere_is_not_shown() {
        let mut l = Line::default();
        for (w, i) in [("a", 1), ("a", 2), ("b", 3), ("c", 4), ("c", 5)] {
            l.push(w.into(), i, ());
        }
        l.keep(|i| i != 1 && i != 3 && i != 5);
        assert_eq!(l.pop().unwrap().ids, [2]);
        assert!(l.is_empty());
    }
    #[test]
    fn one_sender_stands_together() {
        let who = s(&["lan", "minh", "lan", "lan"]);
        let closed = [Row::One(0), Row::Rest { first: 0, n: 2, open: false }, Row::One(1)];
        assert_eq!(rows(&who, None), closed);
        assert_eq!(rows(&who, Some("nobody")), closed);
        assert_eq!(rows(&who, Some("lan")), [Row::One(0), Row::One(2), Row::One(3), Row::Rest { first: 0, n: 2, open: true }, Row::One(1)]);
        assert!(rows(&[], None).is_empty());
    }
    #[test]
    fn counts_what_was_missed() {
        assert_eq!(tally(&s(&["Zalo", "Discord", "Discord", "Mail"])), [("Discord".into(), 2), ("Zalo".into(), 1), ("Mail".into(), 1)]);
    }
    #[test]
    fn appointments_are_told_in_time() {
        let at = 10_000;
        for (now, want) in [
            (at - 601, None),
            (at - 600, Some(Soon::In(10))),
            (at - 61, Some(Soon::In(2))),
            (at - 60, Some(Soon::In(1))),
            (at - 1, Some(Soon::In(1))),
            (at, Some(Soon::Now)),
            (at + 120, Some(Soon::Now)),
            (at + 121, Some(Soon::Ago(2))),
            (at + 3600, Some(Soon::Ago(60))),
            (at + 3601, None),
        ] {
            assert_eq!(soon(at, now), want, "{}", at - now);
        }
    }
    #[test]
    fn nothing_is_said_twice() {
        let (mut s, t) = (Said::default(), Instant::now());
        let after = |ms| t + Duration::from_millis(ms);
        assert!(!s.again("a".into(), t));
        assert!(s.again("a".into(), after(3000)));
        // Every time counts anew, so a program that repeats itself all the time is heard once.
        assert!(s.again("a".into(), after(6000)));
        assert!(!s.again("a".into(), after(10_000)));
        assert!(!s.again("b".into(), after(10_001)));
        assert!(!s.again("a".into(), after(10_002)));
    }
}
