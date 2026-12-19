use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

use crate::state::AppIconKind;
use crate::ui::canvas::{rgba, LayeredCanvas, TextAlign};

pub fn draw_gear_icon(canvas: &LayeredCanvas, cx: f32, cy: f32, color: D2D1_COLOR_F) {
    canvas.stroke_circle(cx, cy, 3.2, 1.4, color);
    for i in 0..6 {
        let ang = (i as f32) * (std::f32::consts::PI / 3.0);
        let x1 = cx + ang.cos() * 3.8;
        let y1 = cy + ang.sin() * 3.8;
        let x2 = cx + ang.cos() * 5.4;
        let y2 = cy + ang.sin() * 5.4;
        canvas.draw_line(x1, y1, x2, y2, 1.5, color);
    }
}

pub fn draw_pin_icon(canvas: &LayeredCanvas, cx: f32, cy: f32, pinned: bool, color: D2D1_COLOR_F) {
    if pinned {
        // Upright locked pushpin
        canvas.draw_line(cx - 3.0, cy - 4.2, cx + 3.0, cy - 4.2, 1.6, color);
        canvas.draw_line(cx - 2.0, cy - 4.2, cx - 2.6, cy + 0.5, 1.4, color);
        canvas.draw_line(cx + 2.0, cy - 4.2, cx + 2.6, cy + 0.5, 1.4, color);
        canvas.draw_line(cx - 4.2, cy + 0.5, cx + 4.2, cy + 0.5, 1.6, color);
        canvas.draw_line(cx, cy + 0.5, cx, cy + 5.0, 1.6, color);
    } else {
        // Tilted unpinned / auto-hide indicator
        canvas.draw_line(cx - 0.5, cy - 4.5, cx + 4.0, cy, 1.5, color);
        canvas.draw_line(cx - 2.5, cy - 1.5, cx + 1.5, cy + 2.5, 1.5, color);
        canvas.draw_line(cx - 0.5, cy + 0.5, cx - 4.2, cy + 4.2, 1.5, color);
    }
}

pub fn draw_music_note(canvas: &LayeredCanvas, cx: f32, cy: f32, color: D2D1_COLOR_F) {
    canvas.fill_circle(cx - 1.5, cy + 2.5, 2.0, color);
    canvas.draw_line(cx + 0.3, cy + 2.5, cx + 0.3, cy - 3.6, 1.6, color);
    canvas.draw_line(cx + 0.3, cy - 3.6, cx + 3.6, cy - 2.6, 1.6, color);
}

pub fn draw_sun_icon(canvas: &LayeredCanvas, cx: f32, cy: f32, color: D2D1_COLOR_F) {
    canvas.stroke_circle(cx, cy, 2.6, 1.4, color);
    for a in 0..8 {
        let ang = (a as f32) * std::f32::consts::FRAC_PI_4;
        let x1 = cx + ang.cos() * 4.2;
        let y1 = cy + ang.sin() * 4.2;
        let x2 = cx + ang.cos() * 5.6;
        let y2 = cy + ang.sin() * 5.6;
        canvas.draw_line(x1, y1, x2, y2, 1.2, color);
    }
}

pub fn draw_speaker_icon(
    canvas: &LayeredCanvas,
    cx: f32,
    cy: f32,
    muted: bool,
    color: D2D1_COLOR_F,
) {
    canvas.fill_round_rect(cx - 4.5, cy - 2.0, 2.8, 4.0, 0.8, color);
    canvas.draw_line(cx - 1.7, cy - 2.0, cx + 1.2, cy - 4.0, 1.4, color);
    canvas.draw_line(cx + 1.2, cy - 4.0, cx + 1.2, cy + 4.0, 1.4, color);
    canvas.draw_line(cx + 1.2, cy + 4.0, cx - 1.7, cy + 2.0, 1.4, color);
    if muted {
        let err = rgba(251, 113, 133, 1.0);
        canvas.draw_line(cx + 2.8, cy - 2.0, cx + 6.0, cy + 2.0, 1.4, err);
        canvas.draw_line(cx + 6.0, cy - 2.0, cx + 2.8, cy + 2.0, 1.4, err);
    } else {
        canvas.draw_line(cx + 3.2, cy - 2.0, cx + 4.2, cy, 1.2, color);
        canvas.draw_line(cx + 4.2, cy, cx + 3.2, cy + 2.0, 1.2, color);
    }
}

pub fn draw_wifi_icon(canvas: &LayeredCanvas, cx: f32, cy: f32, color: D2D1_COLOR_F) {
    canvas.fill_circle(cx, cy + 2.2, 1.3, color);
    canvas.draw_line(cx - 3.0, cy - 0.3, cx, cy - 1.6, 1.3, color);
    canvas.draw_line(cx, cy - 1.6, cx + 3.0, cy - 0.3, 1.3, color);
    canvas.draw_line(cx - 5.2, cy - 2.8, cx, cy - 4.6, 1.3, color);
    canvas.draw_line(cx, cy - 4.6, cx + 5.2, cy - 2.8, 1.3, color);
}

pub fn draw_wifi_signal_bars(
    canvas: &LayeredCanvas,
    x: f32,
    y: f32,
    pct: u32,
    col: D2D1_COLOR_F,
    dim: D2D1_COLOR_F,
) {
    let bars = if pct >= 75 {
        4
    } else if pct >= 50 {
        3
    } else if pct >= 25 {
        2
    } else {
        1
    };
    for i in 0..4 {
        let h = 3.0 + i as f32 * 3.0;
        let bx = x + i as f32 * 4.0;
        let by = y + (12.0 - h);
        canvas.fill_round_rect(bx, by, 2.5, h, 1.0, if i < bars { col } else { dim });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_battery_icon(
    canvas: &LayeredCanvas,
    x: f32,
    y: f32,
    pct: u8,
    charging: bool,
    color: D2D1_COLOR_F,
    plug_color: D2D1_COLOR_F,
    bg_cutout: D2D1_COLOR_F,
) {
    canvas.stroke_round_rect(x, y, 13.0, 8.0, 1.8, 1.3, color);
    canvas.fill_round_rect(x + 13.4, y + 2.2, 1.6, 3.6, 0.7, color);
    let fill_w = ((pct as f32 / 100.0) * 9.5).max(1.5);
    canvas.fill_round_rect(x + 1.8, y + 1.8, fill_w, 4.4, 0.8, color);
    if charging {
        // Subtle cutout halo + Windows taskbar-style AC plug overlay on the left edge
        canvas.fill_round_rect(x - 1.4, y - 1.2, 6.6, 10.0, 1.6, bg_cutout);
        // Two prongs pointing up
        canvas.draw_line(x + 0.6, y - 0.8, x + 0.6, y + 1.6, 1.15, plug_color);
        canvas.draw_line(x + 3.2, y - 0.8, x + 3.2, y + 1.6, 1.15, plug_color);
        // Plug body
        canvas.fill_round_rect(x - 0.2, y + 1.5, 4.2, 3.7, 1.2, plug_color);
        // Cord stem pointing down
        canvas.draw_line(x + 1.9, y + 5.2, x + 1.9, y + 7.7, 1.2, plug_color);
    }
}

pub fn draw_recycle_bin_icon(
    canvas: &LayeredCanvas,
    cx: f32,
    cy: f32,
    has_items: bool,
    color: D2D1_COLOR_F,
) {
    // Handle & lid
    canvas.draw_line(cx - 2.0, cy - 5.2, cx + 2.0, cy - 5.2, 1.3, color);
    canvas.draw_line(cx - 4.8, cy - 3.6, cx + 4.8, cy - 3.6, 1.4, color);
    // Bucket body
    canvas.draw_line(cx - 3.8, cy - 3.6, cx - 3.0, cy + 4.8, 1.3, color);
    canvas.draw_line(cx + 3.8, cy - 3.6, cx + 3.0, cy + 4.8, 1.3, color);
    canvas.draw_line(cx - 3.0, cy + 4.8, cx + 3.0, cy + 4.8, 1.4, color);
    // Vertical ribs
    if has_items {
        canvas.draw_line(cx - 1.2, cy - 1.8, cx - 1.0, cy + 3.0, 1.1, color);
        canvas.draw_line(cx + 1.2, cy - 1.8, cx + 1.0, cy + 3.0, 1.1, color);
    } else {
        canvas.draw_line(cx, cy - 1.8, cx, cy + 3.0, 1.1, color);
    }
}

pub fn draw_app_icon_glyph(
    canvas: &LayeredCanvas,
    kind: AppIconKind,
    cx: f32,
    cy: f32,
    color: D2D1_COLOR_F,
) {
    match kind {
        AppIconKind::Chrome => {
            canvas.stroke_circle(cx, cy, 4.6, 1.4, color);
            canvas.fill_circle(cx, cy, 1.7, color);
        }
        AppIconKind::Explorer => {
            canvas.fill_round_rect(cx - 4.8, cy - 2.8, 9.6, 6.6, 1.5, color);
            canvas.fill_round_rect(cx - 4.8, cy - 4.2, 4.5, 2.2, 0.9, color);
        }
        AppIconKind::WhatsApp => {
            canvas.stroke_circle(cx, cy, 4.5, 1.4, color);
            canvas.draw_line(cx - 3.3, cy + 3.3, cx - 4.7, cy + 4.8, 1.4, color);
            canvas.fill_circle(cx, cy, 1.4, color);
        }
        AppIconKind::VsCode => {
            canvas.draw_line(cx - 1.5, cy - 3.4, cx - 4.5, cy, 1.4, color);
            canvas.draw_line(cx - 4.5, cy, cx - 1.5, cy + 3.4, 1.4, color);
            canvas.draw_line(cx + 1.5, cy - 3.4, cx + 4.5, cy, 1.4, color);
            canvas.draw_line(cx + 4.5, cy, cx + 1.5, cy + 3.4, 1.4, color);
        }
        AppIconKind::Terminal => {
            canvas.stroke_round_rect(cx - 4.8, cy - 3.8, 9.6, 7.6, 1.5, 1.3, color);
            canvas.draw_line(cx - 3.0, cy - 1.5, cx - 1.1, cy, 1.3, color);
            canvas.draw_line(cx - 1.1, cy, cx - 3.0, cy + 1.5, 1.3, color);
            canvas.draw_line(cx, cy + 1.5, cx + 3.0, cy + 1.5, 1.3, color);
        }
        AppIconKind::Spotify => {
            canvas.fill_circle(cx, cy, 4.7, color);
            let dark = rgba(10, 15, 28, 1.0);
            canvas.draw_line(cx - 2.4, cy - 1.1, cx + 2.4, cy - 0.8, 1.2, dark);
            canvas.draw_line(cx - 1.9, cy + 0.8, cx + 1.9, cy + 1.1, 1.2, dark);
        }
        AppIconKind::Notes => {
            canvas.stroke_round_rect(cx - 3.8, cy - 4.5, 7.6, 9.0, 1.5, 1.3, color);
            canvas.draw_line(cx - 1.8, cy - 1.1, cx + 1.8, cy - 1.1, 1.2, color);
            canvas.draw_line(cx - 1.8, cy + 1.5, cx + 1.1, cy + 1.5, 1.2, color);
        }
        AppIconKind::Monogram(ch) => {
            canvas.stroke_round_rect(cx - 4.6, cy - 4.6, 9.2, 9.2, 2.2, 1.2, color);
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            canvas.draw_text(
                s,
                cx - 5.0,
                cy - 5.0,
                10.0,
                10.0,
                &canvas.fmt_small,
                TextAlign::Center,
                color,
            );
        }
    }
}
