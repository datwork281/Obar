//! When to say something, and when it has been said already.
use std::time::{Duration, Instant};

/// How an appointment stands to the present.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Soon {
    /// It begins now, or began a moment ago.
    Now,
    /// In so many minutes, the one that has begun counted as a whole one.
    In(i64),
}
/// Is it time to speak of what starts then? Both in seconds.
pub fn soon(start: i64, now: i64) -> Option<Soon> {
    match start - now {
        -120..=0 => Some(Soon::Now),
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

#[cfg(test)]
mod tests {
    use super::*;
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
            (at + 121, None),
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
