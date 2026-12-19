use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateRoundRectRgn, DeleteObject, SetWindowRgn, ValidateRect, HGDIOBJ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_CONTROL, VK_LBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetCursorPos, GetWindowRect, SetForegroundWindow, SetWindowPos, ShowWindow,
    HWND_TOPMOST, MA_ACTIVATE, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_CHAR,
    WM_CLOSE, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_PAINT,
};

use super::appbar::{maybe_schedule_bar_hide, work_area_rect};
use super::dwm_thumb::{hide_thumb_window, prepare_dwm_thumbnail};
use super::popover_actions::{apply_slider_x, handle_popover_action};
use super::tasks::{start_wifi_scan, submit_wifi_password, StartupTaskResult};
use super::windows::{read_clipboard_text, set_popover_focusable};
use super::{
    extract_xy, point_in_hwnd, redraw_bar, with_runtime, AppRuntime, WM_CAPTURECHANGED,
    WM_MOUSELEAVE,
};
use crate::state::{AddTabFilter, BarPosition, HoverZone, PopoverAction, PopoverKind, RectF};
use crate::ui::bar::BAR_HEIGHT_DIP;
use crate::ui::popovers::{popover_dimensions, render_popover};
use crate::windows_api::{apps, audio, brightness, media::MediaCommand};

pub fn popover_trigger_zone(kind: PopoverKind) -> HoverZone {
    match kind {
        PopoverKind::Music => HoverZone::MusicPill,
        PopoverKind::DateTime => HoverZone::DateTimePill,
        PopoverKind::Brightness => HoverZone::BrightnessPill,
        PopoverKind::Volume => HoverZone::VolumePill,
        PopoverKind::Wifi => HoverZone::WifiPill,
        PopoverKind::Battery | PopoverKind::BatteryAlert => HoverZone::BatteryPill,
        PopoverKind::SystemStats => HoverZone::SystemStatsPill,
        PopoverKind::RecycleBin => HoverZone::RecycleBinBtn,
        PopoverKind::AddTab => HoverZone::AddTabBtn,
        PopoverKind::AppPreview(id) => HoverZone::AppTab(id),
    }
}

pub fn cursor_in_popover_or_trigger(
    rt: &AppRuntime,
    kind: PopoverKind,
    pt: POINT,
) -> (bool, bool) {
    let in_pop = point_in_hwnd(rt.pop_hwnd, pt)
        || (rt.state.thumb_active && point_in_hwnd(rt.thumb_hwnd, pt));
    if in_pop {
        return (true, true);
    }
    let mut bar_rc = RECT::default();
    if unsafe { GetWindowRect(rt.bar_hwnd, &mut bar_rc) }.is_err() {
        return (false, false);
    }
    let bx_dip = (pt.x - bar_rc.left) as f32 / rt.dpi_scale;
    let by_dip = (pt.y - bar_rc.top) as f32 / rt.dpi_scale;
    let zone = popover_trigger_zone(kind);
    let in_trigger_bridge = rt
        .state
        .bar_hitboxes
        .iter()
        .find(|(_, z)| *z == zone)
        .map(|(r, _)| {
            let (top_pad, bot_pad) = match rt.state.settings.position {
                BarPosition::Top => (4.0, 12.0),
                BarPosition::Bottom => (12.0, 4.0),
            };
            let bridge = RectF {
                x: r.x - 3.0,
                y: r.y - top_pad,
                w: r.w + 6.0,
                h: r.h + top_pad + bot_pad,
            };
            bridge.contains(bx_dip, by_dip)
        })
        .unwrap_or(false);
    (false, in_trigger_bridge)
}

pub fn sync_popover_window(rt: &mut AppRuntime) {
    let Some(kind) = rt.state.open_popover else {
        hide_thumb_window(rt);
        unsafe {
            let _ = ShowWindow(rt.pop_hwnd, SW_HIDE);
        }
        rt.dirty_pop = false;
        return;
    };

    let (w_dip, h_dip) = popover_dimensions(kind, &rt.state);
    let w_px = (w_dip * rt.dpi_scale).round() as i32;
    let h_px = (h_dip * rt.dpi_scale).round() as i32;

    let (pop_x_px, pop_y_px) =
        if kind == PopoverKind::BatteryAlert && (rt.state.bar_hidden || !rt.state.bar_pinned) {
            let wa = work_area_rect(rt.screen_w_px, rt.screen_h_px);
            let margin_px = (12.0 * rt.dpi_scale).round() as i32;
            let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
            let gap_px = (6.0 * rt.dpi_scale).round() as i32;
            let top_y = if !rt.state.bar_hidden && rt.state.settings.position == BarPosition::Top {
                (rt.bar_y_px + bar_h_px + gap_px).min((rt.screen_h_px - h_px - 8).max(8))
            } else {
                wa.top + margin_px
            };
            (
                (wa.right - w_px - margin_px).max(wa.left + margin_px),
                top_y,
            )
        } else {
            let zone = popover_trigger_zone(kind);

            let anchor_cx_dip = rt
                .state
                .bar_hitboxes
                .iter()
                .find(|(_, z)| *z == zone)
                .map(|(r, _)| r.x + r.w * 0.5)
                .unwrap_or((rt.screen_w_px as f32 / rt.dpi_scale) * 0.5);

            let screen_w_dip = rt.screen_w_px as f32 / rt.dpi_scale;
            let pop_x_dip = (anchor_cx_dip - w_dip * 0.5)
                .clamp(12.0, (screen_w_dip - w_dip - 12.0).max(12.0));
            let pop_x_px = (pop_x_dip * rt.dpi_scale).round() as i32;
            let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
            let gap_px = (6.0 * rt.dpi_scale).round() as i32;
            let pop_y_px = match rt.state.settings.position {
                BarPosition::Top => {
                    (rt.bar_y_px + bar_h_px + gap_px).min((rt.screen_h_px - h_px - 8).max(8))
                }
                BarPosition::Bottom => (rt.bar_y_px - h_px - gap_px).max(8),
            };
            (pop_x_px, pop_y_px)
        };

    let thumb_rect = prepare_dwm_thumbnail(rt, kind, pop_x_px, pop_y_px, w_dip);

    let wants_focus = (kind == PopoverKind::AddTab && rt.state.add_tab_search_focused)
        || (kind == PopoverKind::Wifi && rt.state.wifi_pw_focused);
    let do_focus = wants_focus && rt.pending_pop_focus;
    let swp_flags = if do_focus {
        SWP_SHOWWINDOW
    } else {
        SWP_NOACTIVATE | SWP_SHOWWINDOW
    };

    unsafe {
        let _ = SetWindowPos(
            rt.pop_hwnd,
            HWND_TOPMOST,
            pop_x_px,
            pop_y_px,
            w_px,
            h_px,
            swp_flags,
        );
    }
    rt.pop_canvas.ensure_size(w_px, h_px);
    if rt.pop_canvas.begin_frame() {
        render_popover(&rt.pop_canvas, &mut rt.state, kind, w_dip, h_dip);
        rt.pop_canvas.end_frame_and_present(rt.pop_hwnd);
    }
    if do_focus {
        rt.pending_pop_focus = false;
        unsafe {
            let _ = SetForegroundWindow(rt.pop_hwnd);
            let _ = SetFocus(rt.pop_hwnd);
        }
    }
    if let Some((tx, ty, tw, th)) = thumb_rect {
        unsafe {
            if rt.thumb_rgn_size != (tw, th) {
                let rad = (16.0 * rt.dpi_scale).round() as i32;
                let rgn = CreateRoundRectRgn(0, 0, tw + 1, th + 1, rad, rad);
                if SetWindowRgn(rt.thumb_hwnd, rgn, true) != 0 {
                    rt.thumb_rgn_size = (tw, th);
                } else {
                    let _ = DeleteObject(HGDIOBJ(rgn.0));
                }
            }
            let _ = SetWindowPos(
                rt.thumb_hwnd,
                HWND_TOPMOST,
                tx,
                ty,
                tw,
                th,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
    rt.dirty_pop = false;
}

pub fn open_popover(rt: &mut AppRuntime, kind: PopoverKind, pin: bool) {
    let changed = rt.state.open_popover != Some(kind);
    rt.state.open_popover = Some(kind);
    if pin {
        rt.state.pinned_popover = Some(kind);
    }
    rt.state.popover_leave_deadline = None;
    if changed {
        if matches!(kind, PopoverKind::Volume | PopoverKind::Music) {
            rt.state.audio = audio::read_audio();
        }
        if kind == PopoverKind::Brightness {
            rt.state.brightness.night_light = brightness::read_night_light();
        }
        if kind == PopoverKind::Wifi {
            rt.state.wifi_expanded_ssid = None;
            rt.state.wifi_error = None;
            rt.state.wifi_pw_focused = false;
            rt.state.wifi_scroll_y = 0.0;
            set_popover_focusable(rt.pop_hwnd, false);
            start_wifi_scan(rt);
        }
        if kind == PopoverKind::AddTab {
            rt.state.add_tab_search.clear();
            rt.state.add_tab_search_focused = true;
            rt.state.caret_visible = true;
            rt.state.add_tab_scroll_y = 0.0;
            rt.state.add_tab_filter = AddTabFilter::All;
            set_popover_focusable(rt.pop_hwnd, true);
            rt.pending_pop_focus = true;
            if !rt.state.installed_apps_loaded {
                let tx = rt.startup_tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(StartupTaskResult::InstalledApps(apps::scan_installed_apps()));
                });
            }
        }
    }
    if changed || pin {
        rt.dirty_pop = true;
    }
}

pub fn close_popover(rt: &mut AppRuntime) {
    rt.state.open_popover = None;
    rt.state.pinned_popover = None;
    rt.state.popover_leave_deadline = None;
    rt.state.bat_alert_started_at = None;
    rt.state.bat_alert_deadline = None;
    rt.state.dragging_brightness = false;
    rt.state.dragging_volume = false;
    rt.state.dragging_app_volume = None;
    rt.state.dragging_seek = false;
    rt.state.wifi_expanded_ssid = None;
    rt.state.wifi_pw_focused = false;
    rt.state.wifi_error = None;
    rt.state.wifi_password.clear();
    rt.state.add_tab_search_focused = false;
    rt.state.add_tab_search.clear();
    rt.pending_pop_focus = false;
    set_popover_focusable(rt.pop_hwnd, false);
    unsafe {
        let _ = ReleaseCapture();
    }
    sync_popover_window(rt);
    maybe_schedule_bar_hide(rt);
}

pub fn toggle_pin(rt: &mut AppRuntime, kind: PopoverKind) {
    if rt.state.pinned_popover == Some(kind) {
        close_popover(rt);
    } else {
        open_popover(rt, kind, true);
    }
}

pub unsafe extern "system" fn pop_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE => {
            with_runtime(close_popover);
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            with_runtime(|rt| {
                rt.state.dragging_brightness = false;
                rt.state.dragging_volume = false;
                rt.state.dragging_app_volume = None;
                rt.state.dragging_seek = false;
            });
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => {
            let mut allow_act = false;
            with_runtime(|rt| {
                allow_act = (rt.state.open_popover == Some(PopoverKind::Wifi)
                    && rt.state.wifi_pw_focused)
                    || (rt.state.open_popover == Some(PopoverKind::AddTab)
                        && rt.state.add_tab_search_focused);
            });
            LRESULT(if allow_act { MA_ACTIVATE } else { MA_NOACTIVATE } as isize)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            if ctrl && vk == b'V' as u32 {
                with_runtime(|rt| {
                    if rt.state.open_popover == Some(PopoverKind::Wifi)
                        && rt.state.wifi_pw_focused
                    {
                        if let Some(clip) = read_clipboard_text(hwnd) {
                            for ch in clip.chars() {
                                if !ch.is_control()
                                    && rt.state.wifi_password.chars().count() < 63
                                {
                                    rt.state.wifi_password.push(ch);
                                }
                            }
                            rt.state.wifi_error = None;
                            rt.dirty_pop = true;
                            sync_popover_window(rt);
                        }
                    } else if rt.state.open_popover == Some(PopoverKind::AddTab)
                        && rt.state.add_tab_search_focused
                    {
                        if let Some(clip) = read_clipboard_text(hwnd) {
                            for ch in clip.chars() {
                                if !ch.is_control()
                                    && rt.state.add_tab_search.chars().count() < 48
                                {
                                    rt.state.add_tab_search.push(ch);
                                }
                            }
                            rt.state.add_tab_scroll_y = 0.0;
                            rt.dirty_pop = true;
                            sync_popover_window(rt);
                        }
                    }
                });
            }
            LRESULT(0)
        }
        WM_CHAR => {
            let ch_code = wparam.0 as u32;
            with_runtime(|rt| {
                if rt.state.open_popover == Some(PopoverKind::Wifi) && rt.state.wifi_pw_focused {
                    if ch_code == 0x0D {
                        submit_wifi_password(rt);
                    } else if ch_code == 0x1B {
                        rt.state.wifi_expanded_ssid = None;
                        rt.state.wifi_pw_focused = false;
                        rt.state.wifi_error = None;
                        rt.state.wifi_password.clear();
                        set_popover_focusable(rt.pop_hwnd, false);
                        rt.dirty_pop = true;
                    } else if ch_code == 0x08 {
                        rt.state.wifi_password.pop();
                        rt.state.wifi_error = None;
                        rt.state.caret_visible = true;
                        rt.dirty_pop = true;
                    } else if let Some(ch) = char::from_u32(ch_code) {
                        if !ch.is_control() && rt.state.wifi_password.chars().count() < 63 {
                            rt.state.wifi_password.push(ch);
                            rt.state.wifi_error = None;
                            rt.state.caret_visible = true;
                            rt.dirty_pop = true;
                        }
                    }
                    if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                        redraw_bar(rt);
                    }
                    if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                        sync_popover_window(rt);
                    }
                } else if rt.state.open_popover == Some(PopoverKind::AddTab)
                    && rt.state.add_tab_search_focused
                {
                    if ch_code == 0x1B {
                        if !rt.state.add_tab_search.is_empty() {
                            rt.state.add_tab_search.clear();
                            rt.state.add_tab_scroll_y = 0.0;
                            rt.dirty_pop = true;
                        } else {
                            close_popover(rt);
                        }
                    } else if ch_code == 0x08 {
                        rt.state.add_tab_search.pop();
                        rt.state.add_tab_scroll_y = 0.0;
                        rt.state.caret_visible = true;
                        rt.dirty_pop = true;
                    } else if let Some(ch) = char::from_u32(ch_code) {
                        if !ch.is_control() && rt.state.add_tab_search.chars().count() < 48 {
                            rt.state.add_tab_search.push(ch);
                            rt.state.add_tab_scroll_y = 0.0;
                            rt.state.caret_visible = true;
                            rt.dirty_pop = true;
                        }
                    }
                    if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                        sync_popover_window(rt);
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as f32;
            with_runtime(|rt| {
                if rt.state.open_popover == Some(PopoverKind::Wifi) {
                    rt.state.wifi_scroll_y =
                        (rt.state.wifi_scroll_y - (delta / 120.0) * 38.0).max(0.0);
                    rt.dirty_pop = true;
                    sync_popover_window(rt);
                } else if rt.state.open_popover == Some(PopoverKind::AddTab) {
                    rt.state.add_tab_scroll_y =
                        (rt.state.add_tab_scroll_y - (delta / 120.0) * 44.0).max(0.0);
                    rt.dirty_pop = true;
                    sync_popover_window(rt);
                }
            });
            LRESULT(0)
        }
        WM_PAINT => {
            let _ = ValidateRect(hwnd, None);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut tme);

            let (x_px, _) = extract_xy(lparam);
            with_runtime(|rt| {
                rt.state.cursor_in_popover = true;
                rt.state.popover_leave_deadline = None;
                rt.state.bar_hide_deadline = None;

                let x_dip = x_px as f32 / rt.dpi_scale;
                if rt.state.dragging_brightness {
                    apply_slider_x(rt, PopoverAction::BrightnessSlider, x_dip);
                } else if rt.state.dragging_volume {
                    apply_slider_x(rt, PopoverAction::VolumeSlider, x_dip);
                } else if let Some(idx) = rt.state.dragging_app_volume {
                    apply_slider_x(rt, PopoverAction::AppVolumeSlider(idx), x_dip);
                } else if rt.state.dragging_seek {
                    apply_slider_x(rt, PopoverAction::MediaSeekBar, x_dip);
                }

                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
                if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                    sync_popover_window(rt);
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_runtime(|rt| {
                rt.state.cursor_in_popover = false;
                let lbtn_down = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
                if !lbtn_down {
                    rt.state.dragging_brightness = false;
                    rt.state.dragging_volume = false;
                    rt.state.dragging_app_volume = None;
                    rt.state.dragging_seek = false;
                }
                let dragging = rt.state.dragging_brightness
                    || rt.state.dragging_volume
                    || rt.state.dragging_app_volume.is_some()
                    || rt.state.dragging_seek;
                if !dragging
                    && rt.state.open_popover.is_some()
                    && rt.state.pinned_popover.is_none()
                {
                    let mut pt = POINT::default();
                    let in_trigger = rt
                        .state
                        .open_popover
                        .and_then(|kind| {
                            GetCursorPos(&mut pt)
                                .ok()
                                .map(|_| cursor_in_popover_or_trigger(rt, kind, pt).1)
                        })
                        .unwrap_or(false);
                    if !in_trigger {
                        rt.state.popover_leave_deadline =
                            Some(Instant::now() + Duration::from_millis(200));
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x_px, y_px) = extract_xy(lparam);
            with_runtime(|rt| {
                let x_dip = x_px as f32 / rt.dpi_scale;
                let y_dip = y_px as f32 / rt.dpi_scale;
                let clicked = rt
                    .state
                    .popover_actions
                    .iter()
                    .find(|a| a.rect.contains(x_dip, y_dip))
                    .map(|a| a.action);

                if let Some(action) = clicked {
                    handle_popover_action(rt, action, x_dip);
                }
                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
                if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                    sync_popover_window(rt);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            with_runtime(|rt| {
                let was_seek = rt.state.dragging_seek;
                let was_dragging = rt.state.dragging_brightness
                    || rt.state.dragging_volume
                    || rt.state.dragging_app_volume.is_some()
                    || was_seek;
                rt.state.dragging_brightness = false;
                rt.state.dragging_volume = false;
                rt.state.dragging_app_volume = None;
                rt.state.dragging_seek = false;
                if was_seek && rt.state.media.duration_secs > 0 {
                    let _ = rt.media_bridge.tx.send(MediaCommand::Seek(
                        rt.state.media.source,
                        rt.state.media.position_secs,
                    ));
                }
                if was_dragging {
                    let _ = ReleaseCapture();
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    if !point_in_hwnd(rt.pop_hwnd, pt)
                        && !point_in_hwnd(rt.bar_hwnd, pt)
                        && rt.state.open_popover.is_some()
                        && rt.state.pinned_popover.is_none()
                    {
                        rt.state.cursor_in_popover = false;
                        rt.state.popover_leave_deadline =
                            Some(Instant::now() + Duration::from_millis(220));
                    }
                }
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
