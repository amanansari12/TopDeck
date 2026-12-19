use crate::state::{
    AppSettings, AppState, BarPosition, BarStyle, BehaviorToggle, HitAction, ModuleToggle,
    PopoverAction, RectF, ResolvedTheme, SettingsTab, ThemeId,
};
use crate::ui::canvas::{rgb_a, rgba, rgba_t, LayeredCanvas, TextAlign};
use crate::ui::render_popover::draw_themed_slider;

pub const SETTINGS_W_DIP: f32 = 740.0;
pub const SETTINGS_H_DIP: f32 = 520.0;

pub fn render_settings_window(canvas: &LayeredCanvas, state: &mut AppState, w: f32, h: f32) {
    state.settings_actions.clear();

    let theme = state.settings.resolve_theme();
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let border_col = rgba_t(theme.border_rgba);

    canvas.draw_settings_glass_surface(2.0, 2.0, w - 4.0, h - 4.0, 24.0, &theme);

    // Sidebar Panel (recessed matte depth)
    let side_w = 188.0;
    canvas.fill_round_rect(
        4.0,
        4.0,
        side_w,
        h - 8.0,
        20.0,
        if theme.is_light {
            rgba(15, 23, 42, 0.045)
        } else {
            rgba(0, 0, 0, 0.22)
        },
    );
    canvas.draw_line(side_w + 4.0, 12.0, side_w + 4.0, h - 12.0, 1.0, border_col);

    // Brand Header
    canvas.draw_text(
        "TopDeck Settings",
        20.0,
        18.0,
        side_w - 28.0,
        22.0,
        &canvas.fmt_title,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        "Theme & Layout Studio",
        20.0,
        40.0,
        side_w - 28.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );
    canvas.draw_line(18.0, 66.0, side_w - 6.0, 66.0, 1.0, border_col);

    let tabs = [
        (SettingsTab::Themes, "Themes & Glass"),
        (SettingsTab::Style, "Bar Style & Shape"),
        (SettingsTab::Modules, "Modules & Order"),
        (SettingsTab::Behavior, "Apps & System"),
    ];
    for (idx, (tab_kind, label)) in tabs.iter().enumerate() {
        let ty = 78.0 + idx as f32 * 42.0;
        let tr = RectF {
            x: 14.0,
            y: ty,
            w: side_w - 20.0,
            h: 34.0,
        };
        let active = state.settings_tab == *tab_kind;
        if active {
            canvas.fill_round_rect(tr.x, tr.y, tr.w, tr.h, 11.0, rgb_a(theme.accent_rgb, 0.22));
            canvas.stroke_round_rect(
                tr.x,
                tr.y,
                tr.w,
                tr.h,
                11.0,
                1.0,
                rgb_a(theme.accent_rgb, 0.50),
            );
        }
        canvas.draw_text(
            label,
            tr.x + 12.0,
            tr.y,
            tr.w - 20.0,
            tr.h,
            &canvas.fmt_semi,
            TextAlign::Left,
            if active { text_col } else { muted_col },
        );
        state.settings_actions.push(HitAction {
            rect: tr,
            action: PopoverAction::SettingsTabSelect(*tab_kind),
        });
    }

    // Close ('×') button top-right
    let close_r = RectF {
        x: w - 38.0,
        y: 16.0,
        w: 24.0,
        h: 24.0,
    };
    canvas.fill_circle(
        close_r.x + 12.0,
        close_r.y + 12.0,
        12.0,
        rgba(244, 63, 94, 0.22),
    );
    let xcx = close_r.x + 12.0;
    let xcy = close_r.y + 12.0;
    canvas.draw_line(
        xcx - 4.0,
        xcy - 4.0,
        xcx + 4.0,
        xcy + 4.0,
        1.6,
        rgba(251, 113, 133, 0.96),
    );
    canvas.draw_line(
        xcx + 4.0,
        xcy - 4.0,
        xcx - 4.0,
        xcy + 4.0,
        1.6,
        rgba(251, 113, 133, 0.96),
    );
    state.settings_actions.push(HitAction {
        rect: close_r,
        action: PopoverAction::SettingsClose,
    });

    // Right Content Body
    let bx = side_w + 22.0;
    let bw = w - bx - 22.0;

    match state.settings_tab {
        SettingsTab::Themes => render_themes_tab(canvas, state, &theme, bx, bw),
        SettingsTab::Style => render_style_tab(canvas, state, &theme, bx, bw),
        SettingsTab::Modules => render_modules_tab(canvas, state, &theme, bx, bw),
        SettingsTab::Behavior => render_behavior_tab(canvas, state, &theme, bx, bw),
    }

    // Footer Bar
    let fy = h - 46.0;
    canvas.draw_line(bx, fy - 8.0, bx + bw, fy - 8.0, 1.0, border_col);
    let summary = format!(
        "{} · {} · {}",
        state.settings.theme.display_name(),
        state.settings.style.display_name(),
        state.settings.position.display_name(),
    );
    canvas.draw_text(&summary, bx, fy, 260.0, 30.0, &canvas.fmt_small, TextAlign::Left, muted_col);

    let reset_r = RectF {
        x: bx + bw - 216.0,
        y: fy,
        w: 96.0,
        h: 30.0,
    };
    canvas.fill_round_rect(reset_r.x, reset_r.y, reset_r.w, reset_r.h, 15.0, chip_col);
    canvas.draw_text(
        "Reset",
        reset_r.x,
        reset_r.y,
        reset_r.w,
        reset_r.h,
        &canvas.fmt_semi,
        TextAlign::Center,
        text_col,
    );
    state.settings_actions.push(HitAction {
        rect: reset_r,
        action: PopoverAction::SettingsResetDefaults,
    });

    let save_r = RectF {
        x: bx + bw - 110.0,
        y: fy,
        w: 110.0,
        h: 30.0,
    };
    canvas.fill_round_rect(save_r.x, save_r.y, save_r.w, save_r.h, 15.0, accent_col);
    canvas.draw_text(
        "Save & Close",
        save_r.x,
        save_r.y,
        save_r.w,
        save_r.h,
        &canvas.fmt_semi,
        TextAlign::Center,
        rgb_a(theme.dark_on_accent, 1.0),
    );
    state.settings_actions.push(HitAction {
        rect: save_r,
        action: PopoverAction::SettingsClose,
    });
}

fn render_themes_tab(
    canvas: &LayeredCanvas,
    state: &mut AppState,
    theme: &ResolvedTheme,
    bx: f32,
    bw: f32,
) {
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let border_col = rgba_t(theme.border_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);

    canvas.draw_text("Themes & Surface", bx, 18.0, 280.0, 22.0, &canvas.fmt_title, TextAlign::Left, text_col);
    canvas.draw_text(
        "Elevated Satin Matte cards + custom palette presets",
        bx,
        41.0,
        bw - 40.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    // 6 Theme Preset Cards (2 rows x 3 columns)
    let gap = 10.0;
    let card_w = (bw - gap * 2.0) / 3.0;
    let card_h = 68.0;
    for (idx, preset) in ThemeId::ALL.iter().enumerate() {
        let col = (idx % 3) as f32;
        let row = (idx / 3) as f32;
        let cx = bx + col * (card_w + gap);
        let cy = 68.0 + row * (card_h + gap);
        let cr = RectF {
            x: cx,
            y: cy,
            w: card_w,
            h: card_h,
        };
        let active = state.settings.theme == *preset;
        canvas.fill_round_rect(
            cx,
            cy,
            card_w,
            card_h,
            13.0,
            if active {
                rgb_a(theme.accent_rgb, 0.16)
            } else {
                chip_col
            },
        );
        canvas.stroke_round_rect(
            cx,
            cy,
            card_w,
            card_h,
            13.0,
            if active { 1.4 } else { 1.0 },
            if active { accent_col } else { border_col },
        );

        let spec = preset.palette_spec();
        canvas.fill_round_rect(
            cx + 8.0,
            cy + 8.0,
            card_w - 16.0,
            28.0,
            8.0,
            rgb_a(spec.bg_rgb, 1.0),
        );
        canvas.stroke_round_rect(
            cx + 8.0,
            cy + 8.0,
            card_w - 16.0,
            28.0,
            8.0,
            1.0,
            rgba_t(spec.border_rgba),
        );
        canvas.draw_text(
            "Aa",
            cx + 15.0,
            cy + 8.0,
            40.0,
            28.0,
            &canvas.fmt_small,
            TextAlign::Left,
            rgb_a(spec.text_rgb, 0.96),
        );
        canvas.fill_circle(cx + card_w - 20.0, cy + 22.0, 5.0, rgb_a(spec.accent_rgb, 1.0));
        canvas.draw_text(
            preset.display_name(),
            cx + 10.0,
            cy + 42.0,
            card_w - 20.0,
            20.0,
            &canvas.fmt_small,
            TextAlign::Left,
            text_col,
        );
        state.settings_actions.push(HitAction {
            rect: cr,
            action: PopoverAction::SettingsPickTheme(*preset),
        });
    }

    // Accent Swatches Row (recessed satin panel)
    let y1 = 238.0;
    canvas.fill_round_rect(bx, y1, bw, 64.0, 14.0, chip_col);
    canvas.stroke_round_rect(bx, y1, bw, 64.0, 14.0, 1.0, border_col);
    canvas.draw_text("Accent Color", bx + 14.0, y1 + 12.0, 160.0, 18.0, &canvas.fmt_semi, TextAlign::Left, text_col);
    canvas.draw_text("Active pills, sliders & top rim accent catch-light", bx + 14.0, y1 + 33.0, 270.0, 16.0, &canvas.fmt_small, TextAlign::Left, muted_col);

    for (i, rgb) in AppSettings::accent_swatches().iter().enumerate() {
        let sx = bx + bw - 190.0 + i as f32 * 30.0;
        let sy = y1 + 21.0;
        let sr = RectF {
            x: sx,
            y: sy,
            w: 22.0,
            h: 22.0,
        };
        canvas.fill_circle(sx + 11.0, sy + 11.0, 9.5, rgb_a(*rgb, 1.0));
        if state.settings.accent_rgb == *rgb {
            canvas.stroke_circle(sx + 11.0, sy + 11.0, 11.2, 2.0, text_col);
        }
        state.settings_actions.push(HitAction {
            rect: sr,
            action: PopoverAction::SettingsPickAccent(rgb.0, rgb.1, rgb.2),
        });
    }

    // Border Glow Toggle (off by default for clean neutral borders)
    let y2 = 318.0;
    draw_toggle_row(
        canvas,
        &mut state.settings_actions,
        theme,
        bx,
        y2,
        bw,
        56.0,
        "Accent Border Glow",
        "Tint outer pill, popover & Cyber Crisp borders with your accent color",
        state.settings.behavior.border_glow,
        PopoverAction::SettingsToggleBehavior(BehaviorToggle::BorderGlow),
    );
}

fn render_style_tab(
    canvas: &LayeredCanvas,
    state: &mut AppState,
    theme: &ResolvedTheme,
    bx: f32,
    bw: f32,
) {
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let border_col = rgba_t(theme.border_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let track_col = rgba_t(theme.track_rgba);

    canvas.draw_text("Bar Layout & Style", bx, 18.0, 280.0, 22.0, &canvas.fmt_title, TextAlign::Left, text_col);
    canvas.draw_text(
        "Switch between floating islands, unified Waybar, notch, minimal, and Cyber Mono",
        bx,
        41.0,
        bw - 40.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    let gap = 10.0;
    let card_w = (bw - gap) * 0.5;
    let card_h = 70.0;
    for (idx, style) in BarStyle::ALL.iter().enumerate() {
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        let cx = bx + col * (card_w + gap);
        let cy = 68.0 + row * (card_h + 8.0);
        let cr = RectF {
            x: cx,
            y: cy,
            w: card_w,
            h: card_h,
        };
        let active = state.settings.style == *style;
        canvas.fill_round_rect(
            cx,
            cy,
            card_w,
            card_h,
            13.0,
            if active { rgb_a(theme.accent_rgb, 0.16) } else { chip_col },
        );
        canvas.stroke_round_rect(
            cx,
            cy,
            card_w,
            card_h,
            13.0,
            if active { 1.4 } else { 1.0 },
            if active { accent_col } else { border_col },
        );

        // Mini wireframe bar preview
        canvas.fill_round_rect(cx + 10.0, cy + 8.0, card_w - 20.0, 16.0, 6.0, rgba(255, 255, 255, 0.05));
        let bar_col = if active { accent_col } else { muted_col };
        match style {
            BarStyle::Unified => {
                canvas.fill_round_rect(cx + 12.0, cy + 11.0, card_w - 24.0, 10.0, 3.0, bar_col);
            }
            BarStyle::Notch => {
                let nw = card_w * 0.56;
                let nx = cx + (card_w - nw) * 0.5;
                canvas.fill_round_rect(nx, cy + 11.0, nw, 10.0, 5.0, bar_col);
            }
            BarStyle::Minimal => {
                for seg_x in [cx + 18.0, cx + card_w * 0.44, cx + card_w - 50.0] {
                    canvas.fill_circle(seg_x + 8.0, cy + 16.0, 3.0, bar_col);
                }
            }
            _ => {
                let r = if *style == BarStyle::Cyber { 2.0 } else { 5.0 };
                canvas.fill_round_rect(cx + 14.0, cy + 11.0, 48.0, 10.0, r, bar_col);
                canvas.fill_round_rect(cx + card_w * 0.5 - 26.0, cy + 11.0, 52.0, 10.0, r, bar_col);
                canvas.fill_round_rect(cx + card_w - 64.0, cy + 11.0, 50.0, 10.0, r, bar_col);
            }
        }

        canvas.draw_text(style.display_name(), cx + 12.0, cy + 29.0, card_w - 24.0, 18.0, &canvas.fmt_semi, TextAlign::Left, text_col);
        canvas.draw_text(style.description(), cx + 12.0, cy + 47.0, card_w - 24.0, 15.0, &canvas.fmt_small, TextAlign::Left, muted_col);
        state.settings_actions.push(HitAction {
            rect: cr,
            action: PopoverAction::SettingsPickStyle(*style),
        });
    }

    // Bar Position Selector (Top Bar default vs Bottom Bar)
    let py = 310.0;
    canvas.fill_round_rect(bx, py, bw, 56.0, 14.0, chip_col);
    canvas.stroke_round_rect(bx, py, bw, 56.0, 14.0, 1.0, border_col);
    canvas.draw_text("Taskbar Position", bx + 14.0, py + 10.0, 200.0, 17.0, &canvas.fmt_semi, TextAlign::Left, text_col);
    canvas.draw_text("Topbar (default) or Bottom — popups open opposite", bx + 14.0, py + 30.0, 280.0, 16.0, &canvas.fmt_small, TextAlign::Left, muted_col);

    for (idx, pos) in BarPosition::ALL.iter().enumerate() {
        let btn_w = 82.0;
        let btn_x = bx + bw - 180.0 + idx as f32 * (btn_w + 6.0);
        let br = RectF {
            x: btn_x,
            y: py + 13.0,
            w: btn_w,
            h: 30.0,
        };
        let active = state.settings.position == *pos;
        canvas.fill_round_rect(
            br.x,
            br.y,
            br.w,
            br.h,
            15.0,
            if active { accent_col } else { chip_col },
        );
        if !active {
            canvas.stroke_round_rect(br.x, br.y, br.w, br.h, 15.0, 1.0, border_col);
        }
        canvas.draw_text(
            match pos {
                BarPosition::Top => "Top",
                BarPosition::Bottom => "Bottom",
            },
            br.x,
            br.y,
            br.w,
            br.h,
            &canvas.fmt_semi,
            TextAlign::Center,
            if active { rgb_a(theme.dark_on_accent, 1.0) } else { text_col },
        );
        state.settings_actions.push(HitAction {
            rect: br,
            action: PopoverAction::SettingsPickPosition(*pos),
        });
    }

    // Corner Radius Slider
    let ry = 376.0;
    canvas.fill_round_rect(bx, ry, bw, 56.0, 14.0, chip_col);
    canvas.stroke_round_rect(bx, ry, bw, 56.0, 14.0, 1.0, border_col);
    canvas.draw_text(
        &format!("Corner Radius ({}px)", state.settings.radius_px),
        bx + 14.0,
        ry + 10.0,
        220.0,
        17.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text("4px sharp technical vs 16px capsule pill", bx + 14.0, ry + 30.0, 250.0, 16.0, &canvas.fmt_small, TextAlign::Left, muted_col);
    let rr = RectF {
        x: bx + bw - 190.0,
        y: ry + 17.0,
        w: 174.0,
        h: 22.0,
    };
    draw_themed_slider(
        canvas,
        &rr,
        (state.settings.radius_px as f32 - 4.0) / 12.0,
        track_col,
        accent_col,
    );
    state.settings_actions.push(HitAction {
        rect: rr,
        action: PopoverAction::SettingsRadiusSlider,
    });
}

fn render_modules_tab(
    canvas: &LayeredCanvas,
    state: &mut AppState,
    theme: &ResolvedTheme,
    bx: f32,
    bw: f32,
) {
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let m = &state.settings.modules;

    canvas.draw_text("Bar Modules", bx, 18.0, 280.0, 22.0, &canvas.fmt_title, TextAlign::Left, text_col);
    canvas.draw_text(
        "Show or hide individual pills on TopDeck live",
        bx,
        41.0,
        bw - 40.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    let items = [
        (ModuleToggle::Start, "Start Button", "Separate Start pill left of middle dock", m.start),
        (ModuleToggle::Date, "Date & Time Pill", "Left clock & calendar card", m.date),
        (ModuleToggle::Music, "Music & Media Pill", "Spotify & System SMTC + seek/vol", m.music),
        (ModuleToggle::Stats, "CPU & RAM Usage", "Live processor & memory %", m.stats),
        (ModuleToggle::Net, "Network Down Speed", "Live download speed beside RAM", m.net),
        (ModuleToggle::Bright, "Display Brightness", "DDC/CI & WMI brightness card", m.bright),
        (ModuleToggle::Vol, "Volume & App Mixer", "Master & per-app audio sliders", m.vol),
        (ModuleToggle::Wifi, "Wi-Fi Network", "Current SSID & nearby networks", m.wifi),
        (ModuleToggle::Bat, "Battery", "Battery percentage indicator", m.bat),
        (ModuleToggle::Bin, "Recycle Bin", "Item dot, open & empty bin", m.bin),
    ];

    let row_h = 34.0;
    for (idx, (tok, title, desc, on)) in items.iter().enumerate() {
        let ry = 66.0 + idx as f32 * (row_h + 3.5);
        draw_toggle_row(
            canvas,
            &mut state.settings_actions,
            theme,
            bx,
            ry,
            bw,
            row_h,
            title,
            desc,
            *on,
            PopoverAction::SettingsToggleModule(*tok),
        );
    }
}

fn render_behavior_tab(
    canvas: &LayeredCanvas,
    state: &mut AppState,
    theme: &ResolvedTheme,
    bx: f32,
    bw: f32,
) {
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let b = &state.settings.behavior;

    canvas.draw_text("Apps & System Behavior", bx, 18.0, 280.0, 22.0, &canvas.fmt_title, TextAlign::Left, text_col);
    canvas.draw_text(
        "Persisted automatically to %APPDATA%\\topdeck\\settings.tsv",
        bx,
        41.0,
        bw - 40.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );

    let items = [
        (BehaviorToggle::AutoHide, "Auto-Hide Top Bar", "Collapse to centered top edge handle when idle (Ctrl+Alt+P)", b.auto_hide),
        (BehaviorToggle::FullscreenHide, "Hide in Fullscreen Video/Games", "Drop cleanly beneath fullscreen media & games", b.fullscreen_hide),
        (BehaviorToggle::HoverMusic, "Hover-Open Info Popovers", "Music & Recycle Bin open on hover (Wi-Fi on click)", b.hover_music),
        (BehaviorToggle::ClickControls, "Click-Only Hardware Cards", "System Monitor, Brightness & Volume open cleanly on click", b.click_controls),
        (BehaviorToggle::Startup, "Run TopDeck on Windows Startup", "Launch immediately at Windows logon via Task Scheduler", b.startup),
    ];

    let row_h = 44.0;
    for (idx, (tok, title, desc, on)) in items.iter().enumerate() {
        let ry = 66.0 + idx as f32 * (row_h + 7.0);
        draw_toggle_row(
            canvas,
            &mut state.settings_actions,
            theme,
            bx,
            ry,
            bw,
            row_h,
            title,
            desc,
            *on,
            PopoverAction::SettingsToggleBehavior(*tok),
        );
    }

    // Low Battery Alert Threshold Selector (Off | 30% | 20%)
    let ay = 66.0 + items.len() as f32 * (row_h + 7.0) + 2.0;
    let ah = 46.0;
    let border_col = rgba_t(theme.border_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    canvas.fill_round_rect(bx, ay, bw, ah, 12.0, chip_col);
    canvas.stroke_round_rect(bx, ay, bw, ah, 12.0, 1.0, border_col);
    canvas.draw_text(
        "Low Battery Alert",
        bx + 14.0,
        ay + 6.0,
        240.0,
        17.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        "Show a 3s warning popover when battery hits threshold",
        bx + 14.0,
        ay + 23.0,
        bw - 208.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );
    let opts = [(0u8, "Off"), (30u8, "30%"), (20u8, "20%")];
    for (idx, (val, label)) in opts.iter().enumerate() {
        let btn_w = 54.0;
        let btn_x = bx + bw - 180.0 + idx as f32 * (btn_w + 5.0);
        let br = RectF {
            x: btn_x,
            y: ay + 10.0,
            w: btn_w,
            h: 26.0,
        };
        let active = state.settings.behavior.battery_alert_pct == *val;
        canvas.fill_round_rect(
            br.x,
            br.y,
            br.w,
            br.h,
            13.0,
            if active { accent_col } else { chip_col },
        );
        if !active {
            canvas.stroke_round_rect(br.x, br.y, br.w, br.h, 13.0, 1.0, border_col);
        }
        canvas.draw_text(
            label,
            br.x,
            br.y,
            br.w,
            br.h,
            &canvas.fmt_small,
            TextAlign::Center,
            if active {
                rgb_a(theme.dark_on_accent, 1.0)
            } else {
                text_col
            },
        );
        state.settings_actions.push(HitAction {
            rect: br,
            action: PopoverAction::SettingsPickBatteryAlert(*val),
        });
    }

    // Clock Format Selector (12h AM/PM | 24h)
    let cy = ay + ah + 7.0;
    let ch = 46.0;
    canvas.fill_round_rect(bx, cy, bw, ch, 12.0, chip_col);
    canvas.stroke_round_rect(bx, cy, bw, ch, 12.0, 1.0, border_col);
    canvas.draw_text(
        "Clock Format",
        bx + 14.0,
        cy + 6.0,
        240.0,
        17.0,
        &canvas.fmt_semi,
        TextAlign::Left,
        text_col,
    );
    canvas.draw_text(
        "Choose 12-hour (AM/PM) or 24-hour taskbar clock",
        bx + 14.0,
        cy + 23.0,
        bw - 196.0,
        16.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );
    let clock_opts = [(false, "12h"), (true, "24h")];
    for (idx, (is_24, label)) in clock_opts.iter().enumerate() {
        let btn_w = 54.0;
        let btn_x = bx + bw - 121.0 + idx as f32 * (btn_w + 5.0);
        let br = RectF {
            x: btn_x,
            y: cy + 10.0,
            w: btn_w,
            h: 26.0,
        };
        let active = state.settings.behavior.clock_24h == *is_24;
        canvas.fill_round_rect(
            br.x,
            br.y,
            br.w,
            br.h,
            13.0,
            if active { accent_col } else { chip_col },
        );
        if !active {
            canvas.stroke_round_rect(br.x, br.y, br.w, br.h, 13.0, 1.0, border_col);
        }
        canvas.draw_text(
            label,
            br.x,
            br.y,
            br.w,
            br.h,
            &canvas.fmt_small,
            TextAlign::Center,
            if active {
                rgb_a(theme.dark_on_accent, 1.0)
            } else {
                text_col
            },
        );
        state.settings_actions.push(HitAction {
            rect: br,
            action: PopoverAction::SettingsPickClockFormat(*is_24),
        });
    }

    canvas.fill_round_rect(bx, 429.0, bw, 28.0, 10.0, chip_col);
    canvas.draw_text(
        "Shortcuts: Ctrl+Alt+P toggles Pin/Auto-Hide · Ctrl+Alt+Q quits safely",
        bx + 14.0,
        429.0,
        bw - 28.0,
        28.0,
        &canvas.fmt_small,
        TextAlign::Left,
        muted_col,
    );
}

fn draw_toggle_row(
    canvas: &LayeredCanvas,
    actions: &mut Vec<HitAction>,
    theme: &ResolvedTheme,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    desc: &str,
    on: bool,
    action: PopoverAction,
) {
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.86);
    let chip_col = rgba_t(theme.inner_chip_rgba);
    let accent_col = rgb_a(theme.accent_rgb, 1.0);
    let track_col = rgba_t(theme.track_rgba);

    canvas.fill_round_rect(x, y, w, h, 12.0, chip_col);
    canvas.stroke_round_rect(x, y, w, h, 12.0, 1.0, rgba_t(theme.border_rgba));
    if h >= 44.0 {
        canvas.draw_text(title, x + 14.0, y + 7.0, w - 80.0, 18.0, &canvas.fmt_semi, TextAlign::Left, text_col);
        canvas.draw_text(desc, x + 14.0, y + 25.0, w - 80.0, 16.0, &canvas.fmt_small, TextAlign::Left, muted_col);
    } else {
        canvas.draw_text(title, x + 14.0, y, 160.0, h, &canvas.fmt_semi, TextAlign::Left, text_col);
        canvas.draw_text(desc, x + 178.0, y, w - 244.0, h, &canvas.fmt_small, TextAlign::Left, muted_col);
    }

    let sw_w = 38.0;
    let sw_h = 20.0;
    let sw_x = x + w - sw_w - 14.0;
    let sw_y = y + (h - sw_h) * 0.5;
    canvas.fill_round_rect(
        sw_x,
        sw_y,
        sw_w,
        sw_h,
        10.0,
        if on { accent_col } else { track_col },
    );
    let knob_x = if on { sw_x + sw_w - 10.0 } else { sw_x + 10.0 };
    canvas.fill_circle(
        knob_x,
        sw_y + sw_h * 0.5,
        7.5,
        if on {
            rgb_a(theme.dark_on_accent, 1.0)
        } else {
            rgba(255, 255, 255, 0.92)
        },
    );

    actions.push(HitAction {
        rect: RectF { x, y, w, h },
        action,
    });
}
