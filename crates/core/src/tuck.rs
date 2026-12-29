//! The pill at the top edge: pushed up out of the way, and how far it reaches for the pointer.
use std::time::{Duration, Instant};

/// For this long the pointer does not bring back what was pushed away.
pub const REST: Duration = Duration::from_secs(5);
/// How far the pill has to be pulled, in the measure of the screen.
const PULL: f32 = 12.0;

/// Has it been pulled up? `dx` and `up` since the button went down, `y` from the edge of the screen.
/// Whoever took it close to the edge cannot go as far.
pub fn pulled(dx: f32, up: f32, y: f32) -> bool {
    up > dx.abs() && (up >= PULL || y <= 1.0 && up >= PULL / 3.0)
}

/// The pill has been pushed away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuck(Instant);
impl Tuck {
    pub fn new(now: Instant) -> Tuck {
        Tuck(now + REST)
    }
    /// When it is worth asking again.
    pub fn until(self) -> Instant {
        self.0
    }
    /// A pointer that still rests at the edge when the time is up has to leave first.
    pub fn holds(self, now: Instant, at_edge: bool) -> bool {
        now < self.0 || at_edge
    }
}

/// How deep, and how far to each side of the middle, the pointer may go before the pill leaves.
/// `call`: half of the place that calls it, which has to be inside. `beside`: something hangs next to it.
pub fn reach(w: f32, bottom: f32, call: f32, beside: bool) -> (f32, f32) {
    (bottom + 14.0, (w / 2.0 + 24.0).max(call + 8.0) + if beside { 190.0 } else { 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pull_is_no_click_and_no_drag_to_the_side() {
        assert!(pulled(0.0, 12.0, 20.0));
        assert!(!pulled(0.0, 11.0, 20.0));
        assert!(!pulled(20.0, 14.0, 20.0));
        assert!(!pulled(0.0, -30.0, 60.0));
        // From close to the edge.
        assert!(pulled(1.0, 5.0, 0.0));
        assert!(!pulled(0.0, 2.0, 0.0));
        assert!(!pulled(0.0, 0.0, 0.0));
    }
    #[test]
    fn it_comes_back_only_for_a_pointer_that_left() {
        let now = Instant::now();
        let t = Tuck::new(now);
        assert!(t.holds(now, false) && t.holds(now + Duration::from_millis(4900), true));
        let late = t.until() + Duration::from_millis(1);
        assert!(t.holds(late, true));
        assert!(!t.holds(late, false));
    }
    #[test]
    fn it_reaches_less_far_than_before_but_never_less_than_what_calls_it() {
        let (deep, wide) = reach(200.0, 52.0, 160.0, false);
        assert!(deep < 70.0 && wide < 230.0 && wide > 160.0);
        assert!(reach(460.0, 52.0, 160.0, false).1 > 230.0);
        assert!(reach(200.0, 52.0, 160.0, true).1 > wide);
    }
}
