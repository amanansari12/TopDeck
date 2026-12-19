use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::time::Instant;

use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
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
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
    HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, IWICImagingFactory};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

use crate::state::ResolvedTheme;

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

pub(super) type IconCacheMap = RefCell<HashMap<String, (Option<ID2D1Bitmap>, Option<Instant>)>>;
pub(super) type PreviewCacheMap = RefCell<HashMap<isize, (Instant, ID2D1Bitmap, f32, f32)>>;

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
    pub(super) wic_factory: Option<IWICImagingFactory>,
    solid_brush: Option<ID2D1SolidColorBrush>,
    pub(super) icon_cache: IconCacheMap,
    pub(super) preview_cache: PreviewCacheMap,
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

            let dwrite_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            let make_fmt = |family, weight, size| -> windows::core::Result<IDWriteTextFormat> {
                let fmt = dwrite_factory.CreateTextFormat(
                    family,
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("en-US"),
                )?;
                let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                Ok(fmt)
            };

            let fmt_regular = make_fmt(w!("Segoe UI"), DWRITE_FONT_WEIGHT_NORMAL, 12.5)?;
            let fmt_semi = make_fmt(w!("Segoe UI"), DWRITE_FONT_WEIGHT_SEMI_BOLD, 12.5)?;
            let fmt_bold = make_fmt(w!("Segoe UI"), DWRITE_FONT_WEIGHT_BOLD, 14.0)?;
            let fmt_title = make_fmt(w!("Segoe UI"), DWRITE_FONT_WEIGHT_BOLD, 15.5)?;
            let fmt_small = make_fmt(w!("Segoe UI"), DWRITE_FONT_WEIGHT_NORMAL, 11.0)?;
            let fmt_mono = make_fmt(w!("Consolas"), DWRITE_FONT_WEIGHT_SEMI_BOLD, 12.0)?;
            let fmt_bar = make_fmt(w!("Segoe UI"), DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.5)?;
            let fmt_bar_mono = make_fmt(w!("Consolas"), DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.0)?;
            let fmt_cyber = make_fmt(w!("Cascadia Mono"), DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.0)?;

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
            let Ok(new_bmp) =
                CreateDIBSection(self.mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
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

    #[allow(clippy::too_many_arguments)]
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
}
