//! Notifications that a program has drawn itself only come as a picture of its small window. Of Telegram's it is known
//! what is where in it, so the face and the words can be taken out of their frame and put on glass, in our colours.

/// Rows from the top, blue, green, red, alpha, already multiplied by alpha.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub bgra: Vec<u8>,
}

// Telegram Desktop, `window.style`, at 100 %.
const WIDTH: f32 = 320.0;
const HEIGHT: f32 = 80.0;
const FACE: (f32, f32) = (9.0, 62.0);
const WORDS: f32 = 83.0;
/// The button to close, and the border.
const RIGHT: f32 = 31.0;
const TOP: f32 = 5.0;

/// How large the face is in what `telegram` returns, compared with its height.
pub const FACE_SHARE: f32 = FACE.1 / (FACE.1 + 2.0 * (FACE.0 - TOP));

/// Whether a window of this size can be one of its notifications, with nothing opened in it.
pub fn is_telegram(w: usize, h: usize) -> bool {
    let k = w as f32 / WIDTH;
    k >= 0.9 && (h as f32 - HEIGHT * k).abs() <= 3.0 * k
}

/// The face and the words on nothing, the words in `ink` (blue, green, red). `None` if it does not look as expected.
pub fn telegram(bgra: &[u8], w: usize, h: usize, ink: [u8; 3]) -> Option<Picture> {
    if !is_telegram(w, h) || bgra.len() != w * h * 4 {
        return None;
    }
    let k = w as f32 / WIDTH;
    let px = |v: f32| (v * k).round() as usize;
    let at = |x: usize, y: usize| -> [i32; 3] {
        let i = (y * w + x) * 4;
        [bgra[i] as i32, bgra[i + 1] as i32, bgra[i + 2] as i32]
    };
    let (left, right, top, bottom) = (px(FACE.0), w - px(RIGHT), px(TOP), h.min(px(HEIGHT)) - px(TOP));
    let words = px(WORDS) - px(4.0);
    // The ground is what there is most of behind the words.
    let mut counts = std::collections::HashMap::new();
    for y in top..bottom {
        for x in words..right {
            *counts.entry(at(x, y)).or_insert(0usize) += 1;
        }
    }
    let (ground, n) = counts.into_iter().max_by_key(|c| c.1)?;
    if n * 3 < (bottom - top) * (right - words) {
        return None;
    }
    let far = |p: [i32; 3]| (0..3).map(|c| (p[c] - ground[c]).abs()).max().unwrap();
    // How strong the strongest letters are: they become ink in full.
    let mut all: Vec<i32> = (top..bottom).flat_map(|y| (words..right).map(move |x| (x, y))).map(|(x, y)| far(at(x, y))).filter(|d| *d > 24).collect();
    if all.len() < 12 {
        return None;
    }
    all.sort_unstable();
    let full = all[all.len() * 9 / 10].max(60) as f32;
    // Colours of little things such as emoji stay. The coloured fringes of letters cancel out next to each other.
    let colourful = |x: usize, y: usize| {
        let (mut a, mut b, mut n) = (0, 0, 0);
        for yy in y.saturating_sub(1).max(top)..(y + 2).min(bottom) {
            for xx in x.saturating_sub(3).max(words)..(x + 4).min(right) {
                let p = at(xx, yy);
                (a, b, n) = (a + (p[2] - ground[2]) - (p[1] - ground[1]), b + (p[0] - ground[0]) - (p[1] - ground[1]), n + 1);
            }
        }
        (a.abs().max(b.abs())) > 26 * n
    };
    let (ow, oh) = (right - left, bottom - top);
    let mut out = vec![0u8; ow * oh * 4];
    let mut last = 0;
    let size = px(FACE.1) as f32;
    let (cx, cy) = ((px(FACE.0) - left) as f32 + size / 2.0, (px(FACE.0) - top) as f32 + size / 2.0);
    for y in 0..oh {
        for x in 0..ow {
            let p = at(x + left, y + top);
            let (col, a) = if x + left < words {
                // Round, with a soft edge.
                let r = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
                (p, (size / 2.0 - r + 0.5).clamp(0.0, 1.0))
            } else {
                let d = far(p) as f32;
                if d < 6.0 {
                    continue;
                }
                last = last.max(x);
                if colourful(x + left, y + top) {
                    let a = (d / 90.0).min(1.0);
                    let c = |i: usize| (ground[i] as f32 + (p[i] - ground[i]) as f32 / a).clamp(0.0, 255.0) as i32;
                    ([c(0), c(1), c(2)], a)
                } else {
                    (ink.map(i32::from), (d / full).min(1.0).powf(0.75))
                }
            };
            let i = (y * ow + x) * 4;
            for c in 0..3 {
                out[i + c] = (col[c] as f32 * a).round() as u8;
            }
            out[i + 3] = (a * 255.0).round() as u8;
        }
    }
    // Nothing is kept for words that are not there.
    let nw = (last + px(4.0)).clamp(px(150.0).min(ow), ow);
    let cut = (0..oh).flat_map(|y| out[y * ow * 4..(y * ow + nw) * 4].iter().copied()).collect();
    Some(Picture { w: nw, h: oh, bgra: cut })
}

/// Is there anything in it yet? Some windows are shown before they are painted.
pub fn painted(bgra: &[u8]) -> bool {
    let mut counts = std::collections::HashMap::new();
    let mut n = 0usize;
    for p in bgra.as_chunks::<4>().0.iter().step_by(7) {
        *counts.entry([p[0], p[1], p[2]]).or_insert(0usize) += 1;
        n += 1;
    }
    let most = counts.values().max().copied().unwrap_or(0);
    n > 0 && most * 100 < n * 97
}

#[cfg(test)]
mod tests {
    use super::*;
    /// White ground, a red face, a black title, grey words, a yellow smile, and a cross to close.
    fn window(k: usize) -> (Vec<u8>, usize, usize) {
        let (w, h) = (320 * k, 80 * k);
        let mut v = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let (x, y) = (x / k, y / k);
                let c: [u8; 3] = match (x, y) {
                    _ if x == 0 || y == 0 || x == 319 || y == 79 => [200, 200, 200],
                    (9..=70, 9..=70) if (x as i32 - 40).pow(2) + (y as i32 - 40).pow(2) < 900 => [40, 40, 220],
                    (296..=306, 10..=20) if x - 296 == y - 10 => [120, 120, 120],
                    (90..=150, 12..=20) if x % 3 == 0 => [0, 0, 0],
                    (90..=190, 34..=42) if x % 3 == 0 => [140, 140, 140],
                    (200..=214, 30..=44) => [30, 200, 250],
                    _ => [255, 255, 255],
                };
                v.extend([c[0], c[1], c[2], 255]);
            }
        }
        (v, w, h)
    }
    #[test]
    fn face_and_words_without_the_frame() {
        for k in [1, 2] {
            let (v, w, h) = window(k);
            let p = telegram(&v, w, h, [250, 250, 250]).unwrap();
            let at = |x: usize, y: usize| {
                let i = ((y - 5) * k * p.w + (x - 9) * k) * 4;
                [p.bgra[i], p.bgra[i + 1], p.bgra[i + 2], p.bgra[i + 3]]
            };
            assert_eq!(p.h, 70 * k);
            assert_eq!(at(40, 40), [40, 40, 220, 255]);
            // Outside of the round face and between the letters there is nothing.
            assert_eq!(at(10, 10)[3], 0);
            assert_eq!(at(100, 60)[3], 0);
            assert_eq!(at(120, 15), [250, 250, 250, 255]);
            assert!(at(120, 38)[3] > 90 && at(120, 38)[3] < 200);
            let smile = at(207, 37);
            assert!(smile[1] > 150 && smile[0] < 90 && smile[3] == 255, "{smile:?}");
            // Cut after the smile: the cross is far to the right of it.
            assert!(p.w < 230 * k, "{}", p.w);
        }
    }
    #[test]
    fn other_windows_are_left_alone() {
        let (v, w, h) = window(1);
        assert!(telegram(&v[..w * 36 * 4], w, 36, [0; 3]).is_none());
        assert!(telegram(&v, w, h + 1, [0; 3]).is_none());
        assert!(telegram(&vec![9; w * h * 4], w, h, [0; 3]).is_none());
        assert!(painted(&v) && !painted(&vec![9; w * h * 4]));
        assert!(is_telegram(400, 100) && !is_telegram(320, 120) && !is_telegram(200, 50));
    }
}
