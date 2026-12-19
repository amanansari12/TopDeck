use crate::state::{AppState, BehaviorToggle, HitAction, PopoverAction, RectF, ResolvedTheme};
use crate::ui::canvas::{rgb_a, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::widgets::draw_toggle_row;

pub(super) fn render_behavior_tab(
    canvas: &LayeredCanvas,
    state: &mut AppState,
    theme: &ResolvedTheme,
    bx: f32,
    bw: f32,
) {
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let b = &state.settings.behavior;

    canvas.draw_text(
        "Apps & System Behavior",
        bx,
        18.0,
        280.0,
        22.0,
        &canvas.fmt_title,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        "Persisted automatically to %APPDATA%\\topdeck\\settings.tsv",
        bx,
        41.0,
        bw - 40.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    let items = [
        (
            BehaviorToggle::AutoHide,
            "Auto-Hide Top Bar",
            "Collapse to centered top edge handle when idle (Ctrl+Alt+P)",
            b.auto_hide,
        ),
        (
            BehaviorToggle::FullscreenHide,
            "Hide in Fullscreen Video/Games",
            "Drop cleanly beneath fullscreen media & games",
            b.fullscreen_hide,
        ),
        (
            BehaviorToggle::HoverMusic,
            "Hover-Open Info Popovers",
            "Music & Recycle Bin open on hover (Wi-Fi on click)",
            b.hover_music,
        ),
        (
            BehaviorToggle::ClickControls,
            "Click-Only Hardware Cards",
            "System Monitor, Brightness & Volume open cleanly on click",
            b.click_controls,
        ),
        (
            BehaviorToggle::Startup,
            "Run TopDeck on Windows Startup",
            "Launch immediately at Windows logon via Task Scheduler",
            b.startup,
        ),
    ];

    let row_h = 44.0;
    for (idx, (tok, title, desc, on)) in items.iter().enumerate() {
        let ry = 66.0 + idx as f32 * (row_h + 7.0);
        draw_toggle_row(
            canvas,
            &mut state.settings_actions,
            theme,
            bx,
            ry,
            bw,
            row_h,
            title,
            desc,
            *on,
            PopoverAction::SettingsToggleBehavior(*tok),
        );
    }

    // Low Battery Alert Threshold Selector (Off | 30% | 20%)
    let ay = 66.0 + items.len() as f32 * (row_h + 7.0) + 2.0;
    let ah = 46.0;
    let border_col = rgba_t(theme.border_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    canvas.fill_round_rect(bx, ay, bw, ah, 12.0, chip_col);
    canvas.stroke_round_rect(bx, ay, bw, ah, 12.0, 1.0, border_col);
    canvas.draw_text(
        "Low Battery Alert",
        bx + 14.0,
        ay + 6.0,
        240.0,
        17.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        "Show a 3s warning popover when battery hits threshold",
        bx + 14.0,
        ay + 23.0,
        bw - 208.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );
    let opts = [(0u8, "Off"), (30u8, "30%"), (20u8, "20%")];
    for (idx, (val, label)) in opts.iter().enumerate() {
        let btn_w = 54.0;
        let btn_x = bx + bw - 180.0 + idx as f32 * (btn_w + 5.0);
        let br = RectF {
            x: btn_x,
            y: ay + 10.0,
            w: btn_w,
            h: 26.0,
        };
        let active = state.settings.behavior.battery_alert_pct == *val;
        canvas.fill_round_rect(
            br.x,
            br.y,
            br.w,
            br.h,
            13.0,
            if active { accent_col } else { chip_col },
        );
        if !active {
            canvas.stroke_round_rect(br.x, br.y, br.w, br.h, 13.0, 1.0, border_col);
        }
        canvas.draw_text(
            label,
            br.x,
            br.y,
            br.w,
            br.h,
            &canvas.fmt_small,
            TextAlign::Center,
            if active {
                rgb_a(theme.dark_on_accent, 1.0)
            } else {
                text_col
            },
        );
        state.settings_actions.push(HitAction {
            rect: br,
            action: PopoverAction::SettingsPickBatteryAlert(*val),
        });
    }

    // Clock Format Selector (12h AM/PM | 24h)
    let cy = ay + ah + 7.0;
    let ch = 46.0;
    canvas.fill_round_rect(bx, cy, bw, ch, 12.0, chip_col);
    canvas.stroke_round_rect(bx, cy, bw, ch, 12.0, 1.0, border_col);
    canvas.draw_text(
        "Clock Format",
        bx + 14.0,
        cy + 6.0,
        240.0,
        17.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        "Choose 12-hour (AM/PM) or 24-hour taskbar clock",
        bx + 14.0,
        cy + 23.0,
        bw - 196.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );
    let clock_opts = [(false, "12h"), (true, "24h")];
    for (idx, (is_24, label)) in clock_opts.iter().enumerate() {
        let btn_w = 54.0;
        let btn_x = bx + bw - 121.0 + idx as f32 * (btn_w + 5.0);
        let br = RectF {
            x: btn_x,
            y: cy + 10.0,
            w: btn_w,
            h: 26.0,
        };
        let active = state.settings.behavior.clock_24h == *is_24;
        canvas.fill_round_rect(
            br.x,
            br.y,
            br.w,
            br.h,
            13.0,
            if active { accent_col } else { chip_col },
        );
        if !active {
            canvas.stroke_round_rect(br.x, br.y, br.w, br.h, 13.0, 1.0, border_col);
        }
        canvas.draw_text(
            label,
            br.x,
            br.y,
            br.w,
            br.h,
            &canvas.fmt_small,
            TextAlign::Center,
            if active {
                rgb_a(theme.dark_on_accent, 1.0)
            } else {
                text_col
            },
        );
        state.settings_actions.push(HitAction {
            rect: br,
            action: PopoverAction::SettingsPickClockFormat(*is_24),
        });
    }

    canvas.fill_round_rect(bx, 429.0, bw, 28.0, 10.0, chip_col);
    canvas.draw_text(
        "Shortcuts: Ctrl+Alt+P toggles Pin/Auto-Hide · Ctrl+Alt+Q quits safely",
        bx + 14.0,
        429.0,
        bw - 28.0,
        28.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );
}
