mod behavior;
mod modules;
mod style;
mod themes;

use crate::state::{AppState, HitAction, PopoverAction, RectF, SettingsTab};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};

pub const SETTINGS_W_DIP: f32 = 740.0;
pub const SETTINGS_H_DIP: f32 = 520.0;

pub fn render_settings_window(canvas: &LayeredCanvas, state: &mut AppState, w: f32, h: f32) {
    state.settings_actions.clear();

    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let border_col = rgba_t(theme.border_rgba);

    canvas.draw_settings_glass_surface(2.0, 2.0, w - 4.0, h - 4.0, 24.0, &theme);

    // Sidebar Panel (recessed matte depth)
    let side_w = 188.0;
    canvas.fill_round_rect(
        4.0,
        4.0,
        side_w,
        h - 8.0,
        20.0,
        if theme.is_light {
            rgba(15, 23, 42, 0.045)
        } else {
            rgba(0, 0, 0, 0.22)
        },
    );
    canvas.draw_line(side_w + 4.0, 12.0, side_w + 4.0, h - 12.0, 1.0, border_col);

    // Brand Header
    canvas.draw_text(
        "TopDeck Settings",
        20.0,
        18.0,
        side_w - 28.0,
        22.0,
        &canvas.fmt_title,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        "Theme & Layout Studio",
        20.0,
        40.0,
        side_w - 28.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );
    canvas.draw_line(18.0, 66.0, side_w - 6.0, 66.0, 1.0, border_col);

    let tabs = [
        (SettingsTab::Themes, "Themes & Glass"),
        (SettingsTab::Style, "Bar Style & Shape"),
        (SettingsTab::Modules, "Modules & Order"),
        (SettingsTab::Behavior, "Apps & System"),
    ];
    for (idx, (tab_kind, label)) in tabs.iter().enumerate() {
        let ty = 78.0 + idx as f32 * 42.0;
        let tr = RectF {
            x: 14.0,
            y: ty,
            w: side_w - 20.0,
            h: 34.0,
        };
        let active = state.settings_tab == *tab_kind;
        if active {
            canvas.fill_round_rect(tr.x, tr.y, tr.w, tr.h, 11.0, rgb_a(theme.accent_rgb, 0.22));
            canvas.stroke_round_rect(
                tr.x,
                tr.y,
                tr.w,
                tr.h,
                11.0,
                1.0,
                rgb_a(theme.accent_rgb, 0.50),
            );
        }
        canvas.draw_text(
            label,
            tr.x + 12.0,
            tr.y,
            tr.w - 20.0,
            tr.h,
            &canvas.fmt_semi,
            TextAlign::Left,
            if active { text_col } else { muted_col },
        );
        state.settings_actions.push(HitAction {
            rect: tr,
            action: PopoverAction::SettingsTabSelect(*tab_kind),
        });
    }

    // Close ('×') button top-right
    let close_r = RectF {
        x: w - 38.0,
        y: 16.0,
        w: 24.0,
        h: 24.0,
    };
    canvas.fill_circle(
        close_r.x + 12.0,
        close_r.y + 12.0,
        12.0,
        rgba(244, 63, 94, 0.22),
    );
    let xcx = close_r.x + 12.0;
    let xcy = close_r.y + 12.0;
    canvas.draw_line(
        xcx - 4.0,
        xcy - 4.0,
        xcx + 4.0,
        xcy + 4.0,
        1.6,
        rgba(251, 113, 133, 0.96),
    );
    canvas.draw_line(
        xcx + 4.0,
        xcy - 4.0,
        xcx - 4.0,
        xcy + 4.0,
        1.6,
        rgba(251, 113, 133, 0.96),
    );
    state.settings_actions.push(HitAction {
        rect: close_r,
        action: PopoverAction::SettingsClose,
    });

    // Right Content Body
    let bx = side_w + 22.0;
    let bw = w - bx - 22.0;

    match state.settings_tab {
        SettingsTab::Themes => themes::render_themes_tab(canvas, state, &theme, bx, bw),
        SettingsTab::Style => style::render_style_tab(canvas, state, &theme, bx, bw),
        SettingsTab::Modules => modules::render_modules_tab(canvas, state, &theme, bx, bw),
        SettingsTab::Behavior => behavior::render_behavior_tab(canvas, state, &theme, bx, bw),
    }

    // Footer Bar
    let fy = h - 46.0;
    canvas.draw_line(bx, fy - 8.0, bx + bw, fy - 8.0, 1.0, border_col);
    let summary = format!(
        "{} · {} · {}",
        state.settings.theme.display_name(),
        state.settings.style.display_name(),
        state.settings.position.display_name(),
    );
    canvas.draw_text(
        &summary,
        bx,
        fy,
        260.0,
        30.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    let reset_r = RectF {
        x: bx + bw - 216.0,
        y: fy,
        w: 96.0,
        h: 30.0,
    };
    canvas.fill_round_rect(reset_r.x, reset_r.y, reset_r.w, reset_r.h, 15.0, chip_col);
    canvas.draw_text(
        "Reset",
        reset_r.x,
        reset_r.y,
        reset_r.w,
        reset_r.h,
        &canvas.fmt_semi,
        TextAlign::Center,
        text_col,
    );
    state.settings_actions.push(HitAction {
        rect: reset_r,
        action: PopoverAction::SettingsResetDefaults,
    });

    let save_r = RectF {
        x: bx + bw - 110.0,
        y: fy,
        w: 110.0,
        h: 30.0,
    };
    canvas.fill_round_rect(save_r.x, save_r.y, save_r.w, save_r.h, 15.0, accent_col);
    canvas.draw_text(
        "Save & Close",
        save_r.x,
        save_r.y,
        save_r.w,
        save_r.h,
        &canvas.fmt_semi,
        TextAlign::Center,
        rgb_a(theme.dark_on_accent, 1.0),
    );
    state.settings_actions.push(HitAction {
        rect: save_r,
        action: PopoverAction::SettingsClose,
    });
}
