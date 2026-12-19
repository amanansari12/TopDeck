use crate::state::{AppState, HitAction, PopoverAction, RectF};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::format::truncate_str;
use crate::ui::icons::draw_wifi_signal_bars;
use crate::ui::widgets::{draw_scrollbar, push_clipped_hit};

const WIFI_LIST_TOP: f32 = 84.0;
const WIFI_VIEWPORT_MAX_H: f32 = 286.0;

fn wifi_row_drawer_height(
    state: &AppState,
    ssid: &str,
    connected: bool,
    secured: bool,
    saved: bool,
) -> f32 {
    if state.wifi_expanded_ssid.as_deref() != Some(ssid) {
        return 0.0;
    }
    if connected {
        72.0
    } else if secured && !saved {
        if state.wifi_error.is_some() {
            124.0
        } else {
            98.0
        }
    } else {
        0.0
    }
}

fn wifi_list_content_height(state: &AppState) -> f32 {
    let mut h = 0.0;
    for net in state.wifi.networks.iter().take(32) {
        let dh = wifi_row_drawer_height(state, &net.ssid, net.connected, net.secured, net.saved);
        h += 46.0 + dh + 6.0;
    }
    h
}

pub(super) fn wifi_popover_height(state: &AppState) -> f32 {
    if !state.wifi.enabled {
        return 204.0;
    }
    if state.wifi.networks.is_empty() {
        return 154.0;
    }
    let content_h = wifi_list_content_height(state);
    let viewport_h = content_h.min(WIFI_VIEWPORT_MAX_H).max(54.0);
    WIFI_LIST_TOP + viewport_h + 10.0
}

pub(super) fn render_wifi_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.86);
    let border_col = rgba_t(theme.border_rgba);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let track_col = rgba_t(theme.track_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let accent2_col = rgb_a(theme.accent2_rgb, 1.0);

    // Header
    canvas.draw_text(
        "Wi-Fi",
        18.0,
        12.0,
        120.0,
        20.0,
        &canvas.fmt_bold,
        TextAlign::Left,
        text_col,
    );
    let (dot_col, status_txt) = if !state.wifi.enabled {
        (muted_col, "Wi-Fi is Off".to_string())
    } else if let Some(ref target) = state.wifi_connecting_ssid {
        (
            accent_col,
            format!("Connecting to {}...", truncate_str(target, 16)),
        )
    } else if state.wifi_scanning {
        (accent_col, "Scanning nearby networks...".to_string())
    } else if state.wifi.signal_pct > 0
        && !state.wifi.ssid.is_empty()
        && state.wifi.ssid != "Disconnected"
    {
        (
            accent2_col,
            format!("{} · {}%", truncate_str(&state.wifi.ssid, 16), state.wifi.signal_pct),
        )
    } else {
        (
            muted_col,
            format!("Not connected · {} found", state.wifi.networks.len()),
        )
    };
    canvas.fill_circle(21.0, 39.0, 3.0, dot_col);
    canvas.draw_text(
        &status_txt,
        29.0,
        31.0,
        w - 126.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    // Rescan Button ('↺')
    let scan_r = RectF {
        x: w - 92.0,
        y: 14.0,
        w: 26.0,
        h: 26.0,
    };
    canvas.fill_circle(scan_r.x + 13.0, scan_r.y + 13.0, 13.0, chip_col);
    canvas.stroke_circle(scan_r.x + 13.0, scan_r.y + 13.0, 13.0, 1.0, border_col);
    let scx = scan_r.x + 13.0;
    let scy = scan_r.y + 13.0;
    let scan_ic_col = if !state.wifi.enabled {
        rgb_a(theme.muted_rgb, 0.35)
    } else if state.wifi_scanning {
        accent_col
    } else {
        text_col
    };
    canvas.stroke_circle(scx, scy, 5.2, 1.4, scan_ic_col);
    canvas.fill_round_rect(
        scx + 1.5,
        scy - 6.5,
        4.0,
        4.0,
        1.0,
        rgb_a(theme.bg_rgb, 1.0),
    );
    canvas.draw_line(scx + 2.2, scy - 5.8, scx + 5.6, scy - 3.0, 1.5, scan_ic_col);
    canvas.draw_line(scx + 5.6, scy - 3.0, scx + 2.2, scy - 1.2, 1.5, scan_ic_col);
    if state.wifi.enabled {
        state.popover_actions.push(HitAction {
            rect: scan_r,
            action: PopoverAction::RefreshWifiScan,
        });
    }

    // Master Wi-Fi On/Off Switch
    let sw_r = RectF {
        x: w - 56.0,
        y: 17.0,
        w: 40.0,
        h: 20.0,
    };
    canvas.fill_round_rect(
        sw_r.x,
        sw_r.y,
        sw_r.w,
        sw_r.h,
        10.0,
        if state.wifi.enabled {
            accent_col
        } else {
            track_col
        },
    );
    let knob_x = if state.wifi.enabled {
        sw_r.x + sw_r.w - 10.0
    } else {
        sw_r.x + 10.0
    };
    canvas.fill_circle(
        knob_x,
        sw_r.y + 10.0,
        7.5,
        if state.wifi.enabled {
            rgb_a(theme.dark_on_accent, 1.0)
        } else {
            rgba(255, 255, 255, 0.92)
        },
    );
    state.popover_actions.push(HitAction {
        rect: sw_r,
        action: PopoverAction::ToggleWifiPower,
    });

    canvas.draw_line(14.0, 54.0, w - 14.0, 54.0, 1.0, border_col);

    // Off State
    if !state.wifi.enabled {
        canvas.fill_circle(w * 0.5, 92.0, 20.0, chip_col);
        canvas.stroke_circle(w * 0.5, 92.0, 20.0, 1.0, border_col);
        canvas.draw_line(w * 0.5 - 7.0, 85.0, w * 0.5 + 7.0, 99.0, 1.8, muted_col);
        canvas.draw_text(
            "Wi-Fi Adapter Turned Off",
            20.0,
            118.0,
            w - 40.0,
            18.0,
            &canvas.fmt_semi,
            TextAlign::Center,
            text_col,
        );
        canvas.draw_text(
            "Turn Wi-Fi on to view & connect to networks",
            20.0,
            137.0,
            w - 40.0,
            16.0,
            &canvas.fmt_small,
            TextAlign::Center,
            muted_col,
        );
        let on_btn = RectF {
            x: (w - 132.0) * 0.5,
            y: 162.0,
            w: 132.0,
            h: 28.0,
        };
        canvas.fill_round_rect(on_btn.x, on_btn.y, on_btn.w, on_btn.h, 14.0, accent_col);
        canvas.draw_text(
            "Turn Wi-Fi On",
            on_btn.x,
            on_btn.y,
            on_btn.w,
            on_btn.h,
            &canvas.fmt_semi,
            TextAlign::Center,
            rgb_a(theme.dark_on_accent, 1.0),
        );
        state.popover_actions.push(HitAction {
            rect: on_btn,
            action: PopoverAction::ToggleWifiPower,
        });
        return;
    }

    canvas.draw_text(
        "AVAILABLE NETWORKS",
        18.0,
        62.0,
        160.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );
    canvas.draw_text(
        &format!("{} found", state.wifi.networks.len()),
        w - 98.0,
        62.0,
        80.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Right,
        muted_col,
    );

    if state.wifi.networks.is_empty() {
        canvas.draw_text(
            if state.wifi_scanning {
                "Scanning nearby Wi-Fi networks..."
            } else {
                "No nearby Wi-Fi networks detected yet"
            },
            18.0,
            96.0,
            w - 36.0,
            26.0,
            &canvas.fmt_regular,
            TextAlign::Center,
            muted_col,
        );
        return;
    }

    let content_h = wifi_list_content_height(state);
    let viewport_h = content_h.min(WIFI_VIEWPORT_MAX_H).max(54.0);
    let max_scroll = (content_h - viewport_h).max(0.0);
    state.wifi_scroll_y = state.wifi_scroll_y.clamp(0.0, max_scroll);
    let scroll_y = state.wifi_scroll_y;
    let list_top = WIFI_LIST_TOP;
    let list_bot = WIFI_LIST_TOP + viewport_h;

    canvas.push_clip(10.0, list_top, w - 20.0, viewport_h);

    let mut cur_y = list_top - scroll_y;
    let nets_snapshot = state.wifi.networks.clone();
    for (idx, net) in nets_snapshot.iter().take(32).enumerate() {
        let drawer_h = wifi_row_drawer_height(state, &net.ssid, net.connected, net.secured, net.saved);
        let box_h = 46.0 + drawer_h;
        if cur_y + box_h < list_top - 4.0 || cur_y > list_bot + 4.0 {
            cur_y += box_h + 6.0;
            continue;
        }
        let is_exp = drawer_h > 0.0;
        let is_busy = state.wifi_connecting_ssid.as_deref() == Some(net.ssid.as_str());

        let box_fill = if net.connected {
            rgb_a(theme.accent_rgb, 0.13)
        } else if is_exp {
            rgb_a(theme.accent_rgb, 0.09)
        } else {
            chip_col
        };
        let box_stroke = if net.connected {
            rgb_a(theme.accent_rgb, 0.50)
        } else if is_exp {
            rgb_a(theme.accent_rgb, 0.44)
        } else {
            border_col
        };
        canvas.fill_round_rect(14.0, cur_y, w - 28.0, box_h, 13.0, box_fill);
        canvas.stroke_round_rect(14.0, cur_y, w - 28.0, box_h, 13.0, 1.0, box_stroke);

        let row = RectF {
            x: 14.0,
            y: cur_y,
            w: w - 28.0,
            h: 46.0,
        };

        // Signal badge box
        canvas.fill_round_rect(
            22.0,
            cur_y + 9.0,
            28.0,
            28.0,
            8.0,
            if net.connected {
                rgb_a(theme.accent_rgb, 0.20)
            } else {
                chip_col
            },
        );
        draw_wifi_signal_bars(
            canvas,
            28.5,
            cur_y + 17.0,
            net.signal_pct,
            if net.connected { accent_col } else { text_col },
            track_col,
        );
        if net.secured {
            canvas.fill_round_rect(42.0, cur_y + 29.0, 6.0, 5.0, 1.2, muted_col);
        }

        canvas.draw_text(
            &truncate_str(&net.ssid, 20),
            58.0,
            cur_y + 7.0,
            w - 154.0,
            17.0,
            &canvas.fmt_semi,
            TextAlign::Left,
            text_col,
        );
        let sub_label = if is_busy {
            "Connecting & verifying key...".to_string()
        } else if net.connected {
            format!("Connected · {}", net.security_label)
        } else if net.saved {
            format!("Saved · {}", net.security_label)
        } else {
            net.security_label.clone()
        };
        canvas.draw_text(
            &sub_label,
            58.0,
            cur_y + 24.0,
            w - 154.0,
            15.0,
            &canvas.fmt_small,
            TextAlign::Left,
            if net.connected { accent_col } else { muted_col },
        );

        canvas.draw_text(
            &format!("{}%", net.signal_pct),
            w - 102.0,
            cur_y + 14.0,
            34.0,
            18.0,
            &canvas.fmt_mono,
            TextAlign::Right,
            muted_col,
        );
        if net.connected || net.saved {
            let tag_col = if net.connected {
                rgb_a(theme.accent_rgb, 0.22)
            } else {
                chip_col
            };
            canvas.fill_round_rect(w - 64.0, cur_y + 14.0, 42.0, 18.0, 9.0, tag_col);
            canvas.draw_text(
                if net.connected { "Active" } else { "Saved" },
                w - 64.0,
                cur_y + 14.0,
                42.0,
                18.0,
                &canvas.fmt_small,
                TextAlign::Center,
                if net.connected { accent_col } else { muted_col },
            );
        }

        push_clipped_hit(
            &mut state.popover_actions,
            row,
            PopoverAction::SelectWifiNetwork(idx),
            list_top,
            list_bot,
        );

        // Inline Drawer
        if is_exp && net.connected {
            let dy = cur_y + 46.0;
            canvas.draw_line(22.0, dy, w - 22.0, dy, 1.0, border_col);
            let band = if state.wifi.band_label.is_empty() {
                "Wi-Fi Link Active"
            } else {
                state.wifi.band_label.as_str()
            };
            let ip = if state.wifi.ip_addr.is_empty() {
                "IP pending".to_string()
            } else {
                format!("IP {}", state.wifi.ip_addr)
            };
            canvas.draw_text(
                band,
                22.0,
                dy + 8.0,
                130.0,
                16.0,
                &canvas.fmt_mono,
                TextAlign::Left,
                muted_col,
            );
            canvas.draw_text(
                &ip,
                w - 152.0,
                dy + 8.0,
                130.0,
                16.0,
                &canvas.fmt_mono,
                TextAlign::Right,
                muted_col,
            );

            let forget_r = RectF {
                x: w - 190.0,
                y: dy + 32.0,
                w: 76.0,
                h: 28.0,
            };
            canvas.fill_round_rect(
                forget_r.x,
                forget_r.y,
                forget_r.w,
                forget_r.h,
                14.0,
                rgba(244, 63, 94, 0.18),
            );
            canvas.stroke_round_rect(
                forget_r.x,
                forget_r.y,
                forget_r.w,
                forget_r.h,
                14.0,
                1.0,
                rgba(251, 113, 133, 0.38),
            );
            canvas.draw_text(
                "Forget",
                forget_r.x,
                forget_r.y,
                forget_r.w,
                forget_r.h,
                &canvas.fmt_semi,
                TextAlign::Center,
                if theme.is_light {
                    rgba(190, 18, 60, 1.0)
                } else {
                    rgba(253, 164, 175, 1.0)
                },
            );
            push_clipped_hit(
                &mut state.popover_actions,
                forget_r,
                PopoverAction::ForgetWifi,
                list_top,
                list_bot,
            );

            let disc_r = RectF {
                x: w - 106.0,
                y: dy + 32.0,
                w: 84.0,
                h: 28.0,
            };
            canvas.fill_round_rect(disc_r.x, disc_r.y, disc_r.w, disc_r.h, 14.0, chip_col);
            canvas.stroke_round_rect(disc_r.x, disc_r.y, disc_r.w, disc_r.h, 14.0, 1.0, border_col);
            canvas.draw_text(
                "Disconnect",
                disc_r.x,
                disc_r.y,
                disc_r.w,
                disc_r.h,
                &canvas.fmt_semi,
                TextAlign::Center,
                text_col,
            );
            push_clipped_hit(
                &mut state.popover_actions,
                disc_r,
                PopoverAction::DisconnectWifi,
                list_top,
                list_bot,
            );
        } else if is_exp && net.secured && !net.saved {
            let dy = cur_y + 46.0;
            canvas.draw_line(22.0, dy, w - 22.0, dy, 1.0, border_col);

            // Password Text Box
            let pw_box = RectF {
                x: 22.0,
                y: dy + 8.0,
                w: w - 44.0,
                h: 30.0,
            };
            let eye_r = RectF {
                x: pw_box.x + pw_box.w - 46.0,
                y: pw_box.y + 3.0,
                w: 42.0,
                h: 24.0,
            };
            let focus_r = RectF {
                x: pw_box.x,
                y: pw_box.y,
                w: pw_box.w - 48.0,
                h: pw_box.h,
            };
            let input_bg = if theme.is_light {
                rgba(255, 255, 255, 0.90)
            } else {
                rgba(6, 9, 17, 0.88)
            };
            canvas.fill_round_rect(pw_box.x, pw_box.y, pw_box.w, pw_box.h, 9.0, input_bg);
            canvas.stroke_round_rect(
                pw_box.x,
                pw_box.y,
                pw_box.w,
                pw_box.h,
                9.0,
                if state.wifi_pw_focused { 1.4 } else { 1.0 },
                if state.wifi_pw_focused {
                    accent_col
                } else {
                    border_col
                },
            );

            let show_caret = state.wifi_pw_focused && state.caret_visible;
            let display_pw = if state.wifi_password.is_empty() {
                if state.wifi_pw_focused {
                    if show_caret {
                        "|".to_string()
                    } else {
                        String::new()
                    }
                } else {
                    "Click & type Wi-Fi password".to_string()
                }
            } else if state.wifi_pw_visible {
                let shown = truncate_str(&state.wifi_password, 24);
                if show_caret {
                    format!("{}|", shown)
                } else {
                    shown
                }
            } else {
                let dots = "•".repeat(state.wifi_password.chars().count().min(22));
                if show_caret {
                    format!("{}|", dots)
                } else {
                    dots
                }
            };
            canvas.draw_text(
                &display_pw,
                pw_box.x + 10.0,
                pw_box.y,
                pw_box.w - 58.0,
                pw_box.h,
                &canvas.fmt_regular,
                TextAlign::Left,
                if state.wifi_password.is_empty() && !state.wifi_pw_focused {
                    muted_col
                } else {
                    text_col
                },
            );
            push_clipped_hit(
                &mut state.popover_actions,
                focus_r,
                PopoverAction::FocusWifiPassword,
                list_top,
                list_bot,
            );

            canvas.draw_text(
                if state.wifi_pw_visible { "Hide" } else { "Show" },
                eye_r.x,
                eye_r.y,
                eye_r.w,
                eye_r.h,
                &canvas.fmt_small,
                TextAlign::Center,
                accent_col,
            );
            push_clipped_hit(
                &mut state.popover_actions,
                eye_r,
                PopoverAction::ToggleWifiPasswordVisible,
                list_top,
                list_bot,
            );

            let mut next_y = dy + 44.0;
            if let Some(ref err) = state.wifi_error {
                canvas.fill_round_rect(22.0, next_y, w - 44.0, 20.0, 6.0, rgba(244, 63, 94, 0.14));
                canvas.draw_text(
                    &truncate_str(err, 38),
                    28.0,
                    next_y,
                    w - 56.0,
                    20.0,
                    &canvas.fmt_small,
                    TextAlign::Left,
                    rgba(251, 113, 133, 1.0),
                );
                next_y += 26.0;
            }

            // Connect automatically checkbox + Security
            let chk_r = RectF {
                x: 22.0,
                y: next_y,
                w: 165.0,
                h: 18.0,
            };
            canvas.fill_round_rect(
                22.0,
                next_y + 2.0,
                14.0,
                14.0,
                4.0,
                if state.wifi_auto_connect {
                    accent_col
                } else {
                    chip_col
                },
            );
            canvas.stroke_round_rect(22.0, next_y + 2.0, 14.0, 14.0, 4.0, 1.0, border_col);
            if state.wifi_auto_connect {
                canvas.draw_text(
                    "✓",
                    22.0,
                    next_y + 1.0,
                    14.0,
                    15.0,
                    &canvas.fmt_small,
                    TextAlign::Center,
                    rgb_a(theme.dark_on_accent, 1.0),
                );
            }
            canvas.draw_text(
                "Connect automatically",
                42.0,
                next_y,
                145.0,
                18.0,
                &canvas.fmt_small,
                TextAlign::Left,
                muted_col,
            );
            push_clipped_hit(
                &mut state.popover_actions,
                chk_r,
                PopoverAction::ToggleWifiAutoConnect,
                list_top,
                list_bot,
            );

            // Cancel & Connect Buttons
            let by = next_y + 22.0;
            let cancel_r = RectF {
                x: w - 180.0,
                y: by,
                w: 72.0,
                h: 26.0,
            };
            canvas.fill_round_rect(
                cancel_r.x,
                cancel_r.y,
                cancel_r.w,
                cancel_r.h,
                13.0,
                chip_col,
            );
            canvas.stroke_round_rect(
                cancel_r.x,
                cancel_r.y,
                cancel_r.w,
                cancel_r.h,
                13.0,
                1.0,
                border_col,
            );
            canvas.draw_text(
                "Cancel",
                cancel_r.x,
                cancel_r.y,
                cancel_r.w,
                cancel_r.h,
                &canvas.fmt_semi,
                TextAlign::Center,
                text_col,
            );
            push_clipped_hit(
                &mut state.popover_actions,
                cancel_r,
                PopoverAction::CancelWifiDrawer,
                list_top,
                list_bot,
            );

            let conn_r = RectF {
                x: w - 102.0,
                y: by,
                w: 80.0,
                h: 26.0,
            };
            canvas.fill_round_rect(conn_r.x, conn_r.y, conn_r.w, conn_r.h, 13.0, accent_col);
            canvas.draw_text(
                if is_busy { "Joining" } else { "Connect" },
                conn_r.x,
                conn_r.y,
                conn_r.w,
                conn_r.h,
                &canvas.fmt_semi,
                TextAlign::Center,
                rgb_a(theme.dark_on_accent, 1.0),
            );
            push_clipped_hit(
                &mut state.popover_actions,
                conn_r,
                PopoverAction::SubmitWifiPassword,
                list_top,
                list_bot,
            );
        }

        cur_y += box_h + 6.0;
    }

    canvas.pop_clip();

    draw_scrollbar(
        canvas,
        w,
        list_top,
        viewport_h,
        content_h,
        scroll_y,
        max_scroll,
        track_col,
        theme.accent_rgb,
    );
}
