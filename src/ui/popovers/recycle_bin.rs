use crate::state::{AppState, HitAction, PopoverAction, RectF};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::format::format_bytes;

pub(super) fn render_recycle_bin_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.95);
    let muted_col = rgb_a(theme.muted_rgb, 0.85);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let rb = &state.recycle_bin;
    canvas.draw_text(
        "Recycle Bin",
        18.0,
        16.0,
        w - 36.0,
        20.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    let summary = if rb.items == 0 {
        "Recycle Bin is empty".to_string()
    } else if rb.items == 1 {
        format!("1 item · {}", format_bytes(rb.size_bytes))
    } else {
        format!("{} items · {}", rb.items, format_bytes(rb.size_bytes))
    };
    canvas.draw_text(
        &summary,
        18.0,
        40.0,
        w - 36.0,
        18.0,
        &canvas.fmt_small,
        TextAlign::Left,
        if rb.items > 0 {
            if theme.is_light {
                rgba(217, 119, 6, 1.0)
            } else {
                rgba(252, 211, 77, 0.95)
            }
        } else {
            muted_col
        },
    );

    let btn_w = (w - 44.0) * 0.5;
    let open_r = RectF {
        x: 18.0,
        y: 72.0,
        w: btn_w,
        h: 30.0,
    };
    let empty_r = RectF {
        x: 26.0 + btn_w,
        y: 72.0,
        w: btn_w,
        h: 30.0,
    };

    canvas.fill_round_rect(open_r.x, open_r.y, open_r.w, open_r.h, 15.0, chip_col);
    canvas.draw_text(
        "Open Bin",
        open_r.x,
        open_r.y,
        open_r.w,
        open_r.h,
        &canvas.fmt_semi,
        TextAlign::Center,
        text_col,
    );
    state.popover_actions.push(HitAction {
        rect: open_r,
        action: PopoverAction::OpenRecycleBin,
    });

    canvas.fill_round_rect(
        empty_r.x,
        empty_r.y,
        empty_r.w,
        empty_r.h,
        15.0,
        if rb.items > 0 {
            rgba(244, 63, 94, 0.85)
        } else {
            chip_col
        },
    );
    canvas.draw_text(
        "Empty Bin",
        empty_r.x,
        empty_r.y,
        empty_r.w,
        empty_r.h,
        &canvas.fmt_semi,
        TextAlign::Center,
        if rb.items > 0 {
            rgba(255, 255, 255, 0.96)
        } else {
            rgb_a(theme.muted_rgb, 0.55)
        },
    );
    if rb.items > 0 {
        state.popover_actions.push(HitAction {
            rect: empty_r,
            action: PopoverAction::EmptyRecycleBin,
        });
    }
}
