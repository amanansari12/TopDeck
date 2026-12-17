use crate::state::{
    AppState, BarPosition, BarStyle, HoverZone, MediaPlaybackState, MediaSource, RectF,
};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};

pub const BAR_HEIGHT_DIP: f32 = 30.0;
pub const HIDDEN_STRIP_DIP: f32 = 6.0;

pub fn render_bar(canvas: &LayeredCanvas, state: &mut AppState, width_dip: f32) {
    state.bar_hitboxes.clear();
    state.bar_island_rects.clear();

    let theme = state.settings.resolve_theme();
    let mods = &state.settings.modules;
    let bar_style = state.settings.style;
    let fmt_main = canvas.bar_fmt(theme.is_cyber);
    let fmt_num = canvas.bar_mono_fmt(theme.is_cyber);
    let text_col = rgb_a(theme.text_rgb, 0.94);
    let muted_col = rgb_a(theme.muted_rgb, 0.85);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let accent2_col = rgb_a(theme.accent2_rgb, 1.0);
    let hover_col = rgba_t(theme.hover_rgba);
    let dot_ring_bg = rgb_a(theme.bg_rgb, 1.0);

    if state.bar_hidden {
        let sensor_w = 360.0_f32.min(width_dip);
        let sensor_x = (width_dip - sensor_w) * 0.5;
        canvas.fill_round_rect(
            sensor_x,
            0.0,
            sensor_w,
            HIDDEN_STRIP_DIP,
            3.0,
            rgb_a(theme.bg_rgb, 0.04),
        );
        let handle_w = 72.0;
        let handle_x = (width_dip - handle_w) * 0.5;
        let handle_y = if state.settings.position == BarPosition::Bottom {
            2.0
        } else {
            1.0
        };
        canvas.fill_round_rect(
            handle_x,
            handle_y,
            handle_w,
            3.0,
            1.5,
            rgb_a(theme.muted_rgb, 0.55),
        );
        state.bar_island_rects.push((
            RectF {
                x: sensor_x,
                y: 0.0,
                w: sensor_w,
                h: HIDDEN_STRIP_DIP,
            },
            3.0,
        ));
        return;
    }

    let pill_y = 2.0;
    let pill_h = 26.0;
    let pill_r = theme.radius.min(13.0);
    let hover_r = (pill_r - 2.0).clamp(4.0, 11.0);
    let cy = pill_y + pill_h * 0.5;
    let is_notch = !state.bar_pinned || bar_style == BarStyle::Notch;
    let is_unified = bar_style == BarStyle::Unified;
    let is_minimal = bar_style == BarStyle::Minimal;

    // Precompute widths & positions
    let date_w = if mods.date {
        if is_notch { 116.0 } else { 126.0 }
    } else {
        0.0
    };
    let is_idle = state.media.state == MediaPlaybackState::Idle;
    let is_paused = state.media.state == MediaPlaybackState::Paused;
    let music_w = if !mods.music {
        0.0
    } else if is_idle {
        26.0
    } else if is_notch {
        150.0
    } else {
        180.0
    };
    let info_gap = if mods.date && mods.music { 6.0 } else { 0.0 };
    let left_w = date_w + info_gap + music_w;

    let tabs_count = state.open_tabs.len() as f32;
    let center_w = 9.0 + tabs_count * 24.0 + 26.0 + 96.0;
    let start_block = if mods.start { 32.0 } else { 0.0 };

    let show_net_bar = mods.stats && mods.net && !is_notch;
    let sys_w = if !mods.stats {
        0.0
    } else if show_net_bar {
        132.0
    } else {
        90.0
    };
    let bright_w = if mods.bright { 50.0 } else { 0.0 };
    let vol_w = if mods.vol { 50.0 } else { 0.0 };
    let wifi_w = if mods.wifi { 84.0 } else { 0.0 };
    let bat_w = if mods.bat { 52.0 } else { 0.0 };
    let trash_w = if mods.bin { 24.0 } else { 0.0 };
    let gear_w = 24.0;
    let pin_w = 24.0;
    let sys_gap = if mods.stats { 2.0 } else { 0.0 };
    let bat_gap = if mods.bat { 2.0 } else { 0.0 };
    let right_w =
        sys_w + sys_gap + bright_w + vol_w + wifi_w + bat_w + bat_gap + trash_w + gear_w + pin_w + 12.0;

    let (left_x, center_x, right_x) = if !is_notch || is_unified {
        let lx = 10.0;
        let rx = width_dip - 10.0 - right_w;
        let min_cx = if left_w > 0.0 {
            lx + left_w + 8.0 + start_block
        } else {
            10.0 + start_block
        };
        let max_cx = (rx - center_w - 8.0).max(min_cx);
        let cx = ((width_dip - center_w) * 0.5).clamp(min_cx, max_cx);
        (lx, cx, rx)
    } else {
        let notch_gap = 6.0;
        let left_block = if left_w > 0.0 { left_w + notch_gap } else { 0.0 };
        let notch_w = left_block + start_block + center_w + notch_gap + right_w;
        let start_x = ((width_dip - notch_w) * 0.5).max(10.0);
        let lx = start_x;
        let cx = lx + left_block + start_block;
        let rx = cx + center_w + notch_gap;
        (lx, cx, rx)
    };

    // Unified edge-to-edge backdrop strip
    if is_unified {
        canvas.fill_round_rect(
            0.0,
            0.0,
            width_dip,
            BAR_HEIGHT_DIP,
            0.0,
            rgb_a(theme.bg_rgb, theme.bg_alpha),
        );
        let line_y = if state.settings.position == BarPosition::Bottom {
            0.0
        } else {
            BAR_HEIGHT_DIP - 1.0
        };
        canvas.draw_line(
            0.0,
            line_y,
            width_dip,
            line_y,
            1.0,
            rgba_t(theme.border_rgba),
        );
        state.bar_island_rects.push((
            RectF {
                x: 0.0,
                y: 0.0,
                w: width_dip,
                h: BAR_HEIGHT_DIP,
            },
            0.0,
        ));
    }

    // -------------------------------------------------------------------------
    // 1. LEFT ISLAND: Date & Time + Music Pill
    // -------------------------------------------------------------------------
    let mut cur_left = left_x;
    if mods.date {
        let date_rect = RectF {
            x: cur_left,
            y: pill_y,
            w: date_w,
            h: pill_h,
        };
        let date_hover = state.hover_zone == HoverZone::DateTimePill;
        if !is_unified && !is_minimal {
            canvas.draw_glass_surface(cur_left, pill_y, date_w, pill_h, pill_r, &theme, false);
        } else if date_hover {
            canvas.fill_round_rect(
                cur_left,
                pill_y + 2.0,
                date_w,
                22.0,
                hover_r,
                hover_col,
            );
        }
        if date_hover && !is_unified && !is_minimal {
            canvas.stroke_round_rect(cur_left, pill_y, date_w, pill_h, pill_r, 1.0, accent_col);
        }
        let dt_label = format!("{} • {}", state.time_str, state.date_str);
        canvas.draw_text(
            &dt_label,
            cur_left + 6.0,
            pill_y,
            date_w - 12.0,
            pill_h,
            fmt_main,
            TextAlign::Center,
            text_col,
        );
        state.bar_hitboxes.push((date_rect.clone(), HoverZone::DateTimePill));
        if !is_unified {
            state.bar_island_rects.push((date_rect, pill_r));
        }
        cur_left += date_w + info_gap;
    }

    if mods.music {
        let music_rect = RectF {
            x: cur_left,
            y: pill_y,
            w: music_w,
            h: pill_h,
        };
        let music_hover = !is_idle && state.hover_zone == HoverZone::MusicPill;
        if !is_unified && !is_minimal {
            canvas.draw_glass_surface(cur_left, pill_y, music_w, pill_h, pill_r, &theme, false);
        } else if music_hover {
            canvas.fill_round_rect(
                cur_left,
                pill_y + 2.0,
                music_w,
                22.0,
                hover_r,
                hover_col,
            );
        }
        if music_hover && !is_unified && !is_minimal {
            canvas.stroke_round_rect(cur_left, pill_y, music_w, pill_h, pill_r, 1.0, accent2_col);
        }

        if is_idle {
            canvas.fill_circle(cur_left + 13.0, cy, 9.0, rgba_t(theme.inner_chip_rgba));
            draw_music_note(canvas, cur_left + 13.0, cy, muted_col);
        } else {
            let is_spotify = state.media.source == MediaSource::Spotify;
            let badge_col = if is_paused {
                rgba(100, 116, 139, 0.55)
            } else if is_spotify {
                accent2_col
            } else {
                accent_col
            };
            canvas.fill_circle(cur_left + 13.0, cy, 9.0, badge_col);
            draw_music_note(canvas, cur_left + 13.0, cy, rgba(255, 255, 255, 0.96));

            let title_w = music_w - 56.0;
            let max_chars: usize = if is_notch { 14 } else { 19 };
            let label = if is_paused {
                format!(
                    "{} · Paused",
                    truncate_str(&state.media.title, max_chars.saturating_sub(7))
                )
            } else {
                truncate_str(&state.media.title, max_chars)
            };
            canvas.draw_text(
                &label,
                cur_left + 27.0,
                pill_y,
                title_w,
                pill_h,
                fmt_main,
                TextAlign::Left,
                if is_paused { muted_col } else { text_col },
            );

            let eq_col = if is_paused {
                muted_col
            } else if is_spotify {
                accent2_col
            } else {
                accent_col
            };
            let eq_x = cur_left + music_w - 22.0;
            let eq_base_y = pill_y + 18.0;
            for i in 0..3 {
                let h = if is_paused {
                    3.0
                } else {
                    ((state.eq_phase + i as f32 * 1.4).sin() * 0.5 + 0.5) * 7.0 + 3.0
                };
                canvas.fill_round_rect(
                    eq_x + i as f32 * 4.5,
                    eq_base_y - h,
                    2.2,
                    h,
                    1.1,
                    eq_col,
                );
            }
        }
        if !is_idle {
            state.bar_hitboxes.push((music_rect.clone(), HoverZone::MusicPill));
        }
        if !is_unified {
            state.bar_island_rects.push((music_rect, pill_r));
        }
    }

    // -------------------------------------------------------------------------
    // 2. CENTER ISLAND: App Icons Dock + Inline '+' + Active App Name
    // -------------------------------------------------------------------------
    state.launcher_rect = RectF {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    };
    let center_rect = RectF {
        x: center_x,
        y: pill_y,
        w: center_w,
        h: pill_h,
    };
    state.tabs_group_rect = center_rect.clone();

    if !is_unified && !is_minimal {
        canvas.draw_glass_surface(center_x, pill_y, center_w, pill_h, pill_r, &theme, false);
    }
    if !is_unified {
        state.bar_island_rects.push((center_rect, pill_r));
    }

    // Separate Start Button pill just left of Middle Island
    if mods.start {
        let start_w = 26.0;
        let sx = center_x - start_w - 6.0;
        let start_rect = RectF {
            x: sx,
            y: pill_y,
            w: start_w,
            h: pill_h,
        };
        if !is_unified && !is_minimal {
            canvas.draw_glass_surface(sx, pill_y, start_w, pill_h, pill_r, &theme, false);
        }
        if !is_unified {
            state.bar_island_rects.push((start_rect.clone(), pill_r));
        }
        let scx = sx + start_w * 0.5;
        let start_hover = state.hover_zone == HoverZone::StartBtn;
        if start_hover {
            canvas.fill_circle(scx, cy, 10.2, hover_col);
            canvas.stroke_circle(scx, cy, 10.2, 1.0, rgb_a(theme.accent_rgb, 0.72));
        }
        let s_col = if start_hover { accent_col } else { text_col };
        let sz = if start_hover { 4.8 } else { 4.2 };
        let gap = 1.4;
        let x0 = scx - sz - gap * 0.5;
        let y0 = cy - sz - gap * 0.5;
        let x1 = scx + gap * 0.5;
        let y1 = cy + gap * 0.5;
        for (px, py) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
            canvas.fill_round_rect(px, py, sz, sz, 1.0, s_col);
        }
        state.bar_hitboxes.push((start_rect, HoverZone::StartBtn));
    }

    let mut cur_x = center_x + 9.0;
    for tab in &state.open_tabs {
        let r = RectF {
            x: cur_x,
            y: pill_y + 2.0,
            w: 24.0,
            h: 22.0,
        };
        let active = tab.id == state.active_tab_id && tab.is_open;
        let hovered = state.hover_zone == HoverZone::AppTab(tab.id);
        let (ar, ag, ab) = tab.accent_rgb;
        let icx = cur_x + 12.0;

        if hovered {
            canvas.fill_circle(
                icx,
                cy,
                11.2,
                if active {
                    rgba(ar, ag, ab, 0.30)
                } else {
                    hover_col
                },
            );
            canvas.stroke_circle(icx, cy, 11.2, 1.0, rgba(ar, ag, ab, 0.72));
        } else if active {
            canvas.fill_circle(icx, cy, 9.2, rgba(ar, ag, ab, 0.26));
            canvas.stroke_circle(icx, cy, 9.2, 1.0, rgba(ar, ag, ab, 0.88));
        }

        let opacity = if active || hovered || tab.is_open {
            1.0
        } else {
            0.52
        };
        let icon_col = if active || hovered {
            rgba(ar, ag, ab, 1.0)
        } else if tab.is_open {
            rgba(ar, ag, ab, 0.88)
        } else {
            rgba(ar, ag, ab, 0.52)
        };
        let icon_size = if hovered { 17.0 } else { 13.5 };
        canvas.draw_tab_icon(tab, icx, cy, icon_size, opacity, icon_col);

        if tab.is_open {
            let dot_off = if hovered { 6.8 } else { 5.6 };
            let gx = icx + dot_off;
            let gy = cy + dot_off;
            canvas.fill_circle(gx, gy, 2.6, dot_ring_bg);
            canvas.fill_circle(gx, gy, 1.8, accent2_col);
        }

        state.bar_hitboxes.push((r, HoverZone::AppTab(tab.id)));
        cur_x += 24.0;
    }

    // Inline '+' Add Tab button
    let add_r = RectF {
        x: cur_x + 3.0,
        y: pill_y + 3.5,
        w: 19.0,
        h: 19.0,
    };
    let add_hover = state.hover_zone == HoverZone::AddTabBtn;
    canvas.fill_circle(
        cur_x + 12.5,
        cy,
        8.5,
        if add_hover {
            accent_col
        } else {
            rgba_t(theme.inner_chip_rgba)
        },
    );
    canvas.draw_text(
        "+",
        add_r.x,
        add_r.y - 0.5,
        add_r.w,
        add_r.h,
        fmt_main,
        TextAlign::Center,
        if add_hover {
            rgb_a(theme.dark_on_accent, 1.0)
        } else {
            text_col
        },
    );
    state.bar_hitboxes.push((add_r, HoverZone::AddTabBtn));
    cur_x += 26.0;

    // Divider + Active Process Name
    canvas.draw_line(
        cur_x + 4.0,
        pill_y + 6.0,
        cur_x + 4.0,
        pill_y + 20.0,
        1.0,
        rgba_t(theme.border_rgba),
    );
    let active_open = state.active_tab().map(|t| t.is_open).unwrap_or(false);
    canvas.fill_circle(
        cur_x + 13.0,
        cy,
        2.3,
        if active_open { accent2_col } else { muted_col },
    );
    let app_name = state
        .active_tab()
        .map(|t| t.name.as_str())
        .unwrap_or("Desktop");
    canvas.draw_text(
        &truncate_str(app_name, 12),
        cur_x + 20.0,
        pill_y,
        66.0,
        pill_h,
        fmt_main,
        TextAlign::Left,
        text_col,
    );

    // -------------------------------------------------------------------------
    // 3. RIGHT ISLAND: SysStats | Brightness | Volume | Wi-Fi | Battery | Bin | Gear | Pin
    // -------------------------------------------------------------------------
    let right_rect = RectF {
        x: right_x,
        y: pill_y,
        w: right_w,
        h: pill_h,
    };
    if !is_unified && !is_minimal {
        canvas.draw_glass_surface(right_x, pill_y, right_w, pill_h, pill_r, &theme, false);
    }
    if !is_unified {
        state.bar_island_rects.push((right_rect, pill_r));
    }

    let mut rx = right_x + 6.0;

    if mods.stats {
        let sys_rect = RectF {
            x: rx,
            y: pill_y + 2.0,
            w: sys_w,
            h: 22.0,
        };
        canvas.fill_round_rect(
            rx,
            pill_y + 2.0,
            sys_w,
            22.0,
            hover_r,
            if state.hover_zone == HoverZone::SystemStatsPill {
                hover_col
            } else if is_minimal {
                rgba(0, 0, 0, 0.0)
            } else {
                rgba_t(theme.inner_chip_rgba)
            },
        );
        let cpu_col = if state.sys_stats.cpu_pct >= 85 {
            rgba(251, 113, 133, 1.0)
        } else if state.sys_stats.cpu_pct >= 65 {
            rgba(252, 211, 77, 1.0)
        } else {
            accent_col
        };
        let ram_col = if theme.is_light {
            rgba(109, 40, 217, 0.95)
        } else {
            rgba(196, 181, 253, 0.96)
        };
        canvas.draw_text(
            &format!("C {}%", state.sys_stats.cpu_pct),
            rx + 5.0,
            pill_y + 2.0,
            40.0,
            22.0,
            fmt_num,
            TextAlign::Left,
            cpu_col,
        );
        canvas.draw_text(
            &format!("R {}%", state.sys_stats.ram_pct),
            rx + 45.0,
            pill_y + 2.0,
            42.0,
            22.0,
            fmt_num,
            TextAlign::Left,
            ram_col,
        );
        if show_net_bar {
            canvas.draw_text(
                &format!("↓{}", format_net_short(state.sys_stats.net_down_bps)),
                rx + 87.0,
                pill_y + 2.0,
                42.0,
                22.0,
                fmt_num,
                TextAlign::Left,
                accent2_col,
            );
        }
        state.bar_hitboxes.push((sys_rect, HoverZone::SystemStatsPill));
        rx += sys_w + 2.0;
    }

    if mods.bright {
        let br_rect = RectF {
            x: rx,
            y: pill_y + 2.0,
            w: bright_w,
            h: 22.0,
        };
        if state.hover_zone == HoverZone::BrightnessPill {
            canvas.fill_round_rect(rx, pill_y + 2.0, bright_w, 22.0, hover_r, hover_col);
        }
        let sun_col = if theme.is_light {
            rgba(217, 119, 6, 1.0)
        } else {
            rgba(252, 211, 77, 1.0)
        };
        draw_sun_icon(canvas, rx + 12.0, cy, sun_col);
        canvas.draw_text(
            &format!("{}%", state.brightness.level_pct),
            rx + 21.0,
            pill_y + 2.0,
            30.0,
            22.0,
            fmt_num,
            TextAlign::Left,
            text_col,
        );
        state.bar_hitboxes.push((br_rect, HoverZone::BrightnessPill));
        rx += bright_w;
    }

    if mods.vol {
        let vol_rect = RectF {
            x: rx,
            y: pill_y + 2.0,
            w: vol_w,
            h: 22.0,
        };
        if state.hover_zone == HoverZone::VolumePill {
            canvas.fill_round_rect(rx, pill_y + 2.0, vol_w, 22.0, hover_r, hover_col);
        }
        draw_speaker_icon(canvas, rx + 11.0, cy, state.audio.muted, accent_col);
        let vol_lbl = if state.audio.muted {
            "Mute".to_string()
        } else {
            format!("{}%", state.audio.volume_pct)
        };
        canvas.draw_text(
            &vol_lbl,
            rx + 20.0,
            pill_y + 2.0,
            31.0,
            22.0,
            fmt_num,
            TextAlign::Left,
            text_col,
        );
        state.bar_hitboxes.push((vol_rect, HoverZone::VolumePill));
        rx += vol_w;
    }

    if mods.wifi {
        let wf_rect = RectF {
            x: rx,
            y: pill_y + 2.0,
            w: wifi_w,
            h: 22.0,
        };
        if state.hover_zone == HoverZone::WifiPill {
            canvas.fill_round_rect(rx, pill_y + 2.0, wifi_w, 22.0, hover_r, hover_col);
        }
        let wf_col = if state.wifi.enabled && state.wifi.signal_pct > 0 {
            accent2_col
        } else {
            muted_col
        };
        draw_wifi_icon(canvas, rx + 12.0, cy + 1.5, wf_col);
        let ssid_label = if !state.wifi.enabled {
            "Off"
        } else if state.wifi.signal_pct == 0 || state.wifi.ssid == "Disconnected" {
            "No Wi-Fi"
        } else {
            state.wifi.ssid.as_str()
        };
        let ssid_short = truncate_str(ssid_label, 9);
        canvas.draw_text(
            &ssid_short,
            rx + 22.0,
            pill_y + 2.0,
            64.0,
            22.0,
            fmt_main,
            TextAlign::Left,
            text_col,
        );
        state.bar_hitboxes.push((wf_rect, HoverZone::WifiPill));
        rx += wifi_w;
    }

    if mods.bat {
        let bat_col = if state.battery.percent <= 20 && !state.battery.charging {
            rgba(251, 113, 133, 1.0)
        } else if theme.is_light {
            rgba(22, 163, 74, 1.0)
        } else {
            rgba(163, 230, 53, 0.96)
        };
        draw_battery_icon(canvas, rx + 6.0, cy - 4.0, state.battery.percent, bat_col);
        canvas.draw_text(
            &format!("{}%", state.battery.percent),
            rx + 24.0,
            pill_y + 2.0,
            29.0,
            22.0,
            fmt_num,
            TextAlign::Left,
            text_col,
        );
        rx += bat_w + 2.0;
    }

    if mods.bin {
        let trash_rect = RectF {
            x: rx,
            y: pill_y + 2.0,
            w: 22.0,
            h: 22.0,
        };
        let tcx = rx + 11.0;
        if state.hover_zone == HoverZone::RecycleBinBtn {
            canvas.fill_circle(tcx, cy, 10.0, hover_col);
        }
        let has_trash = state.recycle_bin.items > 0;
        draw_recycle_bin_icon(
            canvas,
            tcx,
            cy,
            has_trash,
            if has_trash { text_col } else { muted_col },
        );
        if has_trash {
            canvas.fill_circle(tcx + 5.0, cy + 4.8, 2.1, rgba(251, 191, 36, 1.0));
        }
        state.bar_hitboxes.push((trash_rect, HoverZone::RecycleBinBtn));
        rx += trash_w;
    }

    // Settings Gear Button (always accessible before Pin)
    let gear_rect = RectF {
        x: rx,
        y: pill_y + 2.0,
        w: 22.0,
        h: 22.0,
    };
    let gcx = rx + 11.0;
    let gear_hover = state.hover_zone == HoverZone::SettingsBtn;
    if state.settings_open {
        canvas.fill_circle(gcx, cy, 10.0, rgb_a(theme.accent_rgb, 0.25));
    } else if gear_hover {
        canvas.fill_circle(gcx, cy, 10.0, hover_col);
    }
    draw_gear_icon(
        canvas,
        gcx,
        cy,
        if state.settings_open || gear_hover {
            accent_col
        } else {
            muted_col
        },
    );
    state.bar_hitboxes.push((gear_rect, HoverZone::SettingsBtn));
    rx += gear_w;

    // Pin / Auto-Hide Toggle Pill
    let pin_rect = RectF {
        x: rx,
        y: pill_y + 2.0,
        w: 22.0,
        h: 22.0,
    };
    let pin_hover = state.hover_zone == HoverZone::PinToggle;
    let pcx = rx + 11.0;
    if state.bar_pinned {
        canvas.fill_circle(
            pcx,
            cy,
            10.0,
            if pin_hover {
                rgb_a(theme.accent_rgb, 0.32)
            } else {
                rgb_a(theme.accent_rgb, 0.20)
            },
        );
    } else if pin_hover {
        canvas.fill_circle(pcx, cy, 10.0, hover_col);
    }
    draw_pin_icon(
        canvas,
        pcx,
        cy,
        state.bar_pinned,
        if state.bar_pinned {
            accent_col
        } else {
            muted_col
        },
    );
    state.bar_hitboxes.push((pin_rect, HoverZone::PinToggle));
}

fn draw_gear_icon(
    canvas: &LayeredCanvas,
    cx: f32,
    cy: f32,
    color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
) {
    canvas.stroke_circle(cx, cy, 3.2, 1.4, color);
    for i in 0..6 {
        let ang = (i as f32) * (std::f32::consts::PI / 3.0);
        let x1 = cx + ang.cos() * 3.8;
        let y1 = cy + ang.sin() * 3.8;
        let x2 = cx + ang.cos() * 5.4;
        let y2 = cy + ang.sin() * 5.4;
        canvas.draw_line(x1, y1, x2, y2, 1.5, color);
    }
}

pub fn draw_pin_icon(
    canvas: &LayeredCanvas,
    cx: f32,
    cy: f32,
    pinned: bool,
    color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
) {
    if pinned {
        // Upright locked pushpin
        canvas.draw_line(cx - 3.0, cy - 4.2, cx + 3.0, cy - 4.2, 1.6, color);
        canvas.draw_line(cx - 2.0, cy - 4.2, cx - 2.6, cy + 0.5, 1.4, color);
        canvas.draw_line(cx + 2.0, cy - 4.2, cx + 2.6, cy + 0.5, 1.4, color);
        canvas.draw_line(cx - 4.2, cy + 0.5, cx + 4.2, cy + 0.5, 1.6, color);
        canvas.draw_line(cx, cy + 0.5, cx, cy + 5.0, 1.6, color);
    } else {
        // Tilted unpinned / auto-hide indicator
        canvas.draw_line(cx - 0.5, cy - 4.5, cx + 4.0, cy, 1.5, color);
        canvas.draw_line(cx - 2.5, cy - 1.5, cx + 1.5, cy + 2.5, 1.5, color);
        canvas.draw_line(cx - 0.5, cy + 0.5, cx - 4.2, cy + 4.2, 1.5, color);
    }
}

pub fn draw_music_note(
    canvas: &LayeredCanvas,
    cx: f32,
    cy: f32,
    color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
) {
    canvas.fill_circle(cx - 1.5, cy + 2.5, 2.0, color);
    canvas.draw_line(cx + 0.3, cy + 2.5, cx + 0.3, cy - 3.6, 1.6, color);
    canvas.draw_line(cx + 0.3, cy - 3.6, cx + 3.6, cy - 2.6, 1.6, color);
}

fn draw_sun_icon(
    canvas: &LayeredCanvas,
    cx: f32,
    cy: f32,
    color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
) {
    canvas.stroke_circle(cx, cy, 2.6, 1.4, color);
    for a in 0..8 {
        let ang = (a as f32) * std::f32::consts::FRAC_PI_4;
        let x1 = cx + ang.cos() * 4.2;
        let y1 = cy + ang.sin() * 4.2;
        let x2 = cx + ang.cos() * 5.6;
        let y2 = cy + ang.sin() * 5.6;
        canvas.draw_line(x1, y1, x2, y2, 1.2, color);
    }
}

fn draw_speaker_icon(
    canvas: &LayeredCanvas,
    cx: f32,
    cy: f32,
    muted: bool,
    color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
) {
    canvas.fill_round_rect(cx - 4.5, cy - 2.0, 2.8, 4.0, 0.8, color);
    canvas.draw_line(cx - 1.7, cy - 2.0, cx + 1.2, cy - 4.0, 1.4, color);
    canvas.draw_line(cx + 1.2, cy - 4.0, cx + 1.2, cy + 4.0, 1.4, color);
    canvas.draw_line(cx + 1.2, cy + 4.0, cx - 1.7, cy + 2.0, 1.4, color);
    if muted {
        let err = rgba(251, 113, 133, 1.0);
        canvas.draw_line(cx + 2.8, cy - 2.0, cx + 6.0, cy + 2.0, 1.4, err);
        canvas.draw_line(cx + 6.0, cy - 2.0, cx + 2.8, cy + 2.0, 1.4, err);
    } else {
        canvas.draw_line(cx + 3.2, cy - 2.0, cx + 4.2, cy, 1.2, color);
        canvas.draw_line(cx + 4.2, cy, cx + 3.2, cy + 2.0, 1.2, color);
    }
}

fn draw_wifi_icon(
    canvas: &LayeredCanvas,
    cx: f32,
    cy: f32,
    color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
) {
    canvas.fill_circle(cx, cy + 2.2, 1.3, color);
    canvas.draw_line(cx - 3.0, cy - 0.3, cx, cy - 1.6, 1.3, color);
    canvas.draw_line(cx, cy - 1.6, cx + 3.0, cy - 0.3, 1.3, color);
    canvas.draw_line(cx - 5.2, cy - 2.8, cx, cy - 4.6, 1.3, color);
    canvas.draw_line(cx, cy - 4.6, cx + 5.2, cy - 2.8, 1.3, color);
}

fn draw_battery_icon(
    canvas: &LayeredCanvas,
    x: f32,
    y: f32,
    pct: u8,
    color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
) {
    canvas.stroke_round_rect(x, y, 13.0, 8.0, 1.8, 1.3, color);
    canvas.fill_round_rect(x + 13.4, y + 2.2, 1.6, 3.6, 0.7, color);
    let fill_w = ((pct as f32 / 100.0) * 9.5).max(1.5);
    canvas.fill_round_rect(x + 1.8, y + 1.8, fill_w, 4.4, 0.8, color);
}

fn draw_recycle_bin_icon(
    canvas: &LayeredCanvas,
    cx: f32,
    cy: f32,
    has_items: bool,
    color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
) {
    // Handle & lid
    canvas.draw_line(cx - 2.0, cy - 5.2, cx + 2.0, cy - 5.2, 1.3, color);
    canvas.draw_line(cx - 4.8, cy - 3.6, cx + 4.8, cy - 3.6, 1.4, color);
    // Bucket body
    canvas.draw_line(cx - 3.8, cy - 3.6, cx - 3.0, cy + 4.8, 1.3, color);
    canvas.draw_line(cx + 3.8, cy - 3.6, cx + 3.0, cy + 4.8, 1.3, color);
    canvas.draw_line(cx - 3.0, cy + 4.8, cx + 3.0, cy + 4.8, 1.4, color);
    // Vertical ribs
    if has_items {
        canvas.draw_line(cx - 1.2, cy - 1.8, cx - 1.0, cy + 3.0, 1.1, color);
        canvas.draw_line(cx + 1.2, cy - 1.8, cx + 1.0, cy + 3.0, 1.1, color);
    } else {
        canvas.draw_line(cx, cy - 1.8, cx, cy + 3.0, 1.1, color);
    }
}

fn format_net_short(bps: u64) -> String {
    if bps >= 1_048_576 {
        format!("{:.1}M", bps as f64 / 1_048_576.0)
    } else if bps >= 1_024 {
        format!("{}K", bps / 1_024)
    } else {
        format!("{}B", bps)
    }
}

pub fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let head: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{}…", head)
    }
}
