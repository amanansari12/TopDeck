use std::sync::mpsc;
use std::time::Duration;

use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

use super::popover_window::close_popover;
use super::timer::check_battery_alert;
use super::windows::set_popover_focusable;
use super::AppRuntime;
use crate::state::{
    AudioInfo, BatteryInfo, MediaPlaybackState, OpenAppWindow, PopoverKind, PowerMode,
    RecycleBinInfo, WifiInfo,
};
use crate::windows_api::{audio, brightness, power, shell, startup, wifi, windows as win_ops};

pub enum WifiTaskResult {
    ScanPartial(u64, WifiInfo),
    Scanned(u64, WifiInfo),
    Polled(WifiInfo),
    PowerToggled(Result<WifiInfo, String>),
    Connected(String, Result<WifiInfo, String>, Option<WifiInfo>),
    Disconnected(WifiInfo),
    Forgot(WifiInfo),
}

pub enum StartupTaskResult {
    Audio(AudioInfo),
    Brightness(u32),
    Wifi(WifiInfo),
    Battery(BatteryInfo),
    RecycleBin(RecycleBinInfo),
    OpenWindows(Vec<OpenAppWindow>),
    InstalledApps(Vec<(String, String, String)>),
    CustomAppPicked(Option<String>),
}

pub fn spawn_startup_probes(
    tx: mpsc::Sender<StartupTaskResult>,
    power_mode: PowerMode,
    startup_enabled: bool,
) {
    // Fast local COM/Win32 probes off the UI thread so the bar window appears immediately
    let tx_fast = tx.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let _ = tx_fast.send(StartupTaskResult::OpenWindows(win_ops::scan_open_windows()));
        let _ = tx_fast.send(StartupTaskResult::Audio(audio::read_audio()));
        let _ = tx_fast.send(StartupTaskResult::Battery(power::read_battery(power_mode)));
        let _ = tx_fast.send(StartupTaskResult::RecycleBin(shell::read_recycle_bin()));
        unsafe {
            CoUninitialize();
        }
    });

    // Potentially slow DDC/CI / PowerShell-WMI & WLAN probes plus startup-task migration
    std::thread::spawn(move || {
        let _ = tx.send(StartupTaskResult::Brightness(brightness::read_brightness()));
        let _ = tx.send(StartupTaskResult::Wifi(wifi::read_wifi()));
        if startup_enabled && !startup::is_windows_startup_task_present() {
            startup::set_windows_startup(true);
        }
    });
}

pub fn start_wifi_scan(rt: &mut AppRuntime) {
    if rt.state.wifi_scanning {
        return;
    }
    rt.state.wifi_scanning = true;
    rt.wifi_scan_gen = rt.wifi_scan_gen.wrapping_add(1);
    let gen = rt.wifi_scan_gen;
    let tx = rt.wifi_tx.clone();
    std::thread::spawn(move || {
        wifi::trigger_wifi_scan();
        std::thread::sleep(Duration::from_millis(550));
        let _ = tx.send(WifiTaskResult::ScanPartial(gen, wifi::read_wifi()));
        std::thread::sleep(Duration::from_millis(1200));
        let _ = tx.send(WifiTaskResult::ScanPartial(gen, wifi::read_wifi()));
        std::thread::sleep(Duration::from_millis(1400));
        let _ = tx.send(WifiTaskResult::Scanned(gen, wifi::read_wifi()));
    });
}

pub fn submit_wifi_password(rt: &mut AppRuntime) {
    let Some(target_ssid) = rt.state.wifi_expanded_ssid.clone() else {
        return;
    };
    let Some(net) = rt
        .state
        .wifi
        .networks
        .iter()
        .find(|n| n.ssid == target_ssid)
        .cloned()
    else {
        return;
    };
    if rt.state.wifi_password.chars().count() < 8 {
        rt.state.wifi_error = Some("Password must be at least 8 characters".to_string());
        rt.dirty_pop = true;
        return;
    }
    let pw = rt.state.wifi_password.clone();
    let auto_conn = rt.state.wifi_auto_connect;
    rt.state.wifi_error = None;
    rt.state.wifi_connecting_ssid = Some(net.ssid.clone());
    rt.dirty_bar = true;
    rt.dirty_pop = true;
    let tx = rt.wifi_tx.clone();
    std::thread::spawn(move || {
        let ssid = net.ssid.clone();
        match wifi::connect_wifi_network(&net, Some(&pw), auto_conn) {
            Ok(()) => {
                let _ = tx.send(WifiTaskResult::Connected(ssid, Ok(wifi::read_wifi()), None));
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
}

pub fn process_startup_results(rt: &mut AppRuntime) {
    while let Ok(res) = rt.startup_rx.try_recv() {
        match res {
            StartupTaskResult::Audio(info) => {
                if !rt.state.dragging_volume && rt.state.dragging_app_volume.is_none() {
                    rt.state.audio = info;
                    rt.dirty_bar = true;
                    if matches!(
                        rt.state.open_popover,
                        Some(PopoverKind::Volume | PopoverKind::Music)
                    ) {
                        rt.dirty_pop = true;
                    }
                }
            }
            StartupTaskResult::Brightness(pct) => {
                if !rt.state.dragging_brightness {
                    rt.state.brightness.level_pct = pct;
                    rt.dirty_bar = true;
                    if rt.state.open_popover == Some(PopoverKind::Brightness) {
                        rt.dirty_pop = true;
                    }
                }
            }
            StartupTaskResult::Wifi(info) => {
                if !rt.state.wifi_scanning && rt.state.wifi_connecting_ssid.is_none() {
                    rt.state.wifi = info;
                    rt.dirty_bar = true;
                    if rt.state.open_popover == Some(PopoverKind::Wifi) {
                        rt.dirty_pop = true;
                    }
                }
            }
            StartupTaskResult::Battery(info) => {
                rt.state.battery = info;
                rt.dirty_bar = true;
                if rt.state.open_popover == Some(PopoverKind::Battery) {
                    rt.dirty_pop = true;
                }
                check_battery_alert(rt);
            }
            StartupTaskResult::RecycleBin(info) => {
                rt.state.recycle_bin = info;
                rt.dirty_bar = true;
                if rt.state.open_popover == Some(PopoverKind::RecycleBin) {
                    rt.dirty_pop = true;
                }
            }
            StartupTaskResult::OpenWindows(wins) => {
                if rt.state.sync_open_windows(&wins) {
                    rt.dirty_bar = true;
                    if rt.state.open_popover == Some(PopoverKind::AddTab) {
                        rt.dirty_pop = true;
                    }
                }
            }
            StartupTaskResult::InstalledApps(apps) => {
                rt.state.set_installed_apps(apps);
                if rt.state.open_popover == Some(PopoverKind::AddTab) {
                    rt.dirty_pop = true;
                }
            }
            StartupTaskResult::CustomAppPicked(maybe_path) => {
                rt.state.picking_custom_app = false;
                if let Some(path) = maybe_path {
                    rt.state.pin_custom_path(&path);
                    rt.dirty_bar = true;
                }
                if rt.state.open_popover == Some(PopoverKind::AddTab) {
                    rt.dirty_pop = true;
                }
            }
        }
    }
}

pub fn process_media_updates(rt: &mut AppRuntime) {
    while let Ok(mut info) = rt.media_bridge.rx.try_recv() {
        if rt.state.dragging_seek {
            info.position_secs = rt.state.media.position_secs;
        }
        let changed = rt.state.media.state != info.state
            || rt.state.media.title != info.title
            || rt.state.media.source != info.source
            || rt.state.media.position_secs != info.position_secs;
        rt.state.media = info;
        if changed {
            rt.dirty_bar = true;
            if rt.state.open_popover == Some(PopoverKind::Music) {
                if rt.state.media.state == MediaPlaybackState::Idle {
                    close_popover(rt);
                } else {
                    rt.dirty_pop = true;
                }
            }
        }
    }
}

pub fn process_wifi_results(rt: &mut AppRuntime) {
    while let Ok(res) = rt.wifi_rx.try_recv() {
        match res {
            WifiTaskResult::ScanPartial(gen, info) => {
                if gen == rt.wifi_scan_gen && rt.state.wifi.enabled {
                    rt.state.wifi = info;
                    rt.dirty_bar = true;
                    if rt.state.open_popover == Some(PopoverKind::Wifi) {
                        rt.dirty_pop = true;
                    }
                }
            }
            WifiTaskResult::Scanned(gen, info) => {
                if gen == rt.wifi_scan_gen {
                    rt.state.wifi_scanning = false;
                    if rt.state.wifi.enabled {
                        rt.state.wifi = info;
                    }
                    rt.dirty_bar = true;
                    if rt.state.open_popover == Some(PopoverKind::Wifi) {
                        rt.dirty_pop = true;
                    }
                }
            }
            WifiTaskResult::Polled(new_wifi) => {
                rt.wifi_polling = false;
                if !rt.state.wifi_scanning
                    && rt.state.wifi_connecting_ssid.is_none()
                    && (new_wifi.ssid != rt.state.wifi.ssid
                        || new_wifi.signal_pct != rt.state.wifi.signal_pct
                        || new_wifi.enabled != rt.state.wifi.enabled
                        || new_wifi.networks.len() != rt.state.wifi.networks.len())
                {
                    rt.state.wifi = new_wifi;
                    rt.dirty_bar = true;
                    if rt.state.open_popover == Some(PopoverKind::Wifi) {
                        rt.dirty_pop = true;
                    }
                }
            }
            WifiTaskResult::PowerToggled(result) => {
                rt.state.wifi_scanning = false;
                match result {
                    Ok(info) => {
                        rt.state.wifi = info;
                        rt.state.wifi_error = None;
                    }
                    Err(err) => {
                        rt.state.wifi_error = Some(err);
                    }
                }
                rt.dirty_bar = true;
                if rt.state.open_popover == Some(PopoverKind::Wifi) {
                    rt.dirty_pop = true;
                }
            }
            WifiTaskResult::Connected(_ssid, result, fallback_info) => {
                rt.state.wifi_connecting_ssid = None;
                match result {
                    Ok(info) => {
                        rt.state.wifi = info;
                        rt.state.wifi_expanded_ssid = None;
                        rt.state.wifi_password.clear();
                        rt.state.wifi_pw_focused = false;
                        rt.state.wifi_error = None;
                        set_popover_focusable(rt.pop_hwnd, false);
                    }
                    Err(err) => {
                        rt.state.wifi_error = Some(err);
                        if let Some(info) = fallback_info {
                            rt.state.wifi = info;
                        }
                    }
                }
                rt.dirty_bar = true;
                if rt.state.open_popover == Some(PopoverKind::Wifi) {
                    rt.dirty_pop = true;
                }
            }
            WifiTaskResult::Disconnected(info) | WifiTaskResult::Forgot(info) => {
                rt.state.wifi = info;
                rt.state.wifi_expanded_ssid = None;
                rt.state.wifi_connecting_ssid = None;
                rt.dirty_bar = true;
                if rt.state.open_popover == Some(PopoverKind::Wifi) {
                    rt.dirty_pop = true;
                }
            }
        }
    }
}
