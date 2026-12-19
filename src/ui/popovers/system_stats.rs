use crate::state::AppState;
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::format::format_speed;

pub(super) fn render_system_stats_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.95);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let track_col = rgba_t(theme.track_rgba);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let s = &state.sys_stats;
    canvas.draw_text(
        "System Monitor",
        18.0,
        14.0,
        150.0,
        20.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        &format!("{} threads", s.cpu_cores),
        w - 118.0,
        14.0,
        100.0,
        20.0,
        &canvas.fmt_small,
        TextAlign::Right,
        muted_col,
    );

    // CPU Row
    canvas.draw_text(
        "CPU Usage",
        18.0,
        44.0,
        120.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        text_col,
    );
    let cpu_col = if s.cpu_pct >= 85 {
        rgba(251, 113, 133, 1.0)
    } else if s.cpu_pct >= 65 {
        rgba(245, 158, 11, 1.0)
    } else {
        accent_col
    };
    canvas.draw_text(
        &format!("{}%", s.cpu_pct),
        w - 78.0,
        44.0,
        60.0,
        16.0,
        &canvas.fmt_mono,
        TextAlign::Right,
        cpu_col,
    );
    canvas.fill_round_rect(18.0, 64.0, w - 36.0, 7.0, 3.5, track_col);
    canvas.fill_round_rect(
        18.0,
        64.0,
        ((w - 36.0) * (s.cpu_pct as f32 / 100.0)).max(6.0),
        7.0,
        3.5,
        cpu_col,
    );

    // RAM Row
    let ram_col = if theme.is_light {
        rgba(109, 40, 217, 0.95)
    } else {
        rgba(196, 181, 253, 1.0)
    };
    canvas.draw_text(
        "Memory (RAM)",
        18.0,
        84.0,
        120.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        &format!("{:.1}/{:.0} GB ({}%)", s.ram_used_gb, s.ram_total_gb, s.ram_pct),
        w - 158.0,
        84.0,
        140.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Right,
        ram_col,
    );
    canvas.fill_round_rect(18.0, 104.0, w - 36.0, 7.0, 3.5, track_col);
    canvas.fill_round_rect(
        18.0,
        104.0,
        ((w - 36.0) * (s.ram_pct as f32 / 100.0)).max(6.0),
        7.0,
        3.5,
        ram_col,
    );

    // Network Speed Row (Left: Download, Right: Upload)
    let net_x = 18.0;
    let net_y = 126.0;
    let net_w = w - 36.0;
    let net_h = 34.0;
    let half_w = net_w * 0.5;
    canvas.fill_round_rect(net_x, net_y, net_w, net_h, 12.0, chip_col);
    canvas.stroke_round_rect(net_x, net_y, net_w, net_h, 12.0, 1.0, rgb_a(theme.accent_rgb, 0.24));
    canvas.draw_line(
        net_x + half_w,
        net_y + 8.0,
        net_x + half_w,
        net_y + net_h - 8.0,
        1.0,
        rgba_t(theme.border_rgba),
    );
    canvas.draw_text(
        &format!("↓ {}", format_speed(s.net_down_bps)),
        net_x + 12.0,
        net_y,
        half_w - 18.0,
        net_h,
        &canvas.fmt_mono,
        TextAlign::Left,
        accent_col,
    );
    canvas.draw_text(
        &format!("↑ {}", format_speed(s.net_up_bps)),
        net_x + half_w + 6.0,
        net_y,
        half_w - 18.0,
        net_h,
        &canvas.fmt_mono,
        TextAlign::Right,
        accent_col,
    );
}
