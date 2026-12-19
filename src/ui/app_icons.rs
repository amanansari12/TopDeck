use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR};
use windows::Win32::Graphics::Gdi::{DeleteObject, HGDIOBJ};
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapPaletteTypeMedianCut, WICBitmapUseAlpha,
};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON,
    SHGFI_LARGEICON, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetClassLongPtrW, IsWindow, SendMessageTimeoutW, GCLP_HICON, GCLP_HICONSM, HICON,
    ICON_BIG, ICON_SMALL, ICON_SMALL2, SMTO_ABORTIFHUNG, WM_GETICON,
};

use crate::state::AppTab;
use crate::ui::canvas::LayeredCanvas;
use crate::ui::icons::draw_app_icon_glyph;
use crate::windows_api::windows::resolve_exe_path;

impl LayeredCanvas {
    pub fn draw_tab_icon(
        &self,
        tab: &AppTab,
        cx: f32,
        cy: f32,
        size: f32,
        opacity: f32,
        fallback_color: D2D1_COLOR_F,
    ) {
        let key = format!(
            "{}:{}:{}",
            tab.id,
            tab.exe_name.to_ascii_lowercase(),
            tab.launch_cmd.to_ascii_lowercase()
        );
        let now = Instant::now();
        let needs_load = {
            let cache = self.icon_cache.borrow();
            match cache.get(&key) {
                None => true,
                // Retry at most once every 5s when an open app didn't yield an icon yet
                Some((None, last_try)) => {
                    tab.is_open
                        && last_try
                            .map(|t| now.duration_since(t) >= Duration::from_secs(5))
                            .unwrap_or(true)
                }
                Some((Some(_), _)) => false,
            }
        };

        if needs_load {
            let bmp = self.load_app_bitmap(tab);
            let retry_ts = if bmp.is_none() { Some(now) } else { None };
            self.icon_cache
                .borrow_mut()
                .insert(key.clone(), (bmp, retry_ts));
        }

        if let Some((Some(bmp), _)) = self.icon_cache.borrow().get(&key) {
            let half = size * 0.5;
            let dest = D2D_RECT_F {
                left: cx - half,
                top: cy - half,
                right: cx + half,
                bottom: cy + half,
            };
            unsafe {
                self.dc_rt.DrawBitmap(
                    bmp,
                    Some(&dest),
                    opacity,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
            return;
        }

        draw_app_icon_glyph(self, tab.icon, cx, cy, fallback_color);
    }

    fn load_app_bitmap(&self, tab: &AppTab) -> Option<ID2D1Bitmap> {
        let wic = self.wic_factory.as_ref()?;
        let cmd_low = tab.launch_cmd.to_ascii_lowercase();

        // 1. Store/MSIX AUMIDs (`shell:AppsFolder\...`) & Start Menu Chrome/Edge `.lnk` shortcuts:
        // works cleanly even when closed, giving high-res Store and PWA icons.
        if cmd_low.starts_with("shell:") || cmd_low.ends_with(".lnk") {
            if let Some(bmp) = self.load_bitmap_from_shell_item(wic, &tab.launch_cmd) {
                return Some(bmp);
            }
        }

        // 2. Live HWND icon (critical for Chrome/Edge PWAs and Electron windows while open)
        if let Some(raw) = tab.hwnd {
            if let Some(hicon) = unsafe { extract_hwnd_hicon(raw) } {
                if let Some(bmp) = self.load_bitmap_from_hicon(wic, hicon, false) {
                    return Some(bmp);
                }
            }
        }

        // 3. Resolved .exe / fallback shell lookup for desktop apps
        if let Some(candidate) = resolve_exe_path(&tab.launch_cmd, &tab.exe_name) {
            if let Some(hicon) = unsafe { extract_file_hicon(&candidate) } {
                if let Some(bmp) = self.load_bitmap_from_hicon(wic, hicon, true) {
                    return Some(bmp);
                }
            }
            if let Some(bmp) = self.load_bitmap_from_shell_item(wic, &candidate) {
                return Some(bmp);
            }
        }

        None
    }

    fn convert_wic_to_d2d(
        &self,
        wic: &IWICImagingFactory,
        src: &IWICBitmapSource,
    ) -> Option<ID2D1Bitmap> {
        unsafe {
            let conv = wic.CreateFormatConverter().ok()?;
            conv.Initialize(
                src,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )
            .ok()?;
            self.dc_rt.CreateBitmapFromWicBitmap(&conv, None).ok()
        }
    }

    fn load_bitmap_from_hicon(
        &self,
        wic: &IWICImagingFactory,
        hicon: HICON,
        owned: bool,
    ) -> Option<ID2D1Bitmap> {
        let res = unsafe {
            wic.CreateBitmapFromHICON(hicon)
                .ok()
                .and_then(|bmp| self.convert_wic_to_d2d(wic, &bmp))
        };
        if owned {
            unsafe {
                let _ = DestroyIcon(hicon);
            }
        }
        res
    }

    fn load_bitmap_from_shell_item(
        &self,
        wic: &IWICImagingFactory,
        parsing_name: &str,
    ) -> Option<ID2D1Bitmap> {
        let wide: Vec<u16> = parsing_name.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let factory: IShellItemImageFactory =
                SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None::<&IBindCtx>).ok()?;
            let hbmp = factory
                .GetImage(SIZE { cx: 48, cy: 48 }, SIIGBF_ICONONLY)
                .ok()?;
            let res = wic
                .CreateBitmapFromHBITMAP(hbmp, None, WICBitmapUseAlpha)
                .ok()
                .and_then(|bmp| self.convert_wic_to_d2d(wic, &bmp));
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            res
        }
    }
}

unsafe fn extract_hwnd_hicon(raw: isize) -> Option<HICON> {
    let hwnd = HWND(raw as *mut c_void);
    if !IsWindow(hwnd).as_bool() {
        return None;
    }
    for msg_w in [ICON_BIG as usize, ICON_SMALL2 as usize, ICON_SMALL as usize] {
        let mut out = 0usize;
        let lr = SendMessageTimeoutW(
            hwnd,
            WM_GETICON,
            WPARAM(msg_w),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            40,
            Some(&mut out),
        );
        if lr.0 != 0 && out != 0 {
            return Some(HICON(out as *mut c_void));
        }
    }
    let cls_big = GetClassLongPtrW(hwnd, GCLP_HICON);
    if cls_big != 0 {
        return Some(HICON(cls_big as *mut c_void));
    }
    let cls_sm = GetClassLongPtrW(hwnd, GCLP_HICONSM);
    if cls_sm != 0 {
        return Some(HICON(cls_sm as *mut c_void));
    }
    None
}

unsafe fn extract_file_hicon(path: &str) -> Option<HICON> {
    let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let mut sfi = SHFILEINFOW::default();
    let ok = SHGetFileInfoW(
        PCWSTR(wide.as_ptr()),
        FILE_FLAGS_AND_ATTRIBUTES(0),
        Some(&mut sfi),
        std::mem::size_of::<SHFILEINFOW>() as u32,
        SHGFI_ICON | SHGFI_LARGEICON,
    );
    if ok != 0 && !sfi.hIcon.is_invalid() {
        return Some(sfi.hIcon);
    }
    None
}
