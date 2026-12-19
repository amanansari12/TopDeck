use std::collections::HashSet;
use std::ffi::c_void;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{BOOL, HWND};

use super::common::wide_z_to_string;

fn collect_lnk_shortcuts(
    dir: &Path,
    depth: usize,
    out: &mut Vec<(String, String, String)>,
    seen: &mut HashSet<String>,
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
    let mut seen = HashSet::new();
    for env_key in ["APPDATA", "PROGRAMDATA"] {
        if let Some(root) = std::env::var_os(env_key) {
            let programs = PathBuf::from(root).join(r"Microsoft\Windows\Start Menu\Programs");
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
