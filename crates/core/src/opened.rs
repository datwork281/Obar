//! Which files were opened from the search and which apps were started, so that those used often come first. Stays on
//! this computer.
use crate::names::Query;
use serde::{Deserialize, Serialize};

const MOST: usize = 300;
const HALF: f64 = 30.0 * 86_400.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct One {
    path: String,
    folder: bool,
    /// How often, with every month that passes counting half.
    times: f64,
    at: i64,
}
impl One {
    fn weight(&self, now: i64) -> f64 {
        self.times * 0.5f64.powf((now - self.at).max(0) as f64 / HALF)
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Opened(Vec<One>);

impl Opened {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn open(&mut self, path: &str, folder: bool, now: i64) {
        match self.0.iter_mut().find(|o| o.path.eq_ignore_ascii_case(path)) {
            Some(o) => (o.times, o.at, o.folder) = (o.weight(now) + 1.0, now, folder),
            None => self.0.push(One { path: path.into(), folder, times: 1.0, at: now }),
        }
        if self.0.len() > MOST {
            self.0.sort_by(|a, b| b.weight(now).total_cmp(&a.weight(now)));
            self.0.truncate(MOST);
        }
    }
    /// How much sooner an app is found because it is used often, for `search::score`: enough to pass one that fits a step
    /// better, after a dozen times.
    pub fn favour(&self, id: &str, now: i64) -> i32 {
        let used = self.0.iter().find(|o| o.path.eq_ignore_ascii_case(id)).map_or(0.0, |o| o.weight(now));
        (240.0 * (1.0 - 0.5f64.powf(used / 4.0))) as i32
    }
    /// Those that fit, the ones used most first: path, and whether it is a folder.
    pub fn find(&self, q: &str, now: i64, max: usize) -> Vec<(String, bool)> {
        let Some(q) = Query::new(q) else { return vec![] };
        let mut v: Vec<&One> = self.0.iter().filter(|o| q.fits(&o.path)).collect();
        v.sort_by(|a, b| b.weight(now).total_cmp(&a.weight(now)));
        v.into_iter().take(max).map(|o| (o.path.clone(), o.folder)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DAY: i64 = 86_400;
    #[test]
    fn often_and_lately() {
        let mut o = Opened::default();
        for _ in 0..3 {
            o.open(r"D:\old plan.txt", false, 0);
        }
        o.open(r"D:\plan.txt", false, 0);
        assert_eq!(o.find("plan", 0, 9)[0].0, r"D:\old plan.txt");
        // Half a year later the one that is used now counts more.
        o.open(r"d:\PLAN.txt", false, 180 * DAY);
        assert_eq!(o.find("plan", 180 * DAY, 9)[0].0, r"D:\plan.txt");
        assert_eq!(o.find("plan", 180 * DAY, 9).len(), 2);
        assert!(o.find("else", 0, 9).is_empty() && o.find("", 0, 9).is_empty());
    }
    #[test]
    fn apps_that_are_used_come_first() {
        let mut o = Opened::default();
        assert_eq!(o.favour("code", 0), 0);
        o.open("code", false, 0);
        let once = o.favour("CODE", 0);
        for _ in 0..15 {
            o.open("code", false, 0);
        }
        let often = o.favour("code", 0);
        assert!(once > 0 && once < 60 && often > 200 && often < 240, "{once} {often}");
        assert!(o.favour("code", 365 * DAY) < 5, "what is no longer used is forgotten");
    }
    #[test]
    fn does_not_grow_for_ever() {
        let mut o = Opened::default();
        o.open(r"D:\kept.txt", false, 0);
        o.open(r"D:\kept.txt", false, 0);
        for i in 0..1000 {
            o.open(&format!(r"D:\{i}.txt"), false, 0);
        }
        assert_eq!(o.0.len(), MOST);
        assert_eq!(o.find("kept", 0, 9).len(), 1);
    }
}
