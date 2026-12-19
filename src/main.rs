#![windows_subsystem = "windows"]

mod app;
mod state;
mod ui;
mod windows_api;

use std::sync::atomic::Ordering;
use std::sync::mpsc;

use windows::core::w;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::{
    GetCurrentProcess, SetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, GetSystemMetrics, KillTimer, RegisterWindowMessageW, SetTimer,
    SetWindowPos, ShowWindow, TranslateMessage, HWND_TOPMOST, MSG, SM_CXSCREEN, SM_CYSCREEN,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE,
};

use app::appbar::{register_and_place_appbar, remove_appbar, set_bar_hidden, work_area_rect};
use app::tasks::spawn_startup_probes;
use app::windows::create_app_windows;
use app::{redraw_bar, set_runtime, with_runtime, AppRuntime, TASKBAR_CREATED_MSG};
use state::{AppState, BarPosition};
use ui::bar::{BAR_HEIGHT_DIP, HIDDEN_STRIP_DIP};
use ui::canvas::LayeredCanvas;
use windows_api::{datetime, media::start_media_worker, stats::SystemStatsSampler};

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
    let reserved_h_px = bar_h_px;

    let wins = create_app_windows(screen_w_px, screen_h_px, bar_h_px, dpi_scale);

    let mut state = AppState::new();
    let initial_appbar = state.bar_pinned;
    let init_pos = state.settings.position;
    let bar_y_px = match init_pos {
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
        datetime::read_local_datetime(state.settings.behavior.clock_24h);
    state.time_str = time_str;
    state.date_str = date_str;
    state.today_year = y;
    state.today_month = m;
    state.today_day = d;
    state.cal_year = y;
    state.cal_month = m;
    let power_mode = state.battery.power_mode;
    let startup_enabled = state.settings.behavior.startup;
    let sys_sampler = SystemStatsSampler::new();

    let mut bar_canvas = LayeredCanvas::new(dpi_scale).expect("Direct2D init failed");
    bar_canvas.ensure_size(screen_w_px, bar_h_px);
    let pop_canvas = LayeredCanvas::new(dpi_scale).expect("Direct2D popover init failed");
    let settings_canvas = LayeredCanvas::new(dpi_scale).expect("Direct2D settings init failed");

    let media_bridge = start_media_worker();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    let (startup_tx, startup_rx) = mpsc::channel();
    spawn_startup_probes(startup_tx.clone(), power_mode, startup_enabled);

    set_runtime(AppRuntime {
        state,
        bar_hwnd: wins.bar_hwnd,
        pop_hwnd: wins.pop_hwnd,
        thumb_hwnd: wins.thumb_hwnd,
        settings_hwnd: wins.settings_hwnd,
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

    with_runtime(|rt| {
        if rt.state.bar_pinned {
            redraw_bar(rt);
        } else {
            set_bar_hidden(rt, true);
        }
    });

    unsafe {
        let _ = ShowWindow(wins.bar_hwnd, SW_SHOWNOACTIVATE);
    }
    let init_y = if initial_appbar {
        let (ok, top) =
            register_and_place_appbar(wins.bar_hwnd, init_pos, screen_w_px, screen_h_px, reserved_h_px);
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
            wins.bar_hwnd,
            HWND_TOPMOST,
            0,
            init_y,
            screen_w_px,
            init_h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = SetTimer(wins.bar_hwnd, 1, 50, None);
        let _ = SetPriorityClass(GetCurrentProcess(), NORMAL_PRIORITY_CLASS);
    }

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = KillTimer(wins.bar_hwnd, 1);
        remove_appbar(wins.bar_hwnd);
        CoUninitialize();
    }
}
