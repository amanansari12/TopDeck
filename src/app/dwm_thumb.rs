use std::ffi::c_void;

use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, IsWindow, ShowWindow, MA_NOACTIVATE, SW_HIDE, WM_ERASEBKGND, WM_MOUSEACTIVATE,
    WM_NCHITTEST, WM_PAINT,
};

use super::AppRuntime;
use crate::state::PopoverKind;

const DWM_TNP_RECTDESTINATION: u32 = 0x0000_0001;
const DWM_TNP_OPACITY: u32 = 0x0000_0004;
const DWM_TNP_VISIBLE: u32 = 0x0000_0008;
const DWM_TNP_SOURCECLIENTAREAONLY: u32 = 0x0000_0010;

#[repr(C)]
struct RawDwmThumbnailProperties {
    dw_flags: u32,
    rc_destination: RECT,
    rc_source: RECT,
    opacity: u8,
    f_visible: BOOL,
    f_source_client_area_only: BOOL,
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmRegisterThumbnail(
        hwnd_destination: HWND,
        hwnd_source: HWND,
        ph_thumbnail_id: *mut isize,
    ) -> i32;
    fn DwmUnregisterThumbnail(h_thumbnail_id: isize) -> i32;
    fn DwmQueryThumbnailSourceSize(h_thumbnail: isize, p_size: *mut SIZE) -> i32;
    fn DwmUpdateThumbnailProperties(
        h_thumbnail_id: isize,
        ptn_properties: *const RawDwmThumbnailProperties,
    ) -> i32;
}

pub fn hide_thumb_window(rt: &mut AppRuntime) {
    rt.state.thumb_active = false;
    if rt.active_thumb != 0 {
        unsafe {
            let _ = DwmUnregisterThumbnail(rt.active_thumb);
        }
        rt.active_thumb = 0;
        rt.active_thumb_src = 0;
    }
    unsafe {
        let _ = ShowWindow(rt.thumb_hwnd, SW_HIDE);
    }
}

pub fn prepare_dwm_thumbnail(
    rt: &mut AppRuntime,
    kind: PopoverKind,
    pop_x_px: i32,
    pop_y_px: i32,
    w_dip: f32,
) -> Option<(i32, i32, i32, i32)> {
    let PopoverKind::AppPreview(id) = kind else {
        hide_thumb_window(rt);
        return None;
    };
    let target_raw = rt
        .state
        .open_tabs
        .iter()
        .find(|t| t.id == id && t.is_open)
        .and_then(|t| t.hwnd)
        .unwrap_or(0);
    if target_raw == 0 {
        hide_thumb_window(rt);
        return None;
    }
    let target_hwnd = HWND(target_raw as *mut c_void);
    if !unsafe { IsWindow(target_hwnd).as_bool() } {
        hide_thumb_window(rt);
        return None;
    }

    if rt.active_thumb == 0 || rt.active_thumb_src != target_raw {
        if rt.active_thumb != 0 {
            unsafe {
                let _ = DwmUnregisterThumbnail(rt.active_thumb);
            }
            rt.active_thumb = 0;
            rt.active_thumb_src = 0;
        }
        let mut tid = 0isize;
        let hr = unsafe { DwmRegisterThumbnail(rt.thumb_hwnd, target_hwnd, &mut tid) };
        if hr < 0 || tid == 0 {
            hide_thumb_window(rt);
            return None;
        }
        rt.active_thumb = tid;
        rt.active_thumb_src = target_raw;
    }

    let mut src_sz = SIZE::default();
    let hr_sz = unsafe { DwmQueryThumbnailSourceSize(rt.active_thumb, &mut src_sz) };
    if hr_sz < 0 || src_sz.cx <= 0 || src_sz.cy <= 0 {
        hide_thumb_window(rt);
        return None;
    }

    let tx = pop_x_px + (11.0 * rt.dpi_scale).round() as i32;
    let ty = pop_y_px + (35.0 * rt.dpi_scale).round() as i32;
    let tw = ((w_dip - 22.0) * rt.dpi_scale).round().max(40.0) as i32;
    let th = (110.0 * rt.dpi_scale).round().max(40.0) as i32;

    let scale = (tw as f32 / src_sz.cx as f32).min(th as f32 / src_sz.cy as f32);
    let draw_w = (src_sz.cx as f32 * scale).round().max(1.0) as i32;
    let draw_h = (src_sz.cy as f32 * scale).round().max(1.0) as i32;
    let dx = (tw - draw_w) / 2;
    let dy = (th - draw_h) / 2;

    let props = RawDwmThumbnailProperties {
        dw_flags: DWM_TNP_RECTDESTINATION
            | DWM_TNP_OPACITY
            | DWM_TNP_VISIBLE
            | DWM_TNP_SOURCECLIENTAREAONLY,
        rc_destination: RECT {
            left: dx,
            top: dy,
            right: dx + draw_w,
            bottom: dy + draw_h,
        },
        rc_source: RECT::default(),
        opacity: 255,
        f_visible: BOOL(1),
        f_source_client_area_only: BOOL(0),
    };
    let hr_upd = unsafe { DwmUpdateThumbnailProperties(rt.active_thumb, &props) };
    if hr_upd < 0 {
        hide_thumb_window(rt);
        return None;
    }
    rt.state.thumb_active = true;
    Some((tx, ty, tw, th))
}

pub unsafe extern "system" fn thumb_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(-1), // HTTRANSPARENT: pass hover & clicks directly to pop_hwnd underneath
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let _ = ValidateRect(hwnd, None);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
