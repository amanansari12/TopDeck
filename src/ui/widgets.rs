use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

use crate::state::{HitAction, PopoverAction, RectF, ResolvedTheme};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};

pub fn draw_themed_slider(
    canvas: &LayeredCanvas,
    rect: &RectF,
    frac: f32,
    track: D2D1_COLOR_F,
    accent: D2D1_COLOR_F,
) {
    let clamped = frac.clamp(0.0, 1.0);
    let track_y = rect.y + rect.h * 0.5 - 4.0;
    canvas.fill_round_rect(rect.x, track_y, rect.w, 8.0, 4.0, track);
    if clamped > 0.001 {
        let fill_w = (rect.w * clamped).max(8.0).min(rect.w);
        canvas.fill_round_rect(rect.x, track_y, fill_w, 8.0, 4.0, accent);
    }
    let thumb_x = rect.x + rect.w * clamped;
    canvas.fill_circle(thumb_x, rect.y + rect.h * 0.5, 7.5, rgba(255, 255, 255, 1.0));
    canvas.stroke_circle(thumb_x, rect.y + rect.h * 0.5, 7.5, 1.5, accent);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_toggle_row(
    canvas: &LayeredCanvas,
    actions: &mut Vec<HitAction>,
    theme: &ResolvedTheme,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    desc: &str,
    on: bool,
    action: PopoverAction,
) {
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.86);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let track_col = rgba_t(theme.track_rgba);

    canvas.fill_round_rect(x, y, w, h, 12.0, chip_col);
    canvas.stroke_round_rect(x, y, w, h, 12.0, 1.0, rgba_t(theme.border_rgba));
    if h >= 44.0 {
        canvas.draw_text(
            title,
            x + 14.0,
            y + 7.0,
            w - 80.0,
            18.0,
            &canvas.fmt_semi,
            TextAlign::Left,
            text_col,
        );
        canvas.draw_text(
            desc,
            x + 14.0,
            y + 25.0,
            w - 80.0,
            16.0,
            &canvas.fmt_small,
            TextAlign::Left,
            muted_col,
        );
    } else {
        canvas.draw_text(
            title,
            x + 14.0,
            y,
            160.0,
            h,
            &canvas.fmt_semi,
            TextAlign::Left,
            text_col,
        );
        canvas.draw_text(
            desc,
            x + 178.0,
            y,
            w - 244.0,
            h,
            &canvas.fmt_small,
            TextAlign::Left,
            muted_col,
        );
    }

    let sw_w = 38.0;
    let sw_h = 20.0;
    let sw_x = x + w - sw_w - 14.0;
    let sw_y = y + (h - sw_h) * 0.5;
    canvas.fill_round_rect(
        sw_x,
        sw_y,
        sw_w,
        sw_h,
        10.0,
        if on { accent_col } else { track_col },
    );
    let knob_x = if on {
        sw_x + sw_w - 10.0
    } else {
        sw_x + 10.0
    };
    canvas.fill_circle(
        knob_x,
        sw_y + sw_h * 0.5,
        7.5,
        if on {
            rgb_a(theme.dark_on_accent, 1.0)
        } else {
            rgba(255, 255, 255, 0.92)
        },
    );

    actions.push(HitAction {
        rect: RectF { x, y, w, h },
        action,
    });
}

pub fn push_clipped_hit(
    actions: &mut Vec<HitAction>,
    rect: RectF,
    action: PopoverAction,
    min_y: f32,
    max_y: f32,
) {
    let y1 = rect.y.max(min_y);
    let y2 = (rect.y + rect.h).min(max_y);
    if y2 > y1 + 1.0 {
        actions.push(HitAction {
            rect: RectF {
                x: rect.x,
                y: y1,
                w: rect.w,
                h: y2 - y1,
            },
            action,
        });
    }
}

pub fn draw_scrollbar(
    canvas: &LayeredCanvas,
    w: f32,
    list_top: f32,
    viewport_h: f32,
    content_h: f32,
    scroll_y: f32,
    max_scroll: f32,
    track_col: D2D1_COLOR_F,
    accent_rgb: (u8, u8, u8),
) {
    if max_scroll <= 0.5 {
        return;
    }
    let track_h = viewport_h - 6.0;
    let sb_x = w - 8.5;
    let sb_y = list_top + 2.0;
    canvas.fill_round_rect(sb_x, sb_y, 3.5, track_h, 1.8, track_col);
    let thumb_h = ((viewport_h / content_h) * track_h).clamp(24.0, track_h);
    let thumb_y = sb_y + (scroll_y / max_scroll) * (track_h - thumb_h);
    canvas.fill_round_rect(sb_x, thumb_y, 3.5, thumb_h, 1.8, rgb_a(accent_rgb, 0.72));
}
