#![windows_subsystem = "windows"]

mod state;
mod ui;
mod windows_api;

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateRoundRectRgn, DeleteObject, SetWindowRgn, ValidateRect, HGDIOBJ,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED,
};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Threading::{
    GetCurrentProcess, SetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE,
    TRACKMOUSEEVENT, VK_CONTROL, VK_LBUTTON, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_BOTTOM, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS,
    ABN_FULLSCREENAPP, ABN_POSCHANGED, APPBARDATA,
};
const WM_MOUSELEAVE: u32 = 0x02A3;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics,
    GetWindowLongW, GetWindowRect, IsWindow, KillTimer, LoadCursorW, LoadIconW, PostQuitMessage,
    RegisterClassW, RegisterWindowMessageW, SendMessageW, SetForegroundWindow, SetTimer,
    SetWindowLongW, SetWindowPos, ShowWindow, SystemParametersInfoW, TranslateMessage, CS_HREDRAW, CS_VREDRAW, GWL_EXSTYLE,
    HWND_BOTTOM, HWND_TOPMOST, IDC_ARROW, MA_ACTIVATE, MA_NOACTIVATE, MSG, SM_CXSCREEN,
    SM_CYSCREEN, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOW, SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_CHAR, WM_CLOSE,
    WM_DESTROY, WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT,
    WM_RBUTTONUP, WM_SYSCOMMAND, WM_TIMER, WM_USER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_APPBAR_CALLBACK: u32 = WM_USER + 101;
static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);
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

use state::{
    AppSettings, AppState, AudioInfo, BarPosition, BatteryInfo, BehaviorToggle, HoverZone,
    MediaPlaybackState, MediaSource, ModuleToggle, OpenAppWindow, PopoverAction, PopoverKind,
    PowerMode, RectF, RecycleBinInfo, WifiInfo,
};
use ui::canvas::LayeredCanvas;
use ui::render_bar::{render_bar, BAR_HEIGHT_DIP, HIDDEN_STRIP_DIP};
use ui::render_popover::{popover_dimensions, render_popover};
use ui::render_settings::{render_settings_window, SETTINGS_H_DIP, SETTINGS_W_DIP};
use windows_api::audio;
use windows_api::brightness;
use windows_api::media::{start_media_worker, MediaBridge, MediaCommand};
use windows_api::system;

enum WifiTaskResult {
    ScanPartial(u64, WifiInfo),
    Scanned(u64, WifiInfo),
    Polled(WifiInfo),
    PowerToggled(Result<WifiInfo, String>),
    Connected(String, Result<WifiInfo, String>, Option<WifiInfo>),
    Disconnected(WifiInfo),
    Forgot(WifiInfo),
}

enum StartupTaskResult {
    Audio(AudioInfo),
    Brightness(u32),
    Wifi(WifiInfo),
    Battery(BatteryInfo),
    RecycleBin(RecycleBinInfo),
    OpenWindows(Vec<OpenAppWindow>),
    InstalledApps(Vec<(String, String, String)>),
    CustomAppPicked(Option<String>),
}

struct AppRuntime {
    state: AppState,
    bar_hwnd: HWND,
    pop_hwnd: HWND,
    thumb_hwnd: HWND,
    settings_hwnd: HWND,
    active_thumb: isize,
    active_thumb_src: isize,
    thumb_rgn_size: (i32, i32),
    bar_canvas: LayeredCanvas,
    pop_canvas: LayeredCanvas,
    settings_canvas: LayeredCanvas,
    media_bridge: MediaBridge,
    wifi_tx: mpsc::Sender<WifiTaskResult>,
    wifi_rx: mpsc::Receiver<WifiTaskResult>,
    wifi_scan_gen: u64,
    wifi_polling: bool,
    startup_tx: mpsc::Sender<StartupTaskResult>,
    startup_rx: mpsc::Receiver<StartupTaskResult>,
    sys_sampler: system::SystemStatsSampler,
    dpi_scale: f32,
    screen_w_px: i32,
    screen_h_px: i32,
    bar_y_px: i32,
    appbar_registered: bool,
    tick_counter: u32,
    was_lbutton_down: bool,
    was_pin_hotkey_down: bool,
    dirty_bar: bool,
    dirty_pop: bool,
    dirty_settings: bool,
    pending_pop_focus: bool,
}

thread_local! {
    static RUNTIME: RefCell<Option<AppRuntime>> = const { RefCell::new(None) };
}

fn with_runtime<F: FnOnce(&mut AppRuntime)>(f: F) {
    RUNTIME.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            if let Some(ref mut rt) = *guard {
                f(rt);
            }
        }
    });
}

fn spawn_startup_probes(
    tx: mpsc::Sender<StartupTaskResult>,
    power_mode: PowerMode,
    startup_enabled: bool,
) {
    // Fast local COM/Win32 probes off the UI thread so the bar window appears immediately
    let tx_fast = tx.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let _ = tx_fast.send(StartupTaskResult::OpenWindows(system::scan_open_windows()));
        let _ = tx_fast.send(StartupTaskResult::Audio(audio::read_audio()));
        let _ = tx_fast.send(StartupTaskResult::Battery(system::read_battery(power_mode)));
        let _ = tx_fast.send(StartupTaskResult::RecycleBin(system::read_recycle_bin()));
        unsafe {
            CoUninitialize();
        }
    });

    // Potentially slow DDC/CI / PowerShell-WMI & WLAN probes plus startup-task migration
    std::thread::spawn(move || {
        let _ = tx.send(StartupTaskResult::Brightness(brightness::read_brightness()));
        let _ = tx.send(StartupTaskResult::Wifi(system::read_wifi()));
        if startup_enabled && !system::is_windows_startup_task_present() {
            system::set_windows_startup(true);
        }
    });
}

fn main() {
    unsafe {
        // Briefly boost priority during launch so TopDeck renders ahead of heavy logon apps
        let _ = SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS);
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let dpi_scale = unsafe { (GetDpiForSystem() as f32 / 96.0).max(1.0) };
    let screen_w_px = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h_px = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let bar_h_px = (BAR_HEIGHT_DIP * dpi_scale).round() as i32;
    let reserved_h_px = (BAR_HEIGHT_DIP * dpi_scale).round() as i32;
    let mut bar_y_px = 0;

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() };
    let app_icon = unsafe { LoadIconW(hinstance, PCWSTR(1usize as *const u16)).unwrap_or_default() };

    let bar_class = w!("TopDeckMainWindow");
    let pop_class = w!("TopDeckPopoverWindow");
    let thumb_class = w!("TopDeckThumbWindow");
    let set_class = w!("TopDeckSettingsWindow");

    unsafe {
        let wc_bar = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(bar_wnd_proc),
            hInstance: hinstance.into(),
            hIcon: app_icon,
            hCursor: cursor,
            lpszClassName: bar_class,
            ..Default::default()
        };
        RegisterClassW(&wc_bar);

        let wc_pop = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(pop_wnd_proc),
            hInstance: hinstance.into(),
            hIcon: app_icon,
            hCursor: cursor,
            lpszClassName: pop_class,
            ..Default::default()
        };
        RegisterClassW(&wc_pop);

        let wc_thumb = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(thumb_wnd_proc),
            hInstance: hinstance.into(),
            hIcon: app_icon,
            hCursor: cursor,
            lpszClassName: thumb_class,
            ..Default::default()
        };
        RegisterClassW(&wc_thumb);

        let wc_set = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(settings_wnd_proc),
            hInstance: hinstance.into(),
            hIcon: app_icon,
            hCursor: cursor,
            lpszClassName: set_class,
            ..Default::default()
        };
        RegisterClassW(&wc_set);
    }

    let bar_ex_style =
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let thumb_ex_style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let set_ex_style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;

    let bar_hwnd = unsafe {
        CreateWindowExW(
            bar_ex_style,
            bar_class,
            w!("TopDeck"),
            WS_POPUP,
            0,
            bar_y_px,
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
            bar_y_px + bar_h_px,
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

    let mut state = AppState::new();
    let initial_appbar = state.bar_pinned;
    let init_pos = state.settings.position;
    bar_y_px = match init_pos {
        BarPosition::Top => 0,
        BarPosition::Bottom => (screen_h_px - bar_h_px).max(0),
    };
    unsafe {
        TASKBAR_CREATED_MSG.store(
            RegisterWindowMessageW(w!("TaskbarCreated")),
            Ordering::Relaxed,
        );
    }

    let (time_str, date_str, y, m, d) =
        system::read_local_datetime(state.settings.behavior.clock_24h);
    state.time_str = time_str;
    state.date_str = date_str;
    state.today_year = y;
    state.today_month = m;
    state.today_day = d;
    state.cal_year = y;
    state.cal_month = m;
    let power_mode = state.battery.power_mode;
    let startup_enabled = state.settings.behavior.startup;
    let sys_sampler = system::SystemStatsSampler::new();

    let mut bar_canvas =
        LayeredCanvas::new(dpi_scale).expect("Direct2D init failed");
    bar_canvas.ensure_size(screen_w_px, bar_h_px);
    let pop_canvas =
        LayeredCanvas::new(dpi_scale).expect("Direct2D popover init failed");
    let settings_canvas =
        LayeredCanvas::new(dpi_scale).expect("Direct2D settings init failed");

    let media_bridge = start_media_worker();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    let (startup_tx, startup_rx) = mpsc::channel();
    spawn_startup_probes(startup_tx.clone(), power_mode, startup_enabled);

    RUNTIME.with(|cell| {
        *cell.borrow_mut() = Some(AppRuntime {
            state,
            bar_hwnd,
            pop_hwnd,
            thumb_hwnd,
            settings_hwnd,
            active_thumb: 0,
            active_thumb_src: 0,
            thumb_rgn_size: (0, 0),
            bar_canvas,
            pop_canvas,
            settings_canvas,
            media_bridge,
            wifi_tx,
            wifi_rx,
            wifi_scan_gen: 0,
            wifi_polling: false,
            startup_tx,
            startup_rx,
            sys_sampler,
            dpi_scale,
            screen_w_px,
            screen_h_px,
            bar_y_px,
            appbar_registered: false,
            tick_counter: 0,
            was_lbutton_down: false,
            was_pin_hotkey_down: false,
            dirty_bar: true,
            dirty_pop: false,
            dirty_settings: false,
            pending_pop_focus: false,
        });
    });

    with_runtime(|rt| {
        if rt.state.bar_pinned {
            redraw_bar(rt);
        } else {
            set_bar_hidden(rt, true);
        }
    });

    unsafe {
        let _ = ShowWindow(bar_hwnd, SW_SHOWNOACTIVATE);
    }
    let init_y = if initial_appbar {
        let (ok, top) =
            register_and_place_appbar(bar_hwnd, init_pos, screen_w_px, screen_h_px, reserved_h_px);
        with_runtime(|rt| {
            rt.appbar_registered = ok;
            rt.bar_y_px = top;
        });
        top
    } else {
        let wa = work_area_rect(screen_w_px, screen_h_px);
        let init_h = (HIDDEN_STRIP_DIP * dpi_scale).round().max(4.0) as i32;
        match init_pos {
            BarPosition::Top => wa.top,
            BarPosition::Bottom => (wa.bottom - init_h).max(0),
        }
    };
    unsafe {
        let init_h = if initial_appbar {
            bar_h_px
        } else {
            (HIDDEN_STRIP_DIP * dpi_scale).round().max(4.0) as i32
        };
        let _ = SetWindowPos(
            bar_hwnd,
            HWND_TOPMOST,
            0,
            init_y,
            screen_w_px,
            init_h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = SetTimer(bar_hwnd, 1, 50, None);
        let _ = SetPriorityClass(GetCurrentProcess(), NORMAL_PRIORITY_CLASS);
    }

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = KillTimer(bar_hwnd, 1);
        remove_appbar(bar_hwnd);
        CoUninitialize();
    }
}

fn register_and_place_appbar(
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

fn set_appbar_pos(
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

fn remove_appbar(hwnd: HWND) {
    unsafe {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            ..Default::default()
        };
        SHAppBarMessage(ABM_REMOVE, &mut abd);
    }
}

fn redraw_bar(rt: &mut AppRuntime) {
    let w_dip = rt.screen_w_px as f32 / rt.dpi_scale;
    if rt.bar_canvas.begin_frame() {
        render_bar(&rt.bar_canvas, &mut rt.state, w_dip);
        rt.bar_canvas.end_frame_and_present(rt.bar_hwnd);
    }
    rt.dirty_bar = false;
}

fn visible_bar_y_px(rt: &AppRuntime, slot_top_px: Option<i32>) -> i32 {
    let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
    match slot_top_px {
        Some(top) => top,
        None => match rt.state.settings.position {
            BarPosition::Top => 0,
            BarPosition::Bottom => (rt.screen_h_px - bar_h_px).max(0),
        },
    }
}

fn work_area_rect(screen_w_px: i32, screen_h_px: i32) -> RECT {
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

fn appbar_work_area_reserved(rt: &AppRuntime) -> bool {
    let reserved_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
    let wa = work_area_rect(rt.screen_w_px, rt.screen_h_px);
    match rt.state.settings.position {
        BarPosition::Top => wa.top >= reserved_h_px,
        BarPosition::Bottom => wa.bottom <= rt.screen_h_px - reserved_h_px,
    }
}

fn ensure_appbar_registered(rt: &mut AppRuntime) -> i32 {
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

fn ensure_appbar_removed(rt: &mut AppRuntime) {
    if rt.appbar_registered {
        remove_appbar(rt.bar_hwnd);
        rt.appbar_registered = false;
    }
}

fn set_bar_hidden(rt: &mut AppRuntime, hidden: bool) {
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
        rt.state.sync_open_windows(&system::scan_open_windows());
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

fn apply_bar_position_change(rt: &mut AppRuntime) {
    close_popover(rt);
    ensure_appbar_removed(rt);
    set_bar_hidden(rt, rt.state.bar_hidden);
}

fn maybe_schedule_bar_hide(rt: &mut AppRuntime) {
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

fn toggle_bar_pinned(rt: &mut AppRuntime) {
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

fn sync_settings_window(rt: &mut AppRuntime) {
    if !rt.state.settings_open {
        unsafe {
            let _ = ShowWindow(rt.settings_hwnd, SW_HIDE);
        }
        rt.dirty_settings = false;
        return;
    }
    let w_px = (SETTINGS_W_DIP * rt.dpi_scale).round() as i32;
    let h_px = (SETTINGS_H_DIP * rt.dpi_scale).round() as i32;
    rt.settings_canvas.ensure_size(w_px, h_px);
    if rt.settings_canvas.begin_frame() {
        render_settings_window(
            &rt.settings_canvas,
            &mut rt.state,
            SETTINGS_W_DIP,
            SETTINGS_H_DIP,
        );
        rt.settings_canvas.end_frame_and_present(rt.settings_hwnd);
    }
    unsafe {
        let _ = SetWindowPos(
            rt.settings_hwnd,
            HWND_TOPMOST,
            0,
            0,
            w_px,
            h_px,
            SWP_NOMOVE | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(rt.settings_hwnd, SW_SHOW);
    }
    rt.dirty_settings = false;
}

fn hide_thumb_window(rt: &mut AppRuntime) {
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

fn prepare_dwm_thumbnail(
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

fn sync_popover_window(rt: &mut AppRuntime) {
    let Some(kind) = rt.state.open_popover else {
        hide_thumb_window(rt);
        unsafe {
            let _ = ShowWindow(rt.pop_hwnd, SW_HIDE);
        }
        rt.dirty_pop = false;
        return;
    };

    let (w_dip, h_dip) = popover_dimensions(kind, &rt.state);
    let w_px = (w_dip * rt.dpi_scale).round() as i32;
    let h_px = (h_dip * rt.dpi_scale).round() as i32;

    let (pop_x_px, pop_y_px) =
        if kind == PopoverKind::BatteryAlert && (rt.state.bar_hidden || !rt.state.bar_pinned) {
            let wa = work_area_rect(rt.screen_w_px, rt.screen_h_px);
            let margin_px = (12.0 * rt.dpi_scale).round() as i32;
            let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
            let gap_px = (6.0 * rt.dpi_scale).round() as i32;
            let top_y = if !rt.state.bar_hidden && rt.state.settings.position == BarPosition::Top {
                (rt.bar_y_px + bar_h_px + gap_px).min((rt.screen_h_px - h_px - 8).max(8))
            } else {
                wa.top + margin_px
            };
            (
                (wa.right - w_px - margin_px).max(wa.left + margin_px),
                top_y,
            )
        } else {
            let zone = popover_trigger_zone(kind);

            let anchor_cx_dip = rt
                .state
                .bar_hitboxes
                .iter()
                .find(|(_, z)| *z == zone)
                .map(|(r, _)| r.x + r.w * 0.5)
                .unwrap_or((rt.screen_w_px as f32 / rt.dpi_scale) * 0.5);

            let screen_w_dip = rt.screen_w_px as f32 / rt.dpi_scale;
            let pop_x_dip = (anchor_cx_dip - w_dip * 0.5)
                .clamp(12.0, (screen_w_dip - w_dip - 12.0).max(12.0));
            let pop_x_px = (pop_x_dip * rt.dpi_scale).round() as i32;
            let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
            let gap_px = (6.0 * rt.dpi_scale).round() as i32;
            let pop_y_px = match rt.state.settings.position {
                BarPosition::Top => {
                    (rt.bar_y_px + bar_h_px + gap_px).min((rt.screen_h_px - h_px - 8).max(8))
                }
                BarPosition::Bottom => (rt.bar_y_px - h_px - gap_px).max(8),
            };
            (pop_x_px, pop_y_px)
        };

    let thumb_rect = prepare_dwm_thumbnail(rt, kind, pop_x_px, pop_y_px, w_dip);

    let wants_focus = (kind == PopoverKind::AddTab && rt.state.add_tab_search_focused)
        || (kind == PopoverKind::Wifi && rt.state.wifi_pw_focused);
    let do_focus = wants_focus && rt.pending_pop_focus;
    let swp_flags = if do_focus {
        SWP_SHOWWINDOW
    } else {
        SWP_NOACTIVATE | SWP_SHOWWINDOW
    };

    unsafe {
        let _ = SetWindowPos(
            rt.pop_hwnd,
            HWND_TOPMOST,
            pop_x_px,
            pop_y_px,
            w_px,
            h_px,
            swp_flags,
        );
    }
    rt.pop_canvas.ensure_size(w_px, h_px);
    if rt.pop_canvas.begin_frame() {
        render_popover(&rt.pop_canvas, &mut rt.state, kind, w_dip, h_dip);
        rt.pop_canvas.end_frame_and_present(rt.pop_hwnd);
    }
    if do_focus {
        rt.pending_pop_focus = false;
        unsafe {
            let _ = SetForegroundWindow(rt.pop_hwnd);
            let _ = SetFocus(rt.pop_hwnd);
        }
    }
    if let Some((tx, ty, tw, th)) = thumb_rect {
        unsafe {
            if rt.thumb_rgn_size != (tw, th) {
                let rad = (16.0 * rt.dpi_scale).round() as i32;
                let rgn = CreateRoundRectRgn(0, 0, tw + 1, th + 1, rad, rad);
                if SetWindowRgn(rt.thumb_hwnd, rgn, true) != 0 {
                    rt.thumb_rgn_size = (tw, th);
                } else {
                    let _ = DeleteObject(HGDIOBJ(rgn.0));
                }
            }
            let _ = SetWindowPos(
                rt.thumb_hwnd,
                HWND_TOPMOST,
                tx,
                ty,
                tw,
                th,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
    rt.dirty_pop = false;
}

fn open_popover(rt: &mut AppRuntime, kind: PopoverKind, pin: bool) {
    let changed = rt.state.open_popover != Some(kind);
    rt.state.open_popover = Some(kind);
    if pin {
        rt.state.pinned_popover = Some(kind);
    }
    rt.state.popover_leave_deadline = None;
    if changed {
        if matches!(kind, PopoverKind::Volume | PopoverKind::Music) {
            rt.state.audio = audio::read_audio();
        }
        if kind == PopoverKind::Brightness {
            rt.state.brightness.night_light = brightness::read_night_light();
        }
        if kind == PopoverKind::Wifi {
            rt.state.wifi_expanded_ssid = None;
            rt.state.wifi_error = None;
            rt.state.wifi_pw_focused = false;
            rt.state.wifi_scroll_y = 0.0;
            set_popover_focusable(rt.pop_hwnd, false);
            start_wifi_scan(rt);
        }
        if kind == PopoverKind::AddTab {
            rt.state.add_tab_search.clear();
            rt.state.add_tab_search_focused = true;
            rt.state.caret_visible = true;
            rt.state.add_tab_scroll_y = 0.0;
            rt.state.add_tab_filter = crate::state::AddTabFilter::All;
            set_popover_focusable(rt.pop_hwnd, true);
            rt.pending_pop_focus = true;
            if !rt.state.installed_apps_loaded {
                let tx = rt.startup_tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(StartupTaskResult::InstalledApps(
                        system::scan_installed_apps(),
                    ));
                });
            }
        }
    }
    if changed || pin {
        rt.dirty_pop = true;
    }
}

fn set_popover_focusable(hwnd: HWND, focusable: bool) {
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
                windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(
                    SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0 | 0x0004 | 0x0020,
                ),
            );
        }
        if focusable && windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd).as_bool() {
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(hwnd);
        }
    }
}

fn start_wifi_scan(rt: &mut AppRuntime) {
    if rt.state.wifi_scanning {
        return;
    }
    rt.state.wifi_scanning = true;
    rt.wifi_scan_gen = rt.wifi_scan_gen.wrapping_add(1);
    let gen = rt.wifi_scan_gen;
    let tx = rt.wifi_tx.clone();
    std::thread::spawn(move || {
        system::trigger_wifi_scan();
        std::thread::sleep(Duration::from_millis(550));
        let _ = tx.send(WifiTaskResult::ScanPartial(gen, system::read_wifi()));
        std::thread::sleep(Duration::from_millis(1200));
        let _ = tx.send(WifiTaskResult::ScanPartial(gen, system::read_wifi()));
        std::thread::sleep(Duration::from_millis(1400));
        let _ = tx.send(WifiTaskResult::Scanned(gen, system::read_wifi()));
    });
}

fn close_popover(rt: &mut AppRuntime) {
    rt.state.open_popover = None;
    rt.state.pinned_popover = None;
    rt.state.popover_leave_deadline = None;
    rt.state.bat_alert_started_at = None;
    rt.state.bat_alert_deadline = None;
    rt.state.dragging_brightness = false;
    rt.state.dragging_volume = false;
    rt.state.dragging_app_volume = None;
    rt.state.dragging_seek = false;
    rt.state.wifi_expanded_ssid = None;
    rt.state.wifi_pw_focused = false;
    rt.state.wifi_error = None;
    rt.state.wifi_password.clear();
    rt.state.add_tab_search_focused = false;
    rt.state.add_tab_search.clear();
    rt.pending_pop_focus = false;
    set_popover_focusable(rt.pop_hwnd, false);
    unsafe {
        let _ = ReleaseCapture();
    }
    sync_popover_window(rt);
    maybe_schedule_bar_hide(rt);
}

fn popover_trigger_zone(kind: PopoverKind) -> HoverZone {
    match kind {
        PopoverKind::Music => HoverZone::MusicPill,
        PopoverKind::DateTime => HoverZone::DateTimePill,
        PopoverKind::Brightness => HoverZone::BrightnessPill,
        PopoverKind::Volume => HoverZone::VolumePill,
        PopoverKind::Wifi => HoverZone::WifiPill,
        PopoverKind::Battery | PopoverKind::BatteryAlert => HoverZone::BatteryPill,
        PopoverKind::SystemStats => HoverZone::SystemStatsPill,
        PopoverKind::RecycleBin => HoverZone::RecycleBinBtn,
        PopoverKind::AddTab => HoverZone::AddTabBtn,
        PopoverKind::AppPreview(id) => HoverZone::AppTab(id),
    }
}

fn cursor_in_popover_or_trigger(rt: &AppRuntime, kind: PopoverKind, pt: POINT) -> (bool, bool) {
    let in_pop = point_in_hwnd(rt.pop_hwnd, pt)
        || (rt.state.thumb_active && point_in_hwnd(rt.thumb_hwnd, pt));
    if in_pop {
        return (true, true);
    }
    let mut bar_rc = RECT::default();
    if unsafe { GetWindowRect(rt.bar_hwnd, &mut bar_rc) }.is_err() {
        return (false, false);
    }
    let bx_dip = (pt.x - bar_rc.left) as f32 / rt.dpi_scale;
    let by_dip = (pt.y - bar_rc.top) as f32 / rt.dpi_scale;
    let zone = popover_trigger_zone(kind);
    let in_trigger_bridge = rt
        .state
        .bar_hitboxes
        .iter()
        .find(|(_, z)| *z == zone)
        .map(|(r, _)| {
            let (top_pad, bot_pad) = match rt.state.settings.position {
                BarPosition::Top => (4.0, 12.0),
                BarPosition::Bottom => (12.0, 4.0),
            };
            let bridge = RectF {
                x: r.x - 3.0,
                y: r.y - top_pad,
                w: r.w + 6.0,
                h: r.h + top_pad + bot_pad,
            };
            bridge.contains(bx_dip, by_dip)
        })
        .unwrap_or(false);
    (false, in_trigger_bridge)
}

fn hit_zone_at(state: &AppState, x_dip: f32, y_dip: f32) -> HoverZone {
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

fn point_in_hwnd(hwnd: HWND, pt: POINT) -> bool {
    let mut rc = RECT::default();
    unsafe {
        if GetWindowRect(hwnd, &mut rc).is_ok() {
            return pt.x >= rc.left && pt.x <= rc.right && pt.y >= rc.top && pt.y <= rc.bottom;
        }
    }
    false
}

fn cursor_in_bar_band(rt: &AppRuntime) -> bool {
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_err() {
            return false;
        }
    }
    point_in_hwnd(rt.bar_hwnd, pt)
}

fn extract_xy(lparam: LPARAM) -> (i16, i16) {
    let x = (lparam.0 & 0xFFFF) as i16;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16;
    (x, y)
}

unsafe extern "system" fn bar_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_PAINT => {
            let _ = ValidateRect(hwnd, None);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut tme);

            let (x_px, y_px) = extract_xy(lparam);
            with_runtime(|rt| {
                rt.state.cursor_in_bar = true;
                rt.state.bar_hide_deadline = None;
                if rt.state.bar_hidden {
                    set_bar_hidden(rt, false);
                }
                let x_dip = x_px as f32 / rt.dpi_scale;
                let y_dip = y_px as f32 / rt.dpi_scale;

                let zone = hit_zone_at(&rt.state, x_dip, y_dip);
                if zone != HoverZone::RecycleBinBtn {
                    rt.state.suppress_bin_hover = false;
                }
                if rt.state.hover_zone != zone {
                    rt.state.hover_zone = zone;
                    rt.dirty_bar = true;
                }

                if rt.state.pinned_popover.is_none()
                    && rt.state.open_popover != Some(PopoverKind::BatteryAlert)
                {
                    let allow_info_hover = rt.state.settings.behavior.hover_music;
                    let allow_ctrl_hover = !rt.state.settings.behavior.click_controls;
                    let hover_pop = match zone {
                        HoverZone::AppTab(id) => {
                            let is_open = rt
                                .state
                                .open_tabs
                                .iter()
                                .find(|t| t.id == id)
                                .map(|t| t.is_open)
                                .unwrap_or(false);
                            if is_open {
                                Some(PopoverKind::AppPreview(id))
                            } else {
                                None
                            }
                        }
                        HoverZone::MusicPill
                            if allow_info_hover
                                && rt.state.media.state != MediaPlaybackState::Idle =>
                        {
                            Some(PopoverKind::Music)
                        }
                        HoverZone::RecycleBinBtn
                            if allow_info_hover && !rt.state.suppress_bin_hover =>
                        {
                            Some(PopoverKind::RecycleBin)
                        }
                        HoverZone::BrightnessPill if allow_ctrl_hover => {
                            Some(PopoverKind::Brightness)
                        }
                        HoverZone::VolumePill if allow_ctrl_hover => Some(PopoverKind::Volume),
                        HoverZone::SystemStatsPill if allow_ctrl_hover => {
                            Some(PopoverKind::SystemStats)
                        }
                        _ => None,
                    };
                    if let Some(kind) = hover_pop {
                        open_popover(rt, kind, false);
                    } else if rt.state.open_popover.is_some()
                        && !rt.state.cursor_in_popover
                        && rt.state.popover_leave_deadline.is_none()
                    {
                        rt.state.popover_leave_deadline =
                            Some(Instant::now() + Duration::from_millis(220));
                    }
                }

                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
                if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                    sync_popover_window(rt);
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_runtime(|rt| {
                rt.state.suppress_bin_hover = false;
                if rt.state.hover_zone != HoverZone::None {
                    rt.state.hover_zone = HoverZone::None;
                    rt.dirty_bar = true;
                }
                if rt.state.open_popover.is_some()
                    && rt.state.pinned_popover.is_none()
                    && rt.state.open_popover != Some(PopoverKind::BatteryAlert)
                    && !rt.state.cursor_in_popover
                {
                    rt.state.popover_leave_deadline =
                        Some(Instant::now() + Duration::from_millis(220));
                }
                // Keep Auto-Hide bar open if pointer is still inside the bar band (including transparent gaps)
                if !rt.state.bar_hidden && cursor_in_bar_band(rt) {
                    rt.state.cursor_in_bar = true;
                    rt.state.bar_hide_deadline = None;
                } else {
                    rt.state.cursor_in_bar = false;
                    maybe_schedule_bar_hide(rt);
                }
                if rt.dirty_bar {
                    redraw_bar(rt);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x_px, y_px) = extract_xy(lparam);
            with_runtime(|rt| {
                let x_dip = x_px as f32 / rt.dpi_scale;
                let y_dip = y_px as f32 / rt.dpi_scale;

                let zone = hit_zone_at(&rt.state, x_dip, y_dip);
                match zone {
                    HoverZone::StartBtn => {
                        close_popover(rt);
                        system::open_start_menu();
                    }
                    HoverZone::AppTab(id) => {
                        rt.state.active_tab_id = id;
                        if let Some(tab) = rt.state.open_tabs.iter().find(|t| t.id == id).cloned() {
                            system::focus_or_launch_app(&tab);
                        }
                        close_popover(rt);
                        rt.dirty_bar = true;
                    }
                    HoverZone::AddTabBtn => {
                        if rt.state.open_popover == Some(PopoverKind::AddTab) {
                            close_popover(rt);
                        } else {
                            open_popover(rt, PopoverKind::AddTab, true);
                        }
                    }
                    HoverZone::DateTimePill => {
                        if rt.state.open_popover == Some(PopoverKind::DateTime) {
                            close_popover(rt);
                        } else {
                            open_popover(rt, PopoverKind::DateTime, true);
                        }
                    }
                    HoverZone::MusicPill => {
                        if rt.state.media.state != MediaPlaybackState::Idle {
                            toggle_pin(rt, PopoverKind::Music);
                        }
                    }
                    HoverZone::BrightnessPill => toggle_pin(rt, PopoverKind::Brightness),
                    HoverZone::VolumePill => toggle_pin(rt, PopoverKind::Volume),
                    HoverZone::WifiPill => toggle_pin(rt, PopoverKind::Wifi),
                    HoverZone::SystemStatsPill => toggle_pin(rt, PopoverKind::SystemStats),
                    HoverZone::RecycleBinBtn => {
                        rt.state.suppress_bin_hover = true;
                        close_popover(rt);
                        system::open_recycle_bin();
                    }
                    HoverZone::SettingsBtn => {
                        rt.state.settings_open = !rt.state.settings_open;
                        close_popover(rt);
                        rt.dirty_bar = true;
                        rt.dirty_settings = true;
                    }
                    HoverZone::PinToggle => toggle_bar_pinned(rt),
                    _ => {}
                }

                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
                if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                    sync_popover_window(rt);
                }
                if rt.dirty_settings {
                    sync_settings_window(rt);
                }
            });
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let (x_px, y_px) = extract_xy(lparam);
            let mut should_quit = false;
            with_runtime(|rt| {
                let x_dip = x_px as f32 / rt.dpi_scale;
                let y_dip = y_px as f32 / rt.dpi_scale;
                if let HoverZone::AppTab(id) = hit_zone_at(&rt.state, x_dip, y_dip) {
                    rt.state.toggle_pin_tab(id);
                    rt.dirty_bar = true;
                    if rt.state.open_popover == Some(PopoverKind::AddTab) {
                        rt.dirty_pop = true;
                    }
                    redraw_bar(rt);
                    if rt.dirty_pop {
                        sync_popover_window(rt);
                    }
                } else {
                    // Only quit on Shift + Right-Click (prevents accidental quits near icons; Ctrl+Alt+Q also quits)
                    let shift = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
                    if shift {
                        should_quit = true;
                    }
                }
            });
            if should_quit {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            // Middle-click an open app icon to close it without leaving your current app
            let (x_px, y_px) = extract_xy(lparam);
            with_runtime(|rt| {
                let x_dip = x_px as f32 / rt.dpi_scale;
                let y_dip = y_px as f32 / rt.dpi_scale;
                if let HoverZone::AppTab(id) = hit_zone_at(&rt.state, x_dip, y_dip) {
                    if let Some(tab) = rt.state.open_tabs.iter().find(|t| t.id == id).cloned() {
                        system::close_app_window(&tab);
                        close_popover(rt);
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            with_runtime(|rt| {
                let up = delta > 0;
                match rt.state.hover_zone {
                    HoverZone::VolumePill => {
                        let next = if up {
                            (rt.state.audio.volume_pct + 5).min(100)
                        } else {
                            rt.state.audio.volume_pct.saturating_sub(5)
                        };
                        rt.state.audio.volume_pct = next;
                        if next > 0 {
                            rt.state.audio.muted = false;
                        }
                        audio::set_volume_pct(next);
                        rt.dirty_bar = true;
                        if rt.state.open_popover == Some(PopoverKind::Volume) {
                            rt.dirty_pop = true;
                        }
                    }
                    HoverZone::BrightnessPill => {
                        let next = if up {
                            (rt.state.brightness.level_pct + 5).min(100)
                        } else {
                            rt.state.brightness.level_pct.saturating_sub(5).max(10)
                        };
                        rt.state.brightness.level_pct = next;
                        brightness::set_brightness(next);
                        rt.dirty_bar = true;
                        if rt.state.open_popover == Some(PopoverKind::Brightness) {
                            rt.dirty_pop = true;
                        }
                    }
                    HoverZone::AppTab(_) | HoverZone::LauncherGroup => {
                        if let Some(pos) = rt
                            .state
                            .open_tabs
                            .iter()
                            .position(|t| t.id == rt.state.active_tab_id)
                        {
                            let len = rt.state.open_tabs.len();
                            let next_idx = if up {
                                (pos + len - 1) % len
                            } else {
                                (pos + 1) % len
                            };
                            let tab = rt.state.open_tabs[next_idx].clone();
                            rt.state.active_tab_id = tab.id;
                            system::focus_or_launch_app(&tab);
                            rt.dirty_bar = true;
                        }
                    }
                    _ => {}
                }
                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
                if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                    sync_popover_window(rt);
                }
            });
            LRESULT(0)
        }
        WM_TIMER => {
            with_runtime(|rt| {
                // Ctrl+Alt+Q safe exit hotkey | Ctrl+Alt+P Pin/Auto-Hide toggle
                let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
                let alt = (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
                let q = (GetAsyncKeyState(b'Q' as i32) as u16 & 0x8000) != 0;
                if ctrl && alt && q {
                    PostQuitMessage(0);
                    return;
                }
                let p_hotkey = ctrl && alt && ((GetAsyncKeyState(b'P' as i32) as u16 & 0x8000) != 0);
                if p_hotkey && !rt.was_pin_hotkey_down {
                    toggle_bar_pinned(rt);
                }
                rt.was_pin_hotkey_down = p_hotkey;

                // Close pinned popover on outside click (never while native file picker is open)
                let ldown = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
                if ldown
                    && !rt.was_lbutton_down
                    && rt.state.pinned_popover.is_some()
                    && !rt.state.picking_custom_app
                {
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    if !point_in_hwnd(rt.bar_hwnd, pt) && !point_in_hwnd(rt.pop_hwnd, pt) {
                        close_popover(rt);
                    }
                }
                rt.was_lbutton_down = ldown;

                let now = Instant::now();

                // Authoritative cursor-bounds & hover-grace check for unpinned hover modals
                // (prevents Preview / Recycle Bin / Music cards staying stuck if WM_MOUSELEAVE is missed)
                if let Some(kind) = rt.state.open_popover {
                    if kind == PopoverKind::BatteryAlert {
                        if let Some(deadline) = rt.state.bat_alert_deadline {
                            if now >= deadline {
                                close_popover(rt);
                                rt.dirty_bar = true;
                            } else {
                                rt.dirty_pop = true;
                            }
                        } else {
                            close_popover(rt);
                            rt.dirty_bar = true;
                        }
                    } else {
                        let mut pt = POINT::default();
                        if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                            let (in_pop, in_trigger_or_pop) =
                                cursor_in_popover_or_trigger(rt, kind, pt);
                            rt.state.cursor_in_popover = in_pop;

                            if rt.state.pinned_popover.is_none() {
                                let dragging = rt.state.dragging_brightness
                                    || rt.state.dragging_volume
                                    || rt.state.dragging_app_volume.is_some()
                                    || rt.state.dragging_seek;
                                if in_trigger_or_pop || dragging {
                                    rt.state.popover_leave_deadline = None;
                                } else if rt.state.popover_leave_deadline.is_none() {
                                    rt.state.popover_leave_deadline =
                                        Some(now + Duration::from_millis(200));
                                }
                            }
                        }
                    }
                } else {
                    rt.state.cursor_in_popover = false;
                }

                // Hover-grace timer for pill popovers (keeps bridge open across 6px gap)
                if let Some(deadline) = rt.state.popover_leave_deadline {
                    if now >= deadline {
                        rt.state.popover_leave_deadline = None;
                        if rt.state.pinned_popover.is_none()
                            && !rt.state.cursor_in_popover
                            && rt.state.open_popover != Some(PopoverKind::BatteryAlert)
                        {
                            close_popover(rt);
                        }
                    }
                }

                // Non-blocking initial hardware/system probe updates
                while let Ok(res) = rt.startup_rx.try_recv() {
                    match res {
                        StartupTaskResult::Audio(info) => {
                            if !rt.state.dragging_volume && rt.state.dragging_app_volume.is_none() {
                                rt.state.audio = info;
                                rt.dirty_bar = true;
                                if matches!(
                                    rt.state.open_popover,
                                    Some(PopoverKind::Volume | PopoverKind::Music)
                                ) {
                                    rt.dirty_pop = true;
                                }
                            }
                        }
                        StartupTaskResult::Brightness(pct) => {
                            if !rt.state.dragging_brightness {
                                rt.state.brightness.level_pct = pct;
                                rt.dirty_bar = true;
                                if rt.state.open_popover == Some(PopoverKind::Brightness) {
                                    rt.dirty_pop = true;
                                }
                            }
                        }
                        StartupTaskResult::Wifi(info) => {
                            if !rt.state.wifi_scanning && rt.state.wifi_connecting_ssid.is_none() {
                                rt.state.wifi = info;
                                rt.dirty_bar = true;
                                if rt.state.open_popover == Some(PopoverKind::Wifi) {
                                    rt.dirty_pop = true;
                                }
                            }
                        }
                        StartupTaskResult::Battery(info) => {
                            rt.state.battery = info;
                            rt.dirty_bar = true;
                            if rt.state.open_popover == Some(PopoverKind::Battery) {
                                rt.dirty_pop = true;
                            }
                            check_battery_alert(rt);
                        }
                        StartupTaskResult::RecycleBin(info) => {
                            rt.state.recycle_bin = info;
                            rt.dirty_bar = true;
                            if rt.state.open_popover == Some(PopoverKind::RecycleBin) {
                                rt.dirty_pop = true;
                            }
                        }
                        StartupTaskResult::OpenWindows(wins) => {
                            if rt.state.sync_open_windows(&wins) {
                                rt.dirty_bar = true;
                                if rt.state.open_popover == Some(PopoverKind::AddTab) {
                                    rt.dirty_pop = true;
                                }
                            }
                        }
                        StartupTaskResult::InstalledApps(apps) => {
                            rt.state.set_installed_apps(apps);
                            if rt.state.open_popover == Some(PopoverKind::AddTab) {
                                rt.dirty_pop = true;
                            }
                        }
                        StartupTaskResult::CustomAppPicked(maybe_path) => {
                            rt.state.picking_custom_app = false;
                            if let Some(path) = maybe_path {
                                rt.state.pin_custom_path(&path);
                                rt.dirty_bar = true;
                            }
                            if rt.state.open_popover == Some(PopoverKind::AddTab) {
                                rt.dirty_pop = true;
                            }
                        }
                    }
                }

                // Non-blocking SMTC media updates
                while let Ok(mut info) = rt.media_bridge.rx.try_recv() {
                    if rt.state.dragging_seek {
                        info.position_secs = rt.state.media.position_secs;
                    }
                    let changed = rt.state.media.state != info.state
                        || rt.state.media.title != info.title
                        || rt.state.media.source != info.source
                        || rt.state.media.position_secs != info.position_secs;
                    rt.state.media = info;
                    if changed {
                        rt.dirty_bar = true;
                        if rt.state.open_popover == Some(PopoverKind::Music) {
                            if rt.state.media.state == MediaPlaybackState::Idle {
                                close_popover(rt);
                            } else {
                                rt.dirty_pop = true;
                            }
                        }
                    }
                }

                // Non-blocking background Wi-Fi operation updates
                while let Ok(res) = rt.wifi_rx.try_recv() {
                    match res {
                        WifiTaskResult::ScanPartial(gen, info) => {
                            if gen == rt.wifi_scan_gen && rt.state.wifi.enabled {
                                rt.state.wifi = info;
                                rt.dirty_bar = true;
                                if rt.state.open_popover == Some(PopoverKind::Wifi) {
                                    rt.dirty_pop = true;
                                }
                            }
                        }
                        WifiTaskResult::Scanned(gen, info) => {
                            if gen == rt.wifi_scan_gen {
                                rt.state.wifi_scanning = false;
                                if rt.state.wifi.enabled {
                                    rt.state.wifi = info;
                                }
                                rt.dirty_bar = true;
                                if rt.state.open_popover == Some(PopoverKind::Wifi) {
                                    rt.dirty_pop = true;
                                }
                            }
                        }
                        WifiTaskResult::Polled(new_wifi) => {
                            rt.wifi_polling = false;
                            if !rt.state.wifi_scanning
                                && rt.state.wifi_connecting_ssid.is_none()
                                && (new_wifi.ssid != rt.state.wifi.ssid
                                    || new_wifi.signal_pct != rt.state.wifi.signal_pct
                                    || new_wifi.enabled != rt.state.wifi.enabled
                                    || new_wifi.networks.len() != rt.state.wifi.networks.len())
                            {
                                rt.state.wifi = new_wifi;
                                rt.dirty_bar = true;
                                if rt.state.open_popover == Some(PopoverKind::Wifi) {
                                    rt.dirty_pop = true;
                                }
                            }
                        }
                        WifiTaskResult::PowerToggled(result) => {
                            rt.state.wifi_scanning = false;
                            match result {
                                Ok(info) => {
                                    rt.state.wifi = info;
                                    rt.state.wifi_error = None;
                                }
                                Err(err) => {
                                    rt.state.wifi_error = Some(err);
                                }
                            }
                            rt.dirty_bar = true;
                            if rt.state.open_popover == Some(PopoverKind::Wifi) {
                                rt.dirty_pop = true;
                            }
                        }
                        WifiTaskResult::Connected(_ssid, result, fallback_info) => {
                            rt.state.wifi_connecting_ssid = None;
                            match result {
                                Ok(info) => {
                                    rt.state.wifi = info;
                                    rt.state.wifi_expanded_ssid = None;
                                    rt.state.wifi_password.clear();
                                    rt.state.wifi_pw_focused = false;
                                    rt.state.wifi_error = None;
                                    set_popover_focusable(rt.pop_hwnd, false);
                                }
                                Err(err) => {
                                    rt.state.wifi_error = Some(err);
                                    if let Some(info) = fallback_info {
                                        rt.state.wifi = info;
                                    }
                                }
                            }
                            rt.dirty_bar = true;
                            if rt.state.open_popover == Some(PopoverKind::Wifi) {
                                rt.dirty_pop = true;
                            }
                        }
                        WifiTaskResult::Disconnected(info) | WifiTaskResult::Forgot(info) => {
                            rt.state.wifi = info;
                            rt.state.wifi_expanded_ssid = None;
                            rt.state.wifi_connecting_ssid = None;
                            rt.dirty_bar = true;
                            if rt.state.open_popover == Some(PopoverKind::Wifi) {
                                rt.dirty_pop = true;
                            }
                        }
                    }
                }

                // Auto-hide timer & cursor-band guard when unpinned
                if !rt.state.bar_pinned && !rt.state.bar_hidden && !rt.state.fullscreen_suppressed {
                    if cursor_in_bar_band(rt) {
                        rt.state.cursor_in_bar = true;
                        rt.state.bar_hide_deadline = None;
                    } else {
                        rt.state.cursor_in_bar = false;
                        maybe_schedule_bar_hide(rt);
                    }
                }
                if let Some(deadline) = rt.state.bar_hide_deadline {
                    if now >= deadline {
                        rt.state.bar_hide_deadline = None;
                        if !rt.state.bar_pinned
                            && !rt.state.cursor_in_bar
                            && !rt.state.cursor_in_popover
                            && matches!(rt.state.open_popover, None | Some(PopoverKind::BatteryAlert))
                            && !cursor_in_bar_band(rt)
                        {
                            set_bar_hidden(rt, true);
                        }
                    }
                }

                // Animate equalizer only when Playing and visible
                if rt.state.media.state == MediaPlaybackState::Playing
                    && !rt.state.bar_hidden
                    && !rt.state.fullscreen_suppressed
                {
                    rt.state.eq_phase += 0.35;
                    rt.dirty_bar = true;
                }

                // Refresh clock, open windows, fullscreen suppression, audio, battery, wifi
                rt.tick_counter = rt.tick_counter.wrapping_add(1);
                if rt.tick_counter % 10 == 0
                    && ((rt.state.open_popover == Some(PopoverKind::AddTab)
                        && rt.state.add_tab_search_focused)
                        || (rt.state.open_popover == Some(PopoverKind::Wifi)
                            && rt.state.wifi_pw_focused))
                {
                    rt.state.caret_visible = !rt.state.caret_visible;
                    rt.dirty_pop = true;
                }
                if rt.tick_counter % 8 == 0 {
                    let fs = if rt.state.settings.behavior.fullscreen_hide {
                        system::is_foreground_fullscreen(
                            rt.bar_hwnd,
                            rt.pop_hwnd,
                            rt.settings_hwnd,
                        )
                    } else {
                        false
                    };
                    apply_fullscreen_suppression(rt, fs);

                    if !rt.state.bar_hidden && !rt.state.fullscreen_suppressed {
                        if rt.state.sync_open_windows(&system::scan_open_windows()) {
                            rt.dirty_bar = true;
                            if rt.state.open_popover == Some(PopoverKind::AddTab) {
                                rt.dirty_pop = true;
                            }
                        }
                    }
                }
                if rt.tick_counter % 20 == 0 {
                    let new_stats = rt.sys_sampler.sample();
                    if new_stats.cpu_pct != rt.state.sys_stats.cpu_pct
                        || new_stats.ram_pct != rt.state.sys_stats.ram_pct
                        || new_stats.net_down_bps != rt.state.sys_stats.net_down_bps
                        || new_stats.net_up_bps != rt.state.sys_stats.net_up_bps
                    {
                        rt.state.sys_stats = new_stats;
                        rt.dirty_bar = true;
                        if rt.state.open_popover == Some(PopoverKind::SystemStats) {
                            rt.dirty_pop = true;
                        }
                    }
                }
                if rt.tick_counter % 20 == 0
                    && rt.tick_counter % 40 != 0
                    && matches!(rt.state.open_popover, Some(PopoverKind::Volume | PopoverKind::Music))
                    && !rt.state.dragging_volume
                    && rt.state.dragging_app_volume.is_none()
                {
                    let new_audio = audio::read_audio();
                    if new_audio.volume_pct != rt.state.audio.volume_pct
                        || new_audio.muted != rt.state.audio.muted
                        || new_audio.sessions != rt.state.audio.sessions
                    {
                        rt.state.audio = new_audio;
                        rt.dirty_bar = true;
                        rt.dirty_pop = true;
                    }
                }
                if rt.tick_counter % 40 == 0 {
                    let (t, d, y, m, day) =
                        system::read_local_datetime(rt.state.settings.behavior.clock_24h);
                    if rt.state.time_str != t || rt.state.date_str != d {
                        rt.state.time_str = t;
                        rt.state.date_str = d;
                        rt.state.today_year = y;
                        rt.state.today_month = m;
                        rt.state.today_day = day;
                        rt.dirty_bar = true;
                    }
                    if !rt.state.dragging_volume && rt.state.dragging_app_volume.is_none() {
                        let new_audio = audio::read_audio();
                        if new_audio.volume_pct != rt.state.audio.volume_pct
                            || new_audio.muted != rt.state.audio.muted
                            || new_audio.sessions != rt.state.audio.sessions
                        {
                            rt.state.audio = new_audio;
                            rt.dirty_bar = true;
                            if matches!(
                                rt.state.open_popover,
                                Some(PopoverKind::Volume | PopoverKind::Music)
                            ) {
                                rt.dirty_pop = true;
                            }
                        }
                    }
                    let new_bat = system::read_battery(rt.state.battery.power_mode);
                    if new_bat.percent != rt.state.battery.percent
                        || new_bat.charging != rt.state.battery.charging
                        || new_bat.has_battery != rt.state.battery.has_battery
                    {
                        rt.state.battery = new_bat;
                        rt.dirty_bar = true;
                        if rt.state.open_popover == Some(PopoverKind::Battery) {
                            rt.dirty_pop = true;
                        }
                        check_battery_alert(rt);
                    }
                    let new_rb = system::read_recycle_bin();
                    if new_rb.items != rt.state.recycle_bin.items
                        || new_rb.size_bytes != rt.state.recycle_bin.size_bytes
                    {
                        rt.state.recycle_bin = new_rb;
                        rt.dirty_bar = true;
                        if rt.state.open_popover == Some(PopoverKind::RecycleBin) {
                            rt.dirty_pop = true;
                        }
                    }
                    // Self-heal AppBar registration after Windows logon races or Explorer restarts
                    if rt.state.bar_pinned
                        && !rt.state.bar_hidden
                        && !rt.state.fullscreen_suppressed
                        && (!rt.appbar_registered || !appbar_work_area_reserved(rt))
                    {
                        ensure_appbar_removed(rt);
                        let top = ensure_appbar_registered(rt);
                        let new_y = visible_bar_y_px(rt, Some(top));
                        if new_y != rt.bar_y_px {
                            rt.bar_y_px = new_y;
                            let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
                            let _ = SetWindowPos(
                                rt.bar_hwnd,
                                HWND_TOPMOST,
                                0,
                                rt.bar_y_px,
                                rt.screen_w_px,
                                bar_h_px,
                                SWP_NOACTIVATE,
                            );
                            rt.dirty_bar = true;
                        }
                    }
                    // Refresh Wi-Fi every 6s off the UI thread (avoid resetting active scan/connect UI)
                    if rt.tick_counter % 120 == 0
                        && !rt.wifi_polling
                        && !rt.state.wifi_scanning
                        && rt.state.wifi_connecting_ssid.is_none()
                    {
                        rt.wifi_polling = true;
                        let tx = rt.wifi_tx.clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(WifiTaskResult::Polled(system::read_wifi()));
                        });
                    }
                }

                // Retry a pending armed low-battery alert once fullscreen or pinned popovers clear
                if rt.state.bat_alert_armed
                    && rt.state.battery.has_battery
                    && !rt.state.battery.charging
                    && rt.state.settings.behavior.battery_alert_pct > 0
                    && rt.state.battery.percent <= rt.state.settings.behavior.battery_alert_pct
                    && !rt.state.fullscreen_suppressed
                    && rt.state.pinned_popover.is_none()
                    && rt.state.open_popover != Some(PopoverKind::BatteryAlert)
                {
                    check_battery_alert(rt);
                }

                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
                if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                    sync_popover_window(rt);
                }
                if rt.dirty_settings {
                    sync_settings_window(rt);
                }
            });
            LRESULT(0)
        }
        WM_APPBAR_CALLBACK => {
            let notify = wparam.0 as u32;
            if notify == ABN_FULLSCREENAPP {
                let entering_fs = lparam.0 != 0;
                with_runtime(|rt| {
                    let fs = entering_fs && rt.state.settings.behavior.fullscreen_hide;
                    apply_fullscreen_suppression(rt, fs);
                    if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                        redraw_bar(rt);
                    }
                });
            } else if notify == ABN_POSCHANGED {
                with_runtime(|rt| {
                    let w_px = GetSystemMetrics(SM_CXSCREEN);
                    let h_px = GetSystemMetrics(SM_CYSCREEN);
                    rt.screen_w_px = w_px;
                    rt.screen_h_px = h_px;
                    if rt.state.fullscreen_suppressed {
                        return;
                    }
                    if rt.appbar_registered && !rt.state.bar_hidden {
                        let reserved_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
                        let top = set_appbar_pos(
                            hwnd,
                            rt.state.settings.position,
                            w_px,
                            h_px,
                            reserved_h_px,
                        );
                        rt.bar_y_px = visible_bar_y_px(rt, Some(top));
                        let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
                        rt.bar_canvas.ensure_size(w_px, bar_h_px);
                        let _ = SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            0,
                            rt.bar_y_px,
                            w_px,
                            bar_h_px,
                            SWP_NOACTIVATE,
                        );
                        redraw_bar(rt);
                    } else if rt.state.bar_hidden {
                        set_bar_hidden(rt, true);
                    }
                });
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            with_runtime(|rt| {
                let w_px = GetSystemMetrics(SM_CXSCREEN);
                let h_px = GetSystemMetrics(SM_CYSCREEN);
                rt.screen_w_px = w_px;
                rt.screen_h_px = h_px;
                if !rt.state.fullscreen_suppressed {
                    set_bar_hidden(rt, rt.state.bar_hidden);
                }
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            with_runtime(|rt| hide_thumb_window(rt));
            remove_appbar(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => {
            let tc = TASKBAR_CREATED_MSG.load(Ordering::Relaxed);
            if tc != 0 && msg == tc {
                with_runtime(|rt| {
                    rt.appbar_registered = false;
                    if !rt.state.fullscreen_suppressed && !rt.state.bar_hidden {
                        let top = ensure_appbar_registered(rt);
                        rt.bar_y_px = visible_bar_y_px(rt, Some(top));
                        let bar_h_px = (BAR_HEIGHT_DIP * rt.dpi_scale).round() as i32;
                        let _ = SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            0,
                            rt.bar_y_px,
                            rt.screen_w_px,
                            bar_h_px,
                            SWP_NOACTIVATE,
                        );
                        redraw_bar(rt);
                    }
                });
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
    }
}

unsafe extern "system" fn thumb_wnd_proc(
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

fn apply_fullscreen_suppression(rt: &mut AppRuntime, fs: bool) {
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

fn toggle_pin(rt: &mut AppRuntime, kind: PopoverKind) {
    if rt.state.pinned_popover == Some(kind) {
        close_popover(rt);
    } else {
        open_popover(rt, kind, true);
    }
}

unsafe extern "system" fn pop_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE => {
            with_runtime(|rt| close_popover(rt));
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            with_runtime(|rt| {
                rt.state.dragging_brightness = false;
                rt.state.dragging_volume = false;
                rt.state.dragging_app_volume = None;
                rt.state.dragging_seek = false;
            });
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => {
            let mut allow_act = false;
            with_runtime(|rt| {
                allow_act = (rt.state.open_popover == Some(PopoverKind::Wifi)
                    && rt.state.wifi_pw_focused)
                    || (rt.state.open_popover == Some(PopoverKind::AddTab)
                        && rt.state.add_tab_search_focused);
            });
            LRESULT(if allow_act { MA_ACTIVATE } else { MA_NOACTIVATE } as isize)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            if ctrl && vk == b'V' as u32 {
                with_runtime(|rt| {
                    if rt.state.open_popover == Some(PopoverKind::Wifi)
                        && rt.state.wifi_pw_focused
                    {
                        if let Some(clip) = read_clipboard_text(hwnd) {
                            for ch in clip.chars() {
                                if !ch.is_control()
                                    && rt.state.wifi_password.chars().count() < 63
                                {
                                    rt.state.wifi_password.push(ch);
                                }
                            }
                            rt.state.wifi_error = None;
                            rt.dirty_pop = true;
                            sync_popover_window(rt);
                        }
                    } else if rt.state.open_popover == Some(PopoverKind::AddTab)
                        && rt.state.add_tab_search_focused
                    {
                        if let Some(clip) = read_clipboard_text(hwnd) {
                            for ch in clip.chars() {
                                if !ch.is_control()
                                    && rt.state.add_tab_search.chars().count() < 48
                                {
                                    rt.state.add_tab_search.push(ch);
                                }
                            }
                            rt.state.add_tab_scroll_y = 0.0;
                            rt.dirty_pop = true;
                            sync_popover_window(rt);
                        }
                    }
                });
            }
            LRESULT(0)
        }
        WM_CHAR => {
            let ch_code = wparam.0 as u32;
            with_runtime(|rt| {
                if rt.state.open_popover == Some(PopoverKind::Wifi) && rt.state.wifi_pw_focused {
                    if ch_code == 0x0D {
                        submit_wifi_password(rt);
                    } else if ch_code == 0x1B {
                        rt.state.wifi_expanded_ssid = None;
                        rt.state.wifi_pw_focused = false;
                        rt.state.wifi_error = None;
                        rt.state.wifi_password.clear();
                        set_popover_focusable(rt.pop_hwnd, false);
                        rt.dirty_pop = true;
                    } else if ch_code == 0x08 {
                        rt.state.wifi_password.pop();
                        rt.state.wifi_error = None;
                        rt.state.caret_visible = true;
                        rt.dirty_pop = true;
                    } else if let Some(ch) = char::from_u32(ch_code) {
                        if !ch.is_control() && rt.state.wifi_password.chars().count() < 63 {
                            rt.state.wifi_password.push(ch);
                            rt.state.wifi_error = None;
                            rt.state.caret_visible = true;
                            rt.dirty_pop = true;
                        }
                    }
                    if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                        redraw_bar(rt);
                    }
                    if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                        sync_popover_window(rt);
                    }
                } else if rt.state.open_popover == Some(PopoverKind::AddTab)
                    && rt.state.add_tab_search_focused
                {
                    if ch_code == 0x1B {
                        if !rt.state.add_tab_search.is_empty() {
                            rt.state.add_tab_search.clear();
                            rt.state.add_tab_scroll_y = 0.0;
                            rt.dirty_pop = true;
                        } else {
                            close_popover(rt);
                        }
                    } else if ch_code == 0x08 {
                        rt.state.add_tab_search.pop();
                        rt.state.add_tab_scroll_y = 0.0;
                        rt.state.caret_visible = true;
                        rt.dirty_pop = true;
                    } else if let Some(ch) = char::from_u32(ch_code) {
                        if !ch.is_control() && rt.state.add_tab_search.chars().count() < 48 {
                            rt.state.add_tab_search.push(ch);
                            rt.state.add_tab_scroll_y = 0.0;
                            rt.state.caret_visible = true;
                            rt.dirty_pop = true;
                        }
                    }
                    if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                        sync_popover_window(rt);
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as f32;
            with_runtime(|rt| {
                if rt.state.open_popover == Some(PopoverKind::Wifi) {
                    rt.state.wifi_scroll_y = (rt.state.wifi_scroll_y - (delta / 120.0) * 38.0).max(0.0);
                    rt.dirty_pop = true;
                    sync_popover_window(rt);
                } else if rt.state.open_popover == Some(PopoverKind::AddTab) {
                    rt.state.add_tab_scroll_y = (rt.state.add_tab_scroll_y - (delta / 120.0) * 44.0).max(0.0);
                    rt.dirty_pop = true;
                    sync_popover_window(rt);
                }
            });
            LRESULT(0)
        }
        WM_PAINT => {
            let _ = ValidateRect(hwnd, None);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut tme);

            let (x_px, _) = extract_xy(lparam);
            with_runtime(|rt| {
                rt.state.cursor_in_popover = true;
                rt.state.popover_leave_deadline = None;
                rt.state.bar_hide_deadline = None;

                let x_dip = x_px as f32 / rt.dpi_scale;
                if rt.state.dragging_brightness {
                    apply_slider_x(rt, PopoverAction::BrightnessSlider, x_dip);
                } else if rt.state.dragging_volume {
                    apply_slider_x(rt, PopoverAction::VolumeSlider, x_dip);
                } else if let Some(idx) = rt.state.dragging_app_volume {
                    apply_slider_x(rt, PopoverAction::AppVolumeSlider(idx), x_dip);
                } else if rt.state.dragging_seek {
                    apply_slider_x(rt, PopoverAction::MediaSeekBar, x_dip);
                }

                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
                if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                    sync_popover_window(rt);
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_runtime(|rt| {
                rt.state.cursor_in_popover = false;
                let lbtn_down = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
                if !lbtn_down {
                    rt.state.dragging_brightness = false;
                    rt.state.dragging_volume = false;
                    rt.state.dragging_app_volume = None;
                    rt.state.dragging_seek = false;
                }
                let dragging = rt.state.dragging_brightness
                    || rt.state.dragging_volume
                    || rt.state.dragging_app_volume.is_some()
                    || rt.state.dragging_seek;
                if !dragging
                    && rt.state.open_popover.is_some()
                    && rt.state.pinned_popover.is_none()
                {
                    let mut pt = POINT::default();
                    let in_trigger = rt
                        .state
                        .open_popover
                        .and_then(|kind| {
                            unsafe { GetCursorPos(&mut pt) }.ok().map(|_| {
                                cursor_in_popover_or_trigger(rt, kind, pt).1
                            })
                        })
                        .unwrap_or(false);
                    if !in_trigger {
                        rt.state.popover_leave_deadline =
                            Some(Instant::now() + Duration::from_millis(200));
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x_px, y_px) = extract_xy(lparam);
            with_runtime(|rt| {
                let x_dip = x_px as f32 / rt.dpi_scale;
                let y_dip = y_px as f32 / rt.dpi_scale;
                let clicked = rt
                    .state
                    .popover_actions
                    .iter()
                    .find(|a| a.rect.contains(x_dip, y_dip))
                    .map(|a| a.action);

                if let Some(action) = clicked {
                    handle_popover_action(rt, action, x_dip);
                }
                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
                if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                    sync_popover_window(rt);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            with_runtime(|rt| {
                let was_seek = rt.state.dragging_seek;
                let was_dragging = rt.state.dragging_brightness
                    || rt.state.dragging_volume
                    || rt.state.dragging_app_volume.is_some()
                    || was_seek;
                rt.state.dragging_brightness = false;
                rt.state.dragging_volume = false;
                rt.state.dragging_app_volume = None;
                rt.state.dragging_seek = false;
                if was_seek && rt.state.media.duration_secs > 0 {
                    let _ = rt
                        .media_bridge
                        .tx
                        .send(MediaCommand::Seek(rt.state.media.source, rt.state.media.position_secs));
                }
                if was_dragging {
                    let _ = ReleaseCapture();
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    if !point_in_hwnd(rt.pop_hwnd, pt)
                        && !point_in_hwnd(rt.bar_hwnd, pt)
                        && rt.state.open_popover.is_some()
                        && rt.state.pinned_popover.is_none()
                    {
                        rt.state.cursor_in_popover = false;
                        rt.state.popover_leave_deadline =
                            Some(Instant::now() + Duration::from_millis(220));
                    }
                }
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn apply_slider_x(rt: &mut AppRuntime, action: PopoverAction, x_dip: f32) {
    let Some(rect) = rt
        .state
        .popover_actions
        .iter()
        .find(|a| a.action == action)
        .map(|a| a.rect.clone())
    else {
        return;
    };
    let frac = ((x_dip - rect.x) / rect.w).clamp(0.0, 1.0);
    match action {
        PopoverAction::BrightnessSlider => {
            let val = (10.0 + frac * 90.0).round() as u32;
            if val != rt.state.brightness.level_pct {
                rt.state.brightness.level_pct = val;
                brightness::set_brightness(val);
                rt.dirty_bar = true;
                rt.dirty_pop = true;
            }
        }
        PopoverAction::VolumeSlider => {
            let val = (frac * 100.0).round() as u32;
            if val != rt.state.audio.volume_pct {
                rt.state.audio.volume_pct = val;
                if val > 0 {
                    rt.state.audio.muted = false;
                }
                audio::set_volume_pct(val);
                rt.dirty_bar = true;
                rt.dirty_pop = true;
            }
        }
        PopoverAction::AppVolumeSlider(idx) => {
            let val = (frac * 100.0).round() as u32;
            if let Some(sess) = rt.state.audio.sessions.get_mut(idx) {
                if val != sess.volume_pct || (val > 0 && sess.muted) {
                    sess.volume_pct = val;
                    if val > 0 {
                        sess.muted = false;
                    }
                    let exe = sess.exe_name.clone();
                    audio::set_app_volume_pct(&exe, val);
                    rt.dirty_pop = true;
                }
            }
        }
        PopoverAction::MediaSeekBar => {
            if rt.state.media.duration_secs > 0 {
                let target_secs = (frac * rt.state.media.duration_secs as f32).round() as u64;
                if target_secs != rt.state.media.position_secs {
                    rt.state.media.position_secs = target_secs;
                    rt.dirty_pop = true;
                }
            }
        }
        _ => {}
    }
}

fn handle_popover_action(rt: &mut AppRuntime, action: PopoverAction, x_dip: f32) {
    match action {
        PopoverAction::SourceSpotify => {
            let _ = rt
                .media_bridge
                .tx
                .send(MediaCommand::SetPreferredSource(MediaSource::Spotify));
            rt.state.media.source = MediaSource::Spotify;
            rt.state.audio = audio::read_audio();
            rt.dirty_pop = true;
        }
        PopoverAction::SourceSystem => {
            let _ = rt
                .media_bridge
                .tx
                .send(MediaCommand::SetPreferredSource(MediaSource::System));
            rt.state.media.source = MediaSource::System;
            rt.state.audio = audio::read_audio();
            rt.dirty_pop = true;
        }
        PopoverAction::MediaPlayPause => {
            let _ = rt
                .media_bridge
                .tx
                .send(MediaCommand::PlayPause(rt.state.media.source));
            let _ = rt.media_bridge.tx.send(MediaCommand::RefreshNow);
        }
        PopoverAction::MediaNext => {
            let _ = rt
                .media_bridge
                .tx
                .send(MediaCommand::Next(rt.state.media.source));
        }
        PopoverAction::MediaPrev => {
            let _ = rt
                .media_bridge
                .tx
                .send(MediaCommand::Previous(rt.state.media.source));
        }
        PopoverAction::MediaSeekBar => {
            rt.state.dragging_seek = true;
            unsafe {
                let _ = SetCapture(rt.pop_hwnd);
            }
            apply_slider_x(rt, PopoverAction::MediaSeekBar, x_dip);
        }
        PopoverAction::BrightnessSlider => {
            rt.state.dragging_brightness = true;
            unsafe {
                let _ = SetCapture(rt.pop_hwnd);
            }
            apply_slider_x(rt, PopoverAction::BrightnessSlider, x_dip);
        }
        PopoverAction::ToggleNightLight => {
            let target = !rt.state.brightness.night_light;
            if brightness::set_night_light(target) {
                rt.state.brightness.night_light = target;
            } else {
                rt.state.brightness.night_light = brightness::read_night_light();
            }
            rt.dirty_pop = true;
        }
        PopoverAction::VolumeSlider => {
            rt.state.dragging_volume = true;
            unsafe {
                let _ = SetCapture(rt.pop_hwnd);
            }
            apply_slider_x(rt, PopoverAction::VolumeSlider, x_dip);
        }
        PopoverAction::ToggleMute => {
            rt.state.audio.muted = !rt.state.audio.muted;
            audio::set_mute(rt.state.audio.muted);
            rt.dirty_bar = true;
            rt.dirty_pop = true;
        }
        PopoverAction::AppVolumeSlider(idx) => {
            rt.state.dragging_app_volume = Some(idx);
            unsafe {
                let _ = SetCapture(rt.pop_hwnd);
            }
            apply_slider_x(rt, PopoverAction::AppVolumeSlider(idx), x_dip);
        }
        PopoverAction::ToggleAppMute(idx) => {
            if let Some(sess) = rt.state.audio.sessions.get_mut(idx) {
                sess.muted = !sess.muted;
                let muted = sess.muted;
                let exe = sess.exe_name.clone();
                audio::set_app_mute(&exe, muted);
                rt.dirty_pop = true;
            }
        }
        PopoverAction::SetPowerMode(mode) => {
            rt.state.battery.power_mode = mode;
            system::set_power_mode(mode);
            if rt.state.open_popover == Some(PopoverKind::BatteryAlert) {
                close_popover(rt);
                rt.dirty_bar = true;
            } else {
                rt.dirty_pop = true;
            }
        }
        PopoverAction::ToggleWifiPower => {
            let target_on = !rt.state.wifi.enabled;
            rt.wifi_scan_gen = rt.wifi_scan_gen.wrapping_add(1);
            rt.state.wifi_scanning = false;
            rt.state.wifi.enabled = target_on;
            rt.state.wifi_expanded_ssid = None;
            rt.state.wifi_pw_focused = false;
            rt.state.wifi_error = None;
            rt.state.wifi_scroll_y = 0.0;
            rt.state.wifi_password.clear();
            set_popover_focusable(rt.pop_hwnd, false);
            if !target_on {
                rt.state.wifi.ssid = "Off".to_string();
                rt.state.wifi.signal_pct = 0;
                rt.state.wifi.networks.clear();
            } else {
                rt.state.wifi.ssid = "Turning On...".to_string();
                rt.state.wifi_scanning = true;
            }
            rt.dirty_bar = true;
            rt.dirty_pop = true;
            let tx = rt.wifi_tx.clone();
            std::thread::spawn(move || {
                let res = system::set_wifi_enabled(target_on).map(|_| system::read_wifi());
                let _ = tx.send(WifiTaskResult::PowerToggled(res));
            });
        }
        PopoverAction::RefreshWifiScan => {
            if rt.state.wifi.enabled {
                start_wifi_scan(rt);
                rt.dirty_pop = true;
            }
        }
        PopoverAction::SelectWifiNetwork(idx) => {
            if let Some(net) = rt.state.wifi.networks.get(idx).cloned() {
                if rt.state.wifi_connecting_ssid.is_some() {
                    return;
                }
                rt.state.wifi_error = None;
                if net.connected {
                    if rt.state.wifi_expanded_ssid.as_deref() == Some(&net.ssid) {
                        rt.state.wifi_expanded_ssid = None;
                    } else {
                        rt.state.wifi_expanded_ssid = Some(net.ssid);
                    }
                    rt.state.wifi_pw_focused = false;
                    set_popover_focusable(rt.pop_hwnd, false);
                    rt.dirty_pop = true;
                } else if net.saved || !net.secured {
                    rt.state.wifi_expanded_ssid = None;
                    rt.state.wifi_pw_focused = false;
                    set_popover_focusable(rt.pop_hwnd, false);
                    rt.state.wifi_connecting_ssid = Some(net.ssid.clone());
                    rt.dirty_bar = true;
                    rt.dirty_pop = true;
                    let tx = rt.wifi_tx.clone();
                    let auto_conn = rt.state.wifi_auto_connect;
                    std::thread::spawn(move || {
                        let ssid = net.ssid.clone();
                        match system::connect_wifi_network(&net, None, auto_conn) {
                            Ok(()) => {
                                let _ = tx.send(WifiTaskResult::Connected(
                                    ssid,
                                    Ok(system::read_wifi()),
                                    None,
                                ));
                            }
                            Err(err) => {
                                let _ = tx.send(WifiTaskResult::Connected(
                                    ssid,
                                    Err(err),
                                    Some(system::read_wifi()),
                                ));
                            }
                        }
                    });
                } else {
                    if rt.state.wifi_expanded_ssid.as_deref() == Some(&net.ssid) {
                        rt.state.wifi_expanded_ssid = None;
                        rt.state.wifi_pw_focused = false;
                        rt.state.wifi_password.clear();
                        set_popover_focusable(rt.pop_hwnd, false);
                    } else {
                        rt.state.wifi_expanded_ssid = Some(net.ssid);
                        rt.state.wifi_password.clear();
                        rt.state.wifi_pw_visible = false;
                        rt.state.wifi_pw_focused = true;
                        rt.pending_pop_focus = true;
                        set_popover_focusable(rt.pop_hwnd, true);
                    }
                    rt.dirty_pop = true;
                }
            }
        }
        PopoverAction::FocusWifiPassword => {
            rt.state.wifi_pw_focused = true;
            rt.state.caret_visible = true;
            rt.pending_pop_focus = true;
            set_popover_focusable(rt.pop_hwnd, true);
            rt.dirty_pop = true;
        }
        PopoverAction::ToggleWifiPasswordVisible => {
            rt.state.wifi_pw_visible = !rt.state.wifi_pw_visible;
            rt.state.wifi_pw_focused = true;
            rt.pending_pop_focus = true;
            set_popover_focusable(rt.pop_hwnd, true);
            rt.dirty_pop = true;
        }
        PopoverAction::ToggleWifiAutoConnect => {
            rt.state.wifi_auto_connect = !rt.state.wifi_auto_connect;
            rt.dirty_pop = true;
        }
        PopoverAction::SubmitWifiPassword => {
            submit_wifi_password(rt);
        }
        PopoverAction::CancelWifiDrawer => {
            rt.state.wifi_expanded_ssid = None;
            rt.state.wifi_pw_focused = false;
            rt.state.wifi_error = None;
            rt.state.wifi_password.clear();
            set_popover_focusable(rt.pop_hwnd, false);
            rt.dirty_pop = true;
        }
        PopoverAction::DisconnectWifi => {
            rt.state.wifi_expanded_ssid = None;
            rt.state.wifi_connecting_ssid = None;
            rt.dirty_bar = true;
            rt.dirty_pop = true;
            let tx = rt.wifi_tx.clone();
            std::thread::spawn(move || {
                let _ = system::disconnect_wifi();
                std::thread::sleep(Duration::from_millis(250));
                let _ = tx.send(WifiTaskResult::Disconnected(system::read_wifi()));
            });
        }
        PopoverAction::ForgetWifi => {
            let ssid = rt.state.wifi.ssid.clone();
            let prof = rt
                .state
                .wifi
                .networks
                .iter()
                .find(|n| n.ssid == ssid)
                .map(|n| n.profile_name.clone())
                .unwrap_or_else(|| ssid.clone());
            rt.state.wifi_expanded_ssid = None;
            rt.dirty_bar = true;
            rt.dirty_pop = true;
            let tx = rt.wifi_tx.clone();
            std::thread::spawn(move || {
                let _ = system::forget_wifi(&prof, &ssid);
                std::thread::sleep(Duration::from_millis(250));
                let _ = tx.send(WifiTaskResult::Forgot(system::read_wifi()));
            });
        }
        PopoverAction::OpenRecycleBin => {
            system::open_recycle_bin();
            close_popover(rt);
        }
        PopoverAction::EmptyRecycleBin => {
            close_popover(rt);
            let tx = rt.startup_tx.clone();
            std::thread::spawn(move || {
                system::empty_recycle_bin();
                let _ = tx.send(StartupTaskResult::RecycleBin(system::read_recycle_bin()));
            });
        }
        PopoverAction::TogglePinTab(id) => {
            rt.state.toggle_pin_tab(id);
            rt.dirty_bar = true;
            rt.dirty_pop = true;
        }
        PopoverAction::PinInstalledApp(idx) => {
            rt.state.pin_installed_app(idx);
            rt.dirty_bar = true;
            rt.dirty_pop = true;
        }
        PopoverAction::AddTabFilterSelect(f) => {
            rt.state.add_tab_filter = f;
            rt.state.add_tab_scroll_y = 0.0;
            rt.dirty_pop = true;
        }
        PopoverAction::FocusAddTabSearch => {
            rt.state.add_tab_search_focused = true;
            rt.state.caret_visible = true;
            rt.pending_pop_focus = true;
            set_popover_focusable(rt.pop_hwnd, true);
            rt.dirty_pop = true;
        }
        PopoverAction::ClearAddTabSearch => {
            rt.state.add_tab_search.clear();
            rt.state.add_tab_scroll_y = 0.0;
            rt.state.add_tab_search_focused = true;
            rt.state.caret_visible = true;
            rt.pending_pop_focus = true;
            set_popover_focusable(rt.pop_hwnd, true);
            rt.dirty_pop = true;
        }
        PopoverAction::BrowseCustomApp => {
            if !rt.state.picking_custom_app {
                rt.state.picking_custom_app = true;
                rt.dirty_pop = true;
                let tx = rt.startup_tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(StartupTaskResult::CustomAppPicked(
                        system::pick_custom_app_file(),
                    ));
                });
            }
        }
        PopoverAction::FocusOrLaunchApp(id) => {
            if let Some(tab) = rt.state.open_tabs.iter().find(|t| t.id == id).cloned() {
                rt.state.active_tab_id = id;
                system::focus_or_launch_app(&tab);
            }
            close_popover(rt);
            rt.dirty_bar = true;
        }
        PopoverAction::CloseApp(id) => {
            if let Some(tab) = rt.state.open_tabs.iter().find(|t| t.id == id).cloned() {
                system::close_app_window(&tab);
            }
            close_popover(rt);
            rt.dirty_bar = true;
        }
        PopoverAction::CalendarPrevMonth => {
            if rt.state.cal_month == 1 {
                rt.state.cal_month = 12;
                rt.state.cal_year -= 1;
            } else {
                rt.state.cal_month -= 1;
            }
            rt.dirty_pop = true;
        }
        PopoverAction::CalendarNextMonth => {
            if rt.state.cal_month == 12 {
                rt.state.cal_month = 1;
                rt.state.cal_year += 1;
            } else {
                rt.state.cal_month += 1;
            }
            rt.dirty_pop = true;
        }
        PopoverAction::CalendarToday => {
            rt.state.cal_year = rt.state.today_year;
            rt.state.cal_month = rt.state.today_month;
            rt.dirty_pop = true;
        }
        PopoverAction::SettingsPickClockFormat(is_24) => {
            apply_clock_format(rt, is_24);
        }
        _ => {}
    }
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE => {
            with_runtime(|rt| {
                rt.state.settings_open = false;
                rt.state.dragging_settings_radius = false;
                rt.state.save_settings();
                rt.dirty_settings = true;
                rt.dirty_bar = true;
                sync_settings_window(rt);
                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
            });
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if (wparam.0 as u32) == 0x1B {
                with_runtime(|rt| {
                    rt.state.settings_open = false;
                    rt.state.dragging_settings_radius = false;
                    rt.state.save_settings();
                    rt.dirty_settings = true;
                    rt.dirty_bar = true;
                    sync_settings_window(rt);
                    if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                        redraw_bar(rt);
                    }
                });
            }
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            with_runtime(|rt| {
                if rt.state.dragging_settings_radius {
                    rt.state.dragging_settings_radius = false;
                    rt.state.save_settings();
                }
            });
            LRESULT(0)
        }
        WM_PAINT => {
            let _ = ValidateRect(hwnd, None);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x_px, _) = extract_xy(lparam);
            with_runtime(|rt| {
                let x_dip = x_px as f32 / rt.dpi_scale;
                if rt.state.dragging_settings_radius {
                    apply_settings_slider_x(rt, PopoverAction::SettingsRadiusSlider, x_dip);
                }
                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
                if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                    sync_popover_window(rt);
                }
                if rt.dirty_settings {
                    sync_settings_window(rt);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x_px, y_px) = extract_xy(lparam);
            let mut start_window_drag = false;
            with_runtime(|rt| {
                let x_dip = x_px as f32 / rt.dpi_scale;
                let y_dip = y_px as f32 / rt.dpi_scale;
                let clicked = rt
                    .state
                    .settings_actions
                    .iter()
                    .find(|a| a.rect.contains(x_dip, y_dip))
                    .map(|a| a.action);
                if let Some(action) = clicked {
                    handle_settings_action(rt, action, x_dip);
                } else if y_dip < 56.0 {
                    start_window_drag = true;
                }
                if rt.dirty_bar && !rt.state.fullscreen_suppressed {
                    redraw_bar(rt);
                }
                if rt.dirty_pop && !rt.state.fullscreen_suppressed {
                    sync_popover_window(rt);
                }
                if rt.dirty_settings {
                    sync_settings_window(rt);
                }
            });
            if start_window_drag {
                let _ = ReleaseCapture();
                let _ = SendMessageW(hwnd, WM_SYSCOMMAND, WPARAM(0xF012), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            with_runtime(|rt| {
                let was = rt.state.dragging_settings_radius;
                rt.state.dragging_settings_radius = false;
                if was {
                    let _ = ReleaseCapture();
                    rt.state.save_settings();
                }
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn apply_settings_slider_x(rt: &mut AppRuntime, action: PopoverAction, x_dip: f32) {
    let Some(rect) = rt
        .state
        .settings_actions
        .iter()
        .find(|a| a.action == action)
        .map(|a| a.rect.clone())
    else {
        return;
    };
    let frac = ((x_dip - rect.x) / rect.w).clamp(0.0, 1.0);
    match action {
        PopoverAction::SettingsRadiusSlider => {
            let val = (4.0 + frac * 12.0).round() as u32;
            if val != rt.state.settings.radius_px {
                rt.state.settings.radius_px = val;
                rt.dirty_settings = true;
                rt.dirty_bar = true;
                if rt.state.open_popover.is_some() {
                    rt.dirty_pop = true;
                }
            }
        }
        _ => {}
    }
}

fn handle_settings_action(rt: &mut AppRuntime, action: PopoverAction, x_dip: f32) {
    match action {
        PopoverAction::SettingsTabSelect(tab) => {
            rt.state.settings_tab = tab;
            rt.dirty_settings = true;
        }
        PopoverAction::SettingsPickTheme(id) => {
            rt.state.settings.theme = id;
            rt.state.settings.accent_rgb = id.palette_spec().accent_rgb;
            rt.state.save_settings();
            rt.dirty_settings = true;
            rt.dirty_bar = true;
            if rt.state.open_popover.is_some() {
                rt.dirty_pop = true;
            }
        }
        PopoverAction::SettingsPickAccent(r, g, b) => {
            rt.state.settings.accent_rgb = (r, g, b);
            rt.state.save_settings();
            rt.dirty_settings = true;
            rt.dirty_bar = true;
            if rt.state.open_popover.is_some() {
                rt.dirty_pop = true;
            }
        }
        PopoverAction::SettingsPickStyle(style) => {
            rt.state.settings.style = style;
            rt.state.settings.radius_px = style.default_radius();
            rt.state.save_settings();
            rt.dirty_settings = true;
            rt.dirty_bar = true;
            if rt.state.open_popover.is_some() {
                rt.dirty_pop = true;
            }
        }
        PopoverAction::SettingsPickPosition(pos) => {
            if rt.state.settings.position != pos {
                rt.state.settings.position = pos;
                rt.state.save_settings();
                apply_bar_position_change(rt);
                rt.dirty_settings = true;
            }
        }
        PopoverAction::SettingsRadiusSlider => {
            rt.state.dragging_settings_radius = true;
            unsafe {
                let _ = SetCapture(rt.settings_hwnd);
            }
            apply_settings_slider_x(rt, PopoverAction::SettingsRadiusSlider, x_dip);
        }
        PopoverAction::SettingsToggleModule(tok) => {
            let m = &mut rt.state.settings.modules;
            match tok {
                ModuleToggle::Start => m.start = !m.start,
                ModuleToggle::Date => m.date = !m.date,
                ModuleToggle::Music => m.music = !m.music,
                ModuleToggle::Stats => m.stats = !m.stats,
                ModuleToggle::Net => m.net = !m.net,
                ModuleToggle::Bright => m.bright = !m.bright,
                ModuleToggle::Vol => m.vol = !m.vol,
                ModuleToggle::Wifi => m.wifi = !m.wifi,
                ModuleToggle::Bat => m.bat = !m.bat,
                ModuleToggle::Bin => m.bin = !m.bin,
            }
            rt.state.save_settings();
            rt.dirty_settings = true;
            rt.dirty_bar = true;
        }
        PopoverAction::SettingsToggleBehavior(tok) => {
            match tok {
                BehaviorToggle::AutoHide => {
                    toggle_bar_pinned(rt);
                }
                BehaviorToggle::FullscreenHide => {
                    rt.state.settings.behavior.fullscreen_hide =
                        !rt.state.settings.behavior.fullscreen_hide;
                    if !rt.state.settings.behavior.fullscreen_hide {
                        apply_fullscreen_suppression(rt, false);
                    }
                    rt.state.save_settings();
                }
                BehaviorToggle::HoverMusic => {
                    rt.state.settings.behavior.hover_music =
                        !rt.state.settings.behavior.hover_music;
                    rt.state.save_settings();
                }
                BehaviorToggle::ClickControls => {
                    rt.state.settings.behavior.click_controls =
                        !rt.state.settings.behavior.click_controls;
                    rt.state.save_settings();
                }
                BehaviorToggle::Startup => {
                    rt.state.settings.behavior.startup = !rt.state.settings.behavior.startup;
                    let enabled = rt.state.settings.behavior.startup;
                    std::thread::spawn(move || system::set_windows_startup(enabled));
                    rt.state.save_settings();
                }
                BehaviorToggle::BorderGlow => {
                    rt.state.settings.behavior.border_glow =
                        !rt.state.settings.behavior.border_glow;
                    rt.state.save_settings();
                    if rt.state.open_popover.is_some() {
                        rt.dirty_pop = true;
                    }
                }
            }
            rt.dirty_settings = true;
            rt.dirty_bar = true;
        }
        PopoverAction::SettingsPickBatteryAlert(pct) => {
            rt.state.settings.behavior.battery_alert_pct = match pct {
                0 | 20 | 30 => pct,
                _ => 20,
            };
            rt.state.bat_alert_armed = true;
            rt.state.save_settings();
            rt.dirty_settings = true;
            check_battery_alert(rt);
        }
        PopoverAction::SettingsPickClockFormat(is_24) => {
            apply_clock_format(rt, is_24);
        }
        PopoverAction::SettingsResetDefaults => {
            let was_pinned = !rt.state.settings.behavior.auto_hide;
            let prev_pos = rt.state.settings.position;
            rt.state.settings = AppSettings::default();
            let (t, d, y, m, day) =
                system::read_local_datetime(rt.state.settings.behavior.clock_24h);
            rt.state.time_str = t;
            rt.state.date_str = d;
            rt.state.today_year = y;
            rt.state.today_month = m;
            rt.state.today_day = day;
            std::thread::spawn(|| system::set_windows_startup(false));
            rt.state.save_settings();
            if !was_pinned {
                toggle_bar_pinned(rt);
            }
            if prev_pos != rt.state.settings.position {
                apply_bar_position_change(rt);
            }
            rt.dirty_settings = true;
            rt.dirty_bar = true;
            if rt.state.open_popover.is_some() {
                rt.dirty_pop = true;
            }
        }
        PopoverAction::SettingsClose => {
            rt.state.settings_open = false;
            rt.state.save_settings();
            rt.dirty_settings = true;
            rt.dirty_bar = true;
        }
        _ => {}
    }
}

fn apply_clock_format(rt: &mut AppRuntime, is_24: bool) {
    rt.state.settings.behavior.clock_24h = is_24;
    let (t, d, y, m, day) = system::read_local_datetime(is_24);
    rt.state.time_str = t;
    rt.state.date_str = d;
    rt.state.today_year = y;
    rt.state.today_month = m;
    rt.state.today_day = day;
    rt.state.save_settings();
    rt.dirty_bar = true;
    if rt.state.open_popover == Some(PopoverKind::DateTime) {
        rt.dirty_pop = true;
    }
    if rt.state.settings_open {
        rt.dirty_settings = true;
    }
}

fn check_battery_alert(rt: &mut AppRuntime) {
    let threshold = rt.state.settings.behavior.battery_alert_pct;
    let bat = &rt.state.battery;
    if !bat.has_battery || threshold == 0 || bat.charging {
        rt.state.bat_alert_armed = true;
        if rt.state.open_popover == Some(PopoverKind::BatteryAlert) {
            close_popover(rt);
            rt.dirty_bar = true;
        }
        return;
    }
    if bat.percent > threshold {
        rt.state.bat_alert_armed = true;
        return;
    }
    if rt.state.bat_alert_armed
        && bat.percent <= threshold
        && !rt.state.fullscreen_suppressed
        && rt.state.pinned_popover.is_none()
    {
        let now = Instant::now();
        rt.state.bat_alert_armed = false;
        rt.state.open_popover = Some(PopoverKind::BatteryAlert);
        rt.state.pinned_popover = None;
        rt.state.popover_leave_deadline = None;
        rt.state.bat_alert_started_at = Some(now);
        rt.state.bat_alert_deadline = Some(now + Duration::from_secs(3));
        rt.dirty_pop = true;
        if !rt.state.bar_hidden {
            rt.dirty_bar = true;
        }
    }
}

fn submit_wifi_password(rt: &mut AppRuntime) {
    let Some(target_ssid) = rt.state.wifi_expanded_ssid.clone() else {
        return;
    };
    let Some(net) = rt
        .state
        .wifi
        .networks
        .iter()
        .find(|n| n.ssid == target_ssid)
        .cloned()
    else {
        return;
    };
    if rt.state.wifi_password.chars().count() < 8 {
        rt.state.wifi_error = Some("Password must be at least 8 characters".to_string());
        rt.dirty_pop = true;
        return;
    }
    let pw = rt.state.wifi_password.clone();
    let auto_conn = rt.state.wifi_auto_connect;
    rt.state.wifi_error = None;
    rt.state.wifi_connecting_ssid = Some(net.ssid.clone());
    rt.dirty_bar = true;
    rt.dirty_pop = true;
    let tx = rt.wifi_tx.clone();
    std::thread::spawn(move || {
        let ssid = net.ssid.clone();
        match system::connect_wifi_network(&net, Some(&pw), auto_conn) {
            Ok(()) => {
                let _ = tx.send(WifiTaskResult::Connected(
                    ssid,
                    Ok(system::read_wifi()),
                    None,
                ));
            }
            Err(err) => {
                let _ = tx.send(WifiTaskResult::Connected(
                    ssid,
                    Err(err),
                    Some(system::read_wifi()),
                ));
            }
        }
    });
}

fn read_clipboard_text(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd).is_err() {
            return None;
        }
        let result = GetClipboardData(13 /* CF_UNICODETEXT */).ok().and_then(|h| {
            let ptr = GlobalLock(windows::Win32::Foundation::HGLOBAL(h.0)) as *const u16;
            if ptr.is_null() {
                None
            } else {
                let mut len = 0usize;
                while len < 256 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let text = String::from_utf16_lossy(slice);
                let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(h.0));
                Some(text)
            }
        });
        let _ = CloseClipboard();
        result
    }
}
