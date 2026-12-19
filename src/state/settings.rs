use std::path::PathBuf;

use super::theme::{BarPosition, BarStyle, ResolvedTheme, ThemeId};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsTab {
    Themes,
    Style,
    Modules,
    Behavior,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModuleToggle {
    Start,
    Date,
    Music,
    Stats,
    Net,
    Bright,
    Vol,
    Wifi,
    Bat,
    Bin,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BehaviorToggle {
    AutoHide,
    FullscreenHide,
    HoverMusic,
    ClickControls,
    Startup,
    BorderGlow,
}

#[derive(Clone, Debug)]
pub struct VisibleModules {
    pub start: bool,
    pub date: bool,
    pub music: bool,
    pub stats: bool,
    pub net: bool,
    pub bright: bool,
    pub vol: bool,
    pub wifi: bool,
    pub bat: bool,
    pub bin: bool,
}

impl Default for VisibleModules {
    fn default() -> Self {
        Self {
            start: true,
            date: true,
            music: true,
            stats: true,
            net: true,
            bright: true,
            vol: true,
            wifi: true,
            bat: true,
            bin: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BehaviorSettings {
    pub auto_hide: bool,
    pub fullscreen_hide: bool,
    pub hover_music: bool,
    pub click_controls: bool,
    pub startup: bool,
    pub border_glow: bool,
    pub battery_alert_pct: u8, // 0 = Off, 20 = <20%, 30 = <30%
    pub clock_24h: bool,       // true = 24-hour (15:04), false = 12-hour (3:04 PM)
}

impl Default for BehaviorSettings {
    fn default() -> Self {
        Self {
            auto_hide: false,
            fullscreen_hide: true,
            hover_music: true,
            click_controls: true,
            startup: false,
            border_glow: false,
            battery_alert_pct: 20,
            clock_24h: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AppSettings {
    pub theme: ThemeId,
    pub style: BarStyle,
    pub position: BarPosition,
    pub radius_px: u32,
    pub accent_rgb: (u8, u8, u8),
    pub modules: VisibleModules,
    pub behavior: BehaviorSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        let spec = ThemeId::ObsidianGlass.palette_spec();
        Self {
            theme: ThemeId::ObsidianGlass,
            style: BarStyle::Islands,
            position: BarPosition::Top,
            radius_px: 13,
            accent_rgb: spec.accent_rgb,
            modules: VisibleModules::default(),
            behavior: BehaviorSettings::default(),
        }
    }
}

impl AppSettings {
    pub fn resolve_theme(&self) -> ResolvedTheme {
        let spec = self.theme.palette_spec();
        let bg_alpha = if spec.is_light { 0.96 } else { 0.94 };
        let card_alpha = 1.0;
        let settings_alpha = 1.0;
        let is_cyber = self.style == BarStyle::Cyber;
        let radius = self.radius_px.clamp(4, 16) as f32;
        let card_radius = (radius + 9.0).clamp(12.0, 26.0);
        let border_glow = self.behavior.border_glow;
        let border_rgba = if is_cyber && border_glow {
            (self.accent_rgb.0, self.accent_rgb.1, self.accent_rgb.2, 0.45)
        } else {
            spec.border_rgba
        };
        let dark_on_accent = if (0.299 * self.accent_rgb.0 as f32
            + 0.587 * self.accent_rgb.1 as f32
            + 0.114 * self.accent_rgb.2 as f32)
            < 135.0
        {
            (248, 250, 252)
        } else {
            (6, 19, 31)
        };
        let specular_rgba = if spec.is_light {
            (255, 255, 255, 0.85)
        } else {
            (255, 255, 255, 0.22)
        };
        let hover_rgba = if spec.is_light {
            (15, 23, 42, 0.10)
        } else {
            (255, 255, 255, 0.14)
        };
        let inner_chip_rgba = if spec.is_light {
            (15, 23, 42, 0.055)
        } else {
            (255, 255, 255, 0.055)
        };
        let track_rgba = if spec.is_light {
            (15, 23, 42, 0.16)
        } else {
            (255, 255, 255, 0.14)
        };
        ResolvedTheme {
            bg_rgb: spec.bg_rgb,
            bg_alpha,
            card_alpha,
            settings_alpha,
            text_rgb: spec.text_rgb,
            muted_rgb: spec.muted_rgb,
            border_rgba,
            specular_rgba,
            hover_rgba,
            inner_chip_rgba,
            track_rgba,
            accent_rgb: self.accent_rgb,
            accent2_rgb: spec.accent2_rgb,
            dark_on_accent,
            is_light: spec.is_light,
            is_cyber,
            border_glow,
            radius,
            card_radius,
        }
    }

    pub fn accent_swatches() -> [(u8, u8, u8); 6] {
        [
            (56, 189, 248),
            (52, 211, 153),
            (167, 139, 250),
            (251, 113, 133),
            (251, 191, 36),
            (34, 211, 238),
        ]
    }
}

pub(super) fn settings_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(|p| PathBuf::from(p).join("topdeck").join("settings.tsv"))
}

pub(super) fn apply_settings_str(settings: &mut AppSettings, raw: &str) {
    for line in raw.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let v = v.trim();
        let b = v == "1" || v.eq_ignore_ascii_case("true");
        match k.trim() {
            "theme" => settings.theme = ThemeId::from_str(v),
            "style" => settings.style = BarStyle::from_str(v),
            "position" => settings.position = BarPosition::from_str(v),
            "radius" => {
                if let Ok(n) = v.parse::<u32>() {
                    settings.radius_px = n.clamp(4, 16);
                }
            }
            "accent" => {
                let parts: Vec<u8> = v
                    .split(',')
                    .filter_map(|p| p.trim().parse::<u8>().ok())
                    .collect();
                if parts.len() == 3 {
                    settings.accent_rgb = (parts[0], parts[1], parts[2]);
                }
            }
            "mod_start" => settings.modules.start = b,
            "mod_date" => settings.modules.date = b,
            "mod_music" => settings.modules.music = b,
            "mod_stats" => settings.modules.stats = b,
            "mod_net" => settings.modules.net = b,
            "mod_bright" => settings.modules.bright = b,
            "mod_vol" => settings.modules.vol = b,
            "mod_wifi" => settings.modules.wifi = b,
            "mod_bat" => settings.modules.bat = b,
            "mod_bin" => settings.modules.bin = b,
            "beh_autohide" => settings.behavior.auto_hide = b,
            "beh_fullscreen" => settings.behavior.fullscreen_hide = b,
            "beh_hover_music" => settings.behavior.hover_music = b,
            "beh_click_ctrl" => settings.behavior.click_controls = b,
            "beh_startup" => settings.behavior.startup = b,
            "beh_border_glow" => settings.behavior.border_glow = b,
            "beh_bat_alert" => {
                if let Ok(n) = v.parse::<u8>() {
                    settings.behavior.battery_alert_pct = match n {
                        0 | 20 | 30 => n,
                        _ => 20,
                    };
                }
            }
            "beh_clock_24h" => settings.behavior.clock_24h = b,
            _ => {}
        }
    }
}

pub(super) fn format_settings_str(s: &AppSettings) -> String {
    format!(
        "theme={}\nstyle={}\nposition={}\nradius={}\naccent={},{},{}\n\
         mod_start={}\nmod_date={}\nmod_music={}\nmod_stats={}\nmod_net={}\nmod_bright={}\n\
         mod_vol={}\nmod_wifi={}\nmod_bat={}\nmod_bin={}\n\
         beh_autohide={}\nbeh_fullscreen={}\nbeh_hover_music={}\nbeh_click_ctrl={}\nbeh_startup={}\nbeh_border_glow={}\nbeh_bat_alert={}\nbeh_clock_24h={}\n",
        s.theme.id_str(),
        s.style.id_str(),
        s.position.id_str(),
        s.radius_px,
        s.accent_rgb.0,
        s.accent_rgb.1,
        s.accent_rgb.2,
        s.modules.start as u8,
        s.modules.date as u8,
        s.modules.music as u8,
        s.modules.stats as u8,
        s.modules.net as u8,
        s.modules.bright as u8,
        s.modules.vol as u8,
        s.modules.wifi as u8,
        s.modules.bat as u8,
        s.modules.bin as u8,
        s.behavior.auto_hide as u8,
        s.behavior.fullscreen_hide as u8,
        s.behavior.hover_music as u8,
        s.behavior.click_controls as u8,
        s.behavior.startup as u8,
        s.behavior.border_glow as u8,
        s.behavior.battery_alert_pct,
        s.behavior.clock_24h as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_clamping() {
        let mut s = AppSettings::default();
        s.theme = ThemeId::FrostedSnow;
        s.style = BarStyle::Notch;
        s.position = BarPosition::Bottom;
        s.radius_px = 9;
        s.accent_rgb = (10, 20, 30);
        s.modules.bat = false;
        s.modules.net = false;
        s.behavior.auto_hide = true;
        s.behavior.startup = true;
        s.behavior.border_glow = true;
        s.behavior.battery_alert_pct = 30;
        s.behavior.clock_24h = false;

        let text = format_settings_str(&s);
        let mut parsed = AppSettings::default();
        assert!(!parsed.behavior.border_glow);
        assert!(parsed.behavior.clock_24h);
        apply_settings_str(&mut parsed, &text);

        assert_eq!(parsed.theme, ThemeId::FrostedSnow);
        assert_eq!(parsed.style, BarStyle::Notch);
        assert_eq!(parsed.position, BarPosition::Bottom);
        assert_eq!(parsed.radius_px, 9);
        assert_eq!(parsed.accent_rgb, (10, 20, 30));
        assert!(!parsed.modules.bat);
        assert!(!parsed.modules.net);
        assert!(parsed.behavior.auto_hide);
        assert!(parsed.behavior.startup);
        assert!(parsed.behavior.border_glow);
        assert_eq!(parsed.behavior.battery_alert_pct, 30);
        assert!(!parsed.behavior.clock_24h);

        apply_settings_str(
            &mut parsed,
            "radius=99\naccent=1,2\ntheme=unknown\nbeh_autohide=true\nbeh_bat_alert=77\nunknown_key=123\n",
        );
        assert_eq!(parsed.radius_px, 16);
        assert_eq!(parsed.accent_rgb, (10, 20, 30));
        assert_eq!(parsed.theme, ThemeId::ObsidianGlass);
        assert!(parsed.behavior.auto_hide);
        assert_eq!(parsed.behavior.battery_alert_pct, 20);
    }

    #[test]
    fn dark_on_accent_adapts_to_luminance() {
        let mut s = AppSettings::default();
        s.accent_rgb = (251, 191, 36); // bright amber
        assert_eq!(s.resolve_theme().dark_on_accent, (6, 19, 31));
        s.accent_rgb = (30, 58, 138); // dark indigo
        assert_eq!(s.resolve_theme().dark_on_accent, (248, 250, 252));
    }
}
