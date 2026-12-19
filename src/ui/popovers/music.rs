use crate::state::{AppState, HitAction, MediaPlaybackState, MediaSource, PopoverAction, RectF};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::format::{fmt_mm_ss, truncate_str};
use crate::ui::icons::draw_music_note;
use crate::ui::widgets::draw_themed_slider;

pub(super) fn render_music_popover(canvas: &LayeredCanvas, state: &mut AppState, w: f32) {
    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let accent = rgb_a(theme.accent_rgb, 1.0);
    let track_col = rgba_t(theme.track_rgba);
    let chip_col = rgba_t(theme.inner_chip_rgba);

    // Passive fallback if ever rendered while idle (no launcher button)
    if state.media.state == MediaPlaybackState::Idle {
        canvas.fill_circle(22.0, 22.0, 12.0, chip_col);
        draw_music_note(canvas, 22.0, 22.0, muted_col);
        canvas.draw_text(
            "Nothing Playing",
            39.0,
            7.0,
            w - 50.0,
            15.0,
            &canvas.fmt_small,
            TextAlign::Left,
            text_col,
        );
        canvas.draw_text(
            "No active audio session",
            39.0,
            22.0,
            w - 50.0,
            14.0,
            &canvas.fmt_small,
            TextAlign::Left,
            muted_col,
        );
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
            rgb_a(theme.accent_rgb, 0.92),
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
    draw_music_note(canvas, 29.0, 49.0, rgb_a(theme.dark_on_accent, 1.0));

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
    canvas.draw_text(
        "⏮",
        prev_r.x,
        prev_r.y,
        prev_r.w,
        prev_r.h,
        &canvas.fmt_small,
        TextAlign::Center,
        text_col,
    );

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
    canvas.draw_text(
        "⏭",
        next_r.x,
        next_r.y,
        next_r.w,
        next_r.h,
        &canvas.fmt_small,
        TextAlign::Center,
        text_col,
    );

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
    canvas.draw_text(
        &elapsed,
        12.0,
        72.0,
        34.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );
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
    canvas.draw_text(
        &total,
        w - 46.0,
        72.0,
        34.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Right,
        muted_col,
    );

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
        if vol_muted {
            rgba(244, 63, 94, 0.85)
        } else {
            chip_col
        },
    );
    canvas.draw_text(
        if vol_muted { "🔇" } else { "🔊" },
        mute_r.x,
        mute_r.y,
        mute_r.w,
        mute_r.h,
        &canvas.fmt_small,
        TextAlign::Center,
        if vol_muted {
            rgba(255, 255, 255, 0.98)
        } else {
            text_col
        },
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
    let vol_col = if vol_muted {
        rgba(244, 63, 94, 0.70)
    } else {
        accent
    };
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
    canvas.draw_text(
        &pct_txt,
        w - 50.0,
        97.0,
        34.0,
        20.0,
        &canvas.fmt_small,
        TextAlign::Right,
        text_col,
    );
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
