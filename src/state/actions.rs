use super::apps::AddTabFilter;
use super::models::PowerMode;
use super::settings::{BehaviorToggle, ModuleToggle, SettingsTab};
use super::theme::{BarPosition, BarStyle, ThemeId};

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
