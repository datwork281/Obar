//! The text in a picture, read by Windows itself (`Windows.Media.Ocr`). Nothing leaves the computer.
use crate::image::{self, Pixels};
use windows::core::*;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::E_NOTIMPL;

/// Enough for every screen; a larger picture is made smaller.
const LARGEST: u32 = 5000;
/// Letters of an interface are small for the engine, so small pictures are doubled.
const SMALL: u32 = 2400;

/// One for the languages of the user, or whichever there is.
fn engine() -> Result<OcrEngine> {
    if let Ok(e) = OcrEngine::TryCreateFromUserProfileLanguages() {
        return Ok(e);
    }
    let all = OcrEngine::AvailableRecognizerLanguages()?;
    if all.Size()? == 0 {
        return Err(E_NOTIMPL.into());
    }
    OcrEngine::TryCreateFromLanguage(&all.GetAt(0)?)
}
/// Can pictures be read here at all? Some editions of Windows come without.
pub fn able() -> bool {
    engine().is_ok()
}

/// The lines of text in a picture file, from the top. Takes its time: not for the thread of the interface.
pub fn text(path: &str) -> Result<String> {
    let engine = engine()?;
    let most = LARGEST.min(OcrEngine::MaxImageDimension()?);
    let mut p = opaque(image::load(path, most)?);
    if p.w.max(p.h) <= SMALL.min(most / 2) {
        p = doubled(&p);
    }
    let w = DataWriter::new()?;
    w.WriteBytes(&p.bgra)?;
    let b = SoftwareBitmap::CreateCopyFromBuffer(&w.DetachBuffer()?, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32)?;
    let found = engine.RecognizeAsync(&b)?.join()?;
    let lines: Vec<String> = found.Lines()?.into_iter().filter_map(|l| Some(l.Text().ok()?.to_string())).collect();
    Ok(lines.join("\n"))
}
/// Dark letters on nothing would be black on black.
fn opaque(mut p: Pixels) -> Pixels {
    for x in p.bgra.as_chunks_mut::<4>().0.iter_mut().filter(|x| x[3] < 255) {
        let rest = 255 - x[3];
        *x = [x[0].saturating_add(rest), x[1].saturating_add(rest), x[2].saturating_add(rest), 255];
    }
    p
}
/// Twice as large, with what is between two pixels in between.
fn doubled(p: &Pixels) -> Pixels {
    let (w, h) = (p.w as usize, p.h as usize);
    let at = |x: usize, y: usize, c: usize| p.bgra[(y.min(h - 1) * w + x.min(w - 1)) * 4 + c] as u32;
    let mut bgra = Vec::with_capacity(p.bgra.len() * 4);
    for y in 0..h * 2 {
        for x in 0..w * 2 {
            let (l, t, r, b) = (x / 2, y / 2, x.div_ceil(2), y.div_ceil(2));
            bgra.extend((0..4).map(|c| ((at(l, t, c) + at(r, t, c) + at(l, b, c) + at(r, b, c)) / 4) as u8));
        }
    }
    Pixels { w: p.w * 2, h: p.h * 2, bgra }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pictures_are_made_ready() {
        let p = opaque(Pixels { w: 2, h: 1, bgra: vec![0, 0, 0, 0, 10, 20, 30, 255] });
        assert_eq!(p.bgra, [255, 255, 255, 255, 10, 20, 30, 255]);
        let d = doubled(&Pixels { w: 2, h: 1, bgra: vec![0, 0, 0, 255, 100, 100, 100, 255] });
        assert_eq!((d.w, d.h, d.bgra.len()), (4, 2, 32));
        assert_eq!((d.bgra[0], d.bgra[4], d.bgra[8]), (0, 50, 100));
    }
    #[test]
    fn no_picture_is_no_text() {
        assert!(text(r"C:\nowhere\at all.png").is_err());
    }
    /// `SMOOTH_READ` is a picture; prints what is in it.
    #[test]
    #[ignore = "needs a picture and a language of Windows that can be read"]
    fn reads() {
        let t = std::time::Instant::now();
        println!("{}\n-- {:?}", text(&std::env::var("SMOOTH_READ").unwrap()).unwrap(), t.elapsed());
    }
}
