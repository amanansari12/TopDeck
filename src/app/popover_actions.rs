use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::SetCapture;

use super::popover_window::close_popover;
use super::settings_window::apply_clock_format;
use super::tasks::{start_wifi_scan, submit_wifi_password, StartupTaskResult, WifiTaskResult};
use super::windows::set_popover_focusable;
use super::AppRuntime;
use crate::state::{MediaSource, PopoverAction, PopoverKind};
use crate::windows_api::{
    apps, audio, brightness, media::MediaCommand, power, shell, wifi, windows as win_ops,
};

pub fn apply_slider_x(rt: &mut AppRuntime, action: PopoverAction, x_dip: f32) {
    let Some(rect) = rt
        .state
        .popover_actions
        .iter()
        .find(|a| a.action == action)
        .map(|a| a.rect.clone())
    else {
        return;
    };
    let frac = ((x_dip - rect.x) / rect.w).clamp(0.0, 1.0);
    match action {
        PopoverAction::BrightnessSlider => {
            let val = (10.0 + frac * 90.0).round() as u32;
            if val != rt.state.brightness.level_pct {
                rt.state.brightness.level_pct = val;
                brightness::set_brightness(val);
                rt.dirty_bar = true;
                rt.dirty_pop = true;
            }
        }
        PopoverAction::VolumeSlider => {
            let val = (frac * 100.0).round() as u32;
            if val != rt.state.audio.volume_pct {
                rt.state.audio.volume_pct = val;
                if val > 0 {
                    rt.state.audio.muted = false;
                }
                audio::set_volume_pct(val);
                rt.dirty_bar = true;
                rt.dirty_pop = true;
            }
        }
        PopoverAction::AppVolumeSlider(idx) => {
            let val = (frac * 100.0).round() as u32;
            if let Some(sess) = rt.state.audio.sessions.get_mut(idx) {
                if val != sess.volume_pct || (val > 0 && sess.muted) {
                    sess.volume_pct = val;
                    if val > 0 {
                        sess.muted = false;
                    }
                    let exe = sess.exe_name.clone();
                    audio::set_app_volume_pct(&exe, val);
                    rt.dirty_pop = true;
                }
            }
        }
        PopoverAction::MediaSeekBar => {
            if rt.state.media.duration_secs > 0 {
                let target_secs = (frac * rt.state.media.duration_secs as f32).round() as u64;
                if target_secs != rt.state.media.position_secs {
                    rt.state.media.position_secs = target_secs;
                    rt.dirty_pop = true;
                }
            }
        }
        _ => {}
    }
}

pub fn handle_popover_action(rt: &mut AppRuntime, action: PopoverAction, x_dip: f32) {
    match action {
        PopoverAction::SourceSpotify => {
            let _ = rt
                .media_bridge
                .tx
                .send(MediaCommand::SetPreferredSource(MediaSource::Spotify));
            rt.state.media.source = MediaSource::Spotify;
            rt.state.audio = audio::read_audio();
            rt.dirty_pop = true;
        }
        PopoverAction::SourceSystem => {
            let _ = rt
                .media_bridge
                .tx
                .send(MediaCommand::SetPreferredSource(MediaSource::System));
            rt.state.media.source = MediaSource::System;
            rt.state.audio = audio::read_audio();
            rt.dirty_pop = true;
        }
        PopoverAction::MediaPlayPause => {
            let _ = rt
                .media_bridge
                .tx
                .send(MediaCommand::PlayPause(rt.state.media.source));
            let _ = rt.media_bridge.tx.send(MediaCommand::RefreshNow);
        }
        PopoverAction::MediaNext => {
            let _ = rt
                .media_bridge
                .tx
                .send(MediaCommand::Next(rt.state.media.source));
        }
        PopoverAction::MediaPrev => {
            let _ = rt
                .media_bridge
                .tx
                .send(MediaCommand::Previous(rt.state.media.source));
        }
        PopoverAction::MediaSeekBar => {
            rt.state.dragging_seek = true;
            unsafe {
                let _ = SetCapture(rt.pop_hwnd);
            }
            apply_slider_x(rt, PopoverAction::MediaSeekBar, x_dip);
        }
        PopoverAction::BrightnessSlider => {
            rt.state.dragging_brightness = true;
            unsafe {
                let _ = SetCapture(rt.pop_hwnd);
            }
            apply_slider_x(rt, PopoverAction::BrightnessSlider, x_dip);
        }
        PopoverAction::ToggleNightLight => {
            let target = !rt.state.brightness.night_light;
            if brightness::set_night_light(target) {
                rt.state.brightness.night_light = target;
            } else {
                rt.state.brightness.night_light = brightness::read_night_light();
            }
            rt.dirty_pop = true;
        }
        PopoverAction::VolumeSlider => {
            rt.state.dragging_volume = true;
            unsafe {
                let _ = SetCapture(rt.pop_hwnd);
            }
            apply_slider_x(rt, PopoverAction::VolumeSlider, x_dip);
        }
        PopoverAction::ToggleMute => {
            rt.state.audio.muted = !rt.state.audio.muted;
            audio::set_mute(rt.state.audio.muted);
            rt.dirty_bar = true;
            rt.dirty_pop = true;
        }
        PopoverAction::AppVolumeSlider(idx) => {
            rt.state.dragging_app_volume = Some(idx);
            unsafe {
                let _ = SetCapture(rt.pop_hwnd);
            }
            apply_slider_x(rt, PopoverAction::AppVolumeSlider(idx), x_dip);
        }
        PopoverAction::ToggleAppMute(idx) => {
            if let Some(sess) = rt.state.audio.sessions.get_mut(idx) {
                sess.muted = !sess.muted;
                let muted = sess.muted;
                let exe = sess.exe_name.clone();
                audio::set_app_mute(&exe, muted);
                rt.dirty_pop = true;
            }
        }
        PopoverAction::SetPowerMode(mode) => {
            rt.state.battery.power_mode = mode;
            power::set_power_mode(mode);
            if rt.state.open_popover == Some(PopoverKind::BatteryAlert) {
                close_popover(rt);
                rt.dirty_bar = true;
            } else {
                rt.dirty_pop = true;
            }
        }
        PopoverAction::ToggleWifiPower => {
            let target_on = !rt.state.wifi.enabled;
            rt.wifi_scan_gen = rt.wifi_scan_gen.wrapping_add(1);
            rt.state.wifi_scanning = false;
            rt.state.wifi.enabled = target_on;
            rt.state.wifi_expanded_ssid = None;
            rt.state.wifi_pw_focused = false;
            rt.state.wifi_error = None;
            rt.state.wifi_scroll_y = 0.0;
            rt.state.wifi_password.clear();
            set_popover_focusable(rt.pop_hwnd, false);
            if !target_on {
                rt.state.wifi.ssid = "Off".to_string();
                rt.state.wifi.signal_pct = 0;
                rt.state.wifi.networks.clear();
            } else {
                rt.state.wifi.ssid = "Turning On...".to_string();
                rt.state.wifi_scanning = true;
            }
            rt.dirty_bar = true;
            rt.dirty_pop = true;
            let tx = rt.wifi_tx.clone();
            std::thread::spawn(move || {
                let res = wifi::set_wifi_enabled(target_on).map(|_| wifi::read_wifi());
                let _ = tx.send(WifiTaskResult::PowerToggled(res));
            });
        }
        PopoverAction::RefreshWifiScan => {
            if rt.state.wifi.enabled {
                start_wifi_scan(rt);
                rt.dirty_pop = true;
            }
        }
        PopoverAction::SelectWifiNetwork(idx) => {
            if let Some(net) = rt.state.wifi.networks.get(idx).cloned() {
                if rt.state.wifi_connecting_ssid.is_some() {
                    return;
                }
                rt.state.wifi_error = None;
                if net.connected {
                    if rt.state.wifi_expanded_ssid.as_deref() == Some(&net.ssid) {
                        rt.state.wifi_expanded_ssid = None;
                    } else {
                        rt.state.wifi_expanded_ssid = Some(net.ssid);
                    }
                    rt.state.wifi_pw_focused = false;
                    set_popover_focusable(rt.pop_hwnd, false);
                    rt.dirty_pop = true;
                } else if net.saved || !net.secured {
                    rt.state.wifi_expanded_ssid = None;
                    rt.state.wifi_pw_focused = false;
                    set_popover_focusable(rt.pop_hwnd, false);
                    rt.state.wifi_connecting_ssid = Some(net.ssid.clone());
                    rt.dirty_bar = true;
                    rt.dirty_pop = true;
                    let tx = rt.wifi_tx.clone();
                    let auto_conn = rt.state.wifi_auto_connect;
                    std::thread::spawn(move || {
                        let ssid = net.ssid.clone();
                        match wifi::connect_wifi_network(&net, None, auto_conn) {
                            Ok(()) => {
                                let _ = tx.send(WifiTaskResult::Connected(
                                    ssid,
                                    Ok(wifi::read_wifi()),
                                    None,
                                ));
                            }
                            Err(err) => {
                                let _ = tx.send(WifiTaskResult::Connected(
                                    ssid,
                                    Err(err),
                                    Some(wifi::read_wifi()),
                                ));
                            }
                        }
                    });
                } else {
                    if rt.state.wifi_expanded_ssid.as_deref() == Some(&net.ssid) {
                        rt.state.wifi_expanded_ssid = None;
                        rt.state.wifi_pw_focused = false;
                        rt.state.wifi_password.clear();
                        set_popover_focusable(rt.pop_hwnd, false);
                    } else {
                        rt.state.wifi_expanded_ssid = Some(net.ssid);
                        rt.state.wifi_password.clear();
                        rt.state.wifi_pw_visible = false;
                        rt.state.wifi_pw_focused = true;
                        rt.pending_pop_focus = true;
                        set_popover_focusable(rt.pop_hwnd, true);
                    }
                    rt.dirty_pop = true;
                }
            }
        }
        PopoverAction::FocusWifiPassword => {
            rt.state.wifi_pw_focused = true;
            rt.state.caret_visible = true;
            rt.pending_pop_focus = true;
            set_popover_focusable(rt.pop_hwnd, true);
            rt.dirty_pop = true;
        }
        PopoverAction::ToggleWifiPasswordVisible => {
            rt.state.wifi_pw_visible = !rt.state.wifi_pw_visible;
            rt.state.wifi_pw_focused = true;
            rt.pending_pop_focus = true;
            set_popover_focusable(rt.pop_hwnd, true);
            rt.dirty_pop = true;
        }
        PopoverAction::ToggleWifiAutoConnect => {
            rt.state.wifi_auto_connect = !rt.state.wifi_auto_connect;
            rt.dirty_pop = true;
        }
        PopoverAction::SubmitWifiPassword => {
            submit_wifi_password(rt);
        }
        PopoverAction::CancelWifiDrawer => {
            rt.state.wifi_expanded_ssid = None;
            rt.state.wifi_pw_focused = false;
            rt.state.wifi_error = None;
            rt.state.wifi_password.clear();
            set_popover_focusable(rt.pop_hwnd, false);
            rt.dirty_pop = true;
        }
        PopoverAction::DisconnectWifi => {
            rt.state.wifi_expanded_ssid = None;
            rt.state.wifi_connecting_ssid = None;
            rt.dirty_bar = true;
            rt.dirty_pop = true;
            let tx = rt.wifi_tx.clone();
            std::thread::spawn(move || {
                let _ = wifi::disconnect_wifi();
                std::thread::sleep(Duration::from_millis(250));
                let _ = tx.send(WifiTaskResult::Disconnected(wifi::read_wifi()));
            });
        }
        PopoverAction::ForgetWifi => {
            let ssid = rt.state.wifi.ssid.clone();
            let prof = rt
                .state
                .wifi
                .networks
                .iter()
                .find(|n| n.ssid == ssid)
                .map(|n| n.profile_name.clone())
                .unwrap_or_else(|| ssid.clone());
            rt.state.wifi_expanded_ssid = None;
            rt.dirty_bar = true;
            rt.dirty_pop = true;
            let tx = rt.wifi_tx.clone();
            std::thread::spawn(move || {
                let _ = wifi::forget_wifi(&prof, &ssid);
                std::thread::sleep(Duration::from_millis(250));
                let _ = tx.send(WifiTaskResult::Forgot(wifi::read_wifi()));
            });
        }
        PopoverAction::OpenRecycleBin => {
            shell::open_recycle_bin();
            close_popover(rt);
        }
        PopoverAction::EmptyRecycleBin => {
            close_popover(rt);
            let tx = rt.startup_tx.clone();
            std::thread::spawn(move || {
                shell::empty_recycle_bin();
                let _ = tx.send(StartupTaskResult::RecycleBin(shell::read_recycle_bin()));
            });
        }
        PopoverAction::TogglePinTab(id) => {
            rt.state.toggle_pin_tab(id);
            rt.dirty_bar = true;
            rt.dirty_pop = true;
        }
        PopoverAction::PinInstalledApp(idx) => {
            rt.state.pin_installed_app(idx);
            rt.dirty_bar = true;
            rt.dirty_pop = true;
        }
        PopoverAction::AddTabFilterSelect(f) => {
            rt.state.add_tab_filter = f;
            rt.state.add_tab_scroll_y = 0.0;
            rt.dirty_pop = true;
        }
        PopoverAction::FocusAddTabSearch => {
            rt.state.add_tab_search_focused = true;
            rt.state.caret_visible = true;
            rt.pending_pop_focus = true;
            set_popover_focusable(rt.pop_hwnd, true);
            rt.dirty_pop = true;
        }
        PopoverAction::ClearAddTabSearch => {
            rt.state.add_tab_search.clear();
            rt.state.add_tab_scroll_y = 0.0;
            rt.state.add_tab_search_focused = true;
            rt.state.caret_visible = true;
            rt.pending_pop_focus = true;
            set_popover_focusable(rt.pop_hwnd, true);
            rt.dirty_pop = true;
        }
        PopoverAction::BrowseCustomApp => {
            if !rt.state.picking_custom_app {
                rt.state.picking_custom_app = true;
                rt.dirty_pop = true;
                let tx = rt.startup_tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(StartupTaskResult::CustomAppPicked(
                        apps::pick_custom_app_file(),
                    ));
                });
            }
        }
        PopoverAction::FocusOrLaunchApp(id) => {
            if let Some(tab) = rt.state.open_tabs.iter().find(|t| t.id == id).cloned() {
                rt.state.active_tab_id = id;
                win_ops::focus_or_launch_app(&tab);
            }
            close_popover(rt);
            rt.dirty_bar = true;
        }
        PopoverAction::CloseApp(id) => {
            if let Some(tab) = rt.state.open_tabs.iter().find(|t| t.id == id).cloned() {
                win_ops::close_app_window(&tab);
            }
            close_popover(rt);
            rt.dirty_bar = true;
        }
        PopoverAction::CalendarPrevMonth => {
            if rt.state.cal_month == 1 {
                rt.state.cal_month = 12;
                rt.state.cal_year -= 1;
            } else {
                rt.state.cal_month -= 1;
            }
            rt.dirty_pop = true;
        }
        PopoverAction::CalendarNextMonth => {
            if rt.state.cal_month == 12 {
                rt.state.cal_month = 1;
                rt.state.cal_year += 1;
            } else {
                rt.state.cal_month += 1;
            }
            rt.dirty_pop = true;
        }
        PopoverAction::CalendarToday => {
            rt.state.cal_year = rt.state.today_year;
            rt.state.cal_month = rt.state.today_month;
            rt.dirty_pop = true;
        }
        PopoverAction::SettingsPickClockFormat(is_24) => {
            apply_clock_format(rt, is_24);
        }
        _ => {}
    }
}
