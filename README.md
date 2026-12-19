# TopDeck

![TopDeck — Pure Rust Taskbar for Windows 11](img/topdeck-hero.png)

A lightweight, Linux-style taskbar and status bar replacement for **Windows 10 / 11**, written in **Pure Rust** directly on top of Win32, Direct2D, DirectWrite, WinRT SMTC, Windows Core Audio, DDC/CI + WMI, and Native WLAN APIs.

Designed to stay minimal, crisp, and fast without replacing or locking you out of the Windows shell.

---

## Preview

| Music, Audio & Native Wi-Fi | Themes, Bar Styles & Top/Bottom Docking |
| :---: | :---: |
| ![Music, Audio & Native Wi-Fi](img/topdeck-music-wifi.png) | ![6 Themes & 5 Bar Styles](img/topdeck-themes-styles.png) |

---

## Download (Windows 10 / 11)

Grab the latest pre-built release directly from **[Latest GitHub Release](https://github.com/amanansari12/TopDeck/releases/latest)**:

- **Windows Installer (Recommended):** [Download Latest `TopDeck-Setup-1.2.2-win64.exe`](https://github.com/amanansari12/TopDeck/releases/latest/download/TopDeck-Setup-1.2.2-win64.exe)  
  Installs to `%LOCALAPPDATA%\Programs\TopDeck`, adds Start Menu & Desktop shortcuts, and registers an uninstaller in Windows **Installed Apps**.
- **Portable ZIP:** [Download Latest `TopDeck-1.2.2-win64-portable.zip`](https://github.com/amanansari12/TopDeck/releases/latest/download/TopDeck-1.2.2-win64-portable.zip)  
  Extract and run `TopDeck.exe` directly with no installation.
- **What's New:** See [RELEASE_NOTES.md](RELEASE_NOTES.md) for the full `v1.2.2` changelog.

> **Note on Windows SmartScreen ("Windows protected your PC"):**  
> Because TopDeck is a newly released open-source app and does not yet have a paid Authenticode code-signing certificate, Windows Defender SmartScreen displays an *"unrecognized app"* prompt on first download.  
> - Click **More info → Run anyway** to launch safely.
> - **100% Open Source & Non-Intrusive:** All source code (`src/` and `installer/`) is fully visible in this repository—zero telemetry, no administrator rights required, and no Windows system files are modified. You can exit anytime (`Ctrl + Alt + Q` or `Shift + Right-Click`) or uninstall cleanly from Windows **Installed Apps**.
> - **Prefer to compile yourself?** Follow [Build from Source](#build-from-source) below to produce the exact same binary locally.

### Verify Download (`v1.2.2`)
Verify downloaded files in PowerShell against the checksums published on the [GitHub Release page](https://github.com/amanansari12/TopDeck/releases/latest):
```powershell
Get-FileHash TopDeck-Setup-1.2.2-win64.exe -Algorithm SHA256
Get-FileHash TopDeck-1.2.2-win64-portable.zip -Algorithm SHA256
```

---

## Key Features

### Flexible Bar Positioning & Auto-Hide
- **Top or Bottom Docking:** Switch live between **Top Bar** (default) and **Bottom Bar** in Settings. Popovers automatically open downward from the top or upward from the bottom.
- **AppBar Workspace Reservation:** Registers via `SHAppBarMessage` when pinned so maximized windows do not overlap the bar.
- **Flicker-Free Auto-Hide:** Collapses into a thin centered edge strip when idle (`Ctrl + Alt + P` or the Pin toggle button) and reveals smoothly on hover without overlapping the bar and popovers.
- **Fullscreen Awareness:** Automatically drops beneath fullscreen videos, browsers, and games when enabled.

### Start Button, App Dock & Searchable Pin Launcher (`+`)
- **Optional Start Button:** Standalone Windows Start pill placed cleanly to the left of the app dock (accent-tinted and toggleable in Settings).
- **Live Running & Pinned Apps:** Displays pinned apps alongside open windows with crisp proportional names (no `.exe` clutter, dynamic width so full names stay visible), native app icons (including Store/UWP and desktop apps), and an active dot indicator. The center island **grows toward the left** as you pin more apps.
- **Hover Window Previews:** Hovering over an open app icon displays a live DWM preview card with one-click **Pin / Unpin** and **Close** actions without leaving your current window.
- **Pin & Launch Apps Popover (`+`):** Search installed Start Menu apps live (auto-focused typing, blinking caret, `Ctrl + V`, `Esc` to clear/close), filter by **`All | Pinned | Open`**, scroll grouped sections (**Pinned to Dock**, **Running**, **Installed & Suggested**), and click **`+ Browse & Pin Custom App (.exe / .lnk)`** to pin any portable app or shortcut via the native Windows file picker.

### Music & Per-App Audio Controls
- **Live Media Integration:** Reads active **Spotify** and **Windows System Media (SMTC)** sessions (`Playing`, `Paused`, and compact idle states).
- **Accent-Aware Media Pill:** Stays calm muted grey when nothing is playing and follows your chosen accent color while active (badge, equalizer, and popover controls).
- **Interactive Media Card:** Shows track title, artist/source, live playback state, **seekable progress timeline** (click or drag to seek), transport buttons (Previous / Play-Pause / Next), master volume, and **per-app volume sliders**.

### Interactive Wi-Fi Manager (Native WLAN)
- **Live Connection Status:** Displays the active SSID and signal strength directly on the bar.
- **Click-Only Network Modal:**
  - **Wi-Fi Radio On/Off** toggle directly inside the card (follows your accent color along with the connected card & `Active` badge).
  - Multi-stage background scan (`WlanScan`) listing all visible networks in a **scrollable** list.
  - **Inline Password Drawer** with blinking caret, keyboard typing, and `Ctrl + V` clipboard paste support.
  - **Connect**, **Disconnect**, and **Forget** actions for saved/new profiles.

### System & Hardware Modules
- **System Monitor (`CPU` / `RAM` / `Net`):** Real-time processor load, memory percentage, and download speed on the bar, with a detailed System Monitor card on click featuring a compact single-row **`↓ Download` | `↑ Upload`** accent readout.
- **Display Brightness & Night Light:** Scroll directly on the pill or click to open the slider card (external monitors via **DDC/CI**, laptop internal displays via **WMI**), plus a live **Windows Night Light On/Off** toggle switch.
- **Volume & App Mixer:** Scroll on the pill or click to control master volume/mute and individual app sessions via **Windows Core Audio**.
- **Battery & Low Battery Alert:** Semantic battery icon (green / amber ≤ 35% / red ≤ 20%) with a Windows taskbar-style **charging plug icon**, automatic hide on desktops without a battery, and a configurable **3-second Low Battery Alert** toast (**`Off | 30% | 20%`**) with a one-click **Saver** button.
- **Recycle Bin:** Item indicator with hover preview to **Empty** (non-blocking confirmation dialog) and single-click shortcut to open the Recycle Bin.
- **Date & Time Calendar:** Click-only monthly calendar popover with Previous / Next month navigation and quick **Today** jump.

### Themes & Live Settings Studio (`TopDeck Settings`)
All changes apply live with zero restart required across **4 Settings tabs**:

1. **Themes & Glass** — 6 built-in themes (with full light-theme contrast across all popovers), 6 accent swatches with luminance-aware foreground contrast, and an **Accent Border Glow** toggle (off by default for clean neutral borders):
   - `Obsidian Glass` (dark slate)
   - `Frosted Snow` (light theme)
   - `Win11 Mica Dark`
   - `Tokyo Night`
   - `OLED Pitch`
   - `Nordic Slate`
2. **Bar Style & Shape** — 5 layout styles + corner radius slider (`4px` to `16px`) + Top/Bottom position switcher:
   - `3-Island Pills` — Floating Left, Center & Right pills
   - `Unified Waybar` — Edge-to-edge Linux-style bar
   - `Dynamic Notch` — Tight centered macOS-style cluster
   - `Borderless Clear` — Zero pill background until hovered
   - `Cyber Crisp` — Sharp corners with monospace font and optional accent border glow
3. **Modules** — Toggle each module live:
   - Start Button, Date & Time Pill, Music & Media Pill, CPU & RAM Usage, Network Down Speed, Display Brightness, Volume & App Mixer, Wi-Fi Network, Battery, Recycle Bin
4. **Apps & System** — Behavior toggles (Auto-Hide, Fullscreen Hide, Hover Popovers, Click-Only Hardware Cards), **Low Battery Alert (`Off | 30% | 20%`)**, and **Run TopDeck on Windows Startup** (instant `ONLOGON` Task Scheduler launch)

---

## Controls & Shortcuts

### Mouse Actions
| Target | Action | Behavior |
|---|---|---|
| **App Icon** | Left-Click | Focus window or launch app |
| **App Icon** | Right-Click | Pin / Unpin app |
| **App Icon** | Middle-Click | Close app window cleanly without switching away |
| **App Icon** | Scroll Wheel | Cycle through open/pinned apps |
| **App Icon** | Hover | Open window preview card with Pin & Close buttons |
| **Brightness / Volume** | Scroll Wheel | Adjust brightness (`±5%`) or volume directly |
| **Brightness / Volume / Stats** | Left-Click | Open detailed control/monitor card |
| **Wi-Fi / Date & Time** | Left-Click | Open interactive Wi-Fi manager / Calendar |
| **Music / Recycle Bin** | Hover / Click | Open popover card (clicking Music/Pin locks popover open) |
| **Empty Bar Area** | `Shift + Right-Click` | Exit TopDeck safely |

### Keyboard Shortcuts
| Shortcut | Action |
|---|---|
| `Ctrl + Alt + P` | Toggle **Pin** vs **Auto-Hide** mode |
| `Ctrl + Alt + Q` | Exit TopDeck cleanly |

---

## Build & Run (Windows 10 / 11)

Because TopDeck interfaces directly with native Windows APIs, it compiles and runs on **Windows 10 / 11** only.

### Prerequisites
1. **Rust toolchain** (`rustup` / `cargo`):
   ```powershell
   winget install Rustlang.Rustup
   ```
2. **Visual Studio C++ Build Tools** (required by the `windows` crate MSVC linker):
   - Install **Visual Studio** or **Visual Studio Build Tools** with the **"Desktop development with C++"** workload and the **Windows 10/11 SDK**.

### Build from Source & Run Tests
```powershell
git clone https://github.com/amanansari12/TopDeck.git
cd TopDeck
cargo test
cargo build --release
```

Run the compiled executable:
```powershell
.\target\release\topdeck.exe
```
Or package both the Windows installer and portable ZIP into `dist\`:
```powershell
.\package.ps1
```

*(If building from a plain terminal instead of the Developer PowerShell for VS, ensure `cl.exe` / `link.exe` from MSVC and the Windows SDK `Lib`/`Include` paths are on your environment, or launch from **Developer PowerShell for VS**.)*

---

## Configuration & Data Storage

TopDeck persists user preferences automatically with no manual config editing needed:

- **Settings file:** `%APPDATA%\topdeck\settings.tsv` *(automatically migrates legacy `%APPDATA%\aurabar\settings.tsv` on first read if present)*
- **Pinned apps:** `%APPDATA%\topdeck\pins.tsv`
- **Windows Startup entry (optional):** Task Scheduler `TopDeck` logon task (zero-delay `ONLOGON`)

---

## Project Architecture

```text
TopDeck/
├── Cargo.toml                  # Package manifest (windows = "0.58", size/LTO release profile)
├── Cargo.lock                  # Reproducible dependency lockfile
├── build.rs                    # Compiles Windows icon, DPI manifest & version metadata
├── package.ps1                 # Builds dist\ installer & portable ZIP release artifacts
├── README.md                   # Project overview, download links & usage guide
├── RELEASE_NOTES.md            # Changelog & release notes for v1.2.2
├── .gitignore                  # Excludes /target/, /installer/target/, /dist/ & local clutter
├── docs/
│   └── SECURE_CONNECT_ARCHITECTURE.md  # Draft spec for standalone mobile companion app
├── img/                        # Showcase banners & preview graphics for GitHub / LinkedIn
│   ├── topdeck-hero.png
│   ├── topdeck-music-wifi.png
│   └── topdeck-themes-styles.png
├── assets/
│   ├── topdeck.ico             # Multi-resolution Windows app icon
│   ├── topdeck.manifest        # PerMonitorV2 DPI & Windows 10/11 app manifest
│   └── topdeck.rc              # Win32 resource script (icon, manifest, version info)
├── installer/
│   ├── Cargo.toml              # Standalone Pure Rust Windows Setup & Uninstaller package
│   ├── build.rs & setup.rc     # Embeds TopDeck icon & installer metadata
│   └── src/main.rs             # Self-contained installer, shortcuts & Installed Apps uninstaller
└── src/
    ├── main.rs                 # Win32 message loops, AppBar docking, hotkeys, event routing
    ├── state.rs                # Themes, styles, modules, settings/pins persistence, app state
    ├── ui/
    │   ├── mod.rs              # UI module exports
    │   ├── canvas.rs           # WS_EX_LAYERED + Direct2D ID2D1DCRenderTarget + UpdateLayeredWindow
    │   ├── render_bar.rs       # Top/bottom bar layout, Start pill, app dock, status islands
    │   ├── render_popover.rs   # Music mixer, Wi-Fi manager, calendar, stats, preview & sliders
    │   └── render_settings.rs  # TopDeck Settings studio (4 tabs, theme cards, toggles, sliders)
    └── windows_api/
        ├── mod.rs              # Native backend exports
        ├── audio.rs            # Windows Core Audio master & per-app session mixer
        ├── brightness.rs       # DDC/CI external monitor & WMI laptop brightness control
        ├── media.rs            # Async WinRT SMTC worker (Spotify & system media sessions)
        └── system.rs           # WLAN API, CPU/RAM/Net sampler, app icons/windows, Recycle Bin, Startup
```

---

## Tech Stack
- **Language:** Pure Rust (Edition 2021)
- **Windows Bindings:** [`windows`](https://crates.io/crates/windows) `0.58`
- **Graphics & Text:** Direct2D (`ID2D1DCRenderTarget`), DirectWrite, WIC, Layered Windows (`UpdateLayeredWindow`)
- **System Integration:** Win32 `SHAppBarMessage`, WinRT `GlobalSystemMediaTransportControls`, Core Audio (`IAudioEndpointVolume` / `IAudioSessionManager2`), Native Wi-Fi (`wlanapi`), DDC/CI + WMI, IP Helper API
