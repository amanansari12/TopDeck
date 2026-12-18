use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use windows::core::{w, PCWSTR};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_QUERY_VALUE, KEY_SET_VALUE, REG_BINARY, REG_VALUE_TYPE,
};

const NIGHT_LIGHT_STATE_KEY: PCWSTR = w!(
    r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate"
);

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static BRIGHTNESS_TX: OnceLock<Arc<(Mutex<Option<u32>>, Condvar)>> = OnceLock::new();

fn spawn_wmi_shell() -> Option<Child> {
    Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-NoLogo", "-NonInteractive", "-Command", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

fn ensure_brightness_worker() -> &'static Arc<(Mutex<Option<u32>>, Condvar)> {
    BRIGHTNESS_TX.get_or_init(|| {
        let shared = Arc::new((Mutex::new(None::<u32>), Condvar::new()));
        let worker_shared = Arc::clone(&shared);
        std::thread::spawn(move || {
            let mut ps_child: Option<Child> = None;
            loop {
                let target = {
                    let (lock, cvar) = &*worker_shared;
                    let mut guard = lock.lock().unwrap();
                    while guard.is_none() {
                        guard = cvar.wait(guard).unwrap();
                    }
                    guard.take().unwrap()
                };

                // Keep only the latest drag target: try DDC/CI first, else one persistent PowerShell CIM pipe.
                if try_set_ddc_brightness(target) {
                    continue;
                }

                let mut sent = false;
                for _ in 0..2 {
                    if ps_child.is_none() {
                        ps_child = spawn_wmi_shell();
                    }
                    if let Some(ref mut child) = ps_child {
                        if let Some(ref mut stdin) = child.stdin {
                            let cmd = format!(
                                "if (-not $__bm) {{ $__bm = Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods | Select-Object -First 1 }}; if ($__bm) {{ try {{ Invoke-CimMethod -InputObject $__bm -MethodName WmiSetBrightness -Arguments @{{Timeout=0; Brightness={}}} | Out-Null }} catch {{ $__bm = $null }} }}\n",
                                target
                            );
                            if stdin.write_all(cmd.as_bytes()).is_ok() && stdin.flush().is_ok() {
                                sent = true;
                                break;
                            }
                        }
                    }
                    if let Some(mut old) = ps_child.take() {
                        let _ = old.kill();
                        let _ = old.wait();
                    }
                }
                if !sent {
                    ps_child = None;
                }
            }
        });
        shared
    })
}

fn try_get_ddc_brightness() -> Option<u32> {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut count = 0u32;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count).is_err() || count == 0 {
            return None;
        }
        let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
        if GetPhysicalMonitorsFromHMONITOR(hmon, &mut monitors).is_err() {
            return None;
        }
        let mut min_b = 0u32;
        let mut cur_b = 0u32;
        let mut max_b = 0u32;
        let ok = GetMonitorBrightness(monitors[0].hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b) != 0;
        let _ = DestroyPhysicalMonitors(&monitors);
        if ok && max_b > min_b {
            let pct = ((cur_b.saturating_sub(min_b)) * 100) / (max_b - min_b);
            Some(pct.clamp(10, 100))
        } else {
            None
        }
    }
}

fn try_set_ddc_brightness(pct: u32) -> bool {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut count = 0u32;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count).is_err() || count == 0 {
            return false;
        }
        let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
        if GetPhysicalMonitorsFromHMONITOR(hmon, &mut monitors).is_err() {
            return false;
        }
        let mut min_b = 0u32;
        let mut cur_b = 0u32;
        let mut max_b = 0u32;
        let mut applied = false;
        if GetMonitorBrightness(monitors[0].hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b) != 0
            && max_b > min_b
        {
            let target = min_b + ((pct.clamp(10, 100) * (max_b - min_b)) / 100);
            applied = SetMonitorBrightness(monitors[0].hPhysicalMonitor, target) != 0;
        }
        let _ = DestroyPhysicalMonitors(&monitors);
        applied
    }
}

pub fn read_brightness() -> u32 {
    if let Some(ddc) = try_get_ddc_brightness() {
        return ddc;
    }
    // Fallback to WMI for internal laptop displays
    let out = Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-Command",
            "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness | Select-Object -First 1).CurrentBrightness",
        ])
        .output();
    if let Ok(o) = out {
        if let Ok(s) = String::from_utf8(o.stdout) {
            if let Ok(val) = s.trim().parse::<u32>() {
                return val.clamp(10, 100);
            }
        }
    }
    80
}

pub fn set_brightness(pct: u32) {
    let clamped = pct.clamp(10, 100);
    let shared = ensure_brightness_worker();
    let (lock, cvar) = &**shared;
    if let Ok(mut guard) = lock.lock() {
        *guard = Some(clamped);
        cvar.notify_one();
    }
}

fn is_night_light_on_blob(bytes: &[u8]) -> bool {
    bytes.len() > 24 && bytes[18] == 0x15 && bytes[23] == 0x10 && bytes[24] == 0x00
}

fn toggle_night_light_blob(bytes: &[u8], enable: bool) -> Option<Vec<u8>> {
    if bytes.len() <= 22 {
        return None;
    }
    let currently_on = is_night_light_on_blob(bytes);
    if currently_on == enable {
        return None;
    }
    let marker = bytes[18];
    if marker != 0x13 && marker != 0x15 {
        return None;
    }
    let mut out = bytes.to_vec();
    if enable {
        out[18] = 0x15;
        if out.len() >= 23 {
            out.insert(23, 0x10);
            out.insert(24, 0x00);
        }
    } else {
        out[18] = 0x13;
        if out.len() > 24 && out[23] == 0x10 && out[24] == 0x00 {
            out.drain(23..25);
        }
    }
    // Bump CloudStore sequence counter so Windows applies the update immediately
    for b in &mut out[10..15] {
        if *b != 0xFF {
            *b = b.wrapping_add(1);
            break;
        }
    }
    Some(out)
}

fn read_night_light_blob(hkey: HKEY) -> Option<Vec<u8>> {
    unsafe {
        let mut reg_type = REG_VALUE_TYPE(0);
        let mut size = 0u32;
        if RegQueryValueExW(
            hkey,
            w!("Data"),
            None,
            Some(&mut reg_type),
            None,
            Some(&mut size),
        )
        .0 != 0
            || reg_type != REG_BINARY
            || size == 0
        {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        if RegQueryValueExW(
            hkey,
            w!("Data"),
            None,
            Some(&mut reg_type),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
        .0 != 0
        {
            return None;
        }
        buf.truncate(size as usize);
        Some(buf)
    }
}

pub fn read_night_light() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            NIGHT_LIGHT_STATE_KEY,
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        )
        .0 != 0
        {
            return false;
        }
        let on = read_night_light_blob(hkey)
            .map(|b| is_night_light_on_blob(&b))
            .unwrap_or(false);
        let _ = RegCloseKey(hkey);
        on
    }
}

pub fn set_night_light(enabled: bool) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            NIGHT_LIGHT_STATE_KEY,
            0,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            &mut hkey,
        )
        .0 != 0
        {
            return false;
        }
        let ok = if let Some(cur) = read_night_light_blob(hkey) {
            if let Some(updated) = toggle_night_light_blob(&cur, enabled) {
                RegSetValueExW(hkey, w!("Data"), 0, REG_BINARY, Some(&updated)).0 == 0
            } else {
                is_night_light_on_blob(&cur) == enabled
            }
        } else {
            false
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_light_blob_toggle_roundtrip() {
        let mut off = vec![0u8; 41];
        off[10] = 0x05;
        off[18] = 0x13;

        assert!(!is_night_light_on_blob(&off));
        assert!(toggle_night_light_blob(&off, false).is_none());

        let on = toggle_night_light_blob(&off, true).expect("should turn on");
        assert_eq!(on.len(), 43);
        assert_eq!(on[10], 0x06);
        assert_eq!(on[18], 0x15);
        assert_eq!(&on[23..25], &[0x10, 0x00]);
        assert!(is_night_light_on_blob(&on));

        let off_again = toggle_night_light_blob(&on, false).expect("should turn off");
        assert_eq!(off_again.len(), 41);
        assert_eq!(off_again[10], 0x07);
        assert_eq!(off_again[18], 0x13);
        assert!(!is_night_light_on_blob(&off_again));
    }
}
