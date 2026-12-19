use crate::state::{
    AppSettings, AppState, BehaviorToggle, HitAction, PopoverAction, RectF, ResolvedTheme, ThemeId,
};
use crate::ui::canvas::{rgb_a, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::widgets::draw_toggle_row;

pub(super) fn render_themes_tab(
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

    canvas.draw_text(
        "Themes & Surface",
        bx,
        18.0,
        280.0,
        22.0,
        &canvas.fmt_title,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        "Elevated Satin Matte cards + custom palette presets",
        bx,
        41.0,
        bw - 40.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    // 6 Theme Preset Cards (2 rows x 3 columns)
    let gap = 10.0;
    let card_w = (bw - gap * 2.0) / 3.0;
    let card_h = 68.0;
    for (idx, preset) in ThemeId::ALL.iter().enumerate() {
        let col = (idx % 3) as f32;
        let row = (idx / 3) as f32;
        let cx = bx + col * (card_w + gap);
        let cy = 68.0 + row * (card_h + gap);
        let cr = RectF {
            x: cx,
            y: cy,
            w: card_w,
            h: card_h,
        };
        let active = state.settings.theme == *preset;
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

        let spec = preset.palette_spec();
        canvas.fill_round_rect(
            cx + 8.0,
            cy + 8.0,
            card_w - 16.0,
            28.0,
            8.0,
            rgb_a(spec.bg_rgb, 1.0),
        );
        canvas.stroke_round_rect(
            cx + 8.0,
            cy + 8.0,
            card_w - 16.0,
            28.0,
            8.0,
            1.0,
            rgba_t(spec.border_rgba),
        );
        canvas.draw_text(
            "Aa",
            cx + 15.0,
            cy + 8.0,
            40.0,
            28.0,
            &canvas.fmt_small,
            TextAlign::Left,
            rgb_a(spec.text_rgb, 0.96),
        );
        canvas.fill_circle(
            cx + card_w - 20.0,
            cy + 22.0,
            5.0,
            rgb_a(spec.accent_rgb, 1.0),
        );
        canvas.draw_text(
            preset.display_name(),
            cx + 10.0,
            cy + 42.0,
            card_w - 20.0,
            20.0,
            &canvas.fmt_small,
            TextAlign::Left,
            text_col,
        );
        state.settings_actions.push(HitAction {
            rect: cr,
            action: PopoverAction::SettingsPickTheme(*preset),
        });
    }

    // Accent Swatches Row (recessed satin panel)
    let y1 = 238.0;
    canvas.fill_round_rect(bx, y1, bw, 64.0, 14.0, chip_col);
    canvas.stroke_round_rect(bx, y1, bw, 64.0, 14.0, 1.0, border_col);
    canvas.draw_text(
        "Accent Color",
        bx + 14.0,
        y1 + 12.0,
        160.0,
        18.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        "Active pills, sliders & top rim accent catch-light",
        bx + 14.0,
        y1 + 33.0,
        270.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    for (i, rgb) in AppSettings::accent_swatches().iter().enumerate() {
        let sx = bx + bw - 190.0 + i as f32 * 30.0;
        let sy = y1 + 21.0;
        let sr = RectF {
            x: sx,
            y: sy,
            w: 22.0,
            h: 22.0,
        };
        canvas.fill_circle(sx + 11.0, sy + 11.0, 9.5, rgb_a(*rgb, 1.0));
        if state.settings.accent_rgb == *rgb {
            canvas.stroke_circle(sx + 11.0, sy + 11.0, 11.2, 2.0, text_col);
        }
        state.settings_actions.push(HitAction {
            rect: sr,
            action: PopoverAction::SettingsPickAccent(rgb.0, rgb.1, rgb.2),
        });
    }

    // Border Glow Toggle (off by default for clean neutral borders)
    let y2 = 318.0;
    draw_toggle_row(
        canvas,
        &mut state.settings_actions,
        theme,
        bx,
        y2,
        bw,
        56.0,
        "Accent Border Glow",
        "Tint outer pill, popover & Cyber Crisp borders with your accent color",
        state.settings.behavior.border_glow,
        PopoverAction::SettingsToggleBehavior(BehaviorToggle::BorderGlow),
    );
}
