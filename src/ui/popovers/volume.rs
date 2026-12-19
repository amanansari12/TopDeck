use crate::state::{AppState, HitAction, PopoverAction, RectF};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::format::truncate_str;
use crate::ui::widgets::draw_themed_slider;

pub(super) fn render_volume_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.95);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let track_col = rgba_t(theme.track_rgba);
    canvas.draw_text(
        "System Volume",
        18.0,
        14.0,
        140.0,
        20.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    let val = if state.audio.muted {
        "Muted".to_string()
    } else {
        format!("{}%", state.audio.volume_pct)
    };
    canvas.draw_text(
        &val,
        w - 82.0,
        14.0,
        64.0,
        20.0,
        &canvas.fmt_mono,
        TextAlign::Right,
        accent_col,
    );

    let slider = RectF {
        x: 18.0,
        y: 44.0,
        w: w - 36.0,
        h: 22.0,
    };
    draw_themed_slider(
        canvas,
        &slider,
        state.audio.volume_pct as f32 / 100.0,
        track_col,
        accent_col,
    );
    state.popover_actions.push(HitAction {
        rect: slider,
        action: PopoverAction::VolumeSlider,
    });

    let muted_col = rgb_a(theme.muted_rgb, 0.86);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let border_col = rgba_t(theme.border_rgba);
    let accent2_col = rgb_a(theme.accent2_rgb, 1.0);
    let mute_btn = RectF {
        x: 18.0,
        y: 76.0,
        w: w - 36.0,
        h: 26.0,
    };
    canvas.fill_round_rect(
        mute_btn.x,
        mute_btn.y,
        mute_btn.w,
        mute_btn.h,
        13.0,
        if state.audio.muted {
            rgba(244, 63, 94, 0.88)
        } else {
            chip_col
        },
    );
    if !state.audio.muted {
        canvas.stroke_round_rect(
            mute_btn.x,
            mute_btn.y,
            mute_btn.w,
            mute_btn.h,
            13.0,
            1.0,
            border_col,
        );
    }
    canvas.draw_text(
        if state.audio.muted {
            "Unmute Master Audio"
        } else {
            "Mute Master Audio"
        },
        mute_btn.x,
        mute_btn.y,
        mute_btn.w,
        mute_btn.h,
        &canvas.fmt_semi,
        TextAlign::Center,
        if state.audio.muted {
            rgba(255, 255, 255, 0.98)
        } else {
            text_col
        },
    );
    state.popover_actions.push(HitAction {
        rect: mute_btn,
        action: PopoverAction::ToggleMute,
    });

    if !state.audio.sessions.is_empty() {
        canvas.draw_line(18.0, 109.0, w - 18.0, 109.0, 1.0, border_col);
        canvas.draw_text(
            "App Volume Mixer",
            18.0,
            114.0,
            160.0,
            16.0,
            &canvas.fmt_small,
            TextAlign::Left,
            muted_col,
        );

        let sessions: Vec<_> = state.audio.sessions.iter().take(5).cloned().collect();
        for (idx, sess) in sessions.iter().enumerate() {
            let ry = 134.0 + idx as f32 * 44.0;
            let mut label_x = 18.0;
            if sess.active {
                canvas.fill_circle(22.0, ry + 8.0, 3.0, accent2_col);
                label_x = 30.0;
            }
            canvas.draw_text(
                &truncate_str(&sess.label, 16),
                label_x,
                ry,
                140.0,
                16.0,
                &canvas.fmt_small,
                TextAlign::Left,
                text_col,
            );

            let pct_label = if sess.muted {
                "Muted".to_string()
            } else {
                format!("{}%", sess.volume_pct)
            };
            canvas.draw_text(
                &pct_label,
                w - 94.0,
                ry,
                42.0,
                16.0,
                &canvas.fmt_small,
                TextAlign::Right,
                if sess.muted {
                    rgba(225, 29, 72, 0.95)
                } else {
                    muted_col
                },
            );

            let app_mute = RectF {
                x: w - 44.0,
                y: ry - 1.0,
                w: 26.0,
                h: 18.0,
            };
            canvas.fill_round_rect(
                app_mute.x,
                app_mute.y,
                app_mute.w,
                app_mute.h,
                6.0,
                if sess.muted {
                    rgba(244, 63, 94, 0.85)
                } else {
                    chip_col
                },
            );
            canvas.draw_text(
                if sess.muted { "🔇" } else { "🔊" },
                app_mute.x,
                app_mute.y,
                app_mute.w,
                app_mute.h,
                &canvas.fmt_small,
                TextAlign::Center,
                if sess.muted {
                    rgba(255, 255, 255, 0.96)
                } else {
                    text_col
                },
            );
            state.popover_actions.push(HitAction {
                rect: app_mute,
                action: PopoverAction::ToggleAppMute(idx),
            });

            let app_slider = RectF {
                x: 18.0,
                y: ry + 18.0,
                w: w - 36.0,
                h: 18.0,
            };
            let fill = if sess.muted {
                rgba(244, 63, 94, 0.65)
            } else if sess.active {
                accent2_col
            } else {
                accent_col
            };
            draw_themed_slider(
                canvas,
                &app_slider,
                if sess.muted {
                    0.0
                } else {
                    sess.volume_pct as f32 / 100.0
                },
                track_col,
                fill,
            );
            state.popover_actions.push(HitAction {
                rect: app_slider,
                action: PopoverAction::AppVolumeSlider(idx),
            });
        }
    }
}
