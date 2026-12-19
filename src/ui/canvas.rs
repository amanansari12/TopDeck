use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, MAX_PATH, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC,
    ReleaseDC, SelectObject, SetStretchBltMode, StretchBlt, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HALFTONE, HBITMAP, HDC, HGDIOBJ,
    SRCCOPY,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapIgnoreAlpha, WICBitmapPaletteTypeMedianCut,
    WICBitmapUseAlpha,
};
use windows::Win32::Storage::FileSystem::{SearchPathW, FILE_FLAGS_AND_ATTRIBUTES};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::Com::{CoCreateInstance, IBindCtx, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON,
    SHGFI_LARGEICON, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetClassLongPtrW, GetWindowRect, IsIconic, IsWindow, SendMessageTimeoutW,
    UpdateLayeredWindow, GCLP_HICON, GCLP_HICONSM, HICON, ICON_BIG, ICON_SMALL, ICON_SMALL2,
    SMTO_ABORTIFHUNG, ULW_ALPHA, WM_GETICON,
};

use crate::state::{AppIconKind, AppTab, ResolvedTheme};

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

pub fn rgb_a(rgb: (u8, u8, u8), a: f32) -> D2D1_COLOR_F {
    rgba(rgb.0, rgb.1, rgb.2, a)
}

pub fn rgba_t(c: (u8, u8, u8, f32)) -> D2D1_COLOR_F {
    rgba(c.0, c.1, c.2, c.3)
}

#[derive(Clone, Copy)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

pub struct LayeredCanvas {
    pub dc_rt: ID2D1DCRenderTarget,
    mem_dc: HDC,
    dib_bmp: Option<HBITMAP>,
    old_bmp: HGDIOBJ,
    pub fmt_regular: IDWriteTextFormat,
    pub fmt_semi: IDWriteTextFormat,
    pub fmt_bold: IDWriteTextFormat,
    pub fmt_title: IDWriteTextFormat,
    pub fmt_small: IDWriteTextFormat,
    pub fmt_mono: IDWriteTextFormat,
    pub fmt_bar: IDWriteTextFormat,
    pub fmt_bar_mono: IDWriteTextFormat,
    pub fmt_cyber: IDWriteTextFormat,
    dwrite_factory: IDWriteFactory,
    wic_factory: Option<IWICImagingFactory>,
    solid_brush: Option<ID2D1SolidColorBrush>,
    icon_cache: RefCell<HashMap<String, (Option<ID2D1Bitmap>, Option<Instant>)>>,
    preview_cache: RefCell<HashMap<isize, (Instant, ID2D1Bitmap, f32, f32)>>,
    pub width_px: i32,
    pub height_px: i32,
}

impl Drop for LayeredCanvas {
    fn drop(&mut self) {
        unsafe {
            if !self.mem_dc.is_invalid() {
                if !self.old_bmp.is_invalid() {
                    SelectObject(self.mem_dc, self.old_bmp);
                }
                if let Some(bmp) = self.dib_bmp.take() {
                    let _ = DeleteObject(HGDIOBJ(bmp.0));
                }
                let _ = DeleteDC(self.mem_dc);
            }
        }
    }
}

impl LayeredCanvas {
    pub fn new(dpi_scale: f32) -> windows::core::Result<Self> {
        unsafe {
            let d2d_factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;

            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0 * dpi_scale,
                dpiY: 96.0 * dpi_scale,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let dc_rt = d2d_factory.CreateDCRenderTarget(&rt_props)?;
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(screen_dc);
            ReleaseDC(None, screen_dc);

            let dwrite_factory: IDWriteFactory =
                DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            let fmt_regular = dwrite_factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                12.5,
                w!("en-US"),
            )?;
            let _ = fmt_regular.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt_regular.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);

            let fmt_semi = dwrite_factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                12.5,
                w!("en-US"),
            )?;
            let _ = fmt_semi.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt_semi.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);

            let fmt_bold = dwrite_factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                14.0,
                w!("en-US"),
            )?;
            let _ = fmt_bold.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt_bold.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);

            let fmt_title = dwrite_factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                15.5,
                w!("en-US"),
            )?;
            let _ = fmt_title.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt_title.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);

            let fmt_small = dwrite_factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                11.0,
                w!("en-US"),
            )?;
            let _ = fmt_small.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt_small.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);

            let fmt_mono = dwrite_factory.CreateTextFormat(
                w!("Consolas"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                12.0,
                w!("en-US"),
            )?;
            let _ = fmt_mono.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt_mono.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);

            let fmt_bar = dwrite_factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                11.5,
                w!("en-US"),
            )?;
            let _ = fmt_bar.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt_bar.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);

            let fmt_bar_mono = dwrite_factory.CreateTextFormat(
                w!("Consolas"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                11.0,
                w!("en-US"),
            )?;
            let _ = fmt_bar_mono.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt_bar_mono.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);

            let fmt_cyber = dwrite_factory.CreateTextFormat(
                w!("Cascadia Mono"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                11.0,
                w!("en-US"),
            )?;
            let _ = fmt_cyber.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt_cyber.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);

            let wic_factory: Option<IWICImagingFactory> =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();
            let init_col = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            };
            let solid_brush = dc_rt.CreateSolidColorBrush(&init_col, None).ok();

            Ok(Self {
                dc_rt,
                mem_dc,
                dib_bmp: None,
                old_bmp: HGDIOBJ::default(),
                fmt_regular,
                fmt_semi,
                fmt_bold,
                fmt_title,
                fmt_small,
                fmt_mono,
                fmt_bar,
                fmt_bar_mono,
                fmt_cyber,
                dwrite_factory,
                wic_factory,
                solid_brush,
                icon_cache: RefCell::new(HashMap::new()),
                preview_cache: RefCell::new(HashMap::new()),
                width_px: 0,
                height_px: 0,
            })
        }
    }

    pub fn ensure_size(&mut self, width_px: i32, height_px: i32) {
        if width_px <= 0 || height_px <= 0 {
            return;
        }
        if self.width_px == width_px && self.height_px == height_px && self.dib_bmp.is_some() {
            return;
        }
        unsafe {
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width_px,
                biHeight: -height_px, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let Ok(new_bmp) = CreateDIBSection(self.mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                return;
            };
            let prev = SelectObject(self.mem_dc, HGDIOBJ(new_bmp.0));
            if self.dib_bmp.is_none() {
                self.old_bmp = prev;
            }
            if let Some(old) = self.dib_bmp.replace(new_bmp) {
                let _ = DeleteObject(HGDIOBJ(old.0));
            }
            let rect = RECT {
                left: 0,
                top: 0,
                right: width_px,
                bottom: height_px,
            };
            if self.dc_rt.BindDC(self.mem_dc, &rect).is_ok() {
                self.width_px = width_px;
                self.height_px = height_px;
            }
        }
    }

    pub fn begin_frame(&self) -> bool {
        if self.width_px <= 0 || self.height_px <= 0 || self.dib_bmp.is_none() {
            return false;
        }
        unsafe {
            self.dc_rt.BeginDraw();
            self.dc_rt.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
            true
        }
    }

    pub fn end_frame_and_present(&self, hwnd: HWND) {
        unsafe {
            let _ = self.dc_rt.EndDraw(None, None);
            let src_pt = POINT { x: 0, y: 0 };
            let size = SIZE {
                cx: self.width_px,
                cy: self.height_px,
            };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                hwnd,
                None,
                None,
                Some(&size),
                self.mem_dc,
                Some(&src_pt),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }

    pub fn draw_glass_surface(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        theme: &ResolvedTheme,
        is_popup_card: bool,
    ) {
        if is_popup_card {
            // Elevated Satin Matte card: solid theme surface, soft outer shadow, recessed satin sheen, luminous top rim
            self.stroke_round_rect(
                x - 0.7,
                y - 0.2,
                w + 1.4,
                h + 1.2,
                r + 0.7,
                2.2,
                rgba(0, 0, 0, if theme.is_light { 0.12 } else { 0.30 }),
            );
            if theme.is_cyber && theme.border_glow {
                self.stroke_round_rect(
                    x - 0.4,
                    y - 0.4,
                    w + 0.8,
                    h + 0.8,
                    r + 0.4,
                    1.8,
                    rgb_a(theme.accent_rgb, 0.32),
                );
            }
            self.fill_round_rect(x, y, w, h, r, rgb_a(theme.bg_rgb, theme.card_alpha));
            let sheen_h = (h * 0.42).clamp(10.0, 44.0);
            if w > 8.0 && h > 16.0 {
                let sheen_col = if theme.is_light {
                    rgba(255, 255, 255, 0.45)
                } else {
                    rgba(255, 255, 255, 0.032)
                };
                self.fill_round_rect(
                    x + 2.0,
                    y + 2.0,
                    (w - 4.0).max(2.0),
                    sheen_h,
                    (r - 2.0).clamp(4.0, 20.0),
                    sheen_col,
                );
            }
            let inner_rim = if theme.is_light {
                rgba(255, 255, 255, 0.60)
            } else {
                rgba(255, 255, 255, 0.075)
            };
            self.stroke_round_rect(
                x + 1.0,
                y + 1.0,
                (w - 2.0).max(2.0),
                (h - 2.0).max(2.0),
                (r - 1.0).max(1.0),
                1.0,
                inner_rim,
            );
            self.stroke_round_rect(
                x,
                y,
                w,
                h,
                r,
                1.0,
                if theme.border_glow {
                    rgb_a(theme.accent_rgb, if theme.is_cyber { 0.50 } else { 0.34 })
                } else {
                    rgba_t(theme.border_rgba)
                },
            );
            let pad = (r * 0.7).max(8.0);
            if w > pad * 2.0 + 4.0 {
                self.draw_line(
                    x + pad,
                    y + 1.1,
                    x + w - pad,
                    y + 1.1,
                    1.1,
                    rgba_t(theme.specular_rgba),
                );
                let pill_w = (w * 0.48).clamp(48.0, 140.0).min(w - pad * 2.0);
                let px = x + (w - pill_w) * 0.5;
                self.draw_line(
                    px,
                    y + 1.2,
                    px + pill_w,
                    y + 1.2,
                    1.6,
                    rgb_a(theme.accent_rgb, 0.78),
                );
            }
            return;
        }

        if theme.is_cyber && theme.border_glow {
            self.stroke_round_rect(
                x - 0.5,
                y - 0.5,
                w + 1.0,
                h + 1.0,
                r + 0.5,
                2.0,
                rgb_a(theme.accent_rgb, 0.24),
            );
        }
        self.fill_round_rect(x, y, w, h, r, rgb_a(theme.bg_rgb, theme.bg_alpha));
        self.stroke_round_rect(
            x,
            y,
            w,
            h,
            r,
            1.0,
            if theme.border_glow && !theme.is_cyber {
                rgb_a(theme.accent_rgb, if theme.is_light { 0.26 } else { 0.24 })
            } else {
                rgba_t(theme.border_rgba)
            },
        );
        // Subtle specular top highlight on taskbar pills
        let pad = (r * 0.7).max(6.0);
        if w > pad * 2.0 + 4.0 {
            self.draw_line(
                x + pad,
                y + 1.0,
                x + w - pad,
                y + 1.0,
                1.0,
                rgba_t(theme.specular_rgba),
            );
        }
    }

    pub fn draw_settings_glass_surface(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        theme: &ResolvedTheme,
    ) {
        // Soft ambient edge shadow halo for floating Elevated Satin Matte modal
        self.stroke_round_rect(
            x - 0.7,
            y - 0.3,
            w + 1.4,
            h + 1.4,
            r + 0.7,
            2.4,
            rgba(0, 0, 0, if theme.is_light { 0.14 } else { 0.36 }),
        );
        // 100% solid deep matte surface (zero background bleed-through)
        self.fill_round_rect(x, y, w, h, r, rgb_a(theme.bg_rgb, theme.settings_alpha));
        // Subtle top satin sheen across header band
        let sheen_col = if theme.is_light {
            rgba(255, 255, 255, 0.55)
        } else {
            rgba(255, 255, 255, 0.028)
        };
        self.fill_round_rect(
            x + 2.0,
            y + 2.0,
            (w - 4.0).max(2.0),
            66.0,
            (r - 2.0).max(6.0),
            sheen_col,
        );
        // Luminous inner satin rim
        self.stroke_round_rect(
            x + 1.2,
            y + 1.2,
            (w - 2.4).max(2.0),
            (h - 2.4).max(2.0),
            (r - 1.2).max(1.0),
            1.0,
            rgba(255, 255, 255, if theme.is_light { 0.65 } else { 0.08 }),
        );
        // Crisp border & top luminous rim (accent-tinted only when Border Glow is enabled)
        self.stroke_round_rect(
            x,
            y,
            w,
            h,
            r,
            1.0,
            if theme.border_glow {
                rgb_a(theme.accent_rgb, if theme.is_cyber { 0.48 } else { 0.30 })
            } else {
                rgba_t(theme.border_rgba)
            },
        );
        let pad = (r * 0.7).max(12.0);
        if w > pad * 2.0 + 4.0 {
            self.draw_line(
                x + pad,
                y + 1.2,
                x + w - pad,
                y + 1.2,
                1.2,
                rgba_t(theme.specular_rgba),
            );
            let accent_w = 180.0;
            let ax = x + 190.0 + ((w - 190.0 - accent_w) * 0.5).max(0.0);
            self.draw_line(
                ax,
                y + 1.3,
                ax + accent_w,
                y + 1.3,
                1.7,
                rgb_a(theme.accent_rgb, 0.78),
            );
        }
    }

    pub fn bar_fmt(&self, is_cyber: bool) -> &IDWriteTextFormat {
        if is_cyber {
            &self.fmt_cyber
        } else {
            &self.fmt_bar
        }
    }

    pub fn bar_mono_fmt(&self, is_cyber: bool) -> &IDWriteTextFormat {
        if is_cyber {
            &self.fmt_cyber
        } else {
            &self.fmt_bar_mono
        }
    }

    pub fn measure_text_width(&self, text: &str, fmt: &IDWriteTextFormat) -> f32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        if wide.is_empty() {
            return 0.0;
        }
        unsafe {
            let Ok(layout) = self
                .dwrite_factory
                .CreateTextLayout(&wide, fmt, 2000.0, 64.0)
            else {
                return (text.chars().count() as f32) * 6.5;
            };
            let mut metrics = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut metrics).is_ok() {
                metrics.widthIncludingTrailingWhitespace.max(0.0)
            } else {
                (text.chars().count() as f32) * 6.5
            }
        }
    }

    pub fn push_clip(&self, x: f32, y: f32, w: f32, h: f32) {
        let rect = D2D_RECT_F {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            self.dc_rt
                .PushAxisAlignedClip(&rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    pub fn pop_clip(&self) {
        unsafe {
            self.dc_rt.PopAxisAlignedClip();
        }
    }

    pub fn brush(&self, color: D2D1_COLOR_F) -> Option<ID2D1SolidColorBrush> {
        if let Some(ref b) = self.solid_brush {
            unsafe {
                b.SetColor(&color);
            }
            return Some(b.clone());
        }
        unsafe { self.dc_rt.CreateSolidColorBrush(&color, None).ok() }
    }

    pub fn fill_round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: D2D1_COLOR_F) {
        if let Some(b) = self.brush(color) {
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                radiusX: r,
                radiusY: r,
            };
            unsafe {
                self.dc_rt.FillRoundedRectangle(&rr, &b);
            }
        }
    }

    pub fn stroke_round_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stroke: f32,
        color: D2D1_COLOR_F,
    ) {
        if let Some(b) = self.brush(color) {
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                radiusX: r,
                radiusY: r,
            };
            unsafe {
                self.dc_rt.DrawRoundedRectangle(&rr, &b, stroke, None);
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: D2D1_COLOR_F) {
        if let Some(b) = self.brush(color) {
            let ell = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: r,
                radiusY: r,
            };
            unsafe {
                self.dc_rt.FillEllipse(&ell, &b);
            }
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, r: f32, stroke: f32, color: D2D1_COLOR_F) {
        if let Some(b) = self.brush(color) {
            let ell = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: r,
                radiusY: r,
            };
            unsafe {
                self.dc_rt.DrawEllipse(&ell, &b, stroke, None);
            }
        }
    }

    pub fn draw_line(
        &self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        stroke: f32,
        color: D2D1_COLOR_F,
    ) {
        if let Some(b) = self.brush(color) {
            unsafe {
                self.dc_rt.DrawLine(
                    D2D_POINT_2F { x: x1, y: y1 },
                    D2D_POINT_2F { x: x2, y: y2 },
                    &b,
                    stroke,
                    None,
                );
            }
        }
    }

    pub fn draw_text(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fmt: &IDWriteTextFormat,
        align: TextAlign,
        color: D2D1_COLOR_F,
    ) {
        if let Some(b) = self.brush(color) {
            let wide: Vec<u16> = text.encode_utf16().collect();
            unsafe {
                let dwrite_align = match align {
                    TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                    TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                    TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
                };
                let _ = fmt.SetTextAlignment(dwrite_align);
                let rect = D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                };
                self.dc_rt.DrawText(
                    &wide,
                    fmt,
                    &rect,
                    &b,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
        }
    }

    pub fn draw_app_icon(&self, kind: AppIconKind, cx: f32, cy: f32, color: D2D1_COLOR_F) {
        match kind {
            AppIconKind::Chrome => {
                self.stroke_circle(cx, cy, 4.6, 1.4, color);
                self.fill_circle(cx, cy, 1.7, color);
            }
            AppIconKind::Explorer => {
                self.fill_round_rect(cx - 4.8, cy - 2.8, 9.6, 6.6, 1.5, color);
                self.fill_round_rect(cx - 4.8, cy - 4.2, 4.5, 2.2, 0.9, color);
            }
            AppIconKind::WhatsApp => {
                self.stroke_circle(cx, cy, 4.5, 1.4, color);
                self.draw_line(cx - 3.3, cy + 3.3, cx - 4.7, cy + 4.8, 1.4, color);
                self.fill_circle(cx, cy, 1.4, color);
            }
            AppIconKind::VsCode => {
                self.draw_line(cx - 1.5, cy - 3.4, cx - 4.5, cy, 1.4, color);
                self.draw_line(cx - 4.5, cy, cx - 1.5, cy + 3.4, 1.4, color);
                self.draw_line(cx + 1.5, cy - 3.4, cx + 4.5, cy, 1.4, color);
                self.draw_line(cx + 4.5, cy, cx + 1.5, cy + 3.4, 1.4, color);
            }
            AppIconKind::Terminal => {
                self.stroke_round_rect(cx - 4.8, cy - 3.8, 9.6, 7.6, 1.5, 1.3, color);
                self.draw_line(cx - 3.0, cy - 1.5, cx - 1.1, cy, 1.3, color);
                self.draw_line(cx - 1.1, cy, cx - 3.0, cy + 1.5, 1.3, color);
                self.draw_line(cx, cy + 1.5, cx + 3.0, cy + 1.5, 1.3, color);
            }
            AppIconKind::Spotify => {
                self.fill_circle(cx, cy, 4.7, color);
                let dark = rgba(10, 15, 28, 1.0);
                self.draw_line(cx - 2.4, cy - 1.1, cx + 2.4, cy - 0.8, 1.2, dark);
                self.draw_line(cx - 1.9, cy + 0.8, cx + 1.9, cy + 1.1, 1.2, dark);
            }
            AppIconKind::Notes => {
                self.stroke_round_rect(cx - 3.8, cy - 4.5, 7.6, 9.0, 1.5, 1.3, color);
                self.draw_line(cx - 1.8, cy - 1.1, cx + 1.8, cy - 1.1, 1.2, color);
                self.draw_line(cx - 1.8, cy + 1.5, cx + 1.1, cy + 1.5, 1.2, color);
            }
            AppIconKind::Monogram(ch) => {
                self.stroke_round_rect(cx - 4.6, cy - 4.6, 9.2, 9.2, 2.2, 1.2, color);
                let mut buf = [0u8; 4];
                let s = ch.encode_utf8(&mut buf);
                self.draw_text(
                    s,
                    cx - 5.0,
                    cy - 5.0,
                    10.0,
                    10.0,
                    &self.fmt_small,
                    TextAlign::Center,
                    color,
                );
            }
        }
    }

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
            self.icon_cache.borrow_mut().insert(key.clone(), (bmp, retry_ts));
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

        self.draw_app_icon(tab.icon, cx, cy, fallback_color);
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

    pub fn draw_window_preview(
        &self,
        hwnd_raw: isize,
        x: f32,
        y: f32,
        box_w: f32,
        box_h: f32,
    ) -> bool {
        let hwnd = HWND(hwnd_raw as *mut c_void);
        let (valid, minimized) = unsafe {
            (IsWindow(hwnd).as_bool(), IsIconic(hwnd).as_bool())
        };
        if !valid {
            self.preview_cache.borrow_mut().remove(&hwnd_raw);
            return false;
        }

        let now = Instant::now();
        let cached_fresh = {
            let cache = self.preview_cache.borrow();
            cache
                .get(&hwnd_raw)
                .map(|(ts, _, _, _)| minimized || now.duration_since(*ts) < Duration::from_millis(450))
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
                let dst_h = ((340.0 * (win_h as f32 / win_w as f32)).round() as i32).clamp(110, 220);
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
                if let Ok(dst_bmp) = CreateDIBSection(dst_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                    let old_dst = SelectObject(dst_dc, HGDIOBJ(dst_bmp.0));
                    let _ = SetStretchBltMode(dst_dc, HALFTONE);
                    let _ = StretchBlt(
                        dst_dc,
                        0,
                        0,
                        dst_w,
                        dst_h,
                        src_dc,
                        0,
                        0,
                        win_w,
                        win_h,
                        SRCCOPY,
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
                                    if let Ok(d2d) = self.dc_rt.CreateBitmapFromWicBitmap(&conv, None) {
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

fn resolve_exe_path(launch_cmd: &str, exe_name: &str) -> Option<String> {
    if std::path::Path::new(launch_cmd).exists() {
        return Some(launch_cmd.to_string());
    }
    let low = exe_name.to_ascii_lowercase();
    let known: &[&str] = match low.as_str() {
        "chrome.exe" => &[
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        ],
        "code.exe" => &[r"C:\Program Files\Microsoft VS Code\Code.exe"],
        "msedge.exe" => &[
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        ],
        "brave.exe" => &[
            r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe",
            r"C:\Program Files (x86)\BraveSoftware\Brave-Browser\Application\brave.exe",
        ],
        "firefox.exe" => &[
            r"C:\Program Files\Mozilla Firefox\firefox.exe",
            r"C:\Program Files (x86)\Mozilla Firefox\firefox.exe",
        ],
        _ => &[],
    };
    for p in known {
        if std::path::Path::new(p).exists() {
            return Some((*p).to_string());
        }
    }
    if low == "code.exe" {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let p = std::path::PathBuf::from(local)
                .join(r"Programs\Microsoft VS Code\Code.exe");
            if p.exists() {
                return Some(p.to_string_lossy().to_string());
            }
        }
    } else if low == "discord.exe" {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let root = std::path::PathBuf::from(local).join("Discord");
            if let Ok(entries) = std::fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let candidate = entry.path().join("Discord.exe");
                    if candidate.exists() {
                        return Some(candidate.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    // Try PATH lookup (handles explorer.exe, notepad.exe, wt.exe, etc.)
    let exe_w: Vec<u16> = exe_name.encode_utf16().chain(Some(0)).collect();
    let mut buf = [0u16; MAX_PATH as usize];
    unsafe {
        let len = SearchPathW(
            PCWSTR::null(),
            PCWSTR(exe_w.as_ptr()),
            PCWSTR::null(),
            Some(&mut buf),
            None,
        );
        if len > 0 && (len as usize) < buf.len() {
            return Some(String::from_utf16_lossy(&buf[..len as usize]));
        }
    }
    None
}
