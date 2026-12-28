//! The light an album cover throws: its colours, blurred until no shape is left, and dark enough to read white words on.
use crate::color::Color;

/// Each side of the picture that comes out.
pub const SIZE: usize = 96;
/// Brighter than this and white words get lost.
const BRIGHTEST: f32 = 0.36;
/// Yellow is much brighter to the eye than blue, so this counts in the end.
const CONTRAST: f32 = 4.5;

/// From a small picture of `n`×`n` pixels in BGRA to one of `SIZE`×`SIZE`.
pub fn aura(small: &[u8], n: usize) -> Vec<u8> {
    if n == 0 || small.len() < n * n * 4 {
        return [16, 16, 16, 255].repeat(SIZE * SIZE);
    }
    let px: Vec<[f32; 3]> = small[..n * n * 4].as_chunks::<4>().0.iter().map(|p| tone([p[2], p[1], p[0]].map(|v| v as f32 / 255.0))).collect();
    // Soft steps between the few colours there are.
    let at = |x: usize, y: usize| px[y.min(n - 1) * n + x.min(n - 1)];
    let place = |i: usize| {
        let v = ((i as f32 + 0.5) / SIZE as f32 * n as f32 - 0.5).max(0.0);
        let f = v.fract();
        (v as usize, f * f * (3.0 - 2.0 * f))
    };
    let mut big = vec![[0f32; 3]; SIZE * SIZE];
    for y in 0..SIZE {
        let (y0, fy) = place(y);
        for x in 0..SIZE {
            let (x0, fx) = place(x);
            let (a, b, c, d) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
            big[y * SIZE + x] = std::array::from_fn(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy);
        }
    }
    for _ in 0..2 {
        big = blur(&big, true);
        big = blur(&big, false);
    }
    big.iter().flat_map(|p| [p[2], p[1], p[0], 1.0].map(|v| (v * 255.0).round() as u8)).collect()
}

fn tone([r, g, b]: [f32; 3]) -> [f32; 3] {
    let (h, s, l) = Color { r, g, b, a: 1.0 }.hsl();
    let mut c = Color::from_hsl(h, if s < 0.08 { s } else { (s * 1.25).min(0.85) }, l.clamp(0.09, BRIGHTEST));
    while Color::WHITE.contrast(c) < CONTRAST {
        c = c.mix(Color::BLACK, 0.06);
    }
    [c.r, c.g, c.b]
}

fn blur(from: &[[f32; 3]], across: bool) -> Vec<[f32; 3]> {
    const REACH: isize = 7;
    let mut to = vec![[0f32; 3]; from.len()];
    for a in 0..SIZE {
        for b in 0..SIZE {
            let mut sum = [0f32; 3];
            for d in -REACH..=REACH {
                let q = (b as isize + d).clamp(0, SIZE as isize - 1) as usize;
                let p = if across { from[a * SIZE + q] } else { from[q * SIZE + a] };
                (0..3).for_each(|i| sum[i] += p[i]);
            }
            to[if across { a * SIZE + b } else { b * SIZE + a }] = sum.map(|v| v / (2 * REACH + 1) as f32);
        }
    }
    to
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn white_words_can_be_read_on_any_cover() {
        for col in [[255u8, 255, 255, 255], [0, 255, 255, 255], [40, 40, 250, 255], [0, 0, 0, 255], [255, 255, 0, 255]] {
            let a = aura(&col.repeat(9), 3);
            assert_eq!(a.len(), SIZE * SIZE * 4);
            for p in a.as_chunks::<4>().0 {
                let c = Color { r: p[2] as f32 / 255.0, g: p[1] as f32 / 255.0, b: p[0] as f32 / 255.0, a: 1.0 };
                assert!(Color::WHITE.contrast(c) >= 4.4, "{col:?} {p:?}");
            }
        }
        assert_eq!(aura(&[], 12).len(), SIZE * SIZE * 4);
    }
    #[test]
    fn the_places_of_the_colours_stay() {
        // Red on the left, blue on the right.
        let a = aura(&[0, 0, 220, 255, 220, 0, 0, 255, 0, 0, 220, 255, 220, 0, 0, 255], 2);
        let (l, r) = (&a[SIZE * 40 * 4..][..4], &a[(SIZE * 40 + SIZE - 1) * 4..][..4]);
        assert!(l[2] > l[0] && r[0] > r[2]);
    }
}
