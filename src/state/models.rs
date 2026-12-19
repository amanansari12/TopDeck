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
