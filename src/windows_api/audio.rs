use std::collections::HashMap;

use windows::core::{Interface, PWSTR};
use windows::Win32::Foundation::{CloseHandle, MAX_PATH};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDevice,
    IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

use crate::state::{friendly_app_name, AppAudioSession, AudioInfo};

fn get_default_render_device() -> windows::core::Result<IMMDevice> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        enumerator.GetDefaultAudioEndpoint(eRender, eConsole)
    }
}

fn get_endpoint_volume() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        let device = get_default_render_device()?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
    }
}

fn exe_name_for_pid(pid: u32) -> Option<String> {
    if pid == 0 || pid == std::process::id() {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; MAX_PATH as usize];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size)
            .is_ok();
        let _ = CloseHandle(h);
        if !ok || size == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        let fname = full.rsplit('\\').next().unwrap_or(&full).to_string();
        if fname.is_empty() {
            None
        } else {
            Some(fname)
        }
    }
}

fn enum_audio_sessions() -> Vec<(String, IAudioSessionControl2, ISimpleAudioVolume, bool)> {
    let mut out = Vec::new();
    let Ok(device) = get_default_render_device() else {
        return out;
    };
    unsafe {
        let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return out;
        };
        let Ok(enumerator) = mgr.GetSessionEnumerator() else {
            return out;
        };
        let count = enumerator.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(ctrl) = enumerator.GetSession(i) else {
                continue;
            };
            let state = ctrl.GetState().map(|s| s.0).unwrap_or(0);
            // AudioSessionStateExpired = 2
            if state == 2 {
                continue;
            }
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            // S_OK (0) means System Sounds session
            if ctrl2.IsSystemSoundsSession().0 == 0 {
                continue;
            }
            let Ok(pid) = ctrl2.GetProcessId() else {
                continue;
            };
            let Some(exe_name) = exe_name_for_pid(pid) else {
                continue;
            };
            let Ok(simple_vol) = ctrl.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            out.push((exe_name, ctrl2, simple_vol, state == 1));
        }
    }
    out
}

pub fn read_audio() -> AudioInfo {
    let mut info = AudioInfo::default();
    if let Ok(vol) = get_endpoint_volume() {
        unsafe {
            if let Ok(scalar) = vol.GetMasterVolumeLevelScalar() {
                info.volume_pct = (scalar * 100.0).round().clamp(0.0, 100.0) as u32;
            }
            if let Ok(muted) = vol.GetMute() {
                info.muted = muted.as_bool();
            }
        }
    }

    let mut grouped: HashMap<String, AppAudioSession> = HashMap::new();
    for (exe_name, _ctrl2, simple_vol, active) in enum_audio_sessions() {
        unsafe {
            let vol_pct = simple_vol
                .GetMasterVolume()
                .map(|v| (v * 100.0).round().clamp(0.0, 100.0) as u32)
                .unwrap_or(100);
            let muted = simple_vol.GetMute().map(|m| m.as_bool()).unwrap_or(false);
            let key = exe_name.to_ascii_lowercase();
            grouped
                .entry(key)
                .and_modify(|e| {
                    if active && !e.active {
                        e.active = true;
                        e.volume_pct = vol_pct;
                        e.muted = muted;
                    }
                })
                .or_insert_with(|| AppAudioSession {
                    label: friendly_app_name(&exe_name),
                    exe_name,
                    volume_pct: vol_pct,
                    muted,
                    active,
                });
        }
    }

    let mut sessions: Vec<AppAudioSession> = grouped.into_values().collect();
    sessions.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| a.label.to_ascii_lowercase().cmp(&b.label.to_ascii_lowercase()))
    });
    info.sessions = sessions;
    info
}

pub fn set_volume_pct(pct: u32) {
    let clamped = pct.min(100) as f32 / 100.0;
    if let Ok(vol) = get_endpoint_volume() {
        unsafe {
            let _ = vol.SetMasterVolumeLevelScalar(clamped, std::ptr::null());
            if pct > 0 {
                let _ = vol.SetMute(false, std::ptr::null());
            }
        }
    }
}

pub fn set_mute(muted: bool) {
    if let Ok(vol) = get_endpoint_volume() {
        unsafe {
            let _ = vol.SetMute(muted, std::ptr::null());
        }
    }
}

pub fn set_app_volume_pct(exe_name: &str, pct: u32) {
    let clamped = pct.min(100) as f32 / 100.0;
    let target_label = friendly_app_name(exe_name);
    for (sess_exe, _ctrl2, simple_vol, _active) in enum_audio_sessions() {
        if sess_exe.eq_ignore_ascii_case(exe_name)
            || friendly_app_name(&sess_exe).eq_ignore_ascii_case(&target_label)
        {
            unsafe {
                let _ = simple_vol.SetMasterVolume(clamped, std::ptr::null());
                if pct > 0 {
                    let _ = simple_vol.SetMute(false, std::ptr::null());
                }
            }
        }
    }
}

pub fn set_app_mute(exe_name: &str, muted: bool) {
    let target_label = friendly_app_name(exe_name);
    for (sess_exe, _ctrl2, simple_vol, _active) in enum_audio_sessions() {
        if sess_exe.eq_ignore_ascii_case(exe_name)
            || friendly_app_name(&sess_exe).eq_ignore_ascii_case(&target_label)
        {
            unsafe {
                let _ = simple_vol.SetMute(muted, std::ptr::null());
            }
        }
    }
}
