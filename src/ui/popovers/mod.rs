mod add_tab;
mod app_preview;
mod battery;
mod brightness;
mod datetime;
mod music;
mod recycle_bin;
mod system_stats;
mod volume;
mod wifi;

use crate::state::{AppState, MediaPlaybackState, PopoverKind};
use crate::ui::canvas::LayeredCanvas;

pub fn popover_dimensions(kind: PopoverKind, state: &AppState) -> (f32, f32) {
    match kind {
        PopoverKind::Music => {
            if state.media.state == MediaPlaybackState::Idle {
                (236.0, 44.0)
            } else {
                (310.0, 128.0)
            }
        }
        PopoverKind::DateTime => (286.0, 266.0),
        PopoverKind::Brightness => (264.0, 118.0),
        PopoverKind::Volume => {
            let rows = state.audio.sessions.len().min(5);
            if rows == 0 {
                (284.0, 122.0)
            } else {
                (284.0, 134.0 + rows as f32 * 44.0)
            }
        }
        PopoverKind::Wifi => (328.0, wifi::wifi_popover_height(state)),
        PopoverKind::Battery => (268.0, 126.0),
        PopoverKind::BatteryAlert => (294.0, 72.0),
        PopoverKind::SystemStats => (284.0, 176.0),
        PopoverKind::RecycleBin => (256.0, 124.0),
        PopoverKind::AddTab => (348.0, 424.0),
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
        _ => theme.card_radius.min(24.0),
    };
    canvas.draw_glass_surface(2.0, 2.0, w - 4.0, h - 4.0, radius, &theme, true);

    match kind {
        PopoverKind::Music => music::render_music_popover(canvas, state, w),
        PopoverKind::DateTime => datetime::render_datetime_popover(canvas, state, w),
        PopoverKind::Brightness => brightness::render_brightness_popover(canvas, state, w),
        PopoverKind::Volume => volume::render_volume_popover(canvas, state, w),
        PopoverKind::Wifi => wifi::render_wifi_popover(canvas, state, w),
        PopoverKind::Battery => battery::render_battery_popover(canvas, state, w),
        PopoverKind::BatteryAlert => battery::render_battery_alert_popover(canvas, state, w, h),
        PopoverKind::SystemStats => system_stats::render_system_stats_popover(canvas, state, w),
        PopoverKind::RecycleBin => recycle_bin::render_recycle_bin_popover(canvas, state, w),
        PopoverKind::AddTab => add_tab::render_add_tab_popover(canvas, state, w),
        PopoverKind::AppPreview(id) => app_preview::render_app_preview_popover(canvas, state, id, w),
    }
}
