use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};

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
