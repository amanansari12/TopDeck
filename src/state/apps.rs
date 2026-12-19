use std::path::PathBuf;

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

pub(super) fn default_open_tabs() -> Vec<AppTab> {
    vec![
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
            launch_cmd: r"shell:AppsFolder\5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".to_string(),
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
    ]
}

pub(super) fn default_extra_catalog() -> Vec<AppTab> {
    vec![
        AppTab {
            id: 5,
            name: "Terminal".to_string(),
            exe_name: "WindowsTerminal.exe".to_string(),
            launch_cmd: r"shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".to_string(),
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
            launch_cmd: r"shell:AppsFolder\SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".to_string(),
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
            launch_cmd: r"shell:AppsFolder\Microsoft.WindowsNotepad_8wekyb3d8bbwe!App".to_string(),
            launch_args: String::new(),
            icon: AppIconKind::Notes,
            accent_rgb: (251, 113, 133),
            pinned: false,
            is_open: false,
            hwnd: None,
            window_title: String::new(),
        },
    ]
}

pub(super) fn pins_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("topdeck").join("pins.tsv"))
}

pub fn is_pwa_proxy(exe: &str) -> bool {
    let l = exe.to_ascii_lowercase();
    l == "chrome_proxy.exe" || l == "msedge_proxy.exe"
}

pub(super) fn friendly_pwa_name(title: &str) -> String {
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

pub(super) fn tab_matches_window(tab: &AppTab, w: &OpenAppWindow) -> bool {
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
    let programs = PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs");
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

pub(super) fn format_pins_tsv(tabs: &[AppTab]) -> String {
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

pub(super) fn parse_pins_tsv(content: &str, next_id: &mut u32) -> Vec<AppTab> {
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

pub(super) fn guess_icon_and_accent(exe: &str) -> (AppIconKind, (u8, u8, u8)) {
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
}
