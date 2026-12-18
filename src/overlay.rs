use crate::*;
use windows_sys::Win32::Graphics::Gdi::*;
pub struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    data: *mut u8,
    pub w: i32,
    pub h: i32,
}
impl Dib {
    pub unsafe fn new(w: i32, h: i32) -> Option<Self> {
        unsafe {
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as _,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            };
            let mut ptr = null_mut();
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
            if bmp.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp);
            Some(Self {
                dc,
                bmp,
                old,
                data: ptr.cast(),
                w,
                h,
            })
        }
    }
    pub fn bytes(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.data, (self.w * self.h * 4) as usize) }
    }
    pub unsafe fn icon(icon: HICON) -> Option<tiny_skia::Pixmap> {
        unsafe {
            let mut d = Self::new(64, 64)?;
            d.bytes().fill(0);
            if DrawIconEx(d.dc, 0, 0, icon, 64, 64, 0, null_mut(), DI_NORMAL) == 0 {
                return None;
            }
            GdiFlush();
            let mut p = tiny_skia::Pixmap::new(64, 64)?;
            p.data_mut().copy_from_slice(d.bytes());
            if p.data().chunks_exact(4).all(|b| b[3] == 0) {
                d.bytes().fill(255);
                DrawIconEx(d.dc, 0, 0, icon, 64, 64, 0, null_mut(), DI_MASK);
                GdiFlush();
                for (b, m) in p
                    .data_mut()
                    .chunks_exact_mut(4)
                    .zip(d.bytes().chunks_exact(4))
                {
                    b[3] = 255 - m[0];
                }
            }
            Some(p)
        }
    }
    pub unsafe fn present(&self, hw: HWND) {
        unsafe {
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as _,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as _,
            };
            UpdateLayeredWindow(
                hw,
                null_mut(),
                &POINT::default(),
                &SIZE {
                    cx: self.w,
                    cy: self.h,
                },
                self.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            );
            if IsWindowVisible(hw) == 0 {
                SetWindowPos(
                    hw,
                    HWND_TOPMOST,
                    0,
                    0,
                    self.w,
                    self.h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    }
}
impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

pub const PAD: i32 = 3;
// GDI text has no reliable alpha. Rasterize once on black, then convert coverage
// to premultiplied white text over a soft black shadow for UpdateLayeredWindow.
pub fn caption(name: &str, w: i32, h: i32, dpi: u32) -> Option<tiny_skia::Pixmap> {
    if name.is_empty() || !(1..=2048).contains(&w) || !(1..=1024).contains(&h) {
        return None;
    }
    unsafe {
        let mut d = Dib::new(w + 2 * PAD, h + 2 * PAD)?;
        let mut lf = LOGFONTW::default();
        if SystemParametersInfoForDpi(
            SPI_GETICONTITLELOGFONT,
            size_of::<LOGFONTW>() as _,
            (&mut lf as *mut LOGFONTW).cast(),
            0,
            dpi,
        ) == 0
        {
            lf.lfHeight = -(12 * dpi as i32 / 96);
        }
        lf.lfQuality = ANTIALIASED_QUALITY;
        let font = CreateFontIndirectW(&lf);
        if font.is_null() {
            return None;
        }
        let old = SelectObject(d.dc, font);
        d.bytes().fill(0);
        SetBkMode(d.dc, TRANSPARENT as i32);
        SetTextColor(d.dc, 0x00ffffff);
        let mut rect = RECT {
            left: PAD,
            right: PAD + w,
            top: PAD,
            bottom: PAD + h,
        };
        let text = wide(name);
        let flags = DT_CENTER | DT_NOPREFIX | DT_END_ELLIPSIS | DT_WORDBREAK | DT_EDITCONTROL;
        let mut metrics = TEXTMETRICW::default();
        GetTextMetricsW(d.dc, &mut metrics);
        let mode = if h < 2 * metrics.tmHeight {
            DT_CENTER | DT_NOPREFIX | DT_END_ELLIPSIS | DT_SINGLELINE | DT_VCENTER
        } else {
            flags
        };
        let ok = DrawTextW(d.dc, text.as_ptr(), -1, &mut rect, mode);
        GdiFlush();
        SelectObject(d.dc, old);
        DeleteObject(font);
        if ok == 0 {
            return None;
        }
        let width = d.w as usize;
        let mut pix = tiny_skia::Pixmap::new(d.w as _, d.h as _)?;
        let mask: Vec<u8> = d.bytes().chunks_exact(4).map(|b| b[1]).collect();
        let mut shadow = vec![0u8; mask.len()];
        for (i, &v) in mask.iter().enumerate() {
            if v == 0 || i % width == 0 || i % width == width - 1 || i + 2 * width >= mask.len() {
                continue;
            }
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let j = (i as isize + (dy + 1) * width as isize + dx) as usize;
                    let s = match dx.abs() + dy.abs() {
                        0 => 215,
                        1 => 160,
                        _ => 90,
                    };
                    shadow[j] = shadow[j].max((v as u16 * s / 255) as u8);
                }
            }
        }
        for ((pixel, a), s) in pix.data_mut().chunks_exact_mut(4).zip(mask).zip(shadow) {
            let alpha = a + ((255 - a as u16) * s as u16 / 255) as u8;
            pixel.copy_from_slice(&[a, a, a, alpha]);
        }
        Some(pix)
    }
}
