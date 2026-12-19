use crate::state::{AppState, HitAction, PopoverAction, RectF};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::widgets::draw_themed_slider;

pub(super) fn render_brightness_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.95);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let track_col = rgba_t(theme.track_rgba);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    canvas.draw_text(
        "Display Brightness",
        18.0,
        14.0,
        160.0,
        20.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        &format!("{}%", state.brightness.level_pct),
        w - 72.0,
        14.0,
        54.0,
        20.0,
        &canvas.fmt_mono,
        TextAlign::Right,
        if theme.is_light {
            rgba(217, 119, 6, 1.0)
        } else {
            rgba(252, 211, 77, 1.0)
        },
    );

    let slider = RectF {
        x: 18.0,
        y: 44.0,
        w: w - 36.0,
        h: 22.0,
    };
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    draw_themed_slider(
        canvas,
        &slider,
        (state.brightness.level_pct as f32 - 10.0) / 90.0,
        track_col,
        accent_col,
    );
    state.popover_actions.push(HitAction {
        rect: slider,
        action: PopoverAction::BrightnessSlider,
    });

    let nl_row = RectF {
        x: 18.0,
        y: 74.0,
        w: w - 36.0,
        h: 30.0,
    };
    let nl_on = state.brightness.night_light;
    canvas.fill_round_rect(nl_row.x, nl_row.y, nl_row.w, nl_row.h, 12.0, chip_col);
    canvas.stroke_round_rect(
        nl_row.x,
        nl_row.y,
        nl_row.w,
        nl_row.h,
        12.0,
        1.0,
        if nl_on {
            rgb_a(theme.accent_rgb, 0.42)
        } else {
            rgba_t(theme.border_rgba)
        },
    );
    canvas.draw_text(
        if nl_on {
            "Night Light · On"
        } else {
            "Night Light · Off"
        },
        nl_row.x + 12.0,
        nl_row.y,
        nl_row.w - 64.0,
        nl_row.h,
        &canvas.fmt_semi,
        TextAlign::Left,
        if nl_on { text_col } else { muted_col },
    );
    let sw_w = 36.0;
    let sw_h = 18.0;
    let sw_x = nl_row.x + nl_row.w - sw_w - 8.0;
    let sw_y = nl_row.y + (nl_row.h - sw_h) * 0.5;
    canvas.fill_round_rect(
        sw_x,
        sw_y,
        sw_w,
        sw_h,
        9.0,
        if nl_on { accent_col } else { track_col },
    );
    let knob_x = if nl_on {
        sw_x + sw_w - 9.0
    } else {
        sw_x + 9.0
    };
    canvas.fill_circle(
        knob_x,
        sw_y + sw_h * 0.5,
        6.5,
        if nl_on {
            rgb_a(theme.dark_on_accent, 1.0)
        } else {
            rgba(255, 255, 255, 0.92)
        },
    );
    state.popover_actions.push(HitAction {
        rect: nl_row,
        action: PopoverAction::ToggleNightLight,
    });
}
