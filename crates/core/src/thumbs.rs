//! The buttons an app puts under the picture of its window. Windows documents what an app hands over (`THUMBBUTTON`),
//! but not how it gets to the taskbar. So this looks for a list of them and takes nothing that is not surely one.

#[derive(Clone, Debug, PartialEq)]
pub struct Thumb {
    /// Which of the others are given: 1 a picture from a list, 2 an icon, 4 the words, 8 the flags.
    pub mask: u32,
    pub id: u32,
    pub icon: u64,
    /// Which picture of the list the app has given for its window.
    pub bitmap: Option<u32>,
    pub tip: String,
    pub flags: u32,
}

struct Shape {
    icon: usize,
    wide: bool,
    tip: usize,
    flags: usize,
    size: usize,
}
const TIP: usize = 260;
/// As 64-bit programs have it, and as 32-bit ones do.
const SHAPES: [Shape; 2] = [Shape { icon: 16, wide: true, tip: 24, flags: 544, size: 552 }, Shape { icon: 12, wide: false, tip: 16, flags: 536, size: 540 }];
/// Windows has room for no more.
const MOST: usize = 7;

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
/// `sure`: something else already says that this is a button.
fn one(b: &[u8], s: &Shape, sure: bool) -> Option<Thumb> {
    let b = b.get(..s.size)?;
    let mask = u32_at(b, 0)?;
    let id = u32_at(b, 4)?;
    let flags = if mask & 8 != 0 { u32_at(b, s.flags)? } else { 0 };
    // An app hears of a click by 16 bits.
    if mask == 0 || mask > 15 || id > 0xffff || flags > 0x3f {
        return None;
    }
    let tip = if mask & 4 != 0 {
        let units: Vec<u16> = b[s.tip..s.tip + TIP * 2].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        let end = units.iter().position(|u| *u == 0)?;
        let t = String::from_utf16(&units[..end]).ok()?;
        if t.chars().any(|c| c.is_control() && !c.is_whitespace()) {
            return None;
        }
        t.trim().to_string()
    } else {
        String::new()
    };
    let icon = u32_at(b, s.icon)? as u64 | if s.wide { (u32_at(b, s.icon + 4)? as u64) << 32 } else { 0 };
    if mask & 2 != 0 && icon == 0 && !sure {
        return None;
    }
    let icon = if mask & 2 != 0 { icon } else { 0 };
    let bitmap = if mask & 1 != 0 && icon == 0 { Some(u32_at(b, 8)?) } else { None };
    Some(Thumb { mask, id, icon, bitmap, tip, flags })
}

/// As Windows 11 sends them: how many there are, and then each as 32-bit programs have it. What an app leaves out of a
/// button is not empty, but whatever was in its memory.
fn counted(b: &[u8]) -> Option<Vec<Thumb>> {
    let (n, s) = (u32_at(b, 0)? as usize, &SHAPES[1]);
    if !(1..=MOST).contains(&n) {
        return None;
    }
    let all: Vec<Thumb> = (0..n).map(|i| one(b.get(4 + i * s.size..)?, s, true)).collect::<Option<_>>()?;
    let twice = all.iter().enumerate().any(|(i, t)| all[..i].iter().any(|o| o.id == t.id));
    (!twice).then_some(all)
}
/// The pictures of a window's buttons, as `ImageList_Write` puts them: first how many bytes there are.
pub fn pictures(b: &[u8]) -> Option<&[u8]> {
    let list = b.get(4..4 + u32_at(b, 0)? as usize)?;
    list.starts_with(b"IL").then_some(list)
}

/// `None` when there is nothing in it that is a list of buttons.
pub fn read(b: &[u8]) -> Option<Vec<Thumb>> {
    if let Some(all) = counted(b) {
        return Some(all);
    }
    let mut best: Option<Vec<Thumb>> = None;
    for s in &SHAPES {
        // Something may stand before the first: how many there are, or whose they are.
        for from in [0, 4, 8, 12, 16, 24] {
            let mut all: Vec<Thumb> = vec![];
            while all.len() < MOST {
                let Some(t) = b.get(from + all.len() * s.size..).and_then(|b| one(b, s, false)).filter(|t| !all.iter().any(|a| a.id == t.id)) else { break };
                all.push(t);
            }
            // One that says how many there are is right about it.
            if let Some(n) = (0..from).step_by(4).filter_map(|i| u32_at(b, i)).find(|n| *n as usize == all.len()) {
                all.truncate(n as usize);
            }
            // Words or an icon, or it could be anything.
            if all.iter().any(|t| t.icon != 0 || !t.tip.is_empty()) && best.as_ref().is_none_or(|b| b.len() < all.len()) {
                best = Some(all);
            }
        }
    }
    best
}

/// What is new about buttons that are already there. Windows does not take more of them later.
pub fn update(old: &mut [Thumb], new: &[Thumb]) {
    for n in new {
        if let Some(o) = old.iter_mut().find(|o| o.id == n.id) {
            if n.icon != 0 {
                (o.icon, o.bitmap) = (n.icon, None);
            } else if n.bitmap.is_some() {
                (o.icon, o.bitmap) = (0, n.bitmap);
            }
            if n.mask & 4 != 0 {
                o.tip.clone_from(&n.tip);
            }
            if n.mask & 8 != 0 {
                o.flags = n.flags;
            }
            o.mask |= n.mask;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(s: &Shape, id: u32, icon: u32, tip: &str, flags: u32) -> Vec<u8> {
        let mut b = vec![0; s.size];
        let mask = 2 | 8 | if tip.is_empty() { 0 } else { 4 };
        b[..4].copy_from_slice(&(mask as u32).to_le_bytes());
        b[4..8].copy_from_slice(&id.to_le_bytes());
        b[s.icon..s.icon + 4].copy_from_slice(&icon.to_le_bytes());
        for (i, u) in tip.encode_utf16().enumerate() {
            b[s.tip + i * 2..s.tip + i * 2 + 2].copy_from_slice(&u.to_le_bytes());
        }
        b[s.flags..s.flags + 4].copy_from_slice(&flags.to_le_bytes());
        b
    }
    #[test]
    fn buttons_are_found_wherever_they_start() {
        for s in &SHAPES {
            for head in [vec![], vec![2, 0, 0, 0], vec![2, 0, 0, 0, 0, 0, 0, 0]] {
                let b = [head, bytes(s, 40001, 77, "Tắt micrô", 0), bytes(s, 40002, 78, "Tắt tiếng", 1), vec![0; 600]].concat();
                let v = read(&b).unwrap();
                assert_eq!(v.iter().map(|t| (t.id, t.icon, t.tip.as_str(), t.flags)).collect::<Vec<_>>(), [(40001, 77, "Tắt micrô", 0), (40002, 78, "Tắt tiếng", 1)]);
            }
        }
    }
    #[test]
    fn buttons_with_nothing_but_a_number_for_their_picture() {
        // One that Windows really sent: three buttons, the first hidden, with rubbish where the words would be.
        let mut b = vec![3u8, 0, 0, 0];
        for (id, picture, flags) in [(0u8, 0u8, 8u8), (1, 2, 0), (2, 3, 1)] {
            let mut one = vec![0xd8; 540];
            one[..12].copy_from_slice(&[9, 0, 0, 0, id, 0, 0, 0, picture, 0, 0, 0]);
            one[536..].copy_from_slice(&[flags, 0, 0, 0]);
            b.extend(one);
        }
        let v = read(&b).unwrap();
        assert_eq!(v.iter().map(|t| (t.id, t.icon, t.bitmap, t.tip.as_str(), t.flags)).collect::<Vec<_>>(), [(0, 0, Some(0), "", 8), (1, 0, Some(2), "", 0), (2, 0, Some(3), "", 1)]);
        assert_eq!(counted(&b[..1500]), None);
        // Another picture from the list, and then one of its own.
        let mut v = v[1..2].to_vec();
        let old = v[0].clone();
        update(&mut v, &[Thumb { mask: 1, bitmap: Some(1), ..old.clone() }]);
        assert_eq!((v[0].bitmap, v[0].icon), (Some(1), 0));
        update(&mut v, &[Thumb { mask: 2, bitmap: None, icon: 7, ..old }]);
        assert_eq!((v[0].bitmap, v[0].icon), (None, 7));
    }
    #[test]
    fn a_list_of_pictures_says_how_long_it_is() {
        assert_eq!(pictures(b"\x03\0\0\0IL!rest"), Some(&b"IL!"[..]));
        for b in [&b""[..], b"\x03\0\0\0BM!", b"\xff\xff\xff\xffIL", b"\x09\0\0\0IL"] {
            assert_eq!(pictures(b), None);
        }
    }
    #[test]
    fn anything_else_is_no_button() {
        for b in [vec![], vec![0; 2000], vec![0xff; 2000], (0..2000).map(|i| (i * 7 % 251) as u8).collect::<Vec<_>>(), vec![1; 100]] {
            assert_eq!(read(&b), None);
        }
    }
    #[test]
    fn an_update_changes_only_what_it_says() {
        let t = |mask, icon, tip: &str, flags| Thumb { mask, id: 5, icon, bitmap: None, tip: tip.into(), flags };
        let mut v = vec![t(14, 7, "Tắt micrô", 0)];
        update(&mut v, &[t(2, 9, "", 0)]);
        assert_eq!(v, [t(14, 9, "Tắt micrô", 0)]);
        update(&mut v, &[t(12, 0, "Bật micrô", 1), Thumb { id: 6, ..t(14, 1, "x", 0) }]);
        assert_eq!(v, [t(14, 9, "Bật micrô", 1)]);
    }
}
