use crate::state::{
    AppState, HitAction, MediaPlaybackState, MediaSource, PopoverAction, PopoverKind, PowerMode,
    RectF,
};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::render_bar::{draw_music_note, truncate_str};

pub fn popover_dimensions(kind: PopoverKind, state: &AppState) -> (f32, f32) {
    match kind {
        PopoverKind::Music => {
            if state.media.state == MediaPlaybackState::Idle {
                (236.0, 44.0)
            } else {
                (310.0, 128.0)
            }
        }
        PopoverKind::DateTime => (286.0, 232.0),
        PopoverKind::Brightness => (264.0, 118.0),
        PopoverKind::Volume => {
            let rows = state.audio.sessions.len().min(5);
            if rows == 0 {
                (284.0, 122.0)
            } else {
                (284.0, 134.0 + rows as f32 * 44.0)
            }
        }
        PopoverKind::Wifi => (328.0, wifi_popover_height(state)),
        PopoverKind::Battery => (268.0, 126.0),
        PopoverKind::SystemStats => (284.0, 200.0),
        PopoverKind::RecycleBin => (256.0, 124.0),
        PopoverKind::AddTab => {
            let count = (state.open_tabs.len() + state.extra_catalog.len()).clamp(1, 8) as f32;
            (252.0, 68.0 + count * 32.0)
        }
        PopoverKind::AppPreview(_) => (228.0, 156.0),
    }
}

pub fn render_popover(
    canvas: &LayeredCanvas,
    state: &mut AppState,
    kind: PopoverKind,
    w: f32,
    h: f32,
) {
    state.popover_actions.clear();

    let theme = state.settings.resolve_theme();
    let radius = match kind {
        PopoverKind::AppPreview(_) => theme.card_radius.min(16.0),
        PopoverKind::Music => theme.card_radius.min(24.0),
        _ => theme.card_radius.min(24.0),
    };
    canvas.draw_glass_surface(2.0, 2.0, w - 4.0, h - 4.0, radius, &theme, true);

    match kind {
        PopoverKind::Music => render_music_popover(canvas, state, w),
        PopoverKind::DateTime => render_datetime_popover(canvas, state, w),
        PopoverKind::Brightness => render_brightness_popover(canvas, state, w),
        PopoverKind::Volume => render_volume_popover(canvas, state, w),
        PopoverKind::Wifi => render_wifi_popover(canvas, state, w),
        PopoverKind::Battery => render_battery_popover(canvas, state, w),
        PopoverKind::SystemStats => render_system_stats_popover(canvas, state, w),
        PopoverKind::RecycleBin => render_recycle_bin_popover(canvas, state, w),
        PopoverKind::AddTab => render_add_tab_popover(canvas, state, w),
        PopoverKind::AppPreview(id) => render_app_preview_popover(canvas, state, id, w),
    }
}

fn render_music_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let accent = if state.media.source == MediaSource::Spotify {
        rgb_a(theme.accent2_rgb, 1.0)
    } else {
        rgb_a(theme.accent_rgb, 1.0)
    };
    let track_col = rgba_t(theme.track_rgba);
    let chip_col = rgba_t(theme.inner_chip_rgba);

    // True slim horizontal capsule pill when Idle (236x44)
    if state.media.state == MediaPlaybackState::Idle {
        canvas.fill_circle(22.0, 22.0, 12.0, chip_col);
        draw_music_note(canvas, 22.0, 22.0, muted_col);
        canvas.draw_text(
            "Nothing Playing",
            39.0,
            7.0,
            106.0,
            15.0,
            &canvas.fmt_small,
            TextAlign::Left,
            text_col,
        );
        canvas.draw_text(
            "Spotify & System idle",
            39.0,
            22.0,
            106.0,
            14.0,
            &canvas.fmt_small,
            TextAlign::Left,
            muted_col,
        );
        let btn = RectF {
            x: w - 90.0,
            y: 9.0,
            w: 80.0,
            h: 26.0,
        };
        canvas.fill_round_rect(btn.x, btn.y, btn.w, btn.h, 13.0, rgb_a(theme.accent2_rgb, 0.92));
        canvas.draw_text(
            "Spotify",
            btn.x,
            btn.y,
            btn.w,
            btn.h,
            &canvas.fmt_small,
            TextAlign::Center,
            rgb_a(theme.dark_on_accent, 1.0),
        );
        state.popover_actions.push(HitAction {
            rect: btn,
            action: PopoverAction::LaunchSpotify,
        });
        return;
    }

    let is_sp = state.media.source == MediaSource::Spotify;
    let s_idx = audio_session_index_for_media(state);

    // 1. Top Micro-Strip (y=8..27): [Spotify | System] Pill + App Volume Readout
    canvas.fill_round_rect(12.0, 8.0, 114.0, 19.0, 9.5, chip_col);
    let sp_rect = RectF {
        x: 14.0,
        y: 10.0,
        w: 54.0,
        h: 15.0,
    };
    let sys_rect = RectF {
        x: 70.0,
        y: 10.0,
        w: 54.0,
        h: 15.0,
    };
    if is_sp {
        canvas.fill_round_rect(
            sp_rect.x,
            sp_rect.y,
            sp_rect.w,
            sp_rect.h,
            7.5,
            rgb_a(theme.accent2_rgb, 0.92),
        );
    } else {
        canvas.fill_round_rect(
            sys_rect.x,
            sys_rect.y,
            sys_rect.w,
            sys_rect.h,
            7.5,
            rgb_a(theme.accent_rgb, 0.92),
        );
    }
    canvas.draw_text(
        "Spotify",
        sp_rect.x,
        sp_rect.y,
        sp_rect.w,
        sp_rect.h,
        &canvas.fmt_small,
        TextAlign::Center,
        if is_sp {
            rgb_a(theme.dark_on_accent, 1.0)
        } else {
            muted_col
        },
    );
    canvas.draw_text(
        "System",
        sys_rect.x,
        sys_rect.y,
        sys_rect.w,
        sys_rect.h,
        &canvas.fmt_small,
        TextAlign::Center,
        if !is_sp {
            rgb_a(theme.dark_on_accent, 1.0)
        } else {
            muted_col
        },
    );
    state.popover_actions.push(HitAction {
        rect: sp_rect,
        action: PopoverAction::SourceSpotify,
    });
    state.popover_actions.push(HitAction {
        rect: sys_rect,
        action: PopoverAction::SourceSystem,
    });

    let (vol_pct, vol_muted, vol_name) = if let Some(idx) = s_idx {
        let sess = &state.audio.sessions[idx];
        (sess.volume_pct, sess.muted, sess.label.clone())
    } else {
        (
            state.audio.volume_pct,
            state.audio.muted,
            if state.media.app_label.is_empty() {
                "Master".to_string()
            } else {
                state.media.app_label.clone()
            },
        )
    };
    let status_txt = if vol_muted {
        format!("{} · Muted", vol_name)
    } else {
        format!("{} · {}%", vol_name, vol_pct)
    };
    canvas.draw_text(
        &status_txt,
        w - 134.0,
        8.0,
        122.0,
        19.0,
        &canvas.fmt_small,
        TextAlign::Right,
        muted_col,
    );

    // 2. Compact Hero Row (y=32..66): [34x34 Art] [Title / Artist] [Prev | Play | Next]
    canvas.fill_round_rect(12.0, 32.0, 34.0, 34.0, 11.0, accent);
    draw_music_note(canvas, 29.0, 49.0, rgba(255, 255, 255, 0.96));

    let title = truncate_str(&state.media.title, 17);
    let artist = if state.media.artist.is_empty() {
        state.media.app_label.clone()
    } else {
        truncate_str(&state.media.artist, 20)
    };
    canvas.draw_text(
        &title,
        52.0,
        32.0,
        w - 148.0,
        17.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        &artist,
        52.0,
        50.0,
        w - 148.0,
        15.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    let prev_r = RectF {
        x: w - 92.0,
        y: 37.0,
        w: 24.0,
        h: 24.0,
    };
    let play_r = RectF {
        x: w - 65.0,
        y: 34.0,
        w: 30.0,
        h: 30.0,
    };
    let next_r = RectF {
        x: w - 32.0,
        y: 37.0,
        w: 24.0,
        h: 24.0,
    };

    canvas.fill_circle(prev_r.x + 12.0, prev_r.y + 12.0, 12.0, chip_col);
    canvas.draw_text("⏮", prev_r.x, prev_r.y, prev_r.w, prev_r.h, &canvas.fmt_small, TextAlign::Center, text_col);

    canvas.fill_circle(play_r.x + 15.0, play_r.y + 15.0, 15.0, text_col);
    let play_sym = if state.media.state == MediaPlaybackState::Playing {
        "⏸"
    } else {
        "▶"
    };
    canvas.draw_text(
        play_sym,
        play_r.x,
        play_r.y,
        play_r.w,
        play_r.h,
        &canvas.fmt_semi,
        TextAlign::Center,
        rgb_a(theme.bg_rgb, 1.0),
    );

    canvas.fill_circle(next_r.x + 12.0, next_r.y + 12.0, 12.0, chip_col);
    canvas.draw_text("⏭", next_r.x, next_r.y, next_r.w, next_r.h, &canvas.fmt_small, TextAlign::Center, text_col);

    state.popover_actions.push(HitAction {
        rect: prev_r,
        action: PopoverAction::MediaPrev,
    });
    state.popover_actions.push(HitAction {
        rect: play_r,
        action: PopoverAction::MediaPlayPause,
    });
    state.popover_actions.push(HitAction {
        rect: next_r,
        action: PopoverAction::MediaNext,
    });

    // 3. Inline Time + Interactive Click/Drag Seek Scrubber
    let elapsed = fmt_mm_ss(state.media.position_secs);
    let total = fmt_mm_ss(state.media.duration_secs);
    canvas.draw_text(&elapsed, 12.0, 72.0, 34.0, 16.0, &canvas.fmt_small, TextAlign::Left, muted_col);
    let seek_r = RectF {
        x: 46.0,
        y: 71.0,
        w: w - 92.0,
        h: 18.0,
    };
    let frac = if state.media.duration_secs > 0 {
        (state.media.position_secs as f32 / state.media.duration_secs as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    draw_themed_slider(canvas, &seek_r, frac, track_col, accent);
    state.popover_actions.push(HitAction {
        rect: seek_r,
        action: PopoverAction::MediaSeekBar,
    });
    canvas.draw_text(&total, w - 46.0, 72.0, 34.0, 16.0, &canvas.fmt_small, TextAlign::Right, muted_col);

    // 4. Bottom Dedicated Full-Width App Volume Pill Strip
    canvas.fill_round_rect(12.0, 95.0, w - 24.0, 24.0, 12.0, chip_col);
    canvas.stroke_round_rect(12.0, 95.0, w - 24.0, 24.0, 12.0, 1.0, rgba_t(theme.border_rgba));

    let mute_r = RectF {
        x: 16.0,
        y: 97.0,
        w: 20.0,
        h: 20.0,
    };
    canvas.fill_circle(
        mute_r.x + 10.0,
        mute_r.y + 10.0,
        10.0,
        if vol_muted { rgba(244, 63, 94, 0.85) } else { chip_col },
    );
    canvas.draw_text(
        if vol_muted { "🔇" } else { "🔊" },
        mute_r.x,
        mute_r.y,
        mute_r.w,
        mute_r.h,
        &canvas.fmt_small,
        TextAlign::Center,
        if vol_muted { rgba(255, 255, 255, 0.98) } else { text_col },
    );
    state.popover_actions.push(HitAction {
        rect: mute_r,
        action: s_idx
            .map(PopoverAction::ToggleAppMute)
            .unwrap_or(PopoverAction::ToggleMute),
    });

    let app_slider = RectF {
        x: 42.0,
        y: 98.0,
        w: w - 92.0,
        h: 18.0,
    };
    let vol_frac = if vol_muted { 0.0 } else { vol_pct as f32 / 100.0 };
    let vol_col = if vol_muted { rgba(244, 63, 94, 0.70) } else { accent };
    draw_themed_slider(canvas, &app_slider, vol_frac, track_col, vol_col);
    state.popover_actions.push(HitAction {
        rect: app_slider,
        action: s_idx
            .map(PopoverAction::AppVolumeSlider)
            .unwrap_or(PopoverAction::VolumeSlider),
    });

    let pct_txt = if vol_muted {
        "Mute".to_string()
    } else {
        format!("{}%", vol_pct)
    };
    canvas.draw_text(&pct_txt, w - 50.0, 97.0, 34.0, 20.0, &canvas.fmt_small, TextAlign::Right, text_col);
}

fn audio_session_index_for_media(state: &AppState) -> Option<usize> {
    let want = state.media.app_label.trim().to_ascii_lowercase();
    if !want.is_empty() {
        if let Some(idx) = state.audio.sessions.iter().position(|s| {
            s.label.eq_ignore_ascii_case(&want)
                || s.exe_name.to_ascii_lowercase().contains(&want)
        }) {
            return Some(idx);
        }
    }
    if state.media.source == MediaSource::Spotify {
        if let Some(idx) = state
            .audio
            .sessions
            .iter()
            .position(|s| s.exe_name.to_ascii_lowercase().contains("spotify"))
        {
            return Some(idx);
        }
    }
    state.audio.sessions.iter().position(|s| s.active)
}

fn render_datetime_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let month_name = match state.cal_month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        _ => "December",
    };

    canvas.draw_text(
        &format!("{} {}", month_name, state.cal_year),
        18.0,
        14.0,
        150.0,
        24.0,
        &canvas.fmt_bold,
        TextAlign::Left,
        rgba(255, 255, 255, 0.96),
    );

    let prev_m = RectF {
        x: w - 122.0,
        y: 14.0,
        w: 24.0,
        h: 24.0,
    };
    let today_btn = RectF {
        x: w - 94.0,
        y: 14.0,
        w: 50.0,
        h: 24.0,
    };
    let next_m = RectF {
        x: w - 40.0,
        y: 14.0,
        w: 24.0,
        h: 24.0,
    };

    canvas.fill_circle(prev_m.x + 12.0, prev_m.y + 12.0, 12.0, rgba(255, 255, 255, 0.09));
    canvas.draw_text("<", prev_m.x, prev_m.y, prev_m.w, prev_m.h, &canvas.fmt_semi, TextAlign::Center, rgba(255, 255, 255, 0.85));

    canvas.fill_round_rect(today_btn.x, today_btn.y, today_btn.w, today_btn.h, 12.0, rgba(56, 189, 248, 0.22));
    canvas.draw_text("Today", today_btn.x, today_btn.y, today_btn.w, today_btn.h, &canvas.fmt_small, TextAlign::Center, rgba(125, 211, 252, 1.0));

    canvas.fill_circle(next_m.x + 12.0, next_m.y + 12.0, 12.0, rgba(255, 255, 255, 0.09));
    canvas.draw_text(">", next_m.x, next_m.y, next_m.w, next_m.h, &canvas.fmt_semi, TextAlign::Center, rgba(255, 255, 255, 0.85));

    state.popover_actions.push(HitAction { rect: prev_m, action: PopoverAction::CalendarPrevMonth });
    state.popover_actions.push(HitAction { rect: today_btn, action: PopoverAction::CalendarToday });
    state.popover_actions.push(HitAction { rect: next_m, action: PopoverAction::CalendarNextMonth });

    let cell_w = (w - 32.0) / 7.0;
    let headers = ["M", "T", "W", "T", "F", "S", "S"];
    for (i, h) in headers.iter().enumerate() {
        canvas.draw_text(
            h,
            16.0 + i as f32 * cell_w,
            46.0,
            cell_w,
            18.0,
            &canvas.fmt_small,
            TextAlign::Center,
            rgba(148, 163, 184, 0.75),
        );
    }

    let first_dow = first_weekday_monday0(state.cal_year, state.cal_month); // 0=Mon..6=Sun
    let days = days_in_month(state.cal_year, state.cal_month);
    for d in 1..=days {
        let slot = first_dow + (d - 1);
        let col = slot % 7;
        let row = slot / 7;
        let cx = 16.0 + col as f32 * cell_w;
        let cy = 68.0 + row as f32 * 25.0;
        let is_today = state.cal_year == state.today_year
            && state.cal_month == state.today_month
            && d == state.today_day;

        if is_today {
            canvas.fill_circle(cx + cell_w * 0.5, cy + 12.0, 11.5, rgba(56, 189, 248, 1.0));
        }
        canvas.draw_text(
            &d.to_string(),
            cx,
            cy,
            cell_w,
            24.0,
            &canvas.fmt_regular,
            TextAlign::Center,
            if is_today {
                rgba(10, 15, 28, 1.0)
            } else {
                rgba(255, 255, 255, 0.88)
            },
        );
    }
}

fn render_brightness_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.95);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let track_col = rgba_t(theme.track_rgba);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    canvas.draw_text(
        "Display Brightness",
        18.0,
        14.0,
        160.0,
        20.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        &format!("{}%", state.brightness.level_pct),
        w - 72.0,
        14.0,
        54.0,
        20.0,
        &canvas.fmt_mono,
        TextAlign::Right,
        if theme.is_light { rgba(217, 119, 6, 1.0) } else { rgba(252, 211, 77, 1.0) },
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
        (state.brightness.level_pct as f32 - 10.0) / 90.0,
        track_col,
        rgba(245, 158, 11, 1.0),
    );
    state.popover_actions.push(HitAction {
        rect: slider,
        action: PopoverAction::BrightnessSlider,
    });

    let nl_btn = RectF {
        x: 18.0,
        y: 76.0,
        w: w - 36.0,
        h: 26.0,
    };
    canvas.fill_round_rect(
        nl_btn.x,
        nl_btn.y,
        nl_btn.w,
        nl_btn.h,
        13.0,
        if state.brightness.night_light {
            rgba(245, 158, 11, 0.90)
        } else {
            chip_col
        },
    );
    canvas.draw_text(
        if state.brightness.night_light {
            "Warm Tint: On (Scroll pill anytime)"
        } else {
            "Scroll pill or drag slider"
        },
        nl_btn.x,
        nl_btn.y,
        nl_btn.w,
        nl_btn.h,
        &canvas.fmt_small,
        TextAlign::Center,
        if state.brightness.night_light {
            rgb_a(theme.dark_on_accent, 1.0)
        } else {
            muted_col
        },
    );
    state.popover_actions.push(HitAction {
        rect: nl_btn,
        action: PopoverAction::ToggleNightLight,
    });
}

fn render_volume_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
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
            rgba(251, 113, 133, 0.85)
        } else {
            rgba(255, 255, 255, 0.10)
        },
    );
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
            rgba(10, 15, 28, 1.0)
        } else {
            rgba(255, 255, 255, 0.90)
        },
    );
    state.popover_actions.push(HitAction {
        rect: mute_btn,
        action: PopoverAction::ToggleMute,
    });

    if !state.audio.sessions.is_empty() {
        canvas.draw_line(18.0, 109.0, w - 18.0, 109.0, 1.0, rgba(255, 255, 255, 0.08));
        canvas.draw_text(
            "App Volume Mixer",
            18.0,
            114.0,
            160.0,
            16.0,
            &canvas.fmt_small,
            TextAlign::Left,
            rgba(148, 163, 184, 0.82),
        );

        let sessions: Vec<_> = state.audio.sessions.iter().take(5).cloned().collect();
        for (idx, sess) in sessions.iter().enumerate() {
            let ry = 134.0 + idx as f32 * 44.0;
            let mut label_x = 18.0;
            if sess.active {
                canvas.fill_circle(22.0, ry + 8.0, 3.0, rgba(52, 211, 153, 1.0));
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
                rgba(241, 245, 249, 0.94),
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
                    rgba(251, 113, 133, 0.92)
                } else {
                    rgba(148, 163, 184, 0.90)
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
                    rgba(255, 255, 255, 0.10)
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
                rgba(255, 255, 255, 0.92),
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
                rgba(52, 211, 153, 1.0)
            } else {
                rgba(125, 211, 252, 0.92)
            };
            draw_slider(
                canvas,
                &app_slider,
                if sess.muted { 0.0 } else { sess.volume_pct as f32 / 100.0 },
                fill,
            );
            state.popover_actions.push(HitAction {
                rect: app_slider,
                action: PopoverAction::AppVolumeSlider(idx),
            });
        }
    }
}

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

fn wifi_popover_height(state: &AppState) -> f32 {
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

fn push_clipped_hit(
    actions: &mut Vec<HitAction>,
    rect: RectF,
    action: PopoverAction,
    min_y: f32,
    max_y: f32,
) {
    let y1 = rect.y.max(min_y);
    let y2 = (rect.y + rect.h).min(max_y);
    if y2 > y1 + 1.0 {
        actions.push(HitAction {
            rect: RectF {
                x: rect.x,
                y: y1,
                w: rect.w,
                h: y2 - y1,
            },
            action,
        });
    }
}

fn draw_wifi_signal_bars(canvas: &LayeredCanvas, x: f32, y: f32, pct: u32, col: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F, dim: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F) {
    let bars = if pct >= 75 {
        4
    } else if pct >= 50 {
        3
    } else if pct >= 25 {
        2
    } else {
        1
    };
    for i in 0..4 {
        let h = 3.0 + i as f32 * 3.0;
        let bx = x + i as f32 * 4.0;
        let by = y + (12.0 - h);
        canvas.fill_round_rect(bx, by, 2.5, h, 1.0, if i < bars { col } else { dim });
    }
}

fn render_wifi_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.86);
    let border_col = rgba_t(theme.border_rgba);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let track_col = rgba_t(theme.track_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let accent2_col = rgb_a(theme.accent2_rgb, 1.0);

    // Header
    canvas.draw_text("Wi-Fi", 18.0, 12.0, 120.0, 20.0, &canvas.fmt_bold, TextAlign::Left, text_col);
    let (dot_col, status_txt) = if !state.wifi.enabled {
        (muted_col, "Wi-Fi is Off".to_string())
    } else if let Some(ref target) = state.wifi_connecting_ssid {
        (accent_col, format!("Connecting to {}...", truncate_str(target, 16)))
    } else if state.wifi_scanning {
        (accent_col, "Scanning nearby networks...".to_string())
    } else if state.wifi.signal_pct > 0 && !state.wifi.ssid.is_empty() && state.wifi.ssid != "Disconnected" {
        (accent2_col, format!("{} · {}%", truncate_str(&state.wifi.ssid, 16), state.wifi.signal_pct))
    } else {
        (muted_col, format!("Not connected · {} found", state.wifi.networks.len()))
    };
    canvas.fill_circle(21.0, 39.0, 3.0, dot_col);
    canvas.draw_text(&status_txt, 29.0, 31.0, w - 126.0, 16.0, &canvas.fmt_small, TextAlign::Left, muted_col);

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
    canvas.fill_round_rect(scx + 1.5, scy - 6.5, 4.0, 4.0, 1.0, rgb_a(theme.bg_rgb, 1.0));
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
        if state.wifi.enabled { accent2_col } else { track_col },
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
        canvas.draw_text("Wi-Fi Adapter Turned Off", 20.0, 118.0, w - 40.0, 18.0, &canvas.fmt_semi, TextAlign::Center, text_col);
        canvas.draw_text("Turn Wi-Fi on to view & connect to networks", 20.0, 137.0, w - 40.0, 16.0, &canvas.fmt_small, TextAlign::Center, muted_col);
        let on_btn = RectF {
            x: (w - 132.0) * 0.5,
            y: 162.0,
            w: 132.0,
            h: 28.0,
        };
        canvas.fill_round_rect(on_btn.x, on_btn.y, on_btn.w, on_btn.h, 14.0, accent_col);
        canvas.draw_text("Turn Wi-Fi On", on_btn.x, on_btn.y, on_btn.w, on_btn.h, &canvas.fmt_semi, TextAlign::Center, rgb_a(theme.dark_on_accent, 1.0));
        state.popover_actions.push(HitAction {
            rect: on_btn,
            action: PopoverAction::ToggleWifiPower,
        });
        return;
    }

    canvas.draw_text("AVAILABLE NETWORKS", 18.0, 62.0, 160.0, 16.0, &canvas.fmt_small, TextAlign::Left, muted_col);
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
            rgb_a(theme.accent2_rgb, 0.11)
        } else if is_exp {
            rgb_a(theme.accent_rgb, 0.09)
        } else {
            chip_col
        };
        let box_stroke = if net.connected {
            rgb_a(theme.accent2_rgb, 0.44)
        } else if is_exp {
            rgb_a(theme.accent_rgb, 0.50)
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
                rgb_a(theme.accent2_rgb, 0.18)
            } else {
                chip_col
            },
        );
        draw_wifi_signal_bars(
            canvas,
            28.5,
            cur_y + 17.0,
            net.signal_pct,
            if net.connected { accent2_col } else { text_col },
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
            if net.connected { accent2_col } else { muted_col },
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
                rgb_a(theme.accent2_rgb, 0.22)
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
                if net.connected { accent2_col } else { muted_col },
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
            canvas.draw_text(band, 22.0, dy + 8.0, 130.0, 16.0, &canvas.fmt_mono, TextAlign::Left, muted_col);
            canvas.draw_text(&ip, w - 152.0, dy + 8.0, 130.0, 16.0, &canvas.fmt_mono, TextAlign::Right, muted_col);

            let forget_r = RectF {
                x: w - 190.0,
                y: dy + 32.0,
                w: 76.0,
                h: 28.0,
            };
            canvas.fill_round_rect(forget_r.x, forget_r.y, forget_r.w, forget_r.h, 14.0, rgba(244, 63, 94, 0.18));
            canvas.stroke_round_rect(forget_r.x, forget_r.y, forget_r.w, forget_r.h, 14.0, 1.0, rgba(251, 113, 133, 0.38));
            canvas.draw_text("Forget", forget_r.x, forget_r.y, forget_r.w, forget_r.h, &canvas.fmt_semi, TextAlign::Center, rgba(253, 164, 175, 1.0));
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
            canvas.draw_text("Disconnect", disc_r.x, disc_r.y, disc_r.w, disc_r.h, &canvas.fmt_semi, TextAlign::Center, text_col);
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
                if state.wifi_pw_focused { accent_col } else { border_col },
            );

            let display_pw = if state.wifi_password.is_empty() {
                if state.wifi_pw_focused {
                    "|".to_string()
                } else {
                    "Click & type Wi-Fi password".to_string()
                }
            } else if state.wifi_pw_visible {
                let shown = truncate_str(&state.wifi_password, 24);
                if state.wifi_pw_focused { format!("{}|", shown) } else { shown }
            } else {
                let dots = "•".repeat(state.wifi_password.chars().count().min(22));
                if state.wifi_pw_focused { format!("{}|", dots) } else { dots }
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
                if state.wifi_auto_connect { accent_col } else { chip_col },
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
            canvas.draw_text("Connect automatically", 42.0, next_y, 145.0, 18.0, &canvas.fmt_small, TextAlign::Left, muted_col);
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
            canvas.fill_round_rect(cancel_r.x, cancel_r.y, cancel_r.w, cancel_r.h, 13.0, chip_col);
            canvas.stroke_round_rect(cancel_r.x, cancel_r.y, cancel_r.w, cancel_r.h, 13.0, 1.0, border_col);
            canvas.draw_text("Cancel", cancel_r.x, cancel_r.y, cancel_r.w, cancel_r.h, &canvas.fmt_semi, TextAlign::Center, text_col);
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

    // Sleek vertical scrollbar thumb when content exceeds viewport
    if max_scroll > 0.5 {
        let track_h = viewport_h - 6.0;
        let sb_x = w - 8.5;
        let sb_y = list_top + 2.0;
        canvas.fill_round_rect(sb_x, sb_y, 3.5, track_h, 1.8, track_col);
        let thumb_h = ((viewport_h / content_h) * track_h).clamp(24.0, track_h);
        let thumb_y = sb_y + (scroll_y / max_scroll) * (track_h - thumb_h);
        canvas.fill_round_rect(sb_x, thumb_y, 3.5, thumb_h, 1.8, rgb_a(theme.accent_rgb, 0.72));
    }
}

fn render_battery_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let status = if !state.battery.has_battery {
        "AC Power (Desktop)".to_string()
    } else if state.battery.charging {
        format!("Battery {}% · Charging", state.battery.percent)
    } else if let Some(secs) = state.battery.remaining_secs {
        let hrs = secs / 3600;
        let mins = (secs % 3600) / 60;
        format!("Battery {}% · {}h {}m left", state.battery.percent, hrs, mins)
    } else {
        format!("Battery {}%", state.battery.percent)
    };

    canvas.draw_text(
        &status,
        18.0,
        16.0,
        w - 36.0,
        22.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        rgba(163, 230, 53, 1.0),
    );
    canvas.draw_text(
        "Windows Power Mode",
        18.0,
        44.0,
        w - 36.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        rgba(148, 163, 184, 0.85),
    );

    let pill_w = w - 36.0;
    canvas.fill_round_rect(18.0, 68.0, pill_w, 34.0, 17.0, rgba(255, 255, 255, 0.08));
    let seg_w = (pill_w - 8.0) / 3.0;
    let modes = [
        (PowerMode::Saver, "Saver"),
        (PowerMode::Balanced, "Balanced"),
        (PowerMode::Turbo, "Turbo"),
    ];

    for (i, (mode, label)) in modes.iter().enumerate() {
        let r = RectF {
            x: 22.0 + i as f32 * seg_w,
            y: 72.0,
            w: seg_w,
            h: 26.0,
        };
        let active = state.battery.power_mode == *mode;
        if active {
            canvas.fill_round_rect(r.x, r.y, r.w, r.h, 13.0, rgba(163, 230, 53, 0.95));
        }
        canvas.draw_text(
            label,
            r.x,
            r.y,
            r.w,
            r.h,
            &canvas.fmt_semi,
            TextAlign::Center,
            if active {
                rgba(10, 15, 28, 1.0)
            } else {
                rgba(255, 255, 255, 0.82)
            },
        );
        state.popover_actions.push(HitAction {
            rect: r,
            action: PopoverAction::SetPowerMode(*mode),
        });
    }
}

fn format_speed(bps: u64) -> String {
    if bps >= 1_048_576 {
        format!("{:.2} MB/s", bps as f64 / 1_048_576.0)
    } else if bps >= 1_024 {
        format!("{:.1} KB/s", bps as f64 / 1_024.0)
    } else {
        format!("{} B/s", bps)
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.2} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1_024 {
        format!("{:.0} KB", bytes as f64 / 1_024.0)
    } else {
        format!("{} B", bytes)
    }
}

fn render_system_stats_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.95);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let accent2_col = rgb_a(theme.accent2_rgb, 1.0);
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
    canvas.draw_text("CPU Usage", 18.0, 44.0, 120.0, 16.0, &canvas.fmt_small, TextAlign::Left, text_col);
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
    let ram_col = if theme.is_light { rgba(109, 40, 217, 0.95) } else { rgba(196, 181, 253, 1.0) };
    canvas.draw_text("Memory (RAM)", 18.0, 84.0, 120.0, 16.0, &canvas.fmt_small, TextAlign::Left, text_col);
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

    // Network Speed Box
    canvas.fill_round_rect(18.0, 126.0, w - 36.0, 56.0, 14.0, chip_col);
    canvas.draw_text("Download", 30.0, 134.0, 90.0, 16.0, &canvas.fmt_small, TextAlign::Left, muted_col);
    canvas.draw_text(
        &format!("↓ {}", format_speed(s.net_down_bps)),
        w - 150.0,
        134.0,
        120.0,
        16.0,
        &canvas.fmt_mono,
        TextAlign::Right,
        accent2_col,
    );
    canvas.draw_text("Upload", 30.0, 156.0, 90.0, 16.0, &canvas.fmt_small, TextAlign::Left, muted_col);
    canvas.draw_text(
        &format!("↑ {}", format_speed(s.net_up_bps)),
        w - 150.0,
        156.0,
        120.0,
        16.0,
        &canvas.fmt_mono,
        TextAlign::Right,
        accent_col,
    );
}

fn render_recycle_bin_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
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
            if theme.is_light { rgba(217, 119, 6, 1.0) } else { rgba(252, 211, 77, 0.95) }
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
    canvas.draw_text("Open Bin", open_r.x, open_r.y, open_r.w, open_r.h, &canvas.fmt_semi, TextAlign::Center, text_col);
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
            rgba(255, 255, 255, 0.06)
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
            rgba(148, 163, 184, 0.50)
        },
    );
    if rb.items > 0 {
        state.popover_actions.push(HitAction {
            rect: empty_r,
            action: PopoverAction::EmptyRecycleBin,
        });
    }
}

fn render_add_tab_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    canvas.draw_text(
        "Pin / Unpin Apps",
        16.0,
        12.0,
        w - 32.0,
        18.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        rgba(255, 255, 255, 0.94),
    );

    let mut items: Vec<&crate::state::AppTab> = state.open_tabs.iter().collect();
    items.extend(state.extra_catalog.iter());

    if items.is_empty() {
        canvas.draw_text(
            "No apps found",
            16.0,
            38.0,
            w - 32.0,
            24.0,
            &canvas.fmt_small,
            TextAlign::Left,
            rgba(148, 163, 184, 0.8),
        );
        return;
    }

    let shown = items.into_iter().take(8);
    let mut count = 0usize;
    for (idx, tab) in shown.enumerate() {
        count += 1;
        let ry = 36.0 + idx as f32 * 32.0;
        let row = RectF {
            x: 14.0,
            y: ry,
            w: w - 28.0,
            h: 27.0,
        };
        canvas.fill_round_rect(
            row.x,
            row.y,
            row.w,
            row.h,
            13.5,
            if tab.pinned {
                rgba(56, 189, 248, 0.14)
            } else {
                rgba(255, 255, 255, 0.06)
            },
        );
        let (r, g, b) = tab.accent_rgb;
        canvas.draw_tab_icon(
            tab,
            row.x + 15.0,
            row.y + 13.5,
            15.0,
            if tab.is_open { 1.0 } else { 0.65 },
            rgba(r, g, b, 1.0),
        );
        if tab.is_open {
            canvas.fill_circle(row.x + 21.0, row.y + 19.0, 2.2, rgba(52, 211, 153, 1.0));
        }

        canvas.draw_text(
            &truncate_str(&tab.name, 16),
            row.x + 30.0,
            row.y,
            120.0,
            row.h,
            &canvas.fmt_regular,
            TextAlign::Left,
            rgba(255, 255, 255, 0.92),
        );

        let badge_w = 56.0;
        let bx = row.x + row.w - badge_w - 4.0;
        let by = row.y + 3.5;
        canvas.fill_round_rect(
            bx,
            by,
            badge_w,
            20.0,
            10.0,
            if tab.pinned {
                rgba(56, 189, 248, 0.90)
            } else {
                rgba(255, 255, 255, 0.12)
            },
        );
        canvas.draw_text(
            if tab.pinned { "Pinned" } else { "+ Pin" },
            bx,
            by,
            badge_w,
            20.0,
            &canvas.fmt_small,
            TextAlign::Center,
            if tab.pinned {
                rgba(10, 15, 30, 1.0)
            } else {
                rgba(255, 255, 255, 0.88)
            },
        );

        state.popover_actions.push(HitAction {
            rect: row,
            action: PopoverAction::TogglePinTab(tab.id),
        });
    }

    canvas.draw_text(
        "Tip: Right-click any bar icon to pin/unpin",
        14.0,
        38.0 + count as f32 * 32.0,
        w - 28.0,
        18.0,
        &canvas.fmt_small,
        TextAlign::Center,
        rgba(148, 163, 184, 0.72),
    );
}

fn render_app_preview_popover(canvas: &LayeredCanvas, state: &mut AppState, id: u32, w: f32) {
    let Some(tab) = state.open_tabs.iter().find(|t| t.id == id).cloned() else {
        return;
    };
    if !tab.is_open {
        return;
    }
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
        rgba(255, 255, 255, 0.95),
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
            rgba(56, 189, 248, 0.26)
        } else {
            rgba(255, 255, 255, 0.10)
        },
    );
    super::render_bar::draw_pin_icon(
        canvas,
        pin_r.x + 10.0,
        pin_r.y + 10.0,
        tab.pinned,
        if tab.pinned {
            rgba(125, 211, 252, 1.0)
        } else {
            rgba(203, 213, 225, 0.88)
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
    canvas.draw_line(xcx - 3.2, xcy - 3.2, xcx + 3.2, xcy + 3.2, 1.4, rgba(254, 205, 211, 0.95));
    canvas.draw_line(xcx + 3.2, xcy - 3.2, xcx - 3.2, xcy + 3.2, 1.4, rgba(254, 205, 211, 0.95));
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
    let preview_theme = state.settings.resolve_theme();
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
        rgba_t(preview_theme.border_rgba),
    );

    let drew_live = tab
        .hwnd
        .map(|h| {
            canvas.draw_window_preview(
                h,
                preview_r.x + 2.0,
                preview_r.y + 2.0,
                preview_r.w - 4.0,
                preview_r.h - 4.0,
            )
        })
        .unwrap_or(false);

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
            rgba(203, 213, 225, 0.8),
        );
    }

    canvas.stroke_round_rect(
        preview_r.x,
        preview_r.y,
        preview_r.w,
        preview_r.h,
        10.0,
        1.0,
        rgba(255, 255, 255, 0.10),
    );

    state.popover_actions.push(HitAction {
        rect: preview_r,
        action: PopoverAction::FocusOrLaunchApp(tab.id),
    });
}

fn draw_slider(
    canvas: &LayeredCanvas,
    rect: &RectF,
    frac: f32,
    accent: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
) {
    draw_themed_slider(canvas, rect, frac, rgba(255, 255, 255, 0.14), accent);
}

pub fn draw_themed_slider(
    canvas: &LayeredCanvas,
    rect: &RectF,
    frac: f32,
    track: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
    accent: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
) {
    let clamped = frac.clamp(0.0, 1.0);
    let track_y = rect.y + rect.h * 0.5 - 4.0;
    canvas.fill_round_rect(rect.x, track_y, rect.w, 8.0, 4.0, track);
    let fill_w = (rect.w * clamped).max(8.0);
    canvas.fill_round_rect(rect.x, track_y, fill_w, 8.0, 4.0, accent);
    let thumb_x = rect.x + rect.w * clamped;
    canvas.fill_circle(thumb_x, rect.y + rect.h * 0.5, 7.5, rgba(255, 255, 255, 1.0));
    canvas.stroke_circle(thumb_x, rect.y + rect.h * 0.5, 7.5, 1.5, accent);
}

fn fmt_mm_ss(sec: u64) -> String {
    format!("{}:{:02}", sec / 60, sec % 60)
}

fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn first_weekday_monday0(y: i32, m: u32) -> u32 {
    // Sakamoto's algorithm (0=Sun..6=Sat -> convert to 0=Mon..6=Sun)
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let yy = if m < 3 { y - 1 } else { y };
    let sun0 = (yy + yy / 4 - yy / 100 + yy / 400 + t[(m - 1) as usize] + 1).rem_euclid(7) as u32;
    (sun0 + 6) % 7
}
