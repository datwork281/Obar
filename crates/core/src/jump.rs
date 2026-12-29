//! What apps put in their right-click menu on the taskbar, and the marks they put on their icon there.

/// The name Windows gives the file with the list of an app: a checksum of its id in capitals.
pub fn file_name(id: &str) -> String {
    const POLY: u64 = 0x92C6_4265_D321_39A4;
    let mut crc = u64::MAX;
    for byte in id.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes) {
        crc ^= byte as u64;
        for _ in 0..8 {
            crc = if crc & 1 == 1 { crc >> 1 ^ POLY } else { crc >> 1 };
        }
    }
    format!("{crc:x}.customDestinations-ms")
}

/// How every shortcut starts: the size of its header, and what it is.
const LINK: [u8; 20] = [0x4C, 0, 0, 0, 1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
/// How every group ends.
const END: [u8; 4] = [0xAB, 0xFB, 0xBF, 0xBA];

fn find(b: &[u8], what: &[u8], from: usize) -> Option<usize> {
    b.get(from..)?.windows(what.len()).position(|w| w == what).map(|i| i + from)
}

/// The shortcuts in such a file, and whether each is something to do (“New window”) rather than something to open.
pub fn links(file: &[u8]) -> Vec<(bool, &[u8])> {
    let mut out = vec![];
    // Version, how many groups, and something unknown.
    let mut at = 12;
    while let Some(kind) = file.get(at..at + 4) {
        let Some(end) = find(file, &END, at) else { break };
        let group = &file[..end];
        let mut next = find(group, &LINK, at);
        while let Some(from) = next {
            next = find(group, &LINK, from + LINK.len());
            // Before each shortcut stands once more what it is.
            let to = next.map_or(end, |n| n.saturating_sub(16).max(from));
            out.push((kind == [2, 0, 0, 0], &file[from..to]));
        }
        at = end + END.len();
    }
    out
}

/// What an app has to say on its icon.
#[derive(Clone, Debug, PartialEq)]
pub enum Badge {
    Count(u32),
    Dot,
}
/// `<badge value="3"/>`, as store apps send it.
pub fn badge(xml: &str) -> Option<Badge> {
    let tag = &xml[xml.find("<badge")?..];
    let v = tag[tag.find("value")? + 5..].trim_start().strip_prefix('=')?.trim_start();
    let quote = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let v = v[1..].split(quote).next()?.trim();
    match v.parse::<u32>() {
        Ok(0) => None,
        Ok(n) => Some(Badge::Count(n)),
        Err(_) => (!v.is_empty() && !v.eq_ignore_ascii_case("none")).then_some(Badge::Dot),
    }
}
/// There is little room on an icon.
pub fn short(n: u32) -> String {
    if n > 99 {
        "99+".into()
    } else {
        n.to_string()
    }
}

/// How far something has come, as an app shows it on its icon.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Progress {
    #[default]
    None,
    /// It takes a while, nobody knows how long.
    Busy,
    Run(f32),
    Paused(f32),
    Failed(f32),
}
impl Progress {
    /// What `ITaskbarList3` counts up to.
    const FULL: f32 = 65534.0;
    pub fn part(self) -> f32 {
        match self {
            Progress::None => 0.0,
            Progress::Busy => 1.0,
            Progress::Run(p) | Progress::Paused(p) | Progress::Failed(p) => p,
        }
    }
    /// A new amount. It also starts what was not running, as Windows has it.
    pub fn amount(self, v: usize) -> Progress {
        let p = (v as f32 / Self::FULL).clamp(0.0, 1.0);
        match self {
            Progress::Paused(_) => Progress::Paused(p),
            Progress::Failed(_) => Progress::Failed(p),
            _ => Progress::Run(p),
        }
    }
    pub fn state(self, flags: usize) -> Progress {
        let p = if self == Progress::Busy { 0.0 } else { self.part() };
        match flags {
            1 => Progress::Busy,
            2 => Progress::Run(p),
            4 => Progress::Failed(if p == 0.0 { 1.0 } else { p }),
            8 => Progress::Paused(if p == 0.0 { 1.0 } else { p }),
            _ => Progress::None,
        }
    }
    /// Too little has changed to paint it again.
    pub fn same(self, o: Progress) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&o) && (self.part() - o.part()).abs() < 0.01 && (o.part() < 1.0 || self.part() == 1.0)
    }
}

/// The one of several that is worth showing by itself: whatever will be done first.
/// What nobody knows the end of, has failed or is full does not count, as some apps never take that back.
pub fn leading<K: Copy + Ord>(all: impl Iterator<Item = (K, Progress)>) -> Option<(K, Progress)> {
    let going = all.filter(|(_, p)| matches!(p, Progress::Run(v) | Progress::Paused(v) if *v < 1.0));
    // One that runs is of more interest than one that waits. The key only settles a tie, so that nothing flickers.
    going.max_by(|a, b| {
        let rank = |p: &Progress| (matches!(p, Progress::Run(_)), p.part());
        rank(&a.1).partial_cmp(&rank(&b.1)).unwrap_or(std::cmp::Ordering::Equal).then(b.0.cmp(&a.0))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_called_what_windows_calls_it() {
        // Known from the lists that investigators of such files keep.
        assert_eq!(file_name("Chrome"), "5d696d521de238c3.customDestinations-ms");
        assert_eq!(file_name("Microsoft.Windows.Explorer"), "f01b4d95cf55d32a.customDestinations-ms");
    }
    #[test]
    fn what_is_done_first_leads() {
        use Progress::*;
        let lead = |v: &[Progress]| leading(v.iter().copied().enumerate()).map(|x| x.0);
        assert_eq!(lead(&[Run(0.2), Run(0.6), Paused(0.9)]), Some(1));
        assert_eq!(lead(&[Paused(0.3), Busy, None]), Some(0));
        assert_eq!(lead(&[Run(0.5), Run(0.5)]), Some(0));
        assert_eq!(lead(&[Run(1.0), Failed(0.4), Busy, None]), Option::None);
        assert_eq!(lead(&[]), Option::None);
    }
    #[test]
    fn shortcuts_are_found_by_group() {
        let link = |n: u8| [&LINK[4..], &LINK[..], &[n; 5]].concat();
        let mut f = vec![2, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0];
        // A group with a name, then the things to do.
        f.extend([0, 0, 0, 0, 1, 0, b'a', 0, 2, 0, 0, 0]);
        f.extend([link(7), link(8)].concat());
        f.extend(END);
        f.extend([2, 0, 0, 0, 1, 0, 0, 0]);
        f.extend(link(9));
        f.extend(END);
        let v = links(&f);
        assert_eq!(v.iter().map(|l| (l.0, l.1.len(), l.1[24])).collect::<Vec<_>>(), [(false, 25, 7), (false, 25, 8), (true, 25, 9)]);
        // Cut short, empty, or something else altogether.
        assert!(links(&f[..40]).is_empty() && links(&[]).is_empty() && links(&[7; 90]).is_empty());
    }
    #[test]
    fn badges_are_numbers_or_a_dot() {
        assert_eq!(badge(r#"<?xml version="1.0"?><badge version="1" value="12"/>"#), Some(Badge::Count(12)));
        assert_eq!(badge("<badge value = 'newMessage' />"), Some(Badge::Dot));
        for none in [r#"<badge value="0"/>"#, r#"<badge value="none"/>"#, "<badge/>", "", "<badge value=", "<badge value=\"\"/>"] {
            assert_eq!(badge(none), None, "{none}");
        }
        assert_eq!((short(99), short(100)), ("99".into(), "99+".into()));
    }
    #[test]
    fn progress_follows_the_app() {
        let p = Progress::None.amount(32767);
        assert_eq!(p, Progress::Run(0.5));
        assert_eq!(p.state(8), Progress::Paused(0.5));
        assert_eq!(p.state(8).amount(65534), Progress::Paused(1.0));
        assert_eq!(p.state(1).amount(0), Progress::Run(0.0));
        assert_eq!(p.state(0), Progress::None);
        assert!(p.same(Progress::Run(0.505)) && !p.same(Progress::Run(0.52)) && !p.same(Progress::Paused(0.5)));
        assert!(!Progress::Run(0.995).same(Progress::Run(1.0)), "the end is always shown");
    }
}
