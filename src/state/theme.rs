#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeId {
    ObsidianGlass,
    FrostedSnow,
    Win11Mica,
    TokyoNight,
    OledPitch,
    NordicSlate,
}

impl ThemeId {
    pub const ALL: [ThemeId; 6] = [
        ThemeId::ObsidianGlass,
        ThemeId::FrostedSnow,
        ThemeId::Win11Mica,
        ThemeId::TokyoNight,
        ThemeId::OledPitch,
        ThemeId::NordicSlate,
    ];

    pub fn id_str(self) -> &'static str {
        match self {
            ThemeId::ObsidianGlass => "obsidian-glass",
            ThemeId::FrostedSnow => "frosted-light",
            ThemeId::Win11Mica => "mica-night",
            ThemeId::TokyoNight => "tokyo-night",
            ThemeId::OledPitch => "oled-pure",
            ThemeId::NordicSlate => "nordic-frost",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim() {
            "frosted-light" => ThemeId::FrostedSnow,
            "mica-night" => ThemeId::Win11Mica,
            "tokyo-night" => ThemeId::TokyoNight,
            "oled-pure" => ThemeId::OledPitch,
            "nordic-frost" => ThemeId::NordicSlate,
            _ => ThemeId::ObsidianGlass,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            ThemeId::ObsidianGlass => "Obsidian Glass",
            ThemeId::FrostedSnow => "Frosted Snow",
            ThemeId::Win11Mica => "Win11 Mica Dark",
            ThemeId::TokyoNight => "Tokyo Night",
            ThemeId::OledPitch => "OLED Pitch",
            ThemeId::NordicSlate => "Nordic Slate",
        }
    }

    pub fn palette_spec(self) -> ThemePresetSpec {
        match self {
            ThemeId::ObsidianGlass => ThemePresetSpec {
                bg_rgb: (12, 18, 32),
                text_rgb: (248, 250, 252),
                muted_rgb: (148, 163, 184),
                border_rgba: (255, 255, 255, 0.18),
                accent_rgb: (56, 189, 248),
                accent2_rgb: (52, 211, 153),
                is_light: false,
            },
            ThemeId::FrostedSnow => ThemePresetSpec {
                bg_rgb: (248, 250, 252),
                text_rgb: (15, 23, 42),
                muted_rgb: (71, 85, 105),
                border_rgba: (15, 23, 42, 0.14),
                accent_rgb: (37, 99, 235),
                accent2_rgb: (5, 150, 105),
                is_light: true,
            },
            ThemeId::Win11Mica => ThemePresetSpec {
                bg_rgb: (28, 28, 32),
                text_rgb: (250, 250, 250),
                muted_rgb: (161, 161, 170),
                border_rgba: (255, 255, 255, 0.12),
                accent_rgb: (96, 165, 250),
                accent2_rgb: (74, 222, 128),
                is_light: false,
            },
            ThemeId::TokyoNight => ThemePresetSpec {
                bg_rgb: (22, 24, 42),
                text_rgb: (192, 202, 245),
                muted_rgb: (122, 162, 247),
                border_rgba: (122, 162, 247, 0.28),
                accent_rgb: (187, 154, 247),
                accent2_rgb: (158, 206, 106),
                is_light: false,
            },
            ThemeId::OledPitch => ThemePresetSpec {
                bg_rgb: (0, 0, 0),
                text_rgb: (255, 255, 255),
                muted_rgb: (161, 161, 170),
                border_rgba: (255, 255, 255, 0.16),
                accent_rgb: (34, 211, 238),
                accent2_rgb: (16, 185, 129),
                is_light: false,
            },
            ThemeId::NordicSlate => ThemePresetSpec {
                bg_rgb: (46, 52, 64),
                text_rgb: (236, 239, 244),
                muted_rgb: (136, 192, 208),
                border_rgba: (136, 192, 208, 0.28),
                accent_rgb: (136, 192, 208),
                accent2_rgb: (163, 190, 140),
                is_light: false,
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemePresetSpec {
    pub bg_rgb: (u8, u8, u8),
    pub text_rgb: (u8, u8, u8),
    pub muted_rgb: (u8, u8, u8),
    pub border_rgba: (u8, u8, u8, f32),
    pub accent_rgb: (u8, u8, u8),
    pub accent2_rgb: (u8, u8, u8),
    pub is_light: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BarStyle {
    Islands,
    Unified,
    Notch,
    Minimal,
    Cyber,
}

impl BarStyle {
    pub const ALL: [BarStyle; 5] = [
        BarStyle::Islands,
        BarStyle::Unified,
        BarStyle::Notch,
        BarStyle::Minimal,
        BarStyle::Cyber,
    ];

    pub fn id_str(self) -> &'static str {
        match self {
            BarStyle::Islands => "islands",
            BarStyle::Unified => "unified",
            BarStyle::Notch => "notch",
            BarStyle::Minimal => "minimal",
            BarStyle::Cyber => "cyber",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim() {
            "unified" => BarStyle::Unified,
            "notch" => BarStyle::Notch,
            "minimal" => BarStyle::Minimal,
            "cyber" => BarStyle::Cyber,
            _ => BarStyle::Islands,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            BarStyle::Islands => "3-Island Pills",
            BarStyle::Unified => "Unified Waybar",
            BarStyle::Notch => "Dynamic Notch",
            BarStyle::Minimal => "Borderless Clear",
            BarStyle::Cyber => "Cyber Crisp",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            BarStyle::Islands => "Floating Left, Center & Right glass pills",
            BarStyle::Unified => "Edge-to-edge Linux top bar",
            BarStyle::Notch => "Tight centered macOS-style cluster",
            BarStyle::Minimal => "Zero pill background until hovered",
            BarStyle::Cyber => "Sharp corners + glowing neon edges",
        }
    }

    pub fn default_radius(self) -> u32 {
        match self {
            BarStyle::Islands => 13,
            BarStyle::Unified => 10,
            BarStyle::Notch => 15,
            BarStyle::Minimal => 13,
            BarStyle::Cyber => 6,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BarPosition {
    Top,
    Bottom,
}

impl BarPosition {
    pub const ALL: [BarPosition; 2] = [BarPosition::Top, BarPosition::Bottom];

    pub fn id_str(self) -> &'static str {
        match self {
            BarPosition::Top => "top",
            BarPosition::Bottom => "bottom",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim() {
            "bottom" => BarPosition::Bottom,
            _ => BarPosition::Top,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            BarPosition::Top => "Top Bar",
            BarPosition::Bottom => "Bottom Bar",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ResolvedTheme {
    pub bg_rgb: (u8, u8, u8),
    pub bg_alpha: f32,
    pub card_alpha: f32,
    pub settings_alpha: f32,
    pub text_rgb: (u8, u8, u8),
    pub muted_rgb: (u8, u8, u8),
    pub border_rgba: (u8, u8, u8, f32),
    pub specular_rgba: (u8, u8, u8, f32),
    pub hover_rgba: (u8, u8, u8, f32),
    pub inner_chip_rgba: (u8, u8, u8, f32),
    pub track_rgba: (u8, u8, u8, f32),
    pub accent_rgb: (u8, u8, u8),
    pub accent2_rgb: (u8, u8, u8),
    pub dark_on_accent: (u8, u8, u8),
    pub is_light: bool,
    pub is_cyber: bool,
    pub border_glow: bool,
    pub radius: f32,
    pub card_radius: f32,
}
