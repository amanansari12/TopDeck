pub mod appbar;
pub mod bar_events;
pub mod dwm_thumb;
pub mod popover_actions;
pub mod popover_window;
pub mod settings_window;
pub mod tasks;
pub mod timer;
pub mod windows;

use std::cell::RefCell;
use std::sync::atomic::AtomicU32;
use std::sync::mpsc;

use ::windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use ::windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect, WM_USER};

use crate::state::{AppState, HoverZone};
use crate::ui::bar::render_bar;
use crate::ui::canvas::LayeredCanvas;
use crate::windows_api::media::MediaBridge;
use crate::windows_api::stats::SystemStatsSampler;

pub const WM_MOUSELEAVE: u32 = 0x02A3;
pub const WM_CAPTURECHANGED: u32 = 0x0215;
pub const WM_APPBAR_CALLBACK: u32 = WM_USER + 101;
pub static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);

pub struct AppRuntime {
    pub state: AppState,
    pub bar_hwnd: HWND,
    pub pop_hwnd: HWND,
    pub thumb_hwnd: HWND,
    pub settings_hwnd: HWND,
    pub active_thumb: isize,
    pub active_thumb_src: isize,
    pub thumb_rgn_size: (i32, i32),
    pub bar_canvas: LayeredCanvas,
    pub pop_canvas: LayeredCanvas,
    pub settings_canvas: LayeredCanvas,
    pub media_bridge: MediaBridge,
    pub wifi_tx: mpsc::Sender<tasks::WifiTaskResult>,
    pub wifi_rx: mpsc::Receiver<tasks::WifiTaskResult>,
    pub wifi_scan_gen: u64,
    pub wifi_polling: bool,
    pub startup_tx: mpsc::Sender<tasks::StartupTaskResult>,
    pub startup_rx: mpsc::Receiver<tasks::StartupTaskResult>,
    pub sys_sampler: SystemStatsSampler,
    pub dpi_scale: f32,
    pub screen_w_px: i32,
    pub screen_h_px: i32,
    pub bar_y_px: i32,
    pub appbar_registered: bool,
    pub tick_counter: u32,
    pub was_lbutton_down: bool,
    pub was_pin_hotkey_down: bool,
    pub dirty_bar: bool,
    pub dirty_pop: bool,
    pub dirty_settings: bool,
    pub pending_pop_focus: bool,
}

thread_local! {
    static RUNTIME: RefCell<Option<AppRuntime>> = const { RefCell::new(None) };
}

pub fn set_runtime(rt: AppRuntime) {
    RUNTIME.with(|cell| {
        *cell.borrow_mut() = Some(rt);
    });
}

pub fn with_runtime<F: FnOnce(&mut AppRuntime)>(f: F) {
    RUNTIME.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            if let Some(ref mut rt) = *guard {
                f(rt);
            }
        }
    });
}

pub fn redraw_bar(rt: &mut AppRuntime) {
    let w_dip = rt.screen_w_px as f32 / rt.dpi_scale;
    if rt.bar_canvas.begin_frame() {
        render_bar(&rt.bar_canvas, &mut rt.state, w_dip);
        rt.bar_canvas.end_frame_and_present(rt.bar_hwnd);
    }
    rt.dirty_bar = false;
}

pub fn hit_zone_at(state: &AppState, x_dip: f32, y_dip: f32) -> HoverZone {
    for (rect, zone) in &state.bar_hitboxes {
        if rect.contains(x_dip, y_dip) {
            return *zone;
        }
    }
    if state.tabs_group_rect.contains(x_dip, y_dip) {
        return HoverZone::LauncherGroup;
    }
    HoverZone::None
}

pub fn point_in_hwnd(hwnd: HWND, pt: POINT) -> bool {
    let mut rc = RECT::default();
    unsafe {
        if GetWindowRect(hwnd, &mut rc).is_ok() {
            return pt.x >= rc.left && pt.x <= rc.right && pt.y >= rc.top && pt.y <= rc.bottom;
        }
    }
    false
}

pub fn cursor_in_bar_band(rt: &AppRuntime) -> bool {
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_err() {
            return false;
        }
    }
    point_in_hwnd(rt.bar_hwnd, pt)
}

pub fn extract_xy(lparam: LPARAM) -> (i16, i16) {
    let x = (lparam.0 & 0xFFFF) as i16;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16;
    (x, y)
}
