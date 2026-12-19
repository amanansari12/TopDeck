use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_SHIFT,
};
use windows::Win32::UI::Shell::{ABN_FULLSCREENAPP, ABN_POSCHANGED};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetSystemMetrics, PostQuitMessage, SetWindowPos, HWND_TOPMOST, MA_NOACTIVATE,
    SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, WM_DESTROY, WM_DISPLAYCHANGE, WM_LBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP, WM_TIMER,
};

use super::appbar::{
    apply_fullscreen_suppression, ensure_appbar_registered, maybe_schedule_bar_hide, remove_appbar,
    set_appbar_pos, set_bar_hidden, toggle_bar_pinned, visible_bar_y_px,
};
use super::dwm_thumb::hide_thumb_window;
use super::popover_window::{close_popover, open_popover, sync_popover_window, toggle_pin};
use super::settings_window::sync_settings_window;
use super::timer::handle_timer_tick;
use super::{
    cursor_in_bar_band, extract_xy, hit_zone_at, redraw_bar, with_runtime, TASKBAR_CREATED_MSG,
    WM_APPBAR_CALLBACK, WM_MOUSELEAVE,
};
use crate::state::{HoverZone, MediaPlaybackState, PopoverKind};
use crate::ui::bar::BAR_HEIGHT_DIP;
use crate::windows_api::{audio, brightness, shell, windows as win_ops};

pub unsafe extern "system" fn bar_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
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

            let (x_px, y_px) = extract_xy(lparam);
            with_runtime(|rt| {
                rt.state.cursor_in_bar = true;
                rt.state.bar_hide_deadline = None;
                if rt.state.bar_hidden {
                    set_bar_hidden(rt, false);
                }
                let x_dip = x_px as f32 / rt.dpi_scale;
                let y_dip = y_px as f32 / rt.dpi_scale;

                let zone = hit_zone_at(&rt.state, x_dip, y_dip);
                if zone != HoverZone::RecycleBinBtn {
                    rt.state.suppress_bin_hover = false;
                }
                if rt.state.hover_zone != zone {
                    rt.state.hover_zone = zone;
                    rt.dirty_bar = true;
                }

                if rt.state.pinned_popover.is_none()
                    && rt.state.open_popover != Some(PopoverKind::BatteryAlert)
                {
                    let allow_info_hover = rt.state.settings.behavior.hover_music;
                    let allow_ctrl_hover = !rt.state.settings.behavior.click_controls;
                    let hover_pop = match zone {
                        HoverZone::AppTab(id) => {
                            let is_open = rt
                                .state
                                .open_tabs
                                .iter()
                                .find(|t| t.id == id)
                                .map(|t| t.is_open)
                                .unwrap_or(false);
                            if is_open {
                                Some(PopoverKind::AppPreview(id))
                            } else {
                                None
                            }
                        }
                        HoverZone::MusicPill
                            if allow_info_hover
                                && rt.state.media.state != MediaPlaybackState::Idle =>
                        {
                            Some(PopoverKind::Music)
                        }
                        HoverZone::RecycleBinBtn
                            if allow_info_hover && !rt.state.suppress_bin_hover =>
                        {
                            Some(PopoverKind::RecycleBin)
                        }
                        HoverZone::BrightnessPill if allow_ctrl_hover => {
                            Some(PopoverKind::Brightness)
                        }
                        HoverZone::VolumePill if allow_ctrl_hover => Some(PopoverKind::Volume),
                        HoverZone::SystemStatsPill if allow_ctrl_hover => {
                            Some(PopoverKind::SystemStats)
                        }
                        _ => None,
                    };
                    if let Some(kind) = hover_pop {
                        open_popover(rt, kind, false);
                    } else if rt.state.open_popover.is_some()
                        && !rt.state.cursor_in_popover
                        && rt.state.popover_leave_deadline.is_none()
                    {
                        rt.state.popover_leave_deadline =
                            Some(Instant::now() + Duration::from_millis(220));
                    }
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
                rt.state.suppress_bin_hover = false;
                if rt.state.hover_zone != HoverZone::None {
                    rt.state.hover_zone = HoverZone::None;
                    rt.dirty_bar = true;
                }
                if rt.state.open_popover.is_some()
                    && rt.state.pinned_popover.is_none()
                    && rt.state.open_popover != Some(PopoverKind::BatteryAlert)
                    && !rt.state.cursor_in_popover
                {
                    rt.state.popover_leave_deadline =
                        Some(Instant::now() + Duration::from_millis(220));
                }
                // Keep Auto-Hide bar open if pointer is still inside the bar band (including transparent gaps)
                if !rt.state.bar_hidden && cursor_in_bar_band(rt) {
                    rt.state.cursor_in_bar = true;
                    rt.state.bar_hide_deadline = None;
                } else {
                    rt.state.cursor_in_bar = false;
                    maybe_schedule_bar_hide(rt);
                }
                if rt.dirty_bar {
                    redraw_bar(rt);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x_px, y_px) = extract_xy(lparam);
            with_runtime(|rt| {
                let x_dip = x_px as f32 / rt.dpi_scale;
                let y_dip = y_px as f32 / rt.dpi_scale;

                let zone = hit_zone_at(&rt.state, x_dip, y_dip);
                match zone {
                    HoverZone::StartBtn => {
                        close_popover(rt);
                        shell::open_start_menu();
                    }
                    HoverZone::AppTab(id) => {
                        rt.state.active_tab_id = id;
                        if let Some(tab) = rt.state.open_tabs.iter().find(|t| t.id == id).cloned() {
                            win_ops::focus_or_launch_app(&tab);
                        }
                        close_popover(rt);
                        rt.dirty_bar = true;
                    }
                    HoverZone::AddTabBtn => {
                        if rt.state.open_popover == Some(PopoverKind::AddTab) {
                            close_popover(rt);
                        } else {
                            open_popover(rt, PopoverKind::AddTab, true);
                        }
                    }
                    HoverZone::DateTimePill => {
                        if rt.state.open_popover == Some(PopoverKind::DateTime) {
                            close_popover(rt);
                        } else {
                            open_popover(rt, PopoverKind::DateTime, true);
                        }
                    }
                    HoverZone::MusicPill => {
                        if rt.state.media.state != MediaPlaybackState::Idle {
                            toggle_pin(rt, PopoverKind::Music);
                        }
                    }
                    HoverZone::BrightnessPill => toggle_pin(rt, PopoverKind::Brightness),
                    HoverZone::VolumePill => toggle_pin(rt, PopoverKind::Volume),
                    HoverZone::WifiPill => toggle_pin(rt, PopoverKind::Wifi),
                    HoverZone::SystemStatsPill => toggle_pin(rt, PopoverKind::SystemStats),
                    HoverZone::RecycleBinBtn => {
                        rt.state.suppress_bin_hover = true;
                        close_popover(rt);
                        shell::open_recycle_bin();
                    }
                    HoverZone::SettingsBtn => {
                        rt.state.settings_open = !rt.state.settings_open;
                        close_popover(rt);
                        rt.dirty_bar = true;
                        rt.dirty_settings = true;
                    }
                    HoverZone::PinToggle => toggle_bar_pinned(rt),
                    _ => {}
                }

                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
                if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                    sync_popover_window(rt);
                }
                if rt.dirty_settings {
                    sync_settings_window(rt);
                }
            });
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let (x_px, y_px) = extract_xy(lparam);
            let mut should_quit = false;
            with_runtime(|rt| {
                let x_dip = x_px as f32 / rt.dpi_scale;
                let y_dip = y_px as f32 / rt.dpi_scale;
                if let HoverZone::AppTab(id) = hit_zone_at(&rt.state, x_dip, y_dip) {
                    rt.state.toggle_pin_tab(id);
                    rt.dirty_bar = true;
                    if rt.state.open_popover == Some(PopoverKind::AddTab) {
                        rt.dirty_pop = true;
                    }
                    redraw_bar(rt);
                    if rt.dirty_pop {
                        sync_popover_window(rt);
                    }
                } else {
                    // Only quit on Shift + Right-Click (prevents accidental quits near icons; Ctrl+Alt+Q also quits)
                    let shift = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
                    if shift {
                        should_quit = true;
                    }
                }
            });
            if should_quit {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            // Middle-click an open app icon to close it without leaving your current app
            let (x_px, y_px) = extract_xy(lparam);
            with_runtime(|rt| {
                let x_dip = x_px as f32 / rt.dpi_scale;
                let y_dip = y_px as f32 / rt.dpi_scale;
                if let HoverZone::AppTab(id) = hit_zone_at(&rt.state, x_dip, y_dip) {
                    if let Some(tab) = rt.state.open_tabs.iter().find(|t| t.id == id).cloned() {
                        win_ops::close_app_window(&tab);
                        close_popover(rt);
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            with_runtime(|rt| {
                let up = delta > 0;
                match rt.state.hover_zone {
                    HoverZone::VolumePill => {
                        let next = if up {
                            (rt.state.audio.volume_pct + 5).min(100)
                        } else {
                            rt.state.audio.volume_pct.saturating_sub(5)
                        };
                        rt.state.audio.volume_pct = next;
                        if next > 0 {
                            rt.state.audio.muted = false;
                        }
                        audio::set_volume_pct(next);
                        rt.dirty_bar = true;
                        if rt.state.open_popover == Some(PopoverKind::Volume) {
                            rt.dirty_pop = true;
                        }
                    }
                    HoverZone::BrightnessPill => {
                        let next = if up {
                            (rt.state.brightness.level_pct + 5).min(100)
                        } else {
                            rt.state.brightness.level_pct.saturating_sub(5).max(10)
                        };
                        rt.state.brightness.level_pct = next;
                        brightness::set_brightness(next);
                        rt.dirty_bar = true;
                        if rt.state.open_popover == Some(PopoverKind::Brightness) {
                            rt.dirty_pop = true;
                        }
                    }
                    HoverZone::AppTab(_) | HoverZone::LauncherGroup => {
                        if let Some(pos) = rt
                            .state
                            .open_tabs
                            .iter()
                            .position(|t| t.id == rt.state.active_tab_id)
                        {
                            let len = rt.state.open_tabs.len();
                            let next_idx = if up {
                                (pos + len - 1) % len
                            } else {
                                (pos + 1) % len
                            };
                            let tab = rt.state.open_tabs[next_idx].clone();
                            rt.state.active_tab_id = tab.id;
                            win_ops::focus_or_launch_app(&tab);
                            rt.dirty_bar = true;
                        }
                    }
                    _ => {}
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
        WM_TIMER => {
            with_runtime(handle_timer_tick);
            LRESULT(0)
        }
        WM_APPBAR_CALLBACK => {
            let notify = wparam.0 as u32;
            if notify == ABN_FULLSCREENAPP {
                let entering_fs = lparam.0 != 0;
                with_runtime(|rt| {
                    let fs = entering_fs && rt.state.settings.behavior.fullscreen_hide;
                    apply_fullscreen_suppression(rt, fs);
                    if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                        redraw_bar(rt);
                    }
                });
            } else if notify == ABN_POSCHANGED {
                with_runtime(|rt| {
                    let w_px = GetSystemMetrics(SM_CXSCREEN);
                    let h_px = GetSystemMetrics(SM_CYSCREEN);
                    rt.screen_w_px = w_px;
                    rt.screen_h_px = h_px;
                    if rt.state.fullscreen_suppressed {
                        return;
                    }
                    if rt.appbar_registered && !rt.state.bar_hidden {
                        let reserved_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
                        let top = set_appbar_pos(
                            hwnd,
                            rt.state.settings.position,
                            w_px,
                            h_px,
                            reserved_h_px,
                        );
                        rt.bar_y_px = visible_bar_y_px(rt, Some(top));
                        let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
                        rt.bar_canvas.ensure_size(w_px, bar_h_px);
                        let _ = SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            0,
                            rt.bar_y_px,
                            w_px,
                            bar_h_px,
                            SWP_NOACTIVATE,
                        );
                        redraw_bar(rt);
                    } else if rt.state.bar_hidden {
                        set_bar_hidden(rt, true);
                    }
                });
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            with_runtime(|rt| {
                let w_px = GetSystemMetrics(SM_CXSCREEN);
                let h_px = GetSystemMetrics(SM_CYSCREEN);
                rt.screen_w_px = w_px;
                rt.screen_h_px = h_px;
                if !rt.state.fullscreen_suppressed {
                    set_bar_hidden(rt, rt.state.bar_hidden);
                }
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            with_runtime(hide_thumb_window);
            remove_appbar(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => {
            let tc = TASKBAR_CREATED_MSG.load(Ordering::Relaxed);
            if tc != 0 && msg == tc {
                with_runtime(|rt| {
                    rt.appbar_registered = false;
                    if !rt.state.fullscreen_suppressed && !rt.state.bar_hidden {
                        let top = ensure_appbar_registered(rt);
                        rt.bar_y_px = visible_bar_y_px(rt, Some(top));
                        let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
                        let _ = SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            0,
                            rt.bar_y_px,
                            rt.screen_w_px,
                            bar_h_px,
                            SWP_NOACTIVATE,
                        );
                        redraw_bar(rt);
                    }
                });
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
    }
}
