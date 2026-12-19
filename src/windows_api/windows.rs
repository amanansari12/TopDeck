use std::ffi::c_void;
use std::path::{Path, PathBuf};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, MAX_PATH, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::Storage::FileSystem::SearchPathW;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongW,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindow, IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindow, GWL_EXSTYLE,
    GWL_STYLE, GW_OWNER, SW_RESTORE, SW_SHOWNORMAL, WM_CLOSE, WS_CAPTION, WS_EX_APPWINDOW,
    WS_EX_TOOLWINDOW,
};

use crate::state::{
    exe_names_match, is_pwa_proxy, safe_launch_cmd_for_window, AppTab, OpenAppWindow,
};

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
    if GetApplicationUserModelId(proc_handle, &mut aumid_len, PWSTR(aumid_buf.as_mut_ptr())).0 == 0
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

/// Shared lookup for well-known desktop applications (Chrome, VS Code, Edge, Brave, Firefox, Discord).
pub fn find_known_app_exe(exe_name: &str) -> Option<String> {
    let low = exe_name.to_ascii_lowercase();
    if low == "code.exe" || low == "code" {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let p = PathBuf::from(local).join(r"Programs\Microsoft VS Code\Code.exe");
            if p.exists() {
                return Some(p.to_string_lossy().to_string());
            }
        }
        let sys = r"C:\Program Files\Microsoft VS Code\Code.exe";
        if Path::new(sys).exists() {
            return Some(sys.to_string());
        }
    } else if low == "chrome.exe" {
        for p in [
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        ] {
            if Path::new(p).exists() {
                return Some(p.to_string());
            }
        }
    } else if low == "msedge.exe" {
        for p in [
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        ] {
            if Path::new(p).exists() {
                return Some(p.to_string());
            }
        }
    } else if low == "brave.exe" {
        for p in [
            r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe",
            r"C:\Program Files (x86)\BraveSoftware\Brave-Browser\Application\brave.exe",
        ] {
            if Path::new(p).exists() {
                return Some(p.to_string());
            }
        }
    } else if low == "firefox.exe" {
        for p in [
            r"C:\Program Files\Mozilla Firefox\firefox.exe",
            r"C:\Program Files (x86)\Mozilla Firefox\firefox.exe",
        ] {
            if Path::new(p).exists() {
                return Some(p.to_string());
            }
        }
    } else if low == "discord.exe" {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let root = PathBuf::from(local).join("Discord");
            if let Ok(entries) = std::fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let candidate = entry.path().join("Discord.exe");
                    if candidate.exists() {
                        return Some(candidate.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    None
}

/// Resolves an app executable path for icon extraction (checks explicit path, known locations, then `PATH`).
pub fn resolve_exe_path(launch_cmd: &str, exe_name: &str) -> Option<String> {
    if Path::new(launch_cmd).exists() {
        return Some(launch_cmd.to_string());
    }
    if let Some(known) = find_known_app_exe(exe_name) {
        return Some(known);
    }
    // Try PATH lookup (handles explorer.exe, notepad.exe, wt.exe, etc.)
    let exe_w: Vec<u16> = exe_name.encode_utf16().chain(Some(0)).collect();
    let mut buf = [0u16; MAX_PATH as usize];
    unsafe {
        let len = SearchPathW(
            PCWSTR::null(),
            PCWSTR(exe_w.as_ptr()),
            PCWSTR::null(),
            Some(&mut buf),
            None,
        );
        if len > 0 && (len as usize) < buf.len() {
            return Some(String::from_utf16_lossy(&buf[..len as usize]));
        }
    }
    None
}

fn resolve_launch_target(cmd: &str) -> String {
    let low = cmd.to_ascii_lowercase();
    if low.contains("\\windowsapps\\") {
        let exe_guess = cmd.rsplit('\\').next().unwrap_or("");
        return safe_launch_cmd_for_window(exe_guess, cmd, "", "");
    }
    if Path::new(cmd).exists() || cmd.contains(':') {
        return cmd.to_string();
    }
    find_known_app_exe(cmd).unwrap_or_else(|| cmd.to_string())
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
