use std::time::Instant;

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppIconKind {
    Chrome,
    Explorer,
    WhatsApp,
    VsCode,
    Terminal,
    Spotify,
    Notes,
    Monogram(char),
}

#[derive(Clone, Debug)]
pub struct OpenAppWindow {
    pub exe_name: String,
    pub exe_path: String,
    pub aumid: String,
    pub title: String,
    pub hwnd: isize,
    pub is_foreground: bool,
}

#[derive(Clone, Debug)]
pub struct AppTab {
    pub id: u32,
    pub name: String,
    pub exe_name: String,
    pub launch_cmd: String,
    pub launch_args: String,
    pub icon: AppIconKind,
    pub accent_rgb: (u8, u8, u8),
    pub pinned: bool,
    pub is_open: bool,
    pub hwnd: Option<isize>,
    pub window_title: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MediaPlaybackState {
    Playing,
    Paused,
    Idle,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MediaSource {
    Spotify,
    System,
}

#[derive(Clone, Debug)]
pub struct MediaInfo {
    pub state: MediaPlaybackState,
    pub source: MediaSource,
    pub title: String,
    pub artist: String,
    pub app_label: String,
    pub position_secs: u64,
    pub duration_secs: u64,
    pub has_spotify_session: bool,
    pub has_system_session: bool,
}

impl Default for MediaInfo {
    fn default() -> Self {
        Self {
            state: MediaPlaybackState::Idle,
            source: MediaSource::Spotify,
            title: String::new(),
            artist: String::new(),
            app_label: String::new(),
            position_secs: 0,
            duration_secs: 0,
            has_spotify_session: false,
            has_system_session: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PowerMode {
    Saver,
    Balanced,
    Turbo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppAudioSession {
    pub exe_name: String,
    pub label: String,
    pub volume_pct: u32,
    pub muted: bool,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct AudioInfo {
    pub volume_pct: u32,
    pub muted: bool,
    pub sessions: Vec<AppAudioSession>,
}

impl Default for AudioInfo {
    fn default() -> Self {
        Self {
            volume_pct: 50,
            muted: false,
            sessions: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct BrightnessInfo {
    pub level_pct: u32,
    pub night_light: bool,
}

impl Default for BrightnessInfo {
    fn default() -> Self {
        Self {
            level_pct: 80,
            night_light: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct WifiNetwork {
    pub ssid: String,
    pub profile_name: String,
    pub signal_pct: u32,
    pub secured: bool,
    pub security_label: String,
    pub auth_xml: String,
    pub cipher_xml: String,
    pub saved: bool,
    pub connected: bool,
}

#[derive(Clone, Debug)]
pub struct WifiInfo {
    pub enabled: bool,
    pub ssid: String,
    pub signal_pct: u32,
    pub band_label: String,
    pub ip_addr: String,
    pub networks: Vec<WifiNetwork>,
}

impl Default for WifiInfo {
    fn default() -> Self {
        Self {
            enabled: false,
            ssid: "Disconnected".to_string(),
            signal_pct: 0,
            band_label: String::new(),
            ip_addr: String::new(),
            networks: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct BatteryInfo {
    pub percent: u8,
    pub charging: bool,
    pub has_battery: bool,
    pub remaining_secs: Option<u32>,
    pub power_mode: PowerMode,
}

impl Default for BatteryInfo {
    fn default() -> Self {
        Self {
            percent: 100,
            charging: true,
            has_battery: false,
            remaining_secs: None,
            power_mode: PowerMode::Balanced,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RecycleBinInfo {
    pub items: u64,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct SystemStatsInfo {
    pub cpu_pct: u32,
    pub cpu_cores: u32,
    pub ram_pct: u32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub net_down_bps: u64,
    pub net_up_bps: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PopoverKind {
    Music,
    DateTime,
    Brightness,
    Volume,
    Wifi,
    Battery,
    BatteryAlert,
    SystemStats,
    RecycleBin,
    AddTab,
    AppPreview(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HoverZone {
    None,
    LauncherGroup,
    StartBtn,
    AppTab(u32),
    AddTabBtn,
    MusicPill,
    DateTimePill,
    SystemStatsPill,
    BrightnessPill,
    VolumePill,
    WifiPill,
    BatteryPill,
    RecycleBinBtn,
    SettingsBtn,
    PinToggle,
}

#[derive(Clone, Debug)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Clone, Debug)]
pub struct HitAction {
    pub rect: RectF,
    pub action: PopoverAction,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AddTabFilter {
    All,
    Pinned,
    Open,
}

#[derive(Clone, Debug)]
pub struct InstalledAppEntry {
    pub name: String,
    pub exe_name: String,
    pub launch_cmd: String,
    pub source: &'static str,
    pub icon: AppIconKind,
    pub accent_rgb: (u8, u8, u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PopoverAction {
    SourceSpotify,
    SourceSystem,
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    MediaSeekBar,
    BrightnessSlider,
    ToggleNightLight,
    VolumeSlider,
    ToggleMute,
    AppVolumeSlider(usize),
    ToggleAppMute(usize),
    SetPowerMode(PowerMode),
    ToggleWifiPower,
    RefreshWifiScan,
    SelectWifiNetwork(usize),
    FocusWifiPassword,
    ToggleWifiPasswordVisible,
    ToggleWifiAutoConnect,
    SubmitWifiPassword,
    CancelWifiDrawer,
    DisconnectWifi,
    ForgetWifi,
    OpenRecycleBin,
    EmptyRecycleBin,
    TogglePinTab(u32),
    PinInstalledApp(usize),
    AddTabFilterSelect(AddTabFilter),
    FocusAddTabSearch,
    ClearAddTabSearch,
    BrowseCustomApp,
    FocusOrLaunchApp(u32),
    CloseApp(u32),
    CalendarPrevMonth,
    CalendarNextMonth,
    CalendarToday,
    SettingsTabSelect(SettingsTab),
    SettingsPickTheme(ThemeId),
    SettingsPickAccent(u8, u8, u8),
    SettingsPickStyle(BarStyle),
    SettingsPickPosition(BarPosition),
    SettingsRadiusSlider,
    SettingsToggleModule(ModuleToggle),
    SettingsToggleBehavior(BehaviorToggle),
    SettingsPickBatteryAlert(u8),
    SettingsPickClockFormat(bool),
    SettingsResetDefaults,
    SettingsClose,
}

pub struct AppState {
    pub open_tabs: Vec<AppTab>,
    pub extra_catalog: Vec<AppTab>,
    pub active_tab_id: u32,
    pub next_dynamic_id: u32,

    // Bar visibility mode: Pinned (AppBar reserves space) vs Auto-Hide (full screen for apps)
    pub bar_pinned: bool,
    pub bar_hidden: bool,
    pub bar_hide_deadline: Option<Instant>,
    pub fullscreen_suppressed: bool,

    // Popover state (Hover for Music/Hardware, Click-Only for Date & AddTab)
    pub open_popover: Option<PopoverKind>,
    pub pinned_popover: Option<PopoverKind>,
    pub popover_leave_deadline: Option<Instant>,
    pub bat_alert_armed: bool,
    pub bat_alert_started_at: Option<Instant>,
    pub bat_alert_deadline: Option<Instant>,
    pub cursor_in_popover: bool,
    pub cursor_in_bar: bool,
    pub thumb_active: bool,
    pub hover_zone: HoverZone,
    pub suppress_bin_hover: bool,

    // Live Wi-Fi popover interactive state
    pub wifi_expanded_ssid: Option<String>,
    pub wifi_password: String,
    pub wifi_pw_visible: bool,
    pub wifi_pw_focused: bool,
    pub wifi_auto_connect: bool,
    pub wifi_error: Option<String>,
    pub wifi_scanning: bool,
    pub wifi_connecting_ssid: Option<String>,
    pub wifi_scroll_y: f32,

    // Pin & Launch Apps popover interactive state
    pub add_tab_search: String,
    pub add_tab_search_focused: bool,
    pub add_tab_filter: AddTabFilter,
    pub add_tab_scroll_y: f32,
    pub installed_apps: Vec<InstalledAppEntry>,
    pub installed_apps_loaded: bool,
    pub picking_custom_app: bool,
    pub caret_visible: bool,

    // Live hardware/system state
    pub media: MediaInfo,
    pub audio: AudioInfo,
    pub brightness: BrightnessInfo,
    pub wifi: WifiInfo,
    pub battery: BatteryInfo,
    pub recycle_bin: RecycleBinInfo,
    pub sys_stats: SystemStatsInfo,

    // Date / Calendar state
    pub time_str: String,
    pub date_str: String,
    pub cal_year: i32,
    pub cal_month: u32,
    pub today_year: i32,
    pub today_month: u32,
    pub today_day: u32,

    // Interactive slider drag tracking
    pub dragging_brightness: bool,
    pub dragging_volume: bool,
    pub dragging_app_volume: Option<usize>,
    pub dragging_seek: bool,

    // Theme, Layout Style & Settings Window state
    pub settings: AppSettings,
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub settings_actions: Vec<HitAction>,
    pub dragging_settings_radius: bool,

    // Dynamic UI hitboxes computed during render
    pub bar_hitboxes: Vec<(RectF, HoverZone)>,
    pub tabs_group_rect: RectF,
    pub popover_actions: Vec<HitAction>,
    pub eq_phase: f32,
}

impl AppState {
    pub fn new() -> Self {
        let open_tabs = vec![
            AppTab {
                id: 1,
                name: "Chrome".to_string(),
                exe_name: "chrome.exe".to_string(),
                launch_cmd: "chrome.exe".to_string(),
                launch_args: String::new(),
                icon: AppIconKind::Chrome,
                accent_rgb: (56, 189, 248),
                pinned: true,
                is_open: false,
                hwnd: None,
                window_title: String::new(),
            },
            AppTab {
                id: 2,
                name: "File Explorer".to_string(),
                exe_name: "explorer.exe".to_string(),
                launch_cmd: "explorer.exe".to_string(),
                launch_args: String::new(),
                icon: AppIconKind::Explorer,
                accent_rgb: (251, 191, 36),
                pinned: true,
                is_open: false,
                hwnd: None,
                window_title: String::new(),
            },
            AppTab {
                id: 3,
                name: "WhatsApp".to_string(),
                exe_name: "WhatsApp.exe".to_string(),
                launch_cmd: r"shell:AppsFolder\5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"
                    .to_string(),
                launch_args: String::new(),
                icon: AppIconKind::WhatsApp,
                accent_rgb: (52, 211, 153),
                pinned: true,
                is_open: false,
                hwnd: None,
                window_title: String::new(),
            },
            AppTab {
                id: 4,
                name: "VS Code".to_string(),
                exe_name: "Code.exe".to_string(),
                launch_cmd: "Code.exe".to_string(),
                launch_args: String::new(),
                icon: AppIconKind::VsCode,
                accent_rgb: (167, 139, 250),
                pinned: true,
                is_open: false,
                hwnd: None,
                window_title: String::new(),
            },
        ];

        let extra_catalog = vec![
            AppTab {
                id: 5,
                name: "Terminal".to_string(),
                exe_name: "WindowsTerminal.exe".to_string(),
                launch_cmd: r"shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"
                    .to_string(),
                launch_args: String::new(),
                icon: AppIconKind::Terminal,
                accent_rgb: (34, 211, 238),
                pinned: false,
                is_open: false,
                hwnd: None,
                window_title: String::new(),
            },
            AppTab {
                id: 6,
                name: "Spotify".to_string(),
                exe_name: "Spotify.exe".to_string(),
                launch_cmd: r"shell:AppsFolder\SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"
                    .to_string(),
                launch_args: String::new(),
                icon: AppIconKind::Spotify,
                accent_rgb: (30, 215, 96),
                pinned: false,
                is_open: false,
                hwnd: None,
                window_title: String::new(),
            },
            AppTab {
                id: 7,
                name: "Notepad".to_string(),
                exe_name: "Notepad.exe".to_string(),
                launch_cmd: r"shell:AppsFolder\Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"
                    .to_string(),
                launch_args: String::new(),
                icon: AppIconKind::Notes,
                accent_rgb: (251, 113, 133),
                pinned: false,
                is_open: false,
                hwnd: None,
                window_title: String::new(),
            },
        ];

        let mut state = Self {
            open_tabs,
            extra_catalog,
            active_tab_id: 1,
            next_dynamic_id: 100,
            suppress_bin_hover: false,
            bar_pinned: true,
            bar_hidden: false,
            bar_hide_deadline: None,
            fullscreen_suppressed: false,
            open_popover: None,
            pinned_popover: None,
            popover_leave_deadline: None,
            bat_alert_armed: true,
            bat_alert_started_at: None,
            bat_alert_deadline: None,
            cursor_in_popover: false,
            cursor_in_bar: false,
            thumb_active: false,
            hover_zone: HoverZone::None,
            wifi_expanded_ssid: None,
            wifi_password: String::new(),
            wifi_pw_visible: false,
            wifi_pw_focused: false,
            wifi_auto_connect: true,
            wifi_error: None,
            wifi_scanning: false,
            wifi_connecting_ssid: None,
            wifi_scroll_y: 0.0,
            add_tab_search: String::new(),
            add_tab_search_focused: false,
            add_tab_filter: AddTabFilter::All,
            add_tab_scroll_y: 0.0,
            installed_apps: Vec::new(),
            installed_apps_loaded: false,
            picking_custom_app: false,
            caret_visible: true,
            media: MediaInfo::default(),
            audio: AudioInfo::default(),
            brightness: BrightnessInfo::default(),
            wifi: WifiInfo::default(),
            battery: BatteryInfo::default(),
            recycle_bin: RecycleBinInfo::default(),
            sys_stats: SystemStatsInfo::default(),
            time_str: "--:--".to_string(),
            date_str: "---".to_string(),
            cal_year: 2026,
            cal_month: 12,
            today_year: 2026,
            today_month: 12,
            today_day: 17,
            dragging_brightness: false,
            dragging_volume: false,
            dragging_app_volume: None,
            dragging_seek: false,
            settings: AppSettings::default(),
            settings_open: false,
            settings_tab: SettingsTab::Themes,
            settings_actions: Vec::new(),
            dragging_settings_radius: false,
            bar_hitboxes: Vec::new(),
            tabs_group_rect: RectF { x: 0.0, y: 0.0, w: 0.0, h: 0.0 },
            popover_actions: Vec::new(),
            eq_phase: 0.0,
        };
        state.load_settings();
        state.bar_pinned = !state.settings.behavior.auto_hide;
        state.load_saved_pins();
        state
    }

    fn settings_path() -> Option<std::path::PathBuf> {
        std::env::var_os("APPDATA")
            .map(|p| std::path::PathBuf::from(p).join("topdeck").join("settings.tsv"))
    }

    pub fn load_settings(&mut self) {
        let Some(path) = Self::settings_path() else {
            return;
        };
        let raw = std::fs::read_to_string(&path).or_else(|_| {
            let legacy = std::env::var_os("APPDATA")
                .map(|p| std::path::PathBuf::from(p).join("aurabar").join("settings.tsv"))
                .unwrap_or_default();
            std::fs::read_to_string(legacy)
        });
        let Ok(raw) = raw else {
            return;
        };
        apply_settings_str(&mut self.settings, &raw);
    }

    pub fn save_settings(&self) {
        if cfg!(test) {
            return;
        }
        let Some(path) = Self::settings_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, format_settings_str(&self.settings));
    }

    pub fn active_tab(&self) -> Option<&AppTab> {
        self.open_tabs.iter().find(|t| t.id == self.active_tab_id)
    }

    pub fn toggle_pin_tab(&mut self, id: u32) {
        if let Some(idx) = self.open_tabs.iter().position(|t| t.id == id) {
            let new_pinned = !self.open_tabs[idx].pinned;
            self.open_tabs[idx].pinned = new_pinned;
            if !new_pinned && !self.open_tabs[idx].is_open {
                let removed = self.open_tabs.remove(idx);
                if self.active_tab_id == id {
                    self.active_tab_id = self.open_tabs.first().map(|t| t.id).unwrap_or(0);
                }
                if !self
                    .extra_catalog
                    .iter()
                    .any(|e| e.exe_name.eq_ignore_ascii_case(&removed.exe_name))
                {
                    self.extra_catalog.push(removed);
                }
            }
            self.save_pins();
            return;
        }
        if let Some(pos) = self.extra_catalog.iter().position(|t| t.id == id) {
            let mut tab = self.extra_catalog.remove(pos);
            if let Some(existing) = self
                .open_tabs
                .iter_mut()
                .find(|t| t.exe_name.eq_ignore_ascii_case(&tab.exe_name))
            {
                existing.pinned = true;
                self.active_tab_id = existing.id;
            } else {
                tab.pinned = true;
                self.active_tab_id = tab.id;
                self.open_tabs.push(tab);
            }
            self.save_pins();
        }
    }

    pub fn set_installed_apps(&mut self, raw: Vec<(String, String, String)>) {
        self.installed_apps = raw
            .into_iter()
            .map(|(name, exe_name, launch_cmd)| {
                let (icon, accent_rgb) = guess_icon_and_accent(&format!("{name} {exe_name}"));
                InstalledAppEntry {
                    name,
                    exe_name,
                    launch_cmd,
                    source: "Start Menu",
                    icon,
                    accent_rgb,
                }
            })
            .collect();
        self.installed_apps_loaded = true;
    }

    pub fn pin_installed_app(&mut self, idx: usize) {
        let Some(entry) = self.installed_apps.get(idx).cloned() else {
            return;
        };
        if let Some(existing) = self.open_tabs.iter_mut().find(|t| {
            t.launch_cmd.eq_ignore_ascii_case(&entry.launch_cmd)
                || t.name.eq_ignore_ascii_case(&entry.name)
        }) {
            existing.pinned = !existing.pinned;
            if !existing.pinned && !existing.is_open {
                let id = existing.id;
                self.open_tabs.retain(|t| t.id != id);
            }
            self.save_pins();
            return;
        }
        let id = self.next_dynamic_id;
        self.next_dynamic_id += 1;
        self.open_tabs.push(AppTab {
            id,
            name: entry.name,
            exe_name: entry.exe_name,
            launch_cmd: entry.launch_cmd,
            launch_args: String::new(),
            icon: entry.icon,
            accent_rgb: entry.accent_rgb,
            pinned: true,
            is_open: false,
            hwnd: None,
            window_title: String::new(),
        });
        self.save_pins();
    }

    pub fn pin_custom_path(&mut self, path: &str) {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return;
        }
        let file = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
        let lower = file.to_ascii_lowercase();
        let name = if lower.ends_with(".lnk") || lower.ends_with(".exe") {
            let stem = &file[..file.len() - 4];
            let mut chars = stem.replace(['_', '-'], " ");
            if let Some(first) = chars.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            chars
        } else {
            friendly_app_name(file)
        };
        let exe_name = if lower.ends_with(".lnk") {
            format!("{}.exe", &file[..file.len() - 4])
        } else {
            file.to_string()
        };
        if let Some(existing) = self.open_tabs.iter_mut().find(|t| {
            t.launch_cmd.eq_ignore_ascii_case(trimmed)
                || (t.name.eq_ignore_ascii_case(&name) && t.exe_name.eq_ignore_ascii_case(&exe_name))
        }) {
            existing.pinned = true;
            self.save_pins();
            return;
        }
        let (icon, accent_rgb) = guess_icon_and_accent(&format!("{name} {exe_name}"));
        let id = self.next_dynamic_id;
        self.next_dynamic_id += 1;
        self.open_tabs.push(AppTab {
            id,
            name,
            exe_name,
            launch_cmd: trimmed.to_string(),
            launch_args: String::new(),
            icon,
            accent_rgb,
            pinned: true,
            is_open: false,
            hwnd: None,
            window_title: String::new(),
        });
        self.save_pins();
    }

    fn pins_path() -> Option<std::path::PathBuf> {
        std::env::var_os("APPDATA").map(|p| std::path::PathBuf::from(p).join("topdeck").join("pins.tsv"))
    }

    pub fn save_pins(&self) {
        if cfg!(test) {
            return;
        }
        let Some(path) = Self::pins_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, format_pins_tsv(&self.open_tabs));
    }

    fn load_saved_pins(&mut self) {
        let Some(path) = Self::pins_path() else {
            return;
        };
        let Ok(content) = std::fs::read_to_string(path) else {
            return;
        };
        let loaded = parse_pins_tsv(&content, &mut self.next_dynamic_id);
        if !loaded.is_empty() {
            // Keep any preset items not already pinned in extra_catalog
            let mut all_presets = std::mem::take(&mut self.open_tabs);
            all_presets.extend(std::mem::take(&mut self.extra_catalog));
            self.extra_catalog = all_presets
                .into_iter()
                .filter(|p| {
                    !loaded
                        .iter()
                        .any(|l| l.exe_name.eq_ignore_ascii_case(&p.exe_name))
                })
                .map(|mut p| {
                    p.pinned = false;
                    p
                })
                .collect();
            self.active_tab_id = loaded[0].id;
            self.open_tabs = loaded;
        }
    }

    pub fn sync_open_windows(&mut self, windows: &[OpenAppWindow]) -> bool {
        let mut changed = false;

        // 1. Update existing tabs (pinned stay even if closed; unpinned removed if closed)
        let mut i = 0;
        while i < self.open_tabs.len() {
            let matched = windows
                .iter()
                .find(|w| tab_matches_window(&self.open_tabs[i], w));

            if let Some(w) = matched {
                if !w.aumid.is_empty()
                    && !self.open_tabs[i]
                        .launch_cmd
                        .to_ascii_lowercase()
                        .starts_with("shell:")
                {
                    self.open_tabs[i].launch_cmd = format!(r"shell:AppsFolder\{}", w.aumid);
                } else if !self.open_tabs[i].launch_cmd.contains('\\')
                    && !self.open_tabs[i].launch_cmd.contains(':')
                    && (!w.exe_path.is_empty() || is_pwa_proxy(&w.exe_name))
                {
                    let safe_cmd =
                        safe_launch_cmd_for_window(&w.exe_name, &w.exe_path, &w.aumid, &w.title);
                    if !safe_cmd.to_ascii_lowercase().contains("\\windowsapps\\") {
                        self.open_tabs[i].launch_cmd = safe_cmd;
                    }
                }
                if !self.open_tabs[i].is_open
                    || self.open_tabs[i].hwnd != Some(w.hwnd)
                    || self.open_tabs[i].window_title != w.title
                {
                    self.open_tabs[i].is_open = true;
                    self.open_tabs[i].hwnd = Some(w.hwnd);
                    self.open_tabs[i].window_title = w.title.clone();
                    changed = true;
                }
                if w.is_foreground && self.active_tab_id != self.open_tabs[i].id {
                    self.active_tab_id = self.open_tabs[i].id;
                    changed = true;
                }
                i += 1;
            } else if self.open_tabs[i].pinned {
                if self.open_tabs[i].is_open || self.open_tabs[i].hwnd.is_some() {
                    self.open_tabs[i].is_open = false;
                    self.open_tabs[i].hwnd = None;
                    self.open_tabs[i].window_title.clear();
                    changed = true;
                }
                i += 1;
            } else {
                // Unpinned app was closed -> remove its icon automatically
                if self.active_tab_id == self.open_tabs[i].id {
                    self.active_tab_id = self.open_tabs.first().map(|t| t.id).unwrap_or(0);
                }
                self.open_tabs.remove(i);
                changed = true;
            }
        }

        // 2. Add any newly opened unpinned apps so user can switch effortlessly
        for w in windows {
            let already = self
                .open_tabs
                .iter()
                .any(|t| tab_matches_window(t, w));
            if !already {
                let (icon, accent_rgb) = guess_icon_and_accent(&w.exe_name);
                let short_name = if is_pwa_proxy(&w.exe_name) {
                    friendly_pwa_name(&w.title)
                } else {
                    friendly_app_name(&w.exe_name)
                };
                let safe_cmd = if w.exe_path.is_empty() && w.aumid.is_empty() {
                    w.exe_name.clone()
                } else {
                    safe_launch_cmd_for_window(&w.exe_name, &w.exe_path, &w.aumid, &w.title)
                };
                let new_id = self.next_dynamic_id;
                self.next_dynamic_id += 1;
                if w.is_foreground {
                    self.active_tab_id = new_id;
                }
                self.open_tabs.push(AppTab {
                    id: new_id,
                    name: short_name,
                    exe_name: w.exe_name.clone(),
                    launch_cmd: safe_cmd,
                    launch_args: String::new(),
                    icon,
                    accent_rgb,
                    pinned: false,
                    is_open: true,
                    hwnd: Some(w.hwnd),
                    window_title: w.title.clone(),
                });
                changed = true;
            }
        }

        changed
    }
}

pub fn is_pwa_proxy(exe: &str) -> bool {
    let l = exe.to_ascii_lowercase();
    l == "chrome_proxy.exe" || l == "msedge_proxy.exe"
}

fn friendly_pwa_name(title: &str) -> String {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return "Web App".to_string();
    }
    let clean = trimmed
        .strip_suffix(" - Google Chrome")
        .or_else(|| trimmed.strip_suffix(" - Microsoft Edge"))
        .unwrap_or(trimmed)
        .trim();
    if clean.is_empty() {
        "Web App".to_string()
    } else {
        clean.to_string()
    }
}

fn tab_matches_window(tab: &AppTab, w: &OpenAppWindow) -> bool {
    if is_pwa_proxy(&tab.exe_name) || is_pwa_proxy(&w.exe_name) {
        if !(is_pwa_proxy(&tab.exe_name) && is_pwa_proxy(&w.exe_name)) {
            return false;
        }
        return tab.hwnd == Some(w.hwnd)
            || tab.name.eq_ignore_ascii_case(&friendly_pwa_name(&w.title));
    }
    exe_names_match(&tab.exe_name, &w.exe_name)
}

fn find_pwa_shortcut(exe_name: &str, title: &str) -> Option<String> {
    let app_name = friendly_pwa_name(title);
    if app_name == "Web App" {
        return None;
    }
    let appdata = std::env::var_os("APPDATA")?;
    let programs = std::path::PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs");
    let subdirs: &[&str] = if exe_name.eq_ignore_ascii_case("chrome_proxy.exe") {
        &["Chrome Apps", ""]
    } else {
        &["Edge Apps", ""]
    };
    let want = format!("{app_name}.lnk").to_ascii_lowercase();
    for sub in subdirs {
        let dir = if sub.is_empty() {
            programs.clone()
        } else {
            programs.join(sub)
        };
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if let Some(fname) = p.file_name().and_then(|s| s.to_str()) {
                    if fname.to_ascii_lowercase() == want {
                        return Some(p.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    None
}

pub fn exe_names_match(a: &str, b: &str) -> bool {
    let al = a.to_ascii_lowercase();
    let bl = b.to_ascii_lowercase();
    if al == bl {
        return true;
    }
    al.contains("whatsapp") && bl.contains("whatsapp")
}

/// Converts Store AUMIDs / protected `WindowsApps\` paths / Chrome PWAs into
/// reliable launch targets (`shell:AppsFolder\<AppID>` or Start Menu `.lnk`).
pub fn safe_launch_cmd_for_window(
    exe_name: &str,
    exe_path: &str,
    aumid: &str,
    title: &str,
) -> String {
    if !aumid.is_empty() {
        return format!(r"shell:AppsFolder\{aumid}");
    }
    if is_pwa_proxy(exe_name) {
        if let Some(lnk) = find_pwa_shortcut(exe_name, title) {
            return lnk;
        }
    }
    let low_path = exe_path.to_ascii_lowercase();
    if !low_path.contains("\\windowsapps\\") {
        return exe_path.to_string();
    }
    let low_exe = exe_name.to_ascii_lowercase();
    if low_exe.contains("whatsapp") {
        return r"shell:AppsFolder\5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".to_string();
    }
    if low_exe == "spotify.exe" {
        return r"shell:AppsFolder\SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".to_string();
    }
    if low_exe == "windowsterminal.exe" || low_exe == "wt.exe" {
        return r"shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".to_string();
    }
    if low_exe == "notepad.exe" {
        return r"shell:AppsFolder\Microsoft.WindowsNotepad_8wekyb3d8bbwe!App".to_string();
    }
    if let Some(pos) = low_path.find("\\windowsapps\\") {
        let after = &exe_path[pos + "\\windowsapps\\".len()..];
        let pkg_dir = after.split('\\').next().unwrap_or("");
        if let Some((left, pub_id)) = pkg_dir.split_once("__") {
            if let Some((pkg_name, _)) = left.split_once('_') {
                if !pkg_name.is_empty() && !pub_id.is_empty() {
                    return format!(r"shell:AppsFolder\{pkg_name}_{pub_id}!App");
                }
            }
        }
    }
    exe_name.to_string()
}

pub fn friendly_app_name(exe: &str) -> String {
    let low = exe.to_ascii_lowercase();
    match low.as_str() {
        "chrome.exe" | "chrome" | "chrome_proxy.exe" => return "Chrome".to_string(),
        "msedge.exe" | "msedge" | "msedge_proxy.exe" | "msedgewebview2.exe" => {
            return "Edge".to_string()
        }
        "brave.exe" | "brave" => return "Brave".to_string(),
        "firefox.exe" | "firefox" => return "Firefox".to_string(),
        "explorer.exe" | "explorer" => return "File Explorer".to_string(),
        "code.exe" | "code" => return "VS Code".to_string(),
        "windowsterminal.exe" | "wt.exe" => return "Terminal".to_string(),
        "pwsh.exe" | "powershell.exe" => return "PowerShell".to_string(),
        "cmd.exe" => return "CMD".to_string(),
        "spotify.exe" | "spotify" => return "Spotify".to_string(),
        "notepad.exe" | "notepad" => return "Notepad".to_string(),
        "discord.exe" | "discord" => return "Discord".to_string(),
        "obs64.exe" => return "OBS Studio".to_string(),
        "vlc.exe" | "vlc" => return "VLC".to_string(),
        _ if low.contains("whatsapp") => return "WhatsApp".to_string(),
        _ => {}
    }
    let base = if exe.len() >= 4 && exe.as_bytes()[exe.len() - 4..].eq_ignore_ascii_case(b".exe") {
        &exe[..exe.len() - 4]
    } else {
        exe
    };
    let stem = base.replace(['_', '-'], " ");
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => "App".to_string(),
    }
}

fn apply_settings_str(settings: &mut AppSettings, raw: &str) {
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

fn format_settings_str(s: &AppSettings) -> String {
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

fn format_pins_tsv(tabs: &[AppTab]) -> String {
    let mut out = String::new();
    for tab in tabs.iter().filter(|t| t.pinned) {
        let clean_name = tab.name.replace(['\t', '\n', '\r'], " ");
        let clean_exe = tab.exe_name.replace(['\t', '\n', '\r'], " ");
        let clean_cmd = tab.launch_cmd.replace(['\t', '\n', '\r'], " ");
        let clean_args = tab.launch_args.replace(['\t', '\n', '\r'], " ");
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            clean_name, clean_exe, clean_cmd, clean_args
        ));
    }
    out
}

fn parse_pins_tsv(content: &str, next_id: &mut u32) -> Vec<AppTab> {
    let mut loaded = Vec::new();
    for line in content.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 3 {
            continue;
        }
        let name = parts[0].trim();
        let exe = parts[1].trim();
        let mut cmd = parts[2].trim().to_string();
        let exe_low = exe.to_ascii_lowercase();
        let cmd_low = cmd.to_ascii_lowercase();
        if exe_low.contains("whatsapp")
            && (cmd == "whatsapp:"
                || cmd.starts_with("shell:AppsFolder\\5319275A")
                || cmd_low.contains("\\windowsapps\\"))
        {
            cmd = r"shell:AppsFolder\5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".to_string();
        } else if exe_low == "spotify.exe"
            && (cmd == "spotify:" || cmd_low.contains("\\windowsapps\\"))
        {
            cmd = r"shell:AppsFolder\SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".to_string();
        } else if cmd_low.contains("\\windowsapps\\") {
            cmd = safe_launch_cmd_for_window(exe, &cmd, "", name);
        } else if exe.eq_ignore_ascii_case("Code.exe") && cmd == "code" {
            cmd = "Code.exe".to_string();
        }
        let args = parts.get(3).map(|s| s.trim()).unwrap_or("");
        if exe.is_empty() {
            continue;
        }
        let (icon, accent_rgb) = guess_icon_and_accent(exe);
        let id = *next_id;
        *next_id += 1;
        loaded.push(AppTab {
            id,
            name: name.to_string(),
            exe_name: exe.to_string(),
            launch_cmd: cmd,
            launch_args: args.to_string(),
            icon,
            accent_rgb,
            pinned: true,
            is_open: false,
            hwnd: None,
            window_title: String::new(),
        });
    }
    loaded
}

fn guess_icon_and_accent(exe: &str) -> (AppIconKind, (u8, u8, u8)) {
    let low = exe.to_ascii_lowercase();
    if low.contains("chrome") {
        (AppIconKind::Chrome, (56, 189, 248))
    } else if low == "explorer.exe" {
        (AppIconKind::Explorer, (251, 191, 36))
    } else if low.contains("whatsapp") {
        (AppIconKind::WhatsApp, (52, 211, 153))
    } else if low == "code.exe" {
        (AppIconKind::VsCode, (167, 139, 250))
    } else if low.contains("terminal") || low == "pwsh.exe" || low == "cmd.exe" {
        (AppIconKind::Terminal, (34, 211, 238))
    } else if low.contains("spotify") {
        (AppIconKind::Spotify, (30, 215, 96))
    } else if low.contains("notepad") || low.contains("obsidian") {
        (AppIconKind::Notes, (251, 113, 133))
    } else {
        let ch = exe
            .chars()
            .find(|c| c.is_ascii_alphanumeric())
            .unwrap_or('A')
            .to_ascii_uppercase();
        let palette = [
            (96, 165, 250),
            (244, 114, 182),
            (45, 212, 191),
            (251, 146, 60),
            (192, 132, 252),
        ];
        let color = palette[(ch as usize) % palette.len()];
        (AppIconKind::Monogram(ch), color)
    }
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
    fn pins_tsv_sanitizes_and_migrates() {
        let tabs = vec![
            AppTab {
                id: 1,
                name: "My\tApp\nName".to_string(),
                exe_name: "my\tapp.exe".to_string(),
                launch_cmd: "C:\\Apps\\my\rapp.exe".to_string(),
                launch_args: "--flag\tval".to_string(),
                icon: AppIconKind::Monogram('M'),
                accent_rgb: (1, 2, 3),
                pinned: true,
                is_open: false,
                hwnd: None,
                window_title: String::new(),
            },
            AppTab {
                id: 2,
                name: "Unpinned".to_string(),
                exe_name: "skip.exe".to_string(),
                launch_cmd: "skip.exe".to_string(),
                launch_args: String::new(),
                icon: AppIconKind::Monogram('S'),
                accent_rgb: (1, 2, 3),
                pinned: false,
                is_open: true,
                hwnd: None,
                window_title: String::new(),
            },
        ];

        let tsv = format_pins_tsv(&tabs);
        assert_eq!(tsv.lines().count(), 1);
        assert_eq!(tsv.lines().next().unwrap().split('\t').count(), 4);

        let mut next_id = 100;
        let parsed = parse_pins_tsv(
            "WhatsApp\tWhatsApp.exe\twhatsapp:\t\n\
             Spotify\tSpotify.exe\tC:\\Program Files\\WindowsApps\\Spotify\\Spotify.exe\t\n\
             VS Code\tCode.exe\tcode\t\n\
             BadLine\tOnlyTwo\n\
             EmptyExe\t\tfoo.exe\t\n",
            &mut next_id,
        );
        assert_eq!(parsed.len(), 3);
        assert_eq!(next_id, 103);
        assert_eq!(
            parsed[0].launch_cmd,
            r"shell:AppsFolder\5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"
        );
        assert_eq!(
            parsed[1].launch_cmd,
            r"shell:AppsFolder\SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"
        );
        assert_eq!(parsed[2].launch_cmd, "Code.exe");
    }

    #[test]
    fn safe_launch_cmd_resolves_aumid_and_windowsapps() {
        assert_eq!(
            safe_launch_cmd_for_window("app.exe", "C:\\foo\\app.exe", "Pub.App_abc!Main", "App"),
            r"shell:AppsFolder\Pub.App_abc!Main"
        );
        assert_eq!(
            safe_launch_cmd_for_window(
                "MyApp.exe",
                r"C:\Program Files\WindowsApps\Vendor.MyApp_1.2.3.0_x64__8wekyb3d8bbwe\MyApp.exe",
                "",
                "MyApp"
            ),
            r"shell:AppsFolder\Vendor.MyApp_8wekyb3d8bbwe!App"
        );
        assert_eq!(
            safe_launch_cmd_for_window(
                "notepad.exe",
                r"C:\Program Files\WindowsApps\Microsoft.WindowsNotepad_11_x64__8wekyb3d8bbwe\Notepad.exe",
                "",
                "Notepad"
            ),
            r"shell:AppsFolder\Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"
        );
        assert_eq!(
            safe_launch_cmd_for_window("tool.exe", r"C:\Tools\tool.exe", "", "Tool"),
            r"C:\Tools\tool.exe"
        );
    }

    #[test]
    fn friendly_app_name_and_matching() {
        assert_eq!(friendly_app_name("Code.exe"), "VS Code");
        assert_eq!(friendly_app_name("my_cool-tool.EXE"), "My cool tool");
        assert_eq!(friendly_app_name("café.exe"), "Café");
        assert_eq!(friendly_app_name("αβ.exe"), "Αβ");
        assert_eq!(friendly_app_name(""), "App");
        assert!(exe_names_match("WhatsApp.exe", "whatsapp.root.exe"));
        assert!(!exe_names_match("chrome.exe", "msedge.exe"));
    }

    #[test]
    fn dark_on_accent_adapts_to_luminance() {
        let mut s = AppSettings::default();
        s.accent_rgb = (251, 191, 36); // bright amber
        assert_eq!(s.resolve_theme().dark_on_accent, (6, 19, 31));
        s.accent_rgb = (30, 58, 138); // dark indigo
        assert_eq!(s.resolve_theme().dark_on_accent, (248, 250, 252));
    }

    #[test]
    fn extra_catalog_unpinned_and_custom_pin_works() {
        let mut state = AppState::new();
        assert!(
            state.extra_catalog.iter().all(|t| !t.pinned),
            "extra_catalog defaults must start unpinned"
        );
        state.set_installed_apps(vec![(
            "Obsidian".to_string(),
            "Obsidian.exe".to_string(),
            r"C:\Users\Test\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Obsidian.lnk".to_string(),
        )]);
        let before = state.open_tabs.len();
        state.pin_installed_app(0);
        assert_eq!(state.open_tabs.len(), before + 1);
        assert!(state.open_tabs.iter().any(|t| t.name == "Obsidian" && t.pinned));
        // Pinning again toggles off and removes closed entry
        state.pin_installed_app(0);
        assert_eq!(state.open_tabs.len(), before);

        state.pin_custom_path(r"D:\Tools\my_portable-app.exe");
        let after_custom = state.open_tabs.len();
        assert_eq!(after_custom, before + 1);
        assert!(state.open_tabs.iter().any(|t| t.name == "My portable app" && t.pinned));
        // Duplicate path does not add a second copy
        state.pin_custom_path(r"D:\Tools\my_portable-app.exe");
        assert_eq!(state.open_tabs.len(), after_custom);
    }
}
