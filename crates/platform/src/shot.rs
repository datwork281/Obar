// Ported from Lucent (https://github.com/Ayoub-Yone/Lucent-Obsidian), Copyright (c) 2026 Ayoub-Yone,
// used under the MIT License; see NOTICE.md. Changed to stand on its own.
//! The picture of a window: what it paints when asked to (`PrintWindow`, also under other windows), else the screen.
use crate::image::Pixels;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
    SRCCOPY,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

/// `PW_RENDERFULLCONTENT`: also what is drawn with DirectX (Chromium, UWP).
const PW_RENDERFULLCONTENT: u32 = 2;

struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
}

impl Dib {
    fn new(w: i32, h: i32) -> Option<Self> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            if bits.is_null() {
                let _ = DeleteObject(bmp.into());
                let _ = DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp.into());
            Some(Dib { dc, bmp, old, bits: bits as *mut u32 })
        }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// The picture of a window, even if it is out of sight. Or what the screen shows in its place, if that is allowed.
pub(crate) fn print(hwnd: HWND, screen_ok: bool) -> Option<Pixels> {
    let vis = crate::flight::visible_rect(hwnd)?;
    let mut wr = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut wr).ok()? };
    let (ww, wh) = (wr.right - wr.left, wr.bottom - wr.top);
    let (ox, oy) = ((vis.left - wr.left).max(0), (vis.top - wr.top).max(0));
    let (sw, sh) = (vis.right - vis.left, vis.bottom - vis.top);
    if ww <= 0 || wh <= 0 || sw <= 0 || sh <= 0 || ox + sw > ww || oy + sh > wh {
        return None;
    }
    let dib = Dib::new(ww, wh)?;
    let full = unsafe { std::slice::from_raw_parts(dib.bits, (ww * wh) as usize) };
    let printed = unsafe { PrintWindow(hwnd, dib.dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool() };
    let blank = |buf: &[u32]| buf.iter().step_by(97).all(|p| p & 0x00FF_FFFF == 0);
    if !printed || blank(full) {
        if !screen_ok {
            return None;
        }
        unsafe {
            let screen = GetDC(None);
            let ok = BitBlt(dib.dc, 0, 0, ww, wh, Some(screen), wr.left, wr.top, SRCCOPY | CAPTUREBLT).is_ok();
            ReleaseDC(None, screen);
            if !ok {
                return None;
            }
        }
    }
    let mut bgra = Vec::with_capacity((sw * sh) as usize * 4);
    for row in 0..sh {
        let start = ((oy + row) * ww + ox) as usize;
        bgra.extend(full[start..start + sw as usize].iter().flat_map(|p| (p | 0xFF00_0000).to_le_bytes()));
    }
    Some(Pixels { w: sw as u32, h: sh as u32, bgra })
}
