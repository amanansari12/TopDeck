use crate::state::{AppState, ModuleToggle, PopoverAction, ResolvedTheme};
use crate::ui::canvas::{rgb_a, LayeredCanvas, TextAlign};
use crate::ui::widgets::draw_toggle_row;

pub(super) fn render_modules_tab(
    canvas: &LayeredCanvas,
    state: &mut AppState,
    theme: &ResolvedTheme,
    bx: f32,
    bw: f32,
) {
    let text_col = rgb_a(theme.text_rgb, 0.96);
    let muted_col = rgb_a(theme.muted_rgb, 0.88);
    let m = &state.settings.modules;

    canvas.draw_text(
        "Bar Modules",
        bx,
        18.0,
        280.0,
        22.0,
        &canvas.fmt_title,
        TextAlign::Left,
        text_col,
    );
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
