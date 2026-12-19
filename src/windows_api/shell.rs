use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_LWIN,
};
use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, SHQueryRecycleBinW, SHQUERYRBINFO};

use super::windows::launch_shell;
use crate::state::RecycleBinInfo;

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

pub fn empty_recycle_bin() {
    unsafe {
        // 0 flags -> shows Windows' built-in confirmation dialog before permanent deletion
        let _ = SHEmptyRecycleBinW(HWND::default(), PCWSTR::null(), 0);
    }
}

pub fn open_start_menu() {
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
