use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, BOOL, FILETIME, HANDLE, HWND, LPARAM, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, GetIpAddrTable, MIB_IF_TABLE2, MIB_IPADDRTABLE,
};
use windows::Win32::NetworkManagement::WiFi::{
    dot11_BSS_type_infrastructure, dot11_radio_state_off, dot11_radio_state_on,
    wlan_connection_mode_profile, wlan_interface_state_connected, wlan_interface_state_not_ready,
    wlan_intf_opcode_channel_number, wlan_intf_opcode_current_connection,
    wlan_intf_opcode_radio_state, WlanCloseHandle, WlanConnect, WlanDeleteProfile, WlanDisconnect,
    WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList, WlanOpenHandle,
    WlanQueryInterface, WlanScan, WlanSetInterface, WlanSetProfile, DOT11_AUTH_ALGO_80211_OPEN,
    DOT11_AUTH_ALGO_RSNA, DOT11_AUTH_ALGO_RSNA_PSK, DOT11_AUTH_ALGO_WPA, DOT11_AUTH_ALGO_WPA3,
    DOT11_AUTH_ALGO_WPA3_ENT, DOT11_AUTH_ALGO_WPA3_SAE, DOT11_AUTH_ALGO_WPA_PSK,
    DOT11_CIPHER_ALGO_CCMP, DOT11_CIPHER_ALGO_TKIP, WLAN_AVAILABLE_NETWORK_CONNECTED,
    WLAN_AVAILABLE_NETWORK_HAS_PROFILE, WLAN_AVAILABLE_NETWORK_INCLUDE_ALL_MANUAL_HIDDEN_PROFILES,
    WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_ATTRIBUTES, WLAN_CONNECTION_PARAMETERS,
    WLAN_INTERFACE_INFO_LIST, WLAN_PHY_RADIO_STATE, WLAN_PROFILE_USER, WLAN_RADIO_STATE,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::System::SystemInformation::{
    GetLocalTime, GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO,
};
use windows::Win32::System::Threading::{
    GetSystemTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::UI::Shell::{
    SHEmptyRecycleBinW, SHQueryRecycleBinW, ShellExecuteW, SHQUERYRBINFO,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongW,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindow, IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindow, GWL_EXSTYLE,
    GWL_STYLE, GW_OWNER, SW_RESTORE, SW_SHOWNORMAL, WM_CLOSE, WS_CAPTION, WS_EX_APPWINDOW,
    WS_EX_TOOLWINDOW,
};

use crate::state::{
    exe_names_match, is_pwa_proxy, safe_launch_cmd_for_window, AppTab, BatteryInfo, OpenAppWindow,
    PowerMode, RecycleBinInfo, SystemStatsInfo, WifiInfo, WifiNetwork,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn read_recycle_bin() -> RecycleBinInfo {
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        if SHQueryRecycleBinW(PCWSTR::null(), &mut info).is_ok() {
            return RecycleBinInfo {
                items: info.i64NumItems.max(0) as u64,
                size_bytes: info.i64Size.max(0) as u64,
            };
        }
    }
    RecycleBinInfo::default()
}

pub fn open_recycle_bin() {
    launch_shell("shell:RecycleBinFolder", "");
}

pub fn open_start_menu() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_LWIN,
    };
    unsafe {
        let inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_LWIN,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_LWIN,
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            },
        ];
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn empty_recycle_bin() {
    unsafe {
        // 0 flags -> shows Windows' built-in confirmation dialog before permanent deletion
        let _ = SHEmptyRecycleBinW(HWND::default(), PCWSTR::null(), 0);
    }
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn read_net_totals() -> Option<(u64, u64)> {
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).0 != 0 || table.is_null() {
            return None;
        }
        let num = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), num);
        let mut in_total = 0u64;
        let mut out_total = 0u64;
        for row in rows {
            // IfOperStatusUp = 1, non-loopback (24), hardware interface (bit 0) and not filter (bit 1)
            let is_hw = (row.InterfaceAndOperStatusFlags._bitfield & 0x03) == 0x01;
            if row.OperStatus.0 == 1 && row.Type != 24 && is_hw {
                in_total = in_total.saturating_add(row.InOctets);
                out_total = out_total.saturating_add(row.OutOctets);
            }
        }
        FreeMibTable(table as *const c_void);
        Some((in_total, out_total))
    }
}

pub struct SystemStatsSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    prev_in: u64,
    prev_out: u64,
    prev_at: std::time::Instant,
    cores: u32,
}

impl SystemStatsSampler {
    pub fn new() -> Self {
        let (idle, kernel, user) = Self::read_cpu_times();
        let (net_in, net_out) = read_net_totals().unwrap_or((0, 0));
        let mut si = SYSTEM_INFO::default();
        unsafe { GetSystemInfo(&mut si) };
        Self {
            prev_idle: idle,
            prev_kernel: kernel,
            prev_user: user,
            prev_in: net_in,
            prev_out: net_out,
            prev_at: std::time::Instant::now(),
            cores: si.dwNumberOfProcessors.max(1),
        }
    }

    fn read_cpu_times() -> (u64, u64, u64) {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe {
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
                return (
                    filetime_to_u64(idle),
                    filetime_to_u64(kernel),
                    filetime_to_u64(user),
                );
            }
        }
        (0, 0, 0)
    }

    pub fn sample(&mut self) -> SystemStatsInfo {
        let (idle, kernel, user) = Self::read_cpu_times();
        let d_idle = idle.saturating_sub(self.prev_idle);
        let d_kernel = kernel.saturating_sub(self.prev_kernel);
        let d_user = user.saturating_sub(self.prev_user);
        let d_total = d_kernel.saturating_add(d_user);
        let cpu_pct = if d_total > 0 {
            let busy = d_total.saturating_sub(d_idle);
            ((busy as f64 / d_total as f64) * 100.0).round().clamp(0.0, 100.0) as u32
        } else {
            0
        };
        self.prev_idle = idle;
        self.prev_kernel = kernel;
        self.prev_user = user;

        let mut ram_pct = 0u32;
        let mut ram_used_gb = 0.0f32;
        let mut ram_total_gb = 0.0f32;
        let mut ms = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        unsafe {
            if GlobalMemoryStatusEx(&mut ms).is_ok() && ms.ullTotalPhys > 0 {
                ram_pct = ms.dwMemoryLoad.min(100);
                let gb = 1024.0 * 1024.0 * 1024.0;
                ram_total_gb = (ms.ullTotalPhys as f64 / gb) as f32;
                let used = ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys);
                ram_used_gb = (used as f64 / gb) as f32;
            }
        }

        let elapsed = self.prev_at.elapsed().as_secs_f64();
        let mut net_down_bps = 0u64;
        let mut net_up_bps = 0u64;
        if let Some((cur_in, cur_out)) = read_net_totals() {
            if elapsed >= 0.25 {
                net_down_bps = (cur_in.saturating_sub(self.prev_in) as f64 / elapsed) as u64;
                net_up_bps = (cur_out.saturating_sub(self.prev_out) as f64 / elapsed) as u64;
            }
            self.prev_in = cur_in;
            self.prev_out = cur_out;
        }
        self.prev_at = std::time::Instant::now();

        SystemStatsInfo {
            cpu_pct,
            cpu_cores: self.cores,
            ram_pct,
            ram_used_gb,
            ram_total_gb,
            net_down_bps,
            net_up_bps,
        }
    }
}

pub fn format_clock_time(hour: u16, minute: u16, clock_24h: bool) -> String {
    if clock_24h {
        format!("{:02}:{:02}", hour, minute)
    } else {
        let (h12, suffix) = match hour {
            0 => (12, "AM"),
            1..=11 => (hour, "AM"),
            12 => (12, "PM"),
            _ => (hour - 12, "PM"),
        };
        format!("{}:{:02} {}", h12, minute, suffix)
    }
}

pub fn read_local_datetime(clock_24h: bool) -> (String, String, i32, u32, u32) {
    unsafe {
        let st = GetLocalTime();
        let time_str = format_clock_time(st.wHour, st.wMinute, clock_24h);
        let dow = match st.wDayOfWeek {
            0 => "Sun",
            1 => "Mon",
            2 => "Tue",
            3 => "Wed",
            4 => "Thu",
            5 => "Fri",
            _ => "Sat",
        };
        let mon = match st.wMonth {
            1 => "Jan",
            2 => "Feb",
            3 => "Mar",
            4 => "Apr",
            5 => "May",
            6 => "Jun",
            7 => "Jul",
            8 => "Aug",
            9 => "Sep",
            10 => "Oct",
            11 => "Nov",
            _ => "Dec",
        };
        let date_str = format!("{}, {} {}", dow, mon, st.wDay);
        (
            time_str,
            date_str,
            st.wYear as i32,
            st.wMonth as u32,
            st.wDay as u32,
        )
    }
}

pub fn read_battery(current_mode: PowerMode) -> BatteryInfo {
    let mut sps = SYSTEM_POWER_STATUS::default();
    let mut info = BatteryInfo {
        power_mode: current_mode,
        ..BatteryInfo::default()
    };
    unsafe {
        if GetSystemPowerStatus(&mut sps).is_ok() {
            // 128 = No system battery
            info.has_battery = (sps.BatteryFlag & 128) == 0;
            info.percent = if sps.BatteryLifePercent <= 100 {
                sps.BatteryLifePercent
            } else {
                100
            };
            info.charging = sps.ACLineStatus == 1;
            info.remaining_secs = if sps.BatteryLifeTime != u32::MAX {
                Some(sps.BatteryLifeTime)
            } else {
                None
            };
        }
    }
    info
}

pub fn set_power_mode(mode: PowerMode) {
    let guid = match mode {
        PowerMode::Saver => "a1841308-3541-4fab-bc81-f71556f20b4a",
        PowerMode::Balanced => "381b4222-f694-41f0-9685-ff5bb260df2e",
        PowerMode::Turbo => "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c",
    };
    let _ = Command::new("powercfg")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/setactive", guid])
        .spawn();
}

fn wide_z_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn read_wifi_ipv4(iface_guid: &windows::core::GUID) -> String {
    unsafe {
        let mut if_table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut if_table).is_err() || if_table.is_null() {
            return String::new();
        }
        let rows = std::slice::from_raw_parts(
            (*if_table).Table.as_ptr(),
            (*if_table).NumEntries as usize,
        );
        let iface_index = rows
            .iter()
            .find(|r| &r.InterfaceGuid == iface_guid)
            .map(|r| r.InterfaceIndex);
        FreeMibTable(if_table as *const c_void);

        let Some(target_idx) = iface_index else {
            return String::new();
        };

        let mut size = 0u32;
        let _ = GetIpAddrTable(None, &mut size, false);
        if size == 0 {
            return String::new();
        }
        let mut buf = vec![0u8; size as usize];
        let table_ptr = buf.as_mut_ptr() as *mut MIB_IPADDRTABLE;
        if GetIpAddrTable(Some(table_ptr), &mut size, false) == 0 {
            let count = (*table_ptr).dwNumEntries as usize;
            let entries = std::slice::from_raw_parts((*table_ptr).table.as_ptr(), count);
            for row in entries {
                if row.dwIndex == target_idx && row.dwAddr != 0 {
                    let b = row.dwAddr.to_ne_bytes();
                    if b[0] != 169 || b[1] != 254 {
                        return format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]);
                    }
                }
            }
        }
    }
    String::new()
}

pub fn trigger_wifi_scan() {
    unsafe {
        let mut negotiated_ver = 0u32;
        let mut client_handle = HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated_ver, &mut client_handle) != 0 {
            return;
        }
        let mut iface_list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(client_handle, None, &mut iface_list_ptr) == 0
            && !iface_list_ptr.is_null()
        {
            let iface_list = &*iface_list_ptr;
            if iface_list.dwNumberOfItems > 0 {
                let guid = iface_list.InterfaceInfo[0].InterfaceGuid;
                let _ = WlanScan(client_handle, &guid, None, None, None);
            }
            WlanFreeMemory(iface_list_ptr as *mut c_void);
        }
        let _ = WlanCloseHandle(client_handle, None);
    }
}

pub fn set_wifi_enabled(enabled: bool) -> Result<(), String> {
    let mut wlan_err = 0u32;
    let mut tried_wlan = false;
    unsafe {
        let mut negotiated_ver = 0u32;
        let mut client_handle = HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated_ver, &mut client_handle) == 0 {
            let mut iface_list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            if WlanEnumInterfaces(client_handle, None, &mut iface_list_ptr) == 0
                && !iface_list_ptr.is_null()
            {
                let iface_list = &*iface_list_ptr;
                if iface_list.dwNumberOfItems > 0 {
                    let guid = iface_list.InterfaceInfo[0].InterfaceGuid;
                    let mut data_size = 0u32;
                    let mut data_ptr: *mut c_void = std::ptr::null_mut();
                    let phy_count = if WlanQueryInterface(
                        client_handle,
                        &guid,
                        wlan_intf_opcode_radio_state,
                        None,
                        &mut data_size,
                        &mut data_ptr,
                        None,
                    ) == 0
                        && !data_ptr.is_null()
                    {
                        let rs = &*(data_ptr as *const WLAN_RADIO_STATE);
                        let n = rs.dwNumberOfPhys.min(64);
                        WlanFreeMemory(data_ptr);
                        n.max(1)
                    } else {
                        1
                    };

                    let target_state = if enabled {
                        dot11_radio_state_on
                    } else {
                        dot11_radio_state_off
                    };
                    let mut any_ok = false;
                    for phy_idx in 0..phy_count {
                        tried_wlan = true;
                        let phy = WLAN_PHY_RADIO_STATE {
                            dwPhyIndex: phy_idx,
                            dot11SoftwareRadioState: target_state,
                            dot11HardwareRadioState: dot11_radio_state_on,
                        };
                        let rc = WlanSetInterface(
                            client_handle,
                            &guid,
                            wlan_intf_opcode_radio_state,
                            std::mem::size_of::<WLAN_PHY_RADIO_STATE>() as u32,
                            &phy as *const WLAN_PHY_RADIO_STATE as *const c_void,
                            None,
                        );
                        if rc == 0 {
                            any_ok = true;
                        } else {
                            wlan_err = rc;
                        }
                    }
                    if any_ok {
                        WlanFreeMemory(iface_list_ptr as *mut c_void);
                        let _ = WlanCloseHandle(client_handle, None);
                        if enabled {
                            std::thread::sleep(std::time::Duration::from_millis(300));
                            trigger_wifi_scan();
                        }
                        return Ok(());
                    }
                }
                WlanFreeMemory(iface_list_ptr as *mut c_void);
            }
            let _ = WlanCloseHandle(client_handle, None);
        }
    }

    // Fallback via Windows Runtime Radio API (works without elevation if WlanSetInterface is restricted)
    let state_arg = if enabled { "On" } else { "Off" };
    let script = format!(
        "Add-Type -AssemblyName System.Runtime.WindowsRuntime; \
         $null = [Windows.Devices.Radios.Radio,Windows.System.Runtime,ContentType=WindowsRuntime]; \
         $asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {{ $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -like 'IAsyncOperation*' }})[0]; \
         $radios = $asTask.MakeGenericMethod([System.Collections.Generic.IReadOnlyList[Windows.Devices.Radios.Radio]]).Invoke($null, @([Windows.Devices.Radios.Radio]::GetRadiosAsync())).Result; \
         $w = $radios | Where-Object {{ $_.Kind -eq 'WiFi' }} | Select-Object -First 1; \
         if ($w) {{ $null = $w.SetStateAsync([Windows.Devices.Radios.RadioState]::{}).GetResults(); exit 0 }} else {{ exit 1 }}",
        state_arg
    );
    if let Ok(status) = Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .status()
    {
        if status.success() {
            if enabled {
                std::thread::sleep(std::time::Duration::from_millis(350));
                trigger_wifi_scan();
            }
            return Ok(());
        }
    }

    if tried_wlan {
        Err(format!("Failed to toggle Wi-Fi (code {})", wlan_err))
    } else {
        Err("No Wi-Fi adapter available".to_string())
    }
}

pub fn read_wifi() -> WifiInfo {
    let mut info = WifiInfo::default();
    unsafe {
        let mut negotiated_ver = 0u32;
        let mut client_handle = HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated_ver, &mut client_handle) != 0 {
            return info;
        }

        let mut iface_list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(client_handle, None, &mut iface_list_ptr) == 0
            && !iface_list_ptr.is_null()
        {
            let iface_list = &*iface_list_ptr;
            if iface_list.dwNumberOfItems > 0 {
                let iface = &iface_list.InterfaceInfo[0];
                let mut radio_on = iface.isState != wlan_interface_state_not_ready;
                let mut r_size = 0u32;
                let mut r_ptr: *mut c_void = std::ptr::null_mut();
                if WlanQueryInterface(
                    client_handle,
                    &iface.InterfaceGuid,
                    wlan_intf_opcode_radio_state,
                    None,
                    &mut r_size,
                    &mut r_ptr,
                    None,
                ) == 0
                    && !r_ptr.is_null()
                {
                    let rs = &*(r_ptr as *const WLAN_RADIO_STATE);
                    let count = (rs.dwNumberOfPhys as usize).min(64);
                    if count > 0 {
                        radio_on = rs.PhyRadioState[..count].iter().any(|p| {
                            p.dot11SoftwareRadioState == dot11_radio_state_on
                                && p.dot11HardwareRadioState != dot11_radio_state_off
                        });
                    }
                    WlanFreeMemory(r_ptr);
                }

                info.enabled = radio_on;
                if !radio_on {
                    info.ssid = "Off".to_string();
                    WlanFreeMemory(iface_list_ptr as *mut c_void);
                    let _ = WlanCloseHandle(client_handle, None);
                    return info;
                }

                if iface.isState == wlan_interface_state_connected {
                    let mut data_size = 0u32;
                    let mut data_ptr: *mut c_void = std::ptr::null_mut();
                    if WlanQueryInterface(
                        client_handle,
                        &iface.InterfaceGuid,
                        wlan_intf_opcode_current_connection,
                        None,
                        &mut data_size,
                        &mut data_ptr,
                        None,
                    ) == 0
                        && !data_ptr.is_null()
                    {
                        let conn = &*(data_ptr as *const WLAN_CONNECTION_ATTRIBUTES);
                        let ssid_len = conn.wlanAssociationAttributes.dot11Ssid.uSSIDLength as usize;
                        let raw = &conn.wlanAssociationAttributes.dot11Ssid.ucSSID[..ssid_len.min(32)];
                        info.ssid = String::from_utf8_lossy(raw).to_string();
                        info.signal_pct = conn.wlanAssociationAttributes.wlanSignalQuality;
                        WlanFreeMemory(data_ptr);
                    }

                    let mut ch_size = 0u32;
                    let mut ch_ptr: *mut c_void = std::ptr::null_mut();
                    if WlanQueryInterface(
                        client_handle,
                        &iface.InterfaceGuid,
                        wlan_intf_opcode_channel_number,
                        None,
                        &mut ch_size,
                        &mut ch_ptr,
                        None,
                    ) == 0
                        && !ch_ptr.is_null()
                    {
                        let ch = *(ch_ptr as *const u32);
                        info.band_label = if (1..=14).contains(&ch) {
                            format!("2.4 GHz · Ch {}", ch)
                        } else if ch > 14 {
                            format!("5 GHz · Ch {}", ch)
                        } else {
                            String::new()
                        };
                        WlanFreeMemory(ch_ptr);
                    }
                    info.ip_addr = read_wifi_ipv4(&iface.InterfaceGuid);
                }

                let mut net_list_ptr: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
                if WlanGetAvailableNetworkList(
                    client_handle,
                    &iface.InterfaceGuid,
                    WLAN_AVAILABLE_NETWORK_INCLUDE_ALL_MANUAL_HIDDEN_PROFILES,
                    None,
                    &mut net_list_ptr,
                ) == 0
                    && !net_list_ptr.is_null()
                {
                    let net_list = &*net_list_ptr;
                    let slice = std::slice::from_raw_parts(
                        net_list.Network.as_ptr(),
                        net_list.dwNumberOfItems as usize,
                    );
                    for net in slice {
                        let len = net.dot11Ssid.uSSIDLength as usize;
                        let profile_name = wide_z_to_string(&net.strProfileName);
                        let ssid = if len > 0 {
                            String::from_utf8_lossy(&net.dot11Ssid.ucSSID[..len.min(32)])
                                .to_string()
                        } else if !profile_name.is_empty() {
                            profile_name.clone()
                        } else {
                            continue;
                        };
                        let is_conn = (net.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED) != 0
                            || (!info.ssid.is_empty()
                                && info.ssid != "Disconnected"
                                && ssid == info.ssid);
                        let has_profile = (net.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE) != 0
                            || !profile_name.is_empty();
                        let secured = net.bSecurityEnabled.as_bool();
                        let (security_label, auth_xml, cipher_xml) = if !secured
                            || net.dot11DefaultAuthAlgorithm == DOT11_AUTH_ALGO_80211_OPEN
                        {
                            ("Open".to_string(), "open".to_string(), "none".to_string())
                        } else if net.dot11DefaultAuthAlgorithm == DOT11_AUTH_ALGO_WPA3_SAE {
                            ("WPA3-SAE".to_string(), "WPA3SAE".to_string(), "AES".to_string())
                        } else if net.dot11DefaultAuthAlgorithm == DOT11_AUTH_ALGO_WPA3
                            || net.dot11DefaultAuthAlgorithm == DOT11_AUTH_ALGO_WPA3_ENT
                        {
                            ("WPA3-Ent".to_string(), "WPA3".to_string(), "AES".to_string())
                        } else if net.dot11DefaultAuthAlgorithm == DOT11_AUTH_ALGO_RSNA_PSK {
                            let cip = if net.dot11DefaultCipherAlgorithm == DOT11_CIPHER_ALGO_TKIP {
                                "TKIP"
                            } else {
                                "AES"
                            };
                            ("WPA2-PSK".to_string(), "WPA2PSK".to_string(), cip.to_string())
                        } else if net.dot11DefaultAuthAlgorithm == DOT11_AUTH_ALGO_RSNA {
                            ("WPA2-Ent".to_string(), "WPA2".to_string(), "AES".to_string())
                        } else if net.dot11DefaultAuthAlgorithm == DOT11_AUTH_ALGO_WPA_PSK
                            || net.dot11DefaultAuthAlgorithm == DOT11_AUTH_ALGO_WPA
                        {
                            let cip = if net.dot11DefaultCipherAlgorithm == DOT11_CIPHER_ALGO_CCMP {
                                "AES"
                            } else {
                                "TKIP"
                            };
                            ("WPA-PSK".to_string(), "WPAPSK".to_string(), cip.to_string())
                        } else {
                            ("Secured".to_string(), "WPA2PSK".to_string(), "AES".to_string())
                        };

                        if let Some(existing) = info.networks.iter_mut().find(|n| n.ssid == ssid) {
                            existing.signal_pct = existing.signal_pct.max(net.wlanSignalQuality);
                            existing.saved |= has_profile;
                            existing.connected |= is_conn;
                            if existing.profile_name.is_empty() && !profile_name.is_empty() {
                                existing.profile_name = profile_name;
                            }
                        } else {
                            info.networks.push(WifiNetwork {
                                ssid,
                                profile_name,
                                signal_pct: net.wlanSignalQuality,
                                secured,
                                security_label,
                                auth_xml,
                                cipher_xml,
                                saved: has_profile,
                                connected: is_conn,
                            });
                        }
                    }
                    WlanFreeMemory(net_list_ptr as *mut c_void);
                }
            }
            WlanFreeMemory(iface_list_ptr as *mut c_void);
        }
        let _ = WlanCloseHandle(client_handle, None);
    }

    info.networks.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| b.saved.cmp(&a.saved))
            .then_with(|| b.signal_pct.cmp(&a.signal_pct))
    });
    if info.networks.len() > 32 {
        info.networks.truncate(32);
    }
    info
}

fn build_wlan_profile_xml(
    ssid: &str,
    auth_xml: &str,
    cipher_xml: &str,
    password: Option<&str>,
    auto_connect: bool,
) -> String {
    let ssid_esc = xml_escape(ssid);
    let mode = if auto_connect { "auto" } else { "manual" };
    if let Some(pw) = password {
        let pw_esc = xml_escape(pw);
        format!(
            "<?xml version=\"1.0\"?>\
            <WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\">\
            <name>{ssid_esc}</name>\
            <SSIDConfig><SSID><name>{ssid_esc}</name></SSID></SSIDConfig>\
            <connectionType>ESS</connectionType>\
            <connectionMode>{mode}</connectionMode>\
            <MSM><security>\
            <authEncryption>\
            <authentication>{auth_xml}</authentication>\
            <encryption>{cipher_xml}</encryption>\
            <useOneX>false</useOneX>\
            </authEncryption>\
            <sharedKey>\
            <keyType>passPhrase</keyType>\
            <protected>false</protected>\
            <keyMaterial>{pw_esc}</keyMaterial>\
            </sharedKey>\
            </security></MSM>\
            </WLANProfile>"
        )
    } else {
        format!(
            "<?xml version=\"1.0\"?>\
            <WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\">\
            <name>{ssid_esc}</name>\
            <SSIDConfig><SSID><name>{ssid_esc}</name></SSID></SSIDConfig>\
            <connectionType>ESS</connectionType>\
            <connectionMode>{mode}</connectionMode>\
            <MSM><security>\
            <authEncryption>\
            <authentication>open</authentication>\
            <encryption>none</encryption>\
            <useOneX>false</useOneX>\
            </authEncryption>\
            </security></MSM>\
            </WLANProfile>"
        )
    }
}

pub fn connect_wifi_network(
    net: &WifiNetwork,
    password: Option<&str>,
    auto_connect: bool,
) -> Result<(), String> {
    let had_password = password.is_some();
    unsafe {
        let mut negotiated_ver = 0u32;
        let mut client_handle = HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated_ver, &mut client_handle) != 0 {
            return Err("Could not open Windows WLAN service".to_string());
        }
        let mut iface_list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(client_handle, None, &mut iface_list_ptr) != 0
            || iface_list_ptr.is_null()
        {
            let _ = WlanCloseHandle(client_handle, None);
            return Err("No Wi-Fi interface found".to_string());
        }
        let iface_list = &*iface_list_ptr;
        if iface_list.dwNumberOfItems == 0 {
            WlanFreeMemory(iface_list_ptr as *mut c_void);
            let _ = WlanCloseHandle(client_handle, None);
            return Err("No Wi-Fi interface found".to_string());
        }
        let guid = iface_list.InterfaceInfo[0].InterfaceGuid;
        WlanFreeMemory(iface_list_ptr as *mut c_void);

        let profile_target = if password.is_none() && !net.profile_name.is_empty() {
            net.profile_name.clone()
        } else {
            net.ssid.clone()
        };

        if password.is_some() || !net.saved {
            let mut auth_candidates = vec![(net.auth_xml.as_str(), net.cipher_xml.as_str())];
            if net.auth_xml == "WPA3SAE" {
                auth_candidates.push(("WPA2PSK", "AES"));
            }
            let mut set_ok = false;
            let mut last_rc = 0u32;
            for (auth, cip) in auth_candidates {
                let xml = build_wlan_profile_xml(&net.ssid, auth, cip, password, auto_connect);
                let xml_w: Vec<u16> = xml.encode_utf16().chain(Some(0)).collect();
                let mut reason = 0u32;
                let mut rc = WlanSetProfile(
                    client_handle,
                    &guid,
                    WLAN_PROFILE_USER,
                    PCWSTR(xml_w.as_ptr()),
                    PCWSTR::null(),
                    true,
                    None,
                    &mut reason,
                );
                if rc != 0 {
                    rc = WlanSetProfile(
                        client_handle,
                        &guid,
                        0,
                        PCWSTR(xml_w.as_ptr()),
                        PCWSTR::null(),
                        true,
                        None,
                        &mut reason,
                    );
                }
                if rc == 0 {
                    set_ok = true;
                    break;
                }
                last_rc = rc;
            }
            if !set_ok {
                let _ = WlanCloseHandle(client_handle, None);
                return Err(format!("Could not save Wi-Fi profile (code {})", last_rc));
            }
        }

        let prof_w: Vec<u16> = profile_target.encode_utf16().chain(Some(0)).collect();
        let params = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: PCWSTR(prof_w.as_ptr()),
            pDot11Ssid: std::ptr::null_mut(),
            pDesiredBssidList: std::ptr::null_mut(),
            dot11BssType: dot11_BSS_type_infrastructure,
            dwFlags: 0,
        };
        let conn_rc = WlanConnect(client_handle, &guid, &params, None);
        let _ = WlanCloseHandle(client_handle, None);
        if conn_rc != 0 {
            return Err(format!("Connection failed (code {})", conn_rc));
        }
    }

    for step in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(320));
        let cur = read_wifi();
        if cur.ssid == net.ssid && cur.signal_pct > 0 {
            return Ok(());
        }
        if had_password && step >= 6 && cur.ssid == "Disconnected" {
            break;
        }
    }

    let final_state = read_wifi();
    if final_state.ssid == net.ssid {
        Ok(())
    } else if had_password {
        if !net.saved {
            let _ = forget_wifi(&net.ssid, &net.ssid);
        }
        Err("Could not connect — check Wi-Fi password".to_string())
    } else {
        Err(format!("Could not connect to {}", net.ssid))
    }
}

pub fn disconnect_wifi() -> Result<(), String> {
    unsafe {
        let mut negotiated_ver = 0u32;
        let mut client_handle = HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated_ver, &mut client_handle) != 0 {
            return Err("Could not open Windows WLAN service".to_string());
        }
        let mut iface_list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(client_handle, None, &mut iface_list_ptr) == 0
            && !iface_list_ptr.is_null()
        {
            let iface_list = &*iface_list_ptr;
            if iface_list.dwNumberOfItems > 0 {
                let guid = iface_list.InterfaceInfo[0].InterfaceGuid;
                let _ = WlanDisconnect(client_handle, &guid, None);
            }
            WlanFreeMemory(iface_list_ptr as *mut c_void);
        }
        let _ = WlanCloseHandle(client_handle, None);
    }
    Ok(())
}

pub fn forget_wifi(profile_name: &str, ssid: &str) -> Result<(), String> {
    let target = if profile_name.is_empty() {
        ssid
    } else {
        profile_name
    };
    unsafe {
        let mut negotiated_ver = 0u32;
        let mut client_handle = HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated_ver, &mut client_handle) != 0 {
            return Err("Could not open Windows WLAN service".to_string());
        }
        let mut iface_list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(client_handle, None, &mut iface_list_ptr) == 0
            && !iface_list_ptr.is_null()
        {
            let iface_list = &*iface_list_ptr;
            if iface_list.dwNumberOfItems > 0 {
                let guid = iface_list.InterfaceInfo[0].InterfaceGuid;
                let name_w: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
                let rc = WlanDeleteProfile(client_handle, &guid, PCWSTR(name_w.as_ptr()), None);
                if rc != 0 && target != ssid {
                    let ssid_w: Vec<u16> = ssid.encode_utf16().chain(Some(0)).collect();
                    let _ = WlanDeleteProfile(client_handle, &guid, PCWSTR(ssid_w.as_ptr()), None);
                }
            }
            WlanFreeMemory(iface_list_ptr as *mut c_void);
        }
        let _ = WlanCloseHandle(client_handle, None);
    }
    Ok(())
}

struct ScanState {
    fg_hwnd: isize,
    items: Vec<OpenAppWindow>,
}

fn is_ignored_system_exe(exe_lower: &str) -> bool {
    matches!(
        exe_lower,
        "topdeck.exe"
            | "aurabar.exe"
            | "textinputhost.exe"
            | "searchhost.exe"
            | "shellexperiencehost.exe"
            | "startmenuexperiencehost.exe"
            | "lockapp.exe"
            | "applicationframehost.exe"
            | "systemsettings.exe"
            | "nvidia overlay.exe"
    )
}

unsafe fn query_exe_info(hwnd: HWND) -> Option<(String, String, String)> {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return None;
    }
    let proc_handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        proc_handle,
        PROCESS_NAME_WIN32,
        PWSTR(buf.as_mut_ptr()),
        &mut size,
    )
    .is_ok();
    let mut aumid = String::new();
    let mut aumid_buf = [0u16; 260];
    let mut aumid_len = aumid_buf.len() as u32;
    if GetApplicationUserModelId(proc_handle, &mut aumid_len, PWSTR(aumid_buf.as_mut_ptr())).0
        == 0
        && aumid_len > 1
    {
        let usable = (aumid_len as usize).saturating_sub(1).min(aumid_buf.len());
        aumid = String::from_utf16_lossy(&aumid_buf[..usable]);
    }
    let _ = CloseHandle(proc_handle);
    if !ok {
        return None;
    }
    let full = String::from_utf16_lossy(&buf[..size as usize]);
    let fname = full.rsplit('\\').next().unwrap_or(&full).to_string();
    Some((fname, full, aumid))
}

struct ChildExeTarget {
    host_pid: u32,
    found: Option<(String, String, String)>,
}

unsafe extern "system" fn find_uwp_child_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let target = &mut *(lparam.0 as *mut ChildExeTarget);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid != 0 && pid != target.host_pid {
        if let Some((fname, full, aumid)) = query_exe_info(hwnd) {
            if !fname.eq_ignore_ascii_case("applicationframehost.exe") {
                target.found = Some((fname, full, aumid));
                return BOOL(0);
            }
        }
    }
    BOOL(1)
}

unsafe fn resolve_window_exe(hwnd: HWND) -> Option<(String, String, String)> {
    let (fname, full, aumid) = query_exe_info(hwnd)?;
    if fname.eq_ignore_ascii_case("applicationframehost.exe") {
        let mut host_pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut host_pid));
        let mut child = ChildExeTarget {
            host_pid,
            found: None,
        };
        let _ = EnumChildWindows(
            hwnd,
            Some(find_uwp_child_proc),
            LPARAM(&mut child as *mut ChildExeTarget as isize),
        );
        if let Some(real) = child.found {
            return Some(real);
        }
    }
    Some((fname, full, aumid))
}

unsafe extern "system" fn scan_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let st = &mut *(lparam.0 as *mut ScanState);
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let title_len = GetWindowTextLengthW(hwnd);
    if title_len <= 0 {
        return BOOL(1);
    }

    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
        return BOOL(1);
    }
    if (ex_style & WS_EX_APPWINDOW.0) == 0 {
        if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
            if !owner.0.is_null() {
                return BOOL(1);
            }
        }
    }

    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut c_void,
        std::mem::size_of::<u32>() as u32,
    );
    // Keep shell-cloaked minimized UWP/Store apps (e.g. WhatsApp) so previews work from any app
    if cloaked != 0 && !(cloaked == 2 && IsIconic(hwnd).as_bool()) {
        return BOOL(1);
    }

    let mut title_buf = vec![0u16; (title_len as usize + 1).min(256)];
    let got = GetWindowTextW(hwnd, &mut title_buf);
    if got <= 0 {
        return BOOL(1);
    }
    let title = String::from_utf16_lossy(&title_buf[..got as usize]);
    if title == "Program Manager" || title == "Windows Input Experience" {
        return BOOL(1);
    }

    let Some((exe_name, exe_path, aumid)) = resolve_window_exe(hwnd) else {
        return BOOL(1);
    };
    let exe_lower = exe_name.to_ascii_lowercase();
    if is_ignored_system_exe(&exe_lower) {
        return BOOL(1);
    }

    let raw_hwnd = hwnd.0 as isize;
    let is_fg = raw_hwnd == st.fg_hwnd;
    let pwa = is_pwa_proxy(&exe_lower);
    if let Some(existing) = st.items.iter_mut().find(|it| {
        if pwa {
            it.hwnd == raw_hwnd
        } else {
            it.exe_name.eq_ignore_ascii_case(&exe_name)
        }
    }) {
        if is_fg {
            existing.hwnd = raw_hwnd;
            existing.is_foreground = true;
            existing.title = title;
        }
        return BOOL(1);
    }

    st.items.push(OpenAppWindow {
        exe_name,
        exe_path,
        aumid,
        title,
        hwnd: raw_hwnd,
        is_foreground: is_fg,
    });
    BOOL(1)
}

pub fn is_foreground_fullscreen(bar_hwnd: HWND, pop_hwnd: HWND, settings_hwnd: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == bar_hwnd || fg == pop_hwnd || fg == settings_hwnd {
            return false;
        }
        let mut cls = [0u16; 64];
        let clen = GetClassNameW(fg, &mut cls);
        if clen > 0 {
            let class_name = String::from_utf16_lossy(&cls[..clen as usize]);
            if class_name == "Progman"
                || class_name == "WorkerW"
                || class_name == "Shell_TrayWnd"
                || class_name == "Shell_SecondaryTrayWnd"
            {
                return false;
            }
        }
        let mut win_rc = RECT::default();
        if GetWindowRect(fg, &mut win_rc).is_err() {
            return false;
        }
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return false;
        }
        let m = mi.rcMonitor;
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        // Normal maximized windows (Chrome, VS Code, WhatsApp, Explorer) retain WS_CAPTION;
        // true fullscreen videos and games strip WS_CAPTION when covering the monitor.
        if (style & WS_CAPTION.0) == WS_CAPTION.0 {
            return false;
        }
        win_rc.left <= m.left
            && win_rc.top <= m.top
            && win_rc.right >= m.right
            && win_rc.bottom >= m.bottom
    }
}

pub fn scan_open_windows() -> Vec<OpenAppWindow> {
    unsafe {
        let fg = GetForegroundWindow();
        let mut st = ScanState {
            fg_hwnd: fg.0 as isize,
            items: Vec::new(),
        };
        let _ = EnumWindows(
            Some(scan_windows_proc),
            LPARAM(&mut st as *mut ScanState as isize),
        );
        st.items
    }
}

struct EnumTarget {
    exe_lower: String,
    pwa_name: Option<String>,
    found: Option<HWND>,
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let target = &mut *(lparam.0 as *mut EnumTarget);
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let title_len = GetWindowTextLengthW(hwnd);
    if title_len <= 0 {
        return BOOL(1);
    }
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut c_void,
        std::mem::size_of::<u32>() as u32,
    );
    // Keep shell-cloaked minimized UWP/Store apps (e.g. WhatsApp) so previews work from any app
    if cloaked != 0 && !(cloaked == 2 && IsIconic(hwnd).as_bool()) {
        return BOOL(1);
    }
    let mut title_buf = vec![0u16; (title_len as usize + 1).min(128)];
    let got = GetWindowTextW(hwnd, &mut title_buf);
    let title = if got > 0 {
        String::from_utf16_lossy(&title_buf[..got as usize])
    } else {
        String::new()
    };
    if title == "Program Manager" || title == "Windows Input Experience" {
        return BOOL(1);
    }
    if let Some((fname, _, _)) = resolve_window_exe(hwnd) {
        if exe_names_match(&target.exe_lower, &fname) {
            if let Some(ref want) = target.pwa_name {
                if !title.to_ascii_lowercase().contains(&want.to_ascii_lowercase()) {
                    return BOOL(1);
                }
            }
            target.found = Some(hwnd);
            return BOOL(0);
        }
    }
    BOOL(1)
}

pub fn focus_or_launch_app(tab: &AppTab) {
    unsafe {
        if let Some(raw) = tab.hwnd {
            let hwnd = HWND(raw as *mut c_void);
            if IsWindow(hwnd).as_bool() && IsWindowVisible(hwnd).as_bool() {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
                return;
            }
        }
    }
    let mut target = EnumTarget {
        exe_lower: tab.exe_name.to_ascii_lowercase(),
        pwa_name: if is_pwa_proxy(&tab.exe_name) {
            Some(tab.name.clone())
        } else {
            None
        },
        found: None,
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_windows_proc),
            LPARAM(&mut target as *mut EnumTarget as isize),
        );
        if let Some(hwnd) = target.found {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
            return;
        }
    }
    launch_shell(&tab.launch_cmd, &tab.launch_args);
}

pub fn close_app_window(tab: &AppTab) {
    unsafe {
        if let Some(raw) = tab.hwnd {
            let hwnd = HWND(raw as *mut c_void);
            if IsWindow(hwnd).as_bool() {
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

fn resolve_launch_target(cmd: &str) -> String {
    let low = cmd.to_ascii_lowercase();
    if low.contains("\\windowsapps\\") {
        let exe_guess = cmd.rsplit('\\').next().unwrap_or("");
        return safe_launch_cmd_for_window(exe_guess, cmd, "", "");
    }
    if std::path::Path::new(cmd).exists() || cmd.contains(':') {
        return cmd.to_string();
    }
    if low == "code.exe" || low == "code" {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let p = std::path::PathBuf::from(local).join(r"Programs\Microsoft VS Code\Code.exe");
            if p.exists() {
                return p.to_string_lossy().to_string();
            }
        }
        let sys = r"C:\Program Files\Microsoft VS Code\Code.exe";
        if std::path::Path::new(sys).exists() {
            return sys.to_string();
        }
    } else if low == "chrome.exe" {
        for p in [
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        ] {
            if std::path::Path::new(p).exists() {
                return p.to_string();
            }
        }
    } else if low == "brave.exe" {
        for p in [
            r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe",
            r"C:\Program Files (x86)\BraveSoftware\Brave-Browser\Application\brave.exe",
        ] {
            if std::path::Path::new(p).exists() {
                return p.to_string();
            }
        }
    } else if low == "discord.exe" {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let root = std::path::PathBuf::from(local).join("Discord");
            if let Ok(entries) = std::fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let candidate = entry.path().join("Discord.exe");
                    if candidate.exists() {
                        return candidate.to_string_lossy().to_string();
                    }
                }
            }
        }
    }
    cmd.to_string()
}

pub fn launch_shell(cmd: &str, args: &str) {
    let resolved = resolve_launch_target(cmd);
    let open_w: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
    if resolved.to_ascii_lowercase().starts_with("shell:") {
        let explorer_w: Vec<u16> = "explorer.exe".encode_utf16().chain(Some(0)).collect();
        let target_w: Vec<u16> = resolved.encode_utf16().chain(Some(0)).collect();
        unsafe {
            ShellExecuteW(
                HWND::default(),
                PCWSTR(open_w.as_ptr()),
                PCWSTR(explorer_w.as_ptr()),
                PCWSTR(target_w.as_ptr()),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
        return;
    }
    let cmd_w: Vec<u16> = resolved.encode_utf16().chain(Some(0)).collect();
    let args_w: Vec<u16> = args.encode_utf16().chain(Some(0)).collect();
    unsafe {
        ShellExecuteW(
            HWND::default(),
            PCWSTR(open_w.as_ptr()),
            PCWSTR(cmd_w.as_ptr()),
            if args.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(args_w.as_ptr())
            },
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn is_windows_startup_task_present() -> bool {
    Command::new("schtasks")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/Query", "/TN", "TopDeck"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn delete_run_startup_keys() {
    let subkey: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Run"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let value_name: Vec<u16> = "TopDeck".encode_utf16().chain(Some(0)).collect();
    let legacy_name: Vec<u16> = "AuraBar".encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .0 == 0
        {
            let _ = RegDeleteValueW(hkey, PCWSTR(legacy_name.as_ptr()));
            let _ = RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }
}

fn set_run_startup_key(exe_path: &std::path::Path) {
    let subkey: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Run"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let value_name: Vec<u16> = "TopDeck".encode_utf16().chain(Some(0)).collect();
    let legacy_name: Vec<u16> = "AuraBar".encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .0 != 0
        {
            return;
        }
        let _ = RegDeleteValueW(hkey, PCWSTR(legacy_name.as_ptr()));
        let quoted = format!("\"{}\"", exe_path.to_string_lossy());
        let wide: Vec<u16> = quoted.encode_utf16().chain(Some(0)).collect();
        let bytes = std::slice::from_raw_parts(
            wide.as_ptr() as *const u8,
            wide.len() * std::mem::size_of::<u16>(),
        );
        let _ = RegSetValueExW(hkey, PCWSTR(value_name.as_ptr()), 0, REG_SZ, Some(bytes));
        let _ = RegCloseKey(hkey);
    }
}

fn register_startup_task_xml(exe_path: &std::path::Path) -> bool {
    let exe_str = exe_path.to_string_lossy();
    let work_dir = exe_path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let user = std::env::var("USERNAME").unwrap_or_default();
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let user_id = if !domain.is_empty() && !user.is_empty() {
        format!("{domain}\\{user}")
    } else {
        user
    };

    let user_xml = if user_id.is_empty() {
        String::new()
    } else {
        format!("<UserId>{}</UserId>", xml_escape(&user_id))
    };
    let principal_xml = if user_id.is_empty() {
        String::new()
    } else {
        format!(
            "<Principals><Principal id=\"Author\">\
             <UserId>{}</UserId>\
             <LogonType>InteractiveToken</LogonType>\
             <RunLevel>LeastPrivilege</RunLevel>\
             </Principal></Principals>",
            xml_escape(&user_id)
        )
    };
    let workdir_xml = if work_dir.is_empty() {
        String::new()
    } else {
        format!("<WorkingDirectory>{}</WorkingDirectory>", xml_escape(&work_dir))
    };

    // Priority 4 = Above Normal (Task Scheduler defaults to 7 = Below Normal).
    // ExecutionTimeLimit PT0S prevents Task Scheduler from terminating TopDeck after 72 hours.
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n\
         <Task version=\"1.3\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n\
           <Triggers>\r\n\
             <LogonTrigger>\r\n\
               <Enabled>true</Enabled>\r\n\
               {user_xml}\r\n\
             </LogonTrigger>\r\n\
           </Triggers>\r\n\
           {principal_xml}\r\n\
           <Settings>\r\n\
             <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\r\n\
             <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\r\n\
             <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\r\n\
             <AllowHardTerminate>false</AllowHardTerminate>\r\n\
             <StartWhenAvailable>true</StartWhenAvailable>\r\n\
             <AllowStartOnDemand>true</AllowStartOnDemand>\r\n\
             <Enabled>true</Enabled>\r\n\
             <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>\r\n\
             <Priority>4</Priority>\r\n\
           </Settings>\r\n\
           <Actions Context=\"Author\">\r\n\
             <Exec>\r\n\
               <Command>{}</Command>\r\n\
               {workdir_xml}\r\n\
             </Exec>\r\n\
           </Actions>\r\n\
         </Task>\r\n",
        xml_escape(&format!("\"{exe_str}\""))
    );

    let tmp_path = std::env::temp_dir().join(format!("topdeck_startup_task_{}.xml", std::process::id()));
    let utf16: Vec<u16> = std::iter::once(0xFEFF)
        .chain(xml.encode_utf16())
        .collect();
    let bytes: Vec<u8> = utf16.iter().flat_map(|u| u.to_le_bytes()).collect();
    if std::fs::write(&tmp_path, &bytes).is_err() {
        return false;
    }

    let ok = Command::new("schtasks")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/Create", "/TN", "TopDeck", "/XML"])
        .arg(&tmp_path)
        .arg("/F")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let _ = std::fs::remove_file(&tmp_path);
    if ok {
        return true;
    }

    // Fallback to simple schtasks ONLOGON creation if XML import fails
    let quoted = format!("\"{exe_str}\"");
    Command::new("schtasks")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/Create", "/TN", "TopDeck", "/TR", &quoted, "/SC", "ONLOGON", "/RL", "LIMITED", "/F"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn set_windows_startup(enabled: bool) {
    // Always clear legacy HKCU\...\Run entries so Windows doesn't apply the ~10s Run delay or launch twice
    delete_run_startup_keys();
    if enabled {
        if let Ok(exe) = std::env::current_exe() {
            if !register_startup_task_xml(&exe) {
                set_run_startup_key(&exe);
            }
        }
    } else {
        let _ = Command::new("schtasks")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/Delete", "/TN", "TopDeck", "/F"])
            .output();
    }
}

fn collect_lnk_shortcuts(
    dir: &std::path::Path,
    depth: usize,
    out: &mut Vec<(String, String, String)>,
    seen: &mut std::collections::HashSet<String>,
) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_lnk_shortcuts(&path, depth - 1, out, seen);
            continue;
        }
        let is_lnk = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("lnk"))
            .unwrap_or(false);
        if !is_lnk {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let name = stem.trim();
        let low = name.to_ascii_lowercase();
        if name.is_empty()
            || low.contains("uninstall")
            || low.contains("readme")
            || low.contains("license")
            || low.contains("website")
            || low.contains("documentation")
            || low.contains("manual")
            || low.contains("release notes")
            || low == "topdeck"
            || low == "aurabar"
        {
            continue;
        }
        if !seen.insert(low) {
            continue;
        }
        let full = path.to_string_lossy().to_string();
        let exe_hint = format!("{name}.exe");
        out.push((name.to_string(), exe_hint, full));
    }
}

pub fn scan_installed_apps() -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for env_key in ["APPDATA", "PROGRAMDATA"] {
        if let Some(root) = std::env::var_os(env_key) {
            let programs = std::path::PathBuf::from(root)
                .join(r"Microsoft\Windows\Start Menu\Programs");
            collect_lnk_shortcuts(&programs, 3, &mut out, &mut seen);
        }
    }
    out.sort_by(|a, b| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()));
    out
}

#[repr(C)]
struct RawOpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: HWND,
    h_instance: isize,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: isize,
    lp_template_name: *const u16,
    pv_reserved: *mut c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(lpofn: *mut RawOpenFileNameW) -> BOOL;
}

pub fn pick_custom_app_file() -> Option<String> {
    let filter: Vec<u16> = "Applications (*.exe;*.lnk)\0*.exe;*.lnk\0All Files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = "Select an App to Pin to TopDeck\0".encode_utf16().collect();
    let mut file_buf = vec![0u16; 1024];
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    let mut ofn = RawOpenFileNameW {
        l_struct_size: std::mem::size_of::<RawOpenFileNameW>() as u32,
        hwnd_owner: HWND::default(),
        h_instance: 0,
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title.as_ptr(),
        flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: std::ptr::null(),
        l_cust_data: 0,
        lpfn_hook: 0,
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };
    let ok = unsafe { GetOpenFileNameW(&mut ofn).as_bool() };
    if !ok {
        return None;
    }
    let path = wide_z_to_string(&file_buf);
    if path.is_empty() {
        None
    } else {
        Some(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escape_escapes_all_entities() {
        assert_eq!(
            xml_escape(r#"A&B <"tag"> 'val'"#),
            "A&amp;B &lt;&quot;tag&quot;&gt; &apos;val&apos;"
        );
        assert_eq!(xml_escape("MyHomeWiFi-5G"), "MyHomeWiFi-5G");
    }

    #[test]
    fn wide_z_to_string_stops_at_nul() {
        let buf: Vec<u16> = "TopDeck\0Ignored".encode_utf16().collect();
        assert_eq!(wide_z_to_string(&buf), "TopDeck");
        let full: Vec<u16> = "Hi".encode_utf16().collect();
        assert_eq!(wide_z_to_string(&full), "Hi");
    }

    #[test]
    fn filetime_to_u64_combines_halves() {
        let ft = FILETIME {
            dwLowDateTime: 0x1234_5678,
            dwHighDateTime: 0x9ABC_DEF0,
        };
        assert_eq!(filetime_to_u64(ft), 0x9ABC_DEF0_1234_5678);
    }

    #[test]
    fn format_clock_time_supports_12h_and_24h() {
        assert_eq!(format_clock_time(0, 5, true), "00:05");
        assert_eq!(format_clock_time(9, 30, true), "09:30");
        assert_eq!(format_clock_time(12, 0, true), "12:00");
        assert_eq!(format_clock_time(15, 56, true), "15:56");
        assert_eq!(format_clock_time(23, 59, true), "23:59");

        assert_eq!(format_clock_time(0, 5, false), "12:05 AM");
        assert_eq!(format_clock_time(9, 30, false), "9:30 AM");
        assert_eq!(format_clock_time(12, 0, false), "12:00 PM");
        assert_eq!(format_clock_time(15, 56, false), "3:56 PM");
        assert_eq!(format_clock_time(23, 59, false), "11:59 PM");
    }
}
