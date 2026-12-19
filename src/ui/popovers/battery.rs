use std::time::Instant;

use crate::state::{AppState, HitAction, PopoverAction, PowerMode, RectF};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};

pub(super) fn render_battery_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.95);
    let muted_col = rgb_a(theme.muted_rgb, 0.86);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let bat_col =
        if state.battery.percent <= 20 && !state.battery.charging && state.battery.has_battery {
            rgba(251, 113, 133, 1.0)
        } else if state.battery.percent <= 35 && !state.battery.charging && state.battery.has_battery
        {
            if theme.is_light {
                rgba(217, 119, 6, 1.0)
            } else {
                rgba(251, 191, 36, 1.0)
            }
        } else if theme.is_light {
            rgba(22, 163, 74, 1.0)
        } else {
            rgba(163, 230, 53, 1.0)
        };
    let status = if !state.battery.has_battery {
        "AC Power (Desktop)".to_string()
    } else if state.battery.charging {
        format!("Battery {}% · Charging", state.battery.percent)
    } else if let Some(secs) = state.battery.remaining_secs {
        let hrs = secs / 3600;
        let mins = (secs % 3600) / 60;
        format!("Battery {}% · {}h {}m left", state.battery.percent, hrs, mins)
    } else {
        format!("Battery {}%", state.battery.percent)
    };

    canvas.draw_text(
        &status,
        18.0,
        16.0,
        w - 36.0,
        22.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        bat_col,
    );
    canvas.draw_text(
        "Windows Power Mode",
        18.0,
        44.0,
        w - 36.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    let pill_w = w - 36.0;
    canvas.fill_round_rect(18.0, 68.0, pill_w, 34.0, 17.0, chip_col);
    let seg_w = (pill_w - 8.0) / 3.0;
    let modes = [
        (PowerMode::Saver, "Saver"),
        (PowerMode::Balanced, "Balanced"),
        (PowerMode::Turbo, "Turbo"),
    ];

    for (i, (mode, label)) in modes.iter().enumerate() {
        let r = RectF {
            x: 22.0 + i as f32 * seg_w,
            y: 72.0,
            w: seg_w,
            h: 26.0,
        };
        let active = state.battery.power_mode == *mode;
        if active {
            canvas.fill_round_rect(r.x, r.y, r.w, r.h, 13.0, accent_col);
        }
        canvas.draw_text(
            label,
            r.x,
            r.y,
            r.w,
            r.h,
            &canvas.fmt_semi,
            TextAlign::Center,
            if active {
                rgb_a(theme.dark_on_accent, 1.0)
            } else {
                text_col
            },
        );
        state.popover_actions.push(HitAction {
            rect: r,
            action: PopoverAction::SetPowerMode(*mode),
        });
    }
}

pub(super) fn render_battery_alert_popover(
    canvas: &LayeredCanvas,
    state: &mut AppState,
    w: f32,
    h: f32,
) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.86);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let pct = state.battery.percent;
    let is_crit = pct <= 20;
    let tone_rgb = if is_crit {
        (251, 113, 133)
    } else if theme.is_light {
        (217, 119, 6)
    } else {
        (251, 191, 36)
    };
    let tone_col = rgb_a(tone_rgb, 1.0);

    // Warning border & top rim override
    canvas.stroke_round_rect(
        2.0,
        2.0,
        w - 4.0,
        h - 4.0,
        theme.card_radius.min(20.0),
        1.2,
        rgb_a(tone_rgb, 0.62),
    );
    canvas.draw_line(24.0, 3.2, w - 24.0, 3.2, 1.8, rgb_a(tone_rgb, 0.90));

    // Left battery icon badge
    let bx = 14.0;
    let by = 16.0;
    let bsz = 34.0;
    canvas.fill_round_rect(bx, by, bsz, bsz, 10.0, rgb_a(tone_rgb, 0.16));
    canvas.stroke_round_rect(bx, by, bsz, bsz, 10.0, 1.0, rgb_a(tone_rgb, 0.42));
    let ix = bx + 9.5;
    let iy = by + 12.5;
    canvas.stroke_round_rect(ix, iy, 14.0, 9.0, 2.0, 1.4, tone_col);
    canvas.fill_round_rect(ix + 14.4, iy + 2.5, 1.8, 4.0, 0.8, tone_col);
    let fw = ((pct as f32 / 100.0) * 10.0).max(2.0);
    canvas.fill_round_rect(ix + 2.0, iy + 2.0, fw, 5.0, 0.8, tone_col);

    // Headline + Subtitle
    let title = if is_crit {
        format!("Critical Battery · {}%", pct)
    } else {
        format!("Low Battery · {}%", pct)
    };
    let sub = if is_crit {
        "Plug in your charger right away"
    } else {
        "Consider plugging in soon"
    };
    canvas.draw_text(
        &title,
        58.0,
        16.0,
        w - 128.0,
        17.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        tone_col,
    );
    canvas.draw_text(
        sub,
        58.0,
        34.0,
        w - 128.0,
        15.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    // Quick Power Saver button
    let saver_active = state.battery.power_mode == PowerMode::Saver;
    let btn_r = RectF {
        x: w - 68.0,
        y: 20.0,
        w: 54.0,
        h: 26.0,
    };
    canvas.fill_round_rect(
        btn_r.x,
        btn_r.y,
        btn_r.w,
        btn_r.h,
        13.0,
        if saver_active { accent_col } else { chip_col },
    );
    if !saver_active {
        canvas.stroke_round_rect(
            btn_r.x,
            btn_r.y,
            btn_r.w,
            btn_r.h,
            13.0,
            1.0,
            rgba_t(theme.border_rgba),
        );
    }
    canvas.draw_text(
        if saver_active { "Saved" } else { "Saver" },
        btn_r.x,
        btn_r.y,
        btn_r.w,
        btn_r.h,
        &canvas.fmt_small,
        TextAlign::Center,
        if saver_active {
            rgb_a(theme.dark_on_accent, 1.0)
        } else {
            text_col
        },
    );
    state.popover_actions.push(HitAction {
        rect: btn_r,
        action: PopoverAction::SetPowerMode(PowerMode::Saver),
    });

    // Thin auto-dismiss countdown progress bar
    let frac = match (state.bat_alert_started_at, state.bat_alert_deadline) {
        (Some(start), Some(end)) => {
            let total = end.saturating_duration_since(start).as_secs_f32().max(0.1);
            let rem = end.saturating_duration_since(Instant::now()).as_secs_f32();
            (rem / total).clamp(0.0, 1.0)
        }
        _ => 1.0,
    };
    let bar_x = 18.0;
    let bar_w = w - 36.0;
    let bar_y = h - 10.0;
    canvas.fill_round_rect(bar_x, bar_y, bar_w, 3.0, 1.5, chip_col);
    if frac > 0.01 {
        canvas.fill_round_rect(bar_x, bar_y, (bar_w * frac).max(3.0), 3.0, 1.5, tone_col);
    }
}
