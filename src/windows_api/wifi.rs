use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::core::PCWSTR;
use windows::Win32::Foundation::HANDLE;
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

use super::common::{wide_z_to_string, xml_escape, CREATE_NO_WINDOW};
use crate::state::{WifiInfo, WifiNetwork};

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
