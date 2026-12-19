use std::time::{Duration, Instant};

use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_LBUTTON, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, PostQuitMessage, SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE,
};

use super::appbar::{
    appbar_work_area_reserved, apply_fullscreen_suppression, ensure_appbar_registered,
    ensure_appbar_removed, maybe_schedule_bar_hide, set_bar_hidden, toggle_bar_pinned,
    visible_bar_y_px,
};
use super::popover_window::{close_popover, cursor_in_popover_or_trigger, sync_popover_window};
use super::settings_window::sync_settings_window;
use super::tasks::{process_media_updates, process_startup_results, process_wifi_results, WifiTaskResult};
use super::{cursor_in_bar_band, point_in_hwnd, redraw_bar, AppRuntime};
use crate::state::{MediaPlaybackState, PopoverKind};
use crate::ui::bar::BAR_HEIGHT_DIP;
use crate::windows_api::{audio, datetime, power, shell, wifi, windows as win_ops};

pub fn handle_timer_tick(rt: &mut AppRuntime) {
    unsafe {
        // Ctrl+Alt+Q safe exit hotkey | Ctrl+Alt+P Pin/Auto-Hide toggle
        let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
        let alt = (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
        let q = (GetAsyncKeyState(b'Q' as i32) as u16 & 0x8000) != 0;
        if ctrl && alt && q {
            PostQuitMessage(0);
            return;
        }
        let p_hotkey = ctrl && alt && ((GetAsyncKeyState(b'P' as i32) as u16 & 0x8000) != 0);
        if p_hotkey && !rt.was_pin_hotkey_down {
            toggle_bar_pinned(rt);
        }
        rt.was_pin_hotkey_down = p_hotkey;

        // Close pinned popover on outside click (never while native file picker is open)
        let ldown = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
        if ldown
            && !rt.was_lbutton_down
            && rt.state.pinned_popover.is_some()
            && !rt.state.picking_custom_app
        {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            if !point_in_hwnd(rt.bar_hwnd, pt) && !point_in_hwnd(rt.pop_hwnd, pt) {
                close_popover(rt);
            }
        }
        rt.was_lbutton_down = ldown;
    }

    let now = Instant::now();

    // Authoritative cursor-bounds & hover-grace check for unpinned hover modals
    // (prevents Preview / Recycle Bin / Music cards staying stuck if WM_MOUSELEAVE is missed)
    if let Some(kind) = rt.state.open_popover {
        if kind == PopoverKind::BatteryAlert {
            if let Some(deadline) = rt.state.bat_alert_deadline {
                if now >= deadline {
                    close_popover(rt);
                    rt.dirty_bar = true;
                } else {
                    rt.dirty_pop = true;
                }
            } else {
                close_popover(rt);
                rt.dirty_bar = true;
            }
        } else {
            let mut pt = POINT::default();
            if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                let (in_pop, in_trigger_or_pop) = cursor_in_popover_or_trigger(rt, kind, pt);
                rt.state.cursor_in_popover = in_pop;

                if rt.state.pinned_popover.is_none() {
                    let dragging = rt.state.dragging_brightness
                        || rt.state.dragging_volume
                        || rt.state.dragging_app_volume.is_some()
                        || rt.state.dragging_seek;
                    if in_trigger_or_pop || dragging {
                        rt.state.popover_leave_deadline = None;
                    } else if rt.state.popover_leave_deadline.is_none() {
                        rt.state.popover_leave_deadline = Some(now + Duration::from_millis(200));
                    }
                }
            }
        }
    } else {
        rt.state.cursor_in_popover = false;
    }

    // Hover-grace timer for pill popovers (keeps bridge open across 6px gap)
    if let Some(deadline) = rt.state.popover_leave_deadline {
        if now >= deadline {
            rt.state.popover_leave_deadline = None;
            if rt.state.pinned_popover.is_none()
                && !rt.state.cursor_in_popover
                && rt.state.open_popover != Some(PopoverKind::BatteryAlert)
            {
                close_popover(rt);
            }
        }
    }

    // Drain non-blocking background worker channels
    process_startup_results(rt);
    process_media_updates(rt);
    process_wifi_results(rt);

    // Auto-hide timer & cursor-band guard when unpinned
    if !rt.state.bar_pinned && !rt.state.bar_hidden && !rt.state.fullscreen_suppressed {
        if cursor_in_bar_band(rt) {
            rt.state.cursor_in_bar = true;
            rt.state.bar_hide_deadline = None;
        } else {
            rt.state.cursor_in_bar = false;
            maybe_schedule_bar_hide(rt);
        }
    }
    if let Some(deadline) = rt.state.bar_hide_deadline {
        if now >= deadline {
            rt.state.bar_hide_deadline = None;
            if !rt.state.bar_pinned
                && !rt.state.cursor_in_bar
                && !rt.state.cursor_in_popover
                && matches!(rt.state.open_popover, None | Some(PopoverKind::BatteryAlert))
                && !cursor_in_bar_band(rt)
            {
                set_bar_hidden(rt, true);
            }
        }
    }

    // Animate equalizer only when Playing and visible
    if rt.state.media.state == MediaPlaybackState::Playing
        && !rt.state.bar_hidden
        && !rt.state.fullscreen_suppressed
    {
        rt.state.eq_phase += 0.35;
        rt.dirty_bar = true;
    }

    // Refresh clock, open windows, fullscreen suppression, audio, battery, wifi
    rt.tick_counter = rt.tick_counter.wrapping_add(1);
    if rt.tick_counter % 10 == 0
        && ((rt.state.open_popover == Some(PopoverKind::AddTab)
            && rt.state.add_tab_search_focused)
            || (rt.state.open_popover == Some(PopoverKind::Wifi) && rt.state.wifi_pw_focused))
    {
        rt.state.caret_visible = !rt.state.caret_visible;
        rt.dirty_pop = true;
    }
    if rt.tick_counter % 8 == 0 {
        let fs = if rt.state.settings.behavior.fullscreen_hide {
            win_ops::is_foreground_fullscreen(rt.bar_hwnd, rt.pop_hwnd, rt.settings_hwnd)
        } else {
            false
        };
        apply_fullscreen_suppression(rt, fs);

        if !rt.state.bar_hidden && !rt.state.fullscreen_suppressed {
            if rt.state.sync_open_windows(&win_ops::scan_open_windows()) {
                rt.dirty_bar = true;
                if rt.state.open_popover == Some(PopoverKind::AddTab) {
                    rt.dirty_pop = true;
                }
            }
        }
    }
    if rt.tick_counter % 20 == 0 {
        let new_stats = rt.sys_sampler.sample();
        if new_stats.cpu_pct != rt.state.sys_stats.cpu_pct
            || new_stats.ram_pct != rt.state.sys_stats.ram_pct
            || new_stats.net_down_bps != rt.state.sys_stats.net_down_bps
            || new_stats.net_up_bps != rt.state.sys_stats.net_up_bps
        {
            rt.state.sys_stats = new_stats;
            rt.dirty_bar = true;
            if rt.state.open_popover == Some(PopoverKind::SystemStats) {
                rt.dirty_pop = true;
            }
        }
    }
    if rt.tick_counter % 20 == 0
        && rt.tick_counter % 40 != 0
        && matches!(
            rt.state.open_popover,
            Some(PopoverKind::Volume | PopoverKind::Music)
        )
        && !rt.state.dragging_volume
        && rt.state.dragging_app_volume.is_none()
    {
        let new_audio = audio::read_audio();
        if new_audio.volume_pct != rt.state.audio.volume_pct
            || new_audio.muted != rt.state.audio.muted
            || new_audio.sessions != rt.state.audio.sessions
        {
            rt.state.audio = new_audio;
            rt.dirty_bar = true;
            rt.dirty_pop = true;
        }
    }
    if rt.tick_counter % 40 == 0 {
        let (t, d, y, m, day) = datetime::read_local_datetime(rt.state.settings.behavior.clock_24h);
        if rt.state.time_str != t || rt.state.date_str != d {
            rt.state.time_str = t;
            rt.state.date_str = d;
            rt.state.today_year = y;
            rt.state.today_month = m;
            rt.state.today_day = day;
            rt.dirty_bar = true;
        }
        if !rt.state.dragging_volume && rt.state.dragging_app_volume.is_none() {
            let new_audio = audio::read_audio();
            if new_audio.volume_pct != rt.state.audio.volume_pct
                || new_audio.muted != rt.state.audio.muted
                || new_audio.sessions != rt.state.audio.sessions
            {
                rt.state.audio = new_audio;
                rt.dirty_bar = true;
                if matches!(
                    rt.state.open_popover,
                    Some(PopoverKind::Volume | PopoverKind::Music)
                ) {
                    rt.dirty_pop = true;
                }
            }
        }
        let new_bat = power::read_battery(rt.state.battery.power_mode);
        if new_bat.percent != rt.state.battery.percent
            || new_bat.charging != rt.state.battery.charging
            || new_bat.has_battery != rt.state.battery.has_battery
        {
            rt.state.battery = new_bat;
            rt.dirty_bar = true;
            if rt.state.open_popover == Some(PopoverKind::Battery) {
                rt.dirty_pop = true;
            }
            check_battery_alert(rt);
        }
        let new_rb = shell::read_recycle_bin();
        if new_rb.items != rt.state.recycle_bin.items
            || new_rb.size_bytes != rt.state.recycle_bin.size_bytes
        {
            rt.state.recycle_bin = new_rb;
            rt.dirty_bar = true;
            if rt.state.open_popover == Some(PopoverKind::RecycleBin) {
                rt.dirty_pop = true;
            }
        }
        // Self-heal AppBar registration after Windows logon races or Explorer restarts
        if rt.state.bar_pinned
            && !rt.state.bar_hidden
            && !rt.state.fullscreen_suppressed
            && (!rt.appbar_registered || !appbar_work_area_reserved(rt))
        {
            ensure_appbar_removed(rt);
            let top = ensure_appbar_registered(rt);
            let new_y = visible_bar_y_px(rt, Some(top));
            if new_y != rt.bar_y_px {
                rt.bar_y_px = new_y;
                let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
                unsafe {
                    let _ = SetWindowPos(
                        rt.bar_hwnd,
                        HWND_TOPMOST,
                        0,
                        rt.bar_y_px,
                        rt.screen_w_px,
                        bar_h_px,
                        SWP_NOACTIVATE,
                    );
                }
                rt.dirty_bar = true;
            }
        }
        // Refresh Wi-Fi every 6s off the UI thread (avoid resetting active scan/connect UI)
        if rt.tick_counter % 120 == 0
            && !rt.wifi_polling
            && !rt.state.wifi_scanning
            && rt.state.wifi_connecting_ssid.is_none()
        {
            rt.wifi_polling = true;
            let tx = rt.wifi_tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(WifiTaskResult::Polled(wifi::read_wifi()));
            });
        }
    }

    // Retry a pending armed low-battery alert once fullscreen or pinned popovers clear
    if rt.state.bat_alert_armed
        && rt.state.battery.has_battery
        && !rt.state.battery.charging
        && rt.state.settings.behavior.battery_alert_pct > 0
        && rt.state.battery.percent <= rt.state.settings.behavior.battery_alert_pct
        && !rt.state.fullscreen_suppressed
        && rt.state.pinned_popover.is_none()
        && rt.state.open_popover != Some(PopoverKind::BatteryAlert)
    {
        check_battery_alert(rt);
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
}

pub fn check_battery_alert(rt: &mut AppRuntime) {
    let threshold = rt.state.settings.behavior.battery_alert_pct;
    let bat = &rt.state.battery;
    if !bat.has_battery || threshold == 0 || bat.charging {
        rt.state.bat_alert_armed = true;
        if rt.state.open_popover == Some(PopoverKind::BatteryAlert) {
            close_popover(rt);
            rt.dirty_bar = true;
        }
        return;
    }
    if bat.percent > threshold {
        rt.state.bat_alert_armed = true;
        return;
    }
    if rt.state.bat_alert_armed
        && bat.percent <= threshold
        && !rt.state.fullscreen_suppressed
        && rt.state.pinned_popover.is_none()
    {
        let now = Instant::now();
        rt.state.bat_alert_armed = false;
        rt.state.open_popover = Some(PopoverKind::BatteryAlert);
        rt.state.pinned_popover = None;
        rt.state.popover_leave_deadline = None;
        rt.state.bat_alert_started_at = Some(now);
        rt.state.bat_alert_deadline = Some(now + Duration::from_secs(3));
        rt.dirty_pop = true;
        if !rt.state.bar_hidden {
            rt.dirty_bar = true;
        }
    }
}
