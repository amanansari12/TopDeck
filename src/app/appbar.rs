use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_BOTTOM, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, ShowWindow, SystemParametersInfoW, HWND_BOTTOM, HWND_TOPMOST, SPI_GETWORKAREA,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use super::popover_window::close_popover;
use super::{cursor_in_bar_band, redraw_bar, AppRuntime, WM_APPBAR_CALLBACK};
use crate::state::{BarPosition, PopoverKind};
use crate::ui::bar::{BAR_HEIGHT_DIP, HIDDEN_STRIP_DIP};
use crate::windows_api::windows as win_ops;

pub fn register_and_place_appbar(
    hwnd: HWND,
    pos: BarPosition,
    screen_w_px: i32,
    screen_h_px: i32,
    reserved_h_px: i32,
) -> (bool, i32) {
    let ok = unsafe {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            uCallbackMessage: WM_APPBAR_CALLBACK,
            ..Default::default()
        };
        SHAppBarMessage(ABM_NEW, &mut abd) != 0
    };
    if ok {
        let top = set_appbar_pos(hwnd, pos, screen_w_px, screen_h_px, reserved_h_px);
        (true, top)
    } else {
        let fallback = match pos {
            BarPosition::Top => 0,
            BarPosition::Bottom => (screen_h_px - reserved_h_px).max(0),
        };
        (false, fallback)
    }
}

pub fn set_appbar_pos(
    hwnd: HWND,
    pos: BarPosition,
    screen_w_px: i32,
    screen_h_px: i32,
    reserved_h_px: i32,
) -> i32 {
    unsafe {
        let mut abd = match pos {
            BarPosition::Top => APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: hwnd,
                uEdge: ABE_TOP,
                rc: RECT {
                    left: 0,
                    top: 0,
                    right: screen_w_px,
                    bottom: reserved_h_px,
                },
                ..Default::default()
            },
            BarPosition::Bottom => APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: hwnd,
                uEdge: ABE_BOTTOM,
                rc: RECT {
                    left: 0,
                    top: (screen_h_px - reserved_h_px).max(0),
                    right: screen_w_px,
                    bottom: screen_h_px,
                },
                ..Default::default()
            },
        };
        SHAppBarMessage(ABM_QUERYPOS, &mut abd);
        match pos {
            BarPosition::Top => abd.rc.bottom = abd.rc.top + reserved_h_px,
            BarPosition::Bottom => abd.rc.top = abd.rc.bottom - reserved_h_px,
        }
        SHAppBarMessage(ABM_SETPOS, &mut abd);
        abd.rc.top
    }
}

pub fn remove_appbar(hwnd: HWND) {
    unsafe {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            ..Default::default()
        };
        SHAppBarMessage(ABM_REMOVE, &mut abd);
    }
}

pub fn visible_bar_y_px(rt: &AppRuntime, slot_top_px: Option<i32>) -> i32 {
    let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
    match slot_top_px {
        Some(top) => top,
        None => match rt.state.settings.position {
            BarPosition::Top => 0,
            BarPosition::Bottom => (rt.screen_h_px - bar_h_px).max(0),
        },
    }
}

pub fn work_area_rect(screen_w_px: i32, screen_h_px: i32) -> RECT {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: screen_w_px,
        bottom: screen_h_px,
    };
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rc as *mut RECT as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    rc
}

pub fn appbar_work_area_reserved(rt: &AppRuntime) -> bool {
    let reserved_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
    let wa = work_area_rect(rt.screen_w_px, rt.screen_h_px);
    match rt.state.settings.position {
        BarPosition::Top => wa.top >= reserved_h_px,
        BarPosition::Bottom => wa.bottom <= rt.screen_h_px - reserved_h_px,
    }
}

pub fn ensure_appbar_registered(rt: &mut AppRuntime) -> i32 {
    let reserved_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
    if !rt.appbar_registered {
        let (ok, top) = register_and_place_appbar(
            rt.bar_hwnd,
            rt.state.settings.position,
            rt.screen_w_px,
            rt.screen_h_px,
            reserved_h_px,
        );
        rt.appbar_registered = ok;
        top
    } else {
        set_appbar_pos(
            rt.bar_hwnd,
            rt.state.settings.position,
            rt.screen_w_px,
            rt.screen_h_px,
            reserved_h_px,
        )
    }
}

pub fn ensure_appbar_removed(rt: &mut AppRuntime) {
    if rt.appbar_registered {
        remove_appbar(rt.bar_hwnd);
        rt.appbar_registered = false;
    }
}

pub fn set_bar_hidden(rt: &mut AppRuntime, hidden: bool) {
    rt.state.bar_hidden = hidden;
    if hidden {
        // Release AppBar work-area so apps regain full screen while Auto-Hide is collapsed
        ensure_appbar_removed(rt);
        let strip_h_px = (HIDDEN_STRIP_DIP * rt.dpi_scale).round().max(4.0) as i32;
        let wa = work_area_rect(rt.screen_w_px, rt.screen_h_px);
        rt.bar_y_px = match rt.state.settings.position {
            BarPosition::Top => wa.top,
            BarPosition::Bottom => (wa.bottom - strip_h_px).max(0),
        };
        rt.bar_canvas.ensure_size(rt.screen_w_px, strip_h_px);
        unsafe {
            let _ = SetWindowPos(
                rt.bar_hwnd,
                HWND_TOPMOST,
                0,
                rt.bar_y_px,
                rt.screen_w_px,
                strip_h_px,
                SWP_NOACTIVATE,
            );
        }
    } else {
        // Reserve AppBar slot even in Auto-Hide when hovered so bar never overlaps Taskbar or Apps
        rt.state.sync_open_windows(&win_ops::scan_open_windows());
        let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
        let top = ensure_appbar_registered(rt);
        rt.bar_y_px = visible_bar_y_px(rt, Some(top));
        rt.state.bar_hide_deadline = None;
        rt.bar_canvas.ensure_size(rt.screen_w_px, bar_h_px);
        unsafe {
            let _ = SetWindowPos(
                rt.bar_hwnd,
                HWND_TOPMOST,
                0,
                rt.bar_y_px,
                rt.screen_w_px,
                bar_h_px,
                SWP_NOACTIVATE,
            );
        }
        rt.state.cursor_in_bar = cursor_in_bar_band(rt);
    }
    redraw_bar(rt);
}

pub fn apply_bar_position_change(rt: &mut AppRuntime) {
    close_popover(rt);
    ensure_appbar_removed(rt);
    set_bar_hidden(rt, rt.state.bar_hidden);
}

pub fn maybe_schedule_bar_hide(rt: &mut AppRuntime) {
    if !rt.state.bar_pinned
        && !rt.state.bar_hidden
        && !rt.state.cursor_in_bar
        && !rt.state.cursor_in_popover
        && matches!(rt.state.open_popover, None | Some(PopoverKind::BatteryAlert))
        && rt.state.bar_hide_deadline.is_none()
    {
        rt.state.bar_hide_deadline = Some(Instant::now() + Duration::from_millis(320));
    }
}

pub fn toggle_bar_pinned(rt: &mut AppRuntime) {
    rt.state.bar_pinned = !rt.state.bar_pinned;
    rt.state.settings.behavior.auto_hide = !rt.state.bar_pinned;
    rt.state.save_settings();
    if rt.state.settings_open {
        rt.dirty_settings = true;
    }
    rt.state.bar_hide_deadline = None;
    if rt.state.bar_pinned {
        set_bar_hidden(rt, false);
    } else {
        set_bar_hidden(rt, false);
        maybe_schedule_bar_hide(rt);
    }
}

pub fn apply_fullscreen_suppression(rt: &mut AppRuntime, fs: bool) {
    if fs == rt.state.fullscreen_suppressed {
        return;
    }
    rt.state.fullscreen_suppressed = fs;
    unsafe {
        if fs {
            close_popover(rt);
            ensure_appbar_removed(rt);
            let _ = SetWindowPos(
                rt.bar_hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            let _ = ShowWindow(rt.bar_hwnd, SW_HIDE);
        } else {
            let _ = ShowWindow(rt.bar_hwnd, SW_SHOWNOACTIVATE);
            set_bar_hidden(rt, rt.state.bar_hidden);
        }
    }
}
