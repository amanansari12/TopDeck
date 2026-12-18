#![windows_subsystem = "windows"]

use std::env;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows::core::{w, Interface, GUID, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, REG_SZ,
};
use windows::Win32::System::Threading::{
    OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW, KNOWN_FOLDER_FLAG,
    SHGetKnownFolderPath, ShellExecuteW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowThreadProcessId, MessageBoxW, PostMessageW, IDYES, MB_ICONERROR,
    MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, SW_SHOWNORMAL, WM_CLOSE,
};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const APP_BYTES: &[u8] = include_bytes!("../../target/release/topdeck.exe");
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn msg_box(text: &str, title: &str, flags: u32) -> i32 {
    let wtext = to_wide(text);
    let wtitle = to_wide(title);
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(wtext.as_ptr()),
            PCWSTR(wtitle.as_ptr()),
            windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE(flags),
        )
        .0
    }
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let pwstr = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), HANDLE::default()).ok()?;
        let mut len = 0usize;
        while *pwstr.0.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(pwstr.0, len);
        let path = PathBuf::from(String::from_utf16_lossy(slice));
        CoTaskMemFree(Some(pwstr.0 as *const _));
        Some(path)
    }
}

fn install_dir() -> Result<PathBuf, String> {
    let local = known_folder(&FOLDERID_LocalAppData)
        .or_else(|| env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .ok_or_else(|| "Could not locate %LOCALAPPDATA% folder.".to_string())?;
    Ok(local.join("Programs").join("TopDeck"))
}

fn shortcut_paths() -> (Option<PathBuf>, Option<PathBuf>) {
    let start_menu = known_folder(&FOLDERID_Programs)
        .or_else(|| env::var_os("APPDATA").map(|p| PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs")))
        .map(|p| p.join("TopDeck.lnk"));
    let desktop = known_folder(&FOLDERID_Desktop)
        .or_else(|| env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Desktop")))
        .map(|p| p.join("TopDeck.lnk"));
    (start_menu, desktop)
}

fn create_shortcut(lnk_path: &Path, target_exe: &Path, work_dir: &Path, desc: &str) -> Result<(), String> {
    if let Some(parent) = lnk_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("Failed to create IShellLinkW: {e}"))?;
        let target_w = to_wide(&target_exe.to_string_lossy());
        let dir_w = to_wide(&work_dir.to_string_lossy());
        let desc_w = to_wide(desc);
        link.SetPath(PCWSTR(target_w.as_ptr()))
            .map_err(|e| format!("SetPath failed: {e}"))?;
        link.SetWorkingDirectory(PCWSTR(dir_w.as_ptr()))
            .map_err(|e| format!("SetWorkingDirectory failed: {e}"))?;
        link.SetDescription(PCWSTR(desc_w.as_ptr()))
            .map_err(|e| format!("SetDescription failed: {e}"))?;
        link.SetIconLocation(PCWSTR(target_w.as_ptr()), 0)
            .map_err(|e| format!("SetIconLocation failed: {e}"))?;
        let pf: IPersistFile = link
            .cast()
            .map_err(|e| format!("IPersistFile cast failed: {e}"))?;
        let lnk_w = to_wide(&lnk_path.to_string_lossy());
        pf.Save(PCWSTR(lnk_w.as_ptr()), true)
            .map_err(|e| format!("Shortcut save failed: {e}"))?;
    }
    Ok(())
}

fn set_reg_sz(hkey: HKEY, name: PCWSTR, value: &str) {
    let wide = to_wide(value);
    let bytes = unsafe {
        std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * std::mem::size_of::<u16>())
    };
    unsafe {
        let _ = RegSetValueExW(hkey, name, 0, REG_SZ, Some(bytes));
    }
}

fn set_reg_dword(hkey: HKEY, name: PCWSTR, value: u32) {
    unsafe {
        let _ = RegSetValueExW(hkey, name, 0, REG_DWORD, Some(&value.to_le_bytes()));
    }
}

fn stop_running_topdeck() {
    let mut exited_gracefully = false;
    unsafe {
        if let Ok(hwnd) = FindWindowW(w!("TopDeckMainWindow"), None) {
            if !hwnd.0.is_null() {
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                let proc_h = if pid != 0 {
                    OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid).ok()
                } else {
                    None
                };
                // Close gracefully first so TopDeck unregisters its AppBar and restores work area
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                if let Some(h) = proc_h {
                    if WaitForSingleObject(h, 1500).0 == 0 {
                        exited_gracefully = true;
                    } else {
                        let _ = TerminateProcess(h, 0);
                        let _ = WaitForSingleObject(h, 2000);
                    }
                    let _ = CloseHandle(h);
                }
            }
        }
    }
    if !exited_gracefully {
        let _ = Command::new("taskkill")
            .args(["/IM", "topdeck.exe", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
}

fn register_uninstall_entry(dir: &Path, app_exe: &Path, uninstall_exe: &Path) {
    let mut hkey = HKEY::default();
    let res = unsafe {
        RegCreateKeyW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\TopDeck"),
            &mut hkey,
        )
    };
    if res.is_err() {
        return;
    }
    let app_str = app_exe.to_string_lossy().to_string();
    let uninstall_cmd = format!("\"{}\" --uninstall", uninstall_exe.display());
    let size_kb = (APP_BYTES.len() / 1024).max(1) as u32;

    set_reg_sz(hkey, w!("DisplayName"), "TopDeck");
    set_reg_sz(hkey, w!("DisplayVersion"), APP_VERSION);
    set_reg_sz(hkey, w!("Publisher"), "TopDeck");
    set_reg_sz(hkey, w!("InstallLocation"), &dir.to_string_lossy());
    set_reg_sz(hkey, w!("DisplayIcon"), &format!("{app_str},0"));
    set_reg_sz(hkey, w!("UninstallString"), &uninstall_cmd);
    set_reg_dword(hkey, w!("NoModify"), 1);
    set_reg_dword(hkey, w!("NoRepair"), 1);
    set_reg_dword(hkey, w!("EstimatedSize"), size_kb);

    unsafe {
        let _ = RegCloseKey(hkey);
    }
}

fn run_install() {
    let dir = match install_dir() {
        Ok(d) => d,
        Err(e) => {
            msg_box(&e, "TopDeck Setup", MB_OK.0 | MB_ICONERROR.0);
            return;
        }
    };

    let prompt = format!(
        "Install TopDeck v{APP_VERSION}?\n\n\
         Install folder:\n{}\n\n\
         This setup will:\n\
         • Install TopDeck.exe\n\
         • Create Start Menu & Desktop shortcuts\n\
         • Register TopDeck in Windows Installed Apps",
        dir.display()
    );
    if msg_box(&prompt, "TopDeck Setup", MB_YESNO.0 | MB_ICONINFORMATION.0) != IDYES.0 {
        return;
    }

    stop_running_topdeck();

    if let Err(e) = std::fs::create_dir_all(&dir) {
        msg_box(&format!("Failed to create install folder:\n{e}"), "TopDeck Setup", MB_OK.0 | MB_ICONERROR.0);
        return;
    }

    let app_exe = dir.join("TopDeck.exe");
    if let Err(e) = std::fs::write(&app_exe, APP_BYTES) {
        msg_box(&format!("Failed to write TopDeck.exe:\n{e}"), "TopDeck Setup", MB_OK.0 | MB_ICONERROR.0);
        return;
    }

    let uninstall_exe = dir.join("Uninstall.exe");
    if let Ok(self_exe) = env::current_exe() {
        if self_exe != uninstall_exe {
            let _ = std::fs::copy(&self_exe, &uninstall_exe);
        }
    }

    let (start_lnk, desktop_lnk) = shortcut_paths();
    if let Some(ref p) = start_lnk {
        let _ = create_shortcut(p, &app_exe, &dir, "TopDeck - Linux-Style Windows Taskbar");
    }
    if let Some(ref p) = desktop_lnk {
        let _ = create_shortcut(p, &app_exe, &dir, "TopDeck - Linux-Style Windows Taskbar");
    }

    register_uninstall_entry(&dir, &app_exe, &uninstall_exe);

    let done_msg = format!("TopDeck v{APP_VERSION} was installed successfully!\n\nLaunch TopDeck now?");
    if msg_box(&done_msg, "TopDeck Setup", MB_YESNO.0 | MB_ICONINFORMATION.0) == IDYES.0 {
        let exe_w = to_wide(&app_exe.to_string_lossy());
        let dir_w = to_wide(&dir.to_string_lossy());
        unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(exe_w.as_ptr()),
                None,
                PCWSTR(dir_w.as_ptr()),
                SW_SHOWNORMAL,
            );
        }
    }
}

fn run_uninstall() {
    if msg_box(
        "Uninstall TopDeck from this computer?\n\nYour saved settings in %APPDATA%\\topdeck will be kept.",
        "Uninstall TopDeck",
        MB_YESNO.0 | MB_ICONQUESTION.0,
    ) != IDYES.0
    {
        return;
    }

    stop_running_topdeck();

    unsafe {
        let _ = RegDeleteTreeW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\TopDeck"),
        );
        let mut run_key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Run"),
            0,
            KEY_SET_VALUE,
            &mut run_key,
        )
        .is_ok()
        {
            let _ = RegDeleteValueW(run_key, w!("TopDeck"));
            let _ = RegCloseKey(run_key);
        }
    }
    let _ = Command::new("schtasks")
        .args(["/Delete", "/TN", "TopDeck", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let (start_lnk, desktop_lnk) = shortcut_paths();
    if let Some(p) = start_lnk {
        let _ = std::fs::remove_file(p);
    }
    if let Some(p) = desktop_lnk {
        let _ = std::fs::remove_file(p);
    }

    if let Ok(dir) = install_dir() {
        let _ = std::fs::remove_file(dir.join("TopDeck.exe"));
        let uninstall_exe = dir.join("Uninstall.exe");
        let _ = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "Start-Sleep -Seconds 1; Remove-Item -LiteralPath $env:TOPDECK_UNINST -Force -ErrorAction SilentlyContinue; Remove-Item -LiteralPath $env:TOPDECK_DIR -Force -ErrorAction SilentlyContinue",
            ])
            .env("TOPDECK_UNINST", &uninstall_exe)
            .env("TOPDECK_DIR", &dir)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    msg_box("TopDeck has been uninstalled.", "Uninstall TopDeck", MB_OK.0 | MB_ICONINFORMATION.0);
}

fn main() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let is_uninstall_flag = env::args().any(|a| a.eq_ignore_ascii_case("--uninstall"));
    let is_uninstall_name = env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
        .map(|n| n.contains("uninstall"))
        .unwrap_or(false);

    if is_uninstall_flag || is_uninstall_name {
        run_uninstall();
    } else {
        run_install();
    }

    unsafe {
        CoUninitialize();
    }
}
