use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetWindowLongW, IsWindowVisible, LoadCursorW, LoadIconW, RegisterClassW,
    SetForegroundWindow, SetWindowLongW, SetWindowPos, CS_HREDRAW, CS_VREDRAW, GWL_EXSTYLE,
    IDC_ARROW, SET_WINDOW_POS_FLAGS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use super::bar_events::bar_wnd_proc;
use super::dwm_thumb::thumb_wnd_proc;
use super::popover_window::pop_wnd_proc;
use super::settings_window::settings_wnd_proc;
use crate::ui::settings::{SETTINGS_H_DIP, SETTINGS_W_DIP};

pub struct AppWindows {
    pub bar_hwnd: HWND,
    pub pop_hwnd: HWND,
    pub thumb_hwnd: HWND,
    pub settings_hwnd: HWND,
}

pub fn create_app_windows(
    screen_w_px: i32,
    screen_h_px: i32,
    bar_h_px: i32,
    dpi_scale: f32,
) -> AppWindows {
    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() };
    let app_icon = unsafe { LoadIconW(hinstance, PCWSTR(1usize as *const u16)).unwrap_or_default() };

    let bar_class = w!("TopDeckMainWindow");
    let pop_class = w!("TopDeckPopoverWindow");
    let thumb_class = w!("TopDeckThumbWindow");
    let set_class = w!("TopDeckSettingsWindow");

    unsafe {
        RegisterClassW(&WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(bar_wnd_proc),
            hInstance: hinstance.into(),
            hIcon: app_icon,
            hCursor: cursor,
            lpszClassName: bar_class,
            ..Default::default()
        });
        RegisterClassW(&WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(pop_wnd_proc),
            hInstance: hinstance.into(),
            hIcon: app_icon,
            hCursor: cursor,
            lpszClassName: pop_class,
            ..Default::default()
        });
        RegisterClassW(&WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(thumb_wnd_proc),
            hInstance: hinstance.into(),
            hIcon: app_icon,
            hCursor: cursor,
            lpszClassName: thumb_class,
            ..Default::default()
        });
        RegisterClassW(&WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(settings_wnd_proc),
            hInstance: hinstance.into(),
            hIcon: app_icon,
            hCursor: cursor,
            lpszClassName: set_class,
            ..Default::default()
        });
    }

    let bar_ex_style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let thumb_ex_style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let set_ex_style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;

    let bar_hwnd = unsafe {
        CreateWindowExW(
            bar_ex_style,
            bar_class,
            w!("TopDeck"),
            WS_POPUP,
            0,
            0,
            screen_w_px,
            bar_h_px,
            None,
            None,
            hinstance,
            None,
        )
        .expect("Failed to create TopDeck window")
    };

    let pop_hwnd = unsafe {
        CreateWindowExW(
            bar_ex_style,
            pop_class,
            w!("TopDeckPopover"),
            WS_POPUP,
            0,
            bar_h_px,
            340,
            220,
            None,
            None,
            hinstance,
            None,
        )
        .expect("Failed to create TopDeck popover window")
    };

    let thumb_hwnd = unsafe {
        CreateWindowExW(
            thumb_ex_style,
            thumb_class,
            w!("TopDeckThumb"),
            WS_POPUP,
            0,
            0,
            200,
            110,
            None,
            None,
            hinstance,
            None,
        )
        .expect("Failed to create TopDeck thumbnail window")
    };

    let set_w_px = (SETTINGS_W_DIP * dpi_scale).round() as i32;
    let set_h_px = (SETTINGS_H_DIP * dpi_scale).round() as i32;
    let set_x_px = ((screen_w_px - set_w_px) / 2).max(0);
    let set_y_px = ((screen_h_px - set_h_px) / 2).max(0);
    let settings_hwnd = unsafe {
        CreateWindowExW(
            set_ex_style,
            set_class,
            w!("TopDeck Settings"),
            WS_POPUP,
            set_x_px,
            set_y_px,
            set_w_px,
            set_h_px,
            None,
            None,
            hinstance,
            None,
        )
        .expect("Failed to create TopDeck settings window")
    };

    AppWindows {
        bar_hwnd,
        pop_hwnd,
        thumb_hwnd,
        settings_hwnd,
    }
}

pub fn set_popover_focusable(hwnd: HWND, focusable: bool) {
    unsafe {
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let next = if focusable {
            ex & !(WS_EX_NOACTIVATE.0 as i32)
        } else {
            ex | (WS_EX_NOACTIVATE.0 as i32)
        };
        if next != ex {
            SetWindowLongW(hwnd, GWL_EXSTYLE, next);
            // Apply WS_EX_NOACTIVATE style change immediately (SWP_FRAMECHANGED = 0x0020, SWP_NOZORDER = 0x0004)
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SET_WINDOW_POS_FLAGS(
                    SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0 | 0x0004 | 0x0020,
                ),
            );
        }
        if focusable && IsWindowVisible(hwnd).as_bool() {
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(hwnd);
        }
    }
}

pub fn read_clipboard_text(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd).is_err() {
            return None;
        }
        let result = GetClipboardData(13 /* CF_UNICODETEXT */)
            .ok()
            .and_then(|h| {
                let ptr = GlobalLock(HGLOBAL(h.0)) as *const u16;
                if ptr.is_null() {
                    None
                } else {
                    let mut len = 0usize;
                    while len < 256 && *ptr.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr, len);
                    let text = String::from_utf16_lossy(slice);
                    let _ = GlobalUnlock(HGLOBAL(h.0));
                    Some(text)
                }
            });
        let _ = CloseClipboard();
        result
    }
}
