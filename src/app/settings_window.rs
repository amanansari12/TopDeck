use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, SendMessageW, SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOMOVE,
    SWP_SHOWWINDOW, SW_HIDE, SW_SHOW, WM_CLOSE, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_PAINT, WM_SYSCOMMAND,
};

use super::appbar::{apply_bar_position_change, apply_fullscreen_suppression, toggle_bar_pinned};
use super::popover_window::sync_popover_window;
use super::timer::check_battery_alert;
use super::{extract_xy, redraw_bar, with_runtime, AppRuntime, WM_CAPTURECHANGED};
use crate::state::{AppSettings, BehaviorToggle, ModuleToggle, PopoverAction, PopoverKind};
use crate::ui::settings::{render_settings_window, SETTINGS_H_DIP, SETTINGS_W_DIP};
use crate::windows_api::{datetime, startup};

pub fn sync_settings_window(rt: &mut AppRuntime) {
    if !rt.state.settings_open {
        unsafe {
            let _ = ShowWindow(rt.settings_hwnd, SW_HIDE);
        }
        rt.dirty_settings = false;
        return;
    }
    let w_px = (SETTINGS_W_DIP * rt.dpi_scale).round() as i32;
    let h_px = (SETTINGS_H_DIP * rt.dpi_scale).round() as i32;
    rt.settings_canvas.ensure_size(w_px, h_px);
    if rt.settings_canvas.begin_frame() {
        render_settings_window(
            &rt.settings_canvas,
            &mut rt.state,
            SETTINGS_W_DIP,
            SETTINGS_H_DIP,
        );
        rt.settings_canvas.end_frame_and_present(rt.settings_hwnd);
    }
    unsafe {
        let _ = SetWindowPos(
            rt.settings_hwnd,
            HWND_TOPMOST,
            0,
            0,
            w_px,
            h_px,
            SWP_NOMOVE | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(rt.settings_hwnd, SW_SHOW);
    }
    rt.dirty_settings = false;
}

pub fn apply_clock_format(rt: &mut AppRuntime, is_24: bool) {
    rt.state.settings.behavior.clock_24h = is_24;
    let (t, d, y, m, day) = datetime::read_local_datetime(is_24);
    rt.state.time_str = t;
    rt.state.date_str = d;
    rt.state.today_year = y;
    rt.state.today_month = m;
    rt.state.today_day = day;
    rt.state.save_settings();
    rt.dirty_bar = true;
    if rt.state.open_popover == Some(PopoverKind::DateTime) {
        rt.dirty_pop = true;
    }
    if rt.state.settings_open {
        rt.dirty_settings = true;
    }
}

fn apply_settings_slider_x(rt: &mut AppRuntime, action: PopoverAction, x_dip: f32) {
    let Some(rect) = rt
        .state
        .settings_actions
        .iter()
        .find(|a| a.action == action)
        .map(|a| a.rect.clone())
    else {
        return;
    };
    let frac = ((x_dip - rect.x) / rect.w).clamp(0.0, 1.0);
    if action == PopoverAction::SettingsRadiusSlider {
        let val = (4.0 + frac * 12.0).round() as u32;
        if val != rt.state.settings.radius_px {
            rt.state.settings.radius_px = val;
            rt.dirty_settings = true;
            rt.dirty_bar = true;
            if rt.state.open_popover.is_some() {
                rt.dirty_pop = true;
            }
        }
    }
}

fn handle_settings_action(rt: &mut AppRuntime, action: PopoverAction, x_dip: f32) {
    match action {
        PopoverAction::SettingsTabSelect(tab) => {
            rt.state.settings_tab = tab;
            rt.dirty_settings = true;
        }
        PopoverAction::SettingsPickTheme(id) => {
            rt.state.settings.theme = id;
            rt.state.settings.accent_rgb = id.palette_spec().accent_rgb;
            rt.state.save_settings();
            rt.dirty_settings = true;
            rt.dirty_bar = true;
            if rt.state.open_popover.is_some() {
                rt.dirty_pop = true;
            }
        }
        PopoverAction::SettingsPickAccent(r, g, b) => {
            rt.state.settings.accent_rgb = (r, g, b);
            rt.state.save_settings();
            rt.dirty_settings = true;
            rt.dirty_bar = true;
            if rt.state.open_popover.is_some() {
                rt.dirty_pop = true;
            }
        }
        PopoverAction::SettingsPickStyle(style) => {
            rt.state.settings.style = style;
            rt.state.settings.radius_px = style.default_radius();
            rt.state.save_settings();
            rt.dirty_settings = true;
            rt.dirty_bar = true;
            if rt.state.open_popover.is_some() {
                rt.dirty_pop = true;
            }
        }
        PopoverAction::SettingsPickPosition(pos) => {
            if rt.state.settings.position != pos {
                rt.state.settings.position = pos;
                rt.state.save_settings();
                apply_bar_position_change(rt);
                rt.dirty_settings = true;
            }
        }
        PopoverAction::SettingsRadiusSlider => {
            rt.state.dragging_settings_radius = true;
            unsafe {
                let _ = SetCapture(rt.settings_hwnd);
            }
            apply_settings_slider_x(rt, PopoverAction::SettingsRadiusSlider, x_dip);
        }
        PopoverAction::SettingsToggleModule(tok) => {
            let m = &mut rt.state.settings.modules;
            match tok {
                ModuleToggle::Start => m.start = !m.start,
                ModuleToggle::Date => m.date = !m.date,
                ModuleToggle::Music => m.music = !m.music,
                ModuleToggle::Stats => m.stats = !m.stats,
                ModuleToggle::Net => m.net = !m.net,
                ModuleToggle::Bright => m.bright = !m.bright,
                ModuleToggle::Vol => m.vol = !m.vol,
                ModuleToggle::Wifi => m.wifi = !m.wifi,
                ModuleToggle::Bat => m.bat = !m.bat,
                ModuleToggle::Bin => m.bin = !m.bin,
            }
            rt.state.save_settings();
            rt.dirty_settings = true;
            rt.dirty_bar = true;
        }
        PopoverAction::SettingsToggleBehavior(tok) => {
            match tok {
                BehaviorToggle::AutoHide => {
                    toggle_bar_pinned(rt);
                }
                BehaviorToggle::FullscreenHide => {
                    rt.state.settings.behavior.fullscreen_hide =
                        !rt.state.settings.behavior.fullscreen_hide;
                    if !rt.state.settings.behavior.fullscreen_hide {
                        apply_fullscreen_suppression(rt, false);
                    }
                    rt.state.save_settings();
                }
                BehaviorToggle::HoverMusic => {
                    rt.state.settings.behavior.hover_music =
                        !rt.state.settings.behavior.hover_music;
                    rt.state.save_settings();
                }
                BehaviorToggle::ClickControls => {
                    rt.state.settings.behavior.click_controls =
                        !rt.state.settings.behavior.click_controls;
                    rt.state.save_settings();
                }
                BehaviorToggle::Startup => {
                    rt.state.settings.behavior.startup = !rt.state.settings.behavior.startup;
                    let enabled = rt.state.settings.behavior.startup;
                    std::thread::spawn(move || startup::set_windows_startup(enabled));
                    rt.state.save_settings();
                }
                BehaviorToggle::BorderGlow => {
                    rt.state.settings.behavior.border_glow =
                        !rt.state.settings.behavior.border_glow;
                    rt.state.save_settings();
                    if rt.state.open_popover.is_some() {
                        rt.dirty_pop = true;
                    }
                }
            }
            rt.dirty_settings = true;
            rt.dirty_bar = true;
        }
        PopoverAction::SettingsPickBatteryAlert(pct) => {
            rt.state.settings.behavior.battery_alert_pct = match pct {
                0 | 20 | 30 => pct,
                _ => 20,
            };
            rt.state.bat_alert_armed = true;
            rt.state.save_settings();
            rt.dirty_settings = true;
            check_battery_alert(rt);
        }
        PopoverAction::SettingsPickClockFormat(is_24) => {
            apply_clock_format(rt, is_24);
        }
        PopoverAction::SettingsResetDefaults => {
            let was_pinned = !rt.state.settings.behavior.auto_hide;
            let prev_pos = rt.state.settings.position;
            rt.state.settings = AppSettings::default();
            let (t, d, y, m, day) =
                datetime::read_local_datetime(rt.state.settings.behavior.clock_24h);
            rt.state.time_str = t;
            rt.state.date_str = d;
            rt.state.today_year = y;
            rt.state.today_month = m;
            rt.state.today_day = day;
            std::thread::spawn(|| startup::set_windows_startup(false));
            rt.state.save_settings();
            if !was_pinned {
                toggle_bar_pinned(rt);
            }
            if prev_pos != rt.state.settings.position {
                apply_bar_position_change(rt);
            }
            rt.dirty_settings = true;
            rt.dirty_bar = true;
            if rt.state.open_popover.is_some() {
                rt.dirty_pop = true;
            }
        }
        PopoverAction::SettingsClose => {
            rt.state.settings_open = false;
            rt.state.save_settings();
            rt.dirty_settings = true;
            rt.dirty_bar = true;
        }
        _ => {}
    }
}

pub unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE => {
            with_runtime(|rt| {
                rt.state.settings_open = false;
                rt.state.dragging_settings_radius = false;
                rt.state.save_settings();
                rt.dirty_settings = true;
                rt.dirty_bar = true;
                sync_settings_window(rt);
                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
            });
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if (wparam.0 as u32) == 0x1B {
                with_runtime(|rt| {
                    rt.state.settings_open = false;
                    rt.state.dragging_settings_radius = false;
                    rt.state.save_settings();
                    rt.dirty_settings = true;
                    rt.dirty_bar = true;
                    sync_settings_window(rt);
                    if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                        redraw_bar(rt);
                    }
                });
            }
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            with_runtime(|rt| {
                if rt.state.dragging_settings_radius {
                    rt.state.dragging_settings_radius = false;
                    rt.state.save_settings();
                }
            });
            LRESULT(0)
        }
        WM_PAINT => {
            let _ = ValidateRect(hwnd, None);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x_px, _) = extract_xy(lparam);
            with_runtime(|rt| {
                let x_dip = x_px as f32 / rt.dpi_scale;
                if rt.state.dragging_settings_radius {
                    apply_settings_slider_x(rt, PopoverAction::SettingsRadiusSlider, x_dip);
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
        WM_LBUTTONDOWN => {
            let (x_px, y_px) = extract_xy(lparam);
            let mut start_window_drag = false;
            with_runtime(|rt| {
                let x_dip = x_px as f32 / rt.dpi_scale;
                let y_dip = y_px as f32 / rt.dpi_scale;
                let clicked = rt
                    .state
                    .settings_actions
                    .iter()
                    .find(|a| a.rect.contains(x_dip, y_dip))
                    .map(|a| a.action);
                if let Some(action) = clicked {
                    handle_settings_action(rt, action, x_dip);
                } else if y_dip < 56.0 {
                    start_window_drag = true;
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
            if start_window_drag {
                let _ = ReleaseCapture();
                let _ = SendMessageW(hwnd, WM_SYSCOMMAND, WPARAM(0xF012), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            with_runtime(|rt| {
                let was = rt.state.dragging_settings_radius;
                rt.state.dragging_settings_radius = false;
                if was {
                    let _ = ReleaseCapture();
                    rt.state.save_settings();
                }
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
