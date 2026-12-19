use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC,
    ReleaseDC, SelectObject, SetStretchBltMode, StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HALFTONE, HGDIOBJ, SRCCOPY,
};
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, WICBitmapIgnoreAlpha,
    WICBitmapPaletteTypeMedianCut,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsWindow};

use crate::ui::canvas::LayeredCanvas;

impl LayeredCanvas {
    pub fn draw_window_preview(
        &self,
        hwnd_raw: isize,
        x: f32,
        y: f32,
        box_w: f32,
        box_h: f32,
    ) -> bool {
        let hwnd = HWND(hwnd_raw as *mut c_void);
        let (valid, minimized) =
            unsafe { (IsWindow(hwnd).as_bool(), IsIconic(hwnd).as_bool()) };
        if !valid {
            self.preview_cache.borrow_mut().remove(&hwnd_raw);
            return false;
        }

        let now = Instant::now();
        let cached_fresh = {
            let cache = self.preview_cache.borrow();
            cache
                .get(&hwnd_raw)
                .map(|(ts, _, _, _)| {
                    minimized || now.duration_since(*ts) < Duration::from_millis(450)
                })
                .unwrap_or(false)
        };

        if !cached_fresh && !minimized {
            if let Some((bmp, src_w, src_h)) = self.capture_window_bitmap(hwnd) {
                let mut cache = self.preview_cache.borrow_mut();
                if cache.len() >= 16 && !cache.contains_key(&hwnd_raw) {
                    if let Some(oldest_k) = cache
                        .iter()
                        .min_by_key(|(_, (ts, _, _, _))| *ts)
                        .map(|(k, _)| *k)
                    {
                        cache.remove(&oldest_k);
                    }
                }
                cache.insert(hwnd_raw, (now, bmp, src_w, src_h));
            }
        }

        if let Some((_, bmp, src_w, src_h)) = self.preview_cache.borrow().get(&hwnd_raw) {
            let scale = (box_w / *src_w).min(box_h / *src_h);
            let draw_w = *src_w * scale;
            let draw_h = *src_h * scale;
            let dx = x + (box_w - draw_w) * 0.5;
            let dy = y + (box_h - draw_h) * 0.5;
            let dest = D2D_RECT_F {
                left: dx,
                top: dy,
                right: dx + draw_w,
                bottom: dy + draw_h,
            };
            unsafe {
                self.dc_rt.DrawBitmap(
                    bmp,
                    Some(&dest),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
            return true;
        }
        false
    }

    fn capture_window_bitmap(&self, hwnd: HWND) -> Option<(ID2D1Bitmap, f32, f32)> {
        let wic = self.wic_factory.as_ref()?;
        unsafe {
            let mut rc = RECT::default();
            if GetWindowRect(hwnd, &mut rc).is_err() {
                return None;
            }
            let win_w = rc.right - rc.left;
            let win_h = rc.bottom - rc.top;
            if win_w <= 20 || win_h <= 20 {
                return None;
            }

            let screen_dc = GetDC(None);
            let src_dc = CreateCompatibleDC(screen_dc);
            let src_bmp = CreateCompatibleBitmap(screen_dc, win_w, win_h);
            if src_bmp.is_invalid() {
                let _ = DeleteDC(src_dc);
                ReleaseDC(None, screen_dc);
                return None;
            }
            let old_src = SelectObject(src_dc, HGDIOBJ(src_bmp.0));

            let mut ok = PrintWindow(hwnd, src_dc, PRINT_WINDOW_FLAGS(2)).as_bool();
            if !ok {
                ok = PrintWindow(hwnd, src_dc, PRINT_WINDOW_FLAGS(0)).as_bool();
            }

            let mut result = None;
            if ok {
                let dst_w = 340i32;
                let dst_h =
                    ((340.0 * (win_h as f32 / win_w as f32)).round() as i32).clamp(110, 220);
                let dst_dc = CreateCompatibleDC(screen_dc);
                let mut bmi = BITMAPINFO::default();
                bmi.bmiHeader = BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: dst_w,
                    biHeight: -dst_h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                };
                let mut bits: *mut c_void = std::ptr::null_mut();
                if let Ok(dst_bmp) =
                    CreateDIBSection(dst_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                {
                    let old_dst = SelectObject(dst_dc, HGDIOBJ(dst_bmp.0));
                    let _ = SetStretchBltMode(dst_dc, HALFTONE);
                    let _ = StretchBlt(
                        dst_dc, 0, 0, dst_w, dst_h, src_dc, 0, 0, win_w, win_h, SRCCOPY,
                    );
                    SelectObject(dst_dc, old_dst);

                    // Reject solid-black/blank captures (common when PrintWindow hits an occluded GPU surface)
                    let non_blank = if !bits.is_null() {
                        let px = std::slice::from_raw_parts(
                            bits as *const u32,
                            (dst_w * dst_h) as usize,
                        );
                        let first_rgb = px.first().copied().unwrap_or(0) & 0x00FF_FFFF;
                        let mut any_non_black = false;
                        let mut any_diff = false;
                        for &c in px.iter().step_by(13) {
                            let rgb = c & 0x00FF_FFFF;
                            if rgb != 0 {
                                any_non_black = true;
                            }
                            if rgb != first_rgb {
                                any_diff = true;
                                break;
                            }
                        }
                        any_non_black && any_diff
                    } else {
                        true
                    };

                    if non_blank {
                        if let Ok(wic_bmp) =
                            wic.CreateBitmapFromHBITMAP(dst_bmp, None, WICBitmapIgnoreAlpha)
                        {
                            if let Ok(conv) = wic.CreateFormatConverter() {
                                if conv
                                    .Initialize(
                                        &wic_bmp,
                                        &GUID_WICPixelFormat32bppPBGRA,
                                        WICBitmapDitherTypeNone,
                                        None,
                                        0.0,
                                        WICBitmapPaletteTypeMedianCut,
                                    )
                                    .is_ok()
                                {
                                    if let Ok(d2d) =
                                        self.dc_rt.CreateBitmapFromWicBitmap(&conv, None)
                                    {
                                        result = Some((d2d, dst_w as f32, dst_h as f32));
                                    }
                                }
                            }
                        }
                    }
                    let _ = DeleteObject(HGDIOBJ(dst_bmp.0));
                }
                let _ = DeleteDC(dst_dc);
            }

            SelectObject(src_dc, old_src);
            let _ = DeleteObject(HGDIOBJ(src_bmp.0));
            let _ = DeleteDC(src_dc);
            ReleaseDC(None, screen_dc);
            result
        }
    }
}
