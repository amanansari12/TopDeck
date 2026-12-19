pub mod actions;
pub mod apps;
pub mod models;
pub mod settings;
pub mod theme;

use std::time::Instant;

pub use actions::*;
pub use apps::*;
pub use models::*;
pub use settings::*;
pub use theme::*;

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
        let mut state = Self {
            open_tabs: default_open_tabs(),
            extra_catalog: default_extra_catalog(),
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
            tabs_group_rect: RectF {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
            popover_actions: Vec::new(),
            eq_phase: 0.0,
        };
        state.load_settings();
        state.bar_pinned = !state.settings.behavior.auto_hide;
        state.load_saved_pins();
        state
    }

    pub fn load_settings(&mut self) {
        let Some(path) = settings_path() else {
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
        let Some(path) = settings_path() else {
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

    pub fn save_pins(&self) {
        if cfg!(test) {
            return;
        }
        let Some(path) = pins_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, format_pins_tsv(&self.open_tabs));
    }

    fn load_saved_pins(&mut self) {
        let Some(path) = pins_path() else {
            return;
        };
        let Ok(content) = std::fs::read_to_string(path) else {
            return;
        };
        let loaded = parse_pins_tsv(&content, &mut self.next_dynamic_id);
        if !loaded.is_empty() {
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
            let already = self.open_tabs.iter().any(|t| tab_matches_window(t, w));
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

#[cfg(test)]
mod tests {
    use super::*;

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
