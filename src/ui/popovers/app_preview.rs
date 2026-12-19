use crate::state::{AppState, HitAction, PopoverAction, RectF};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::format::truncate_str;
use crate::ui::icons::draw_pin_icon;

pub(super) fn render_app_preview_popover(
    canvas: &LayeredCanvas,
    state: &mut AppState,
    id: u32,
    w: f32,
) {
    let Some(tab) = state.open_tabs.iter().find(|t| t.id == id).cloned() else {
        return;
    };
    if !tab.is_open {
        return;
    }
    let preview_theme = state.settings.resolve_theme();
    let text_col = rgb_a(preview_theme.text_rgb, 0.95);
    let muted_col = rgb_a(preview_theme.muted_rgb, 0.85);
    let chip_col = rgba_t(preview_theme.inner_chip_rgba);
    let border_col = rgba_t(preview_theme.border_rgba);
    let (r, g, b) = tab.accent_rgb;

    // Windows 11-style compact preview header: [14px Icon] [Window Title] [Pin] [× Close]
    canvas.draw_tab_icon(&tab, 18.0, 19.0, 13.5, 1.0, rgba(r, g, b, 1.0));
    let title = if tab.window_title.is_empty() {
        tab.name.clone()
    } else {
        tab.window_title.clone()
    };
    canvas.draw_text(
        &truncate_str(&title, 22),
        30.0,
        9.0,
        w - 88.0,
        20.0,
        &canvas.fmt_regular,
        TextAlign::Left,
        text_col,
    );

    // Pin / Unpin button right next to Close button
    let pin_r = RectF {
        x: w - 53.0,
        y: 9.0,
        w: 20.0,
        h: 20.0,
    };
    canvas.fill_round_rect(
        pin_r.x,
        pin_r.y,
        pin_r.w,
        pin_r.h,
        6.0,
        if tab.pinned {
            rgb_a(preview_theme.accent_rgb, 0.24)
        } else {
            chip_col
        },
    );
    draw_pin_icon(
        canvas,
        pin_r.x + 10.0,
        pin_r.y + 10.0,
        tab.pinned,
        if tab.pinned {
            rgb_a(preview_theme.accent_rgb, 1.0)
        } else {
            muted_col
        },
    );
    state.popover_actions.push(HitAction {
        rect: pin_r,
        action: PopoverAction::TogglePinTab(tab.id),
    });

    // Subtle Windows-style '×' Close button in top-right
    let close_r = RectF {
        x: w - 29.0,
        y: 9.0,
        w: 20.0,
        h: 20.0,
    };
    canvas.fill_round_rect(
        close_r.x,
        close_r.y,
        close_r.w,
        close_r.h,
        6.0,
        rgba(244, 63, 94, 0.22),
    );
    let xcx = close_r.x + 10.0;
    let xcy = close_r.y + 10.0;
    let x_col = if preview_theme.is_light {
        rgba(190, 18, 60, 0.96)
    } else {
        rgba(254, 205, 211, 0.95)
    };
    canvas.draw_line(xcx - 3.2, xcy - 3.2, xcx + 3.2, xcy + 3.2, 1.4, x_col);
    canvas.draw_line(xcx + 3.2, xcy - 3.2, xcx - 3.2, xcy + 3.2, 1.4, x_col);
    state.popover_actions.push(HitAction {
        rect: close_r,
        action: PopoverAction::CloseApp(tab.id),
    });

    // Live Window Thumbnail Area (click to switch to window)
    let preview_r = RectF {
        x: 9.0,
        y: 33.0,
        w: w - 18.0,
        h: 114.0,
    };
    canvas.fill_round_rect(
        preview_r.x,
        preview_r.y,
        preview_r.w,
        preview_r.h,
        10.0,
        rgb_a(preview_theme.bg_rgb, 1.0),
    );
    canvas.stroke_round_rect(
        preview_r.x,
        preview_r.y,
        preview_r.w,
        preview_r.h,
        10.0,
        1.0,
        border_col,
    );

    let drew_live = if state.thumb_active {
        true
    } else {
        tab.hwnd
            .map(|h| {
                canvas.draw_window_preview(
                    h,
                    preview_r.x + 2.0,
                    preview_r.y + 2.0,
                    preview_r.w - 4.0,
                    preview_r.h - 4.0,
                )
            })
            .unwrap_or(false)
    };

    if !drew_live {
        canvas.draw_tab_icon(
            &tab,
            preview_r.x + preview_r.w * 0.5,
            preview_r.y + preview_r.h * 0.5 - 8.0,
            26.0,
            0.95,
            rgba(r, g, b, 1.0),
        );
        canvas.draw_text(
            "Minimized",
            preview_r.x + 8.0,
            preview_r.y + preview_r.h - 26.0,
            preview_r.w - 16.0,
            18.0,
            &canvas.fmt_small,
            TextAlign::Center,
            muted_col,
        );
    }

    canvas.stroke_round_rect(
        preview_r.x,
        preview_r.y,
        preview_r.w,
        preview_r.h,
        10.0,
        1.0,
        border_col,
    );

    state.popover_actions.push(HitAction {
        rect: preview_r,
        action: PopoverAction::FocusOrLaunchApp(tab.id),
    });
}
