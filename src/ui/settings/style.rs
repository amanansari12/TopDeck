use crate::state::{
    AppState, BarPosition, BarStyle, HitAction, PopoverAction, RectF, ResolvedTheme,
};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::widgets::draw_themed_slider;

pub(super) fn render_style_tab(
    canvas: &LayeredCanvas,
    state: &mut AppState,
    theme: &ResolvedTheme,
    bx: f32,
    bw: f32,
) {
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let border_col = rgba_t(theme.border_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let track_col = rgba_t(theme.track_rgba);

    canvas.draw_text(
        "Bar Layout & Style",
        bx,
        18.0,
        280.0,
        22.0,
        &canvas.fmt_title,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        "Switch between floating islands, unified Waybar, notch, minimal, and Cyber Mono",
        bx,
        41.0,
        bw - 40.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    let gap = 10.0;
    let card_w = (bw - gap) * 0.5;
    let card_h = 70.0;
    for (idx, style) in BarStyle::ALL.iter().enumerate() {
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        let cx = bx + col * (card_w + gap);
        let cy = 68.0 + row * (card_h + 8.0);
        let cr = RectF {
            x: cx,
            y: cy,
            w: card_w,
            h: card_h,
        };
        let active = state.settings.style == *style;
        canvas.fill_round_rect(
            cx,
            cy,
            card_w,
            card_h,
            13.0,
            if active {
                rgb_a(theme.accent_rgb, 0.16)
            } else {
                chip_col
            },
        );
        canvas.stroke_round_rect(
            cx,
            cy,
            card_w,
            card_h,
            13.0,
            if active { 1.4 } else { 1.0 },
            if active { accent_col } else { border_col },
        );

        // Mini wireframe bar preview
        canvas.fill_round_rect(
            cx + 10.0,
            cy + 8.0,
            card_w - 20.0,
            16.0,
            6.0,
            rgba(255, 255, 255, 0.05),
        );
        let bar_col = if active { accent_col } else { muted_col };
        match style {
            BarStyle::Unified => {
                canvas.fill_round_rect(cx + 12.0, cy + 11.0, card_w - 24.0, 10.0, 3.0, bar_col);
            }
            BarStyle::Notch => {
                let nw = card_w * 0.56;
                let nx = cx + (card_w - nw) * 0.5;
                canvas.fill_round_rect(nx, cy + 11.0, nw, 10.0, 5.0, bar_col);
            }
            BarStyle::Minimal => {
                for seg_x in [cx + 18.0, cx + card_w * 0.44, cx + card_w - 50.0] {
                    canvas.fill_circle(seg_x + 8.0, cy + 16.0, 3.0, bar_col);
                }
            }
            _ => {
                let r = if *style == BarStyle::Cyber { 2.0 } else { 5.0 };
                canvas.fill_round_rect(cx + 14.0, cy + 11.0, 48.0, 10.0, r, bar_col);
                canvas.fill_round_rect(cx + card_w * 0.5 - 26.0, cy + 11.0, 52.0, 10.0, r, bar_col);
                canvas.fill_round_rect(cx + card_w - 64.0, cy + 11.0, 50.0, 10.0, r, bar_col);
            }
        }

        canvas.draw_text(
            style.display_name(),
            cx + 12.0,
            cy + 29.0,
            card_w - 24.0,
            18.0,
            &canvas.fmt_semi,
            TextAlign::Left,
            text_col,
        );
        canvas.draw_text(
            style.description(),
            cx + 12.0,
            cy + 47.0,
            card_w - 24.0,
            15.0,
            &canvas.fmt_small,
            TextAlign::Left,
            muted_col,
        );
        state.settings_actions.push(HitAction {
            rect: cr,
            action: PopoverAction::SettingsPickStyle(*style),
        });
    }

    // Bar Position Selector (Top Bar default vs Bottom Bar)
    let py = 310.0;
    canvas.fill_round_rect(bx, py, bw, 56.0, 14.0, chip_col);
    canvas.stroke_round_rect(bx, py, bw, 56.0, 14.0, 1.0, border_col);
    canvas.draw_text(
        "Taskbar Position",
        bx + 14.0,
        py + 10.0,
        200.0,
        17.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        "Topbar (default) or Bottom — popups open opposite",
        bx + 14.0,
        py + 30.0,
        280.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    for (idx, pos) in BarPosition::ALL.iter().enumerate() {
        let btn_w = 82.0;
        let btn_x = bx + bw - 180.0 + idx as f32 * (btn_w + 6.0);
        let br = RectF {
            x: btn_x,
            y: py + 13.0,
            w: btn_w,
            h: 30.0,
        };
        let active = state.settings.position == *pos;
        canvas.fill_round_rect(
            br.x,
            br.y,
            br.w,
            br.h,
            15.0,
            if active { accent_col } else { chip_col },
        );
        if !active {
            canvas.stroke_round_rect(br.x, br.y, br.w, br.h, 15.0, 1.0, border_col);
        }
        canvas.draw_text(
            match pos {
                BarPosition::Top => "Top",
                BarPosition::Bottom => "Bottom",
            },
            br.x,
            br.y,
            br.w,
            br.h,
            &canvas.fmt_semi,
            TextAlign::Center,
            if active {
                rgb_a(theme.dark_on_accent, 1.0)
            } else {
                text_col
            },
        );
        state.settings_actions.push(HitAction {
            rect: br,
            action: PopoverAction::SettingsPickPosition(*pos),
        });
    }

    // Corner Radius Slider
    let ry = 376.0;
    canvas.fill_round_rect(bx, ry, bw, 56.0, 14.0, chip_col);
    canvas.stroke_round_rect(bx, ry, bw, 56.0, 14.0, 1.0, border_col);
    canvas.draw_text(
        &format!("Corner Radius ({}px)", state.settings.radius_px),
        bx + 14.0,
        ry + 10.0,
        220.0,
        17.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        "4px sharp technical vs 16px capsule pill",
        bx + 14.0,
        ry + 30.0,
        250.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );
    let rr = RectF {
        x: bx + bw - 190.0,
        y: ry + 17.0,
        w: 174.0,
        h: 22.0,
    };
    draw_themed_slider(
        canvas,
        &rr,
        (state.settings.radius_px as f32 - 4.0) / 12.0,
        track_col,
        accent_col,
    );
    state.settings_actions.push(HitAction {
        rect: rr,
        action: PopoverAction::SettingsRadiusSlider,
    });
}
