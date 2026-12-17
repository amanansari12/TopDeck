# AuraBar (Pure Rust)

A lightweight, Linux-style Windows taskbar bar written in **Pure Rust** using Win32, Direct2D, DirectWrite, WinRT SMTC, Core Audio, DDC/CI + WMI, and Native WLAN APIs.

## Features Implemented
- **Safe Testing Mode:** Floats as an always-on-top (`HWND_TOPMOST | WS_EX_NOACTIVATE`) top pill bar alongside your existing Windows taskbar—never locks you out. Press **`Ctrl + Alt + Q`** or **right-click** the bar to exit cleanly.
- **Left Island (App Icons + 4-Dot Drawer + Inline `+`):**
  - App icons for **Chrome**, **File Explorer**, **WhatsApp**, and **VS Code** on the same screen (`Alt + Tab` keeps working across everything).
  - Click any icon (or scroll wheel over the icons) to focus/launch that app.
  - Click **`+`** to add more app tabs inline (**Terminal**, **Spotify**, **Notepad**).
  - Click the **4-dotted icon** to shrink/pin the tabs strip; hover over the 4-dotted icon when shrunk to temporarily peek/open the tabs.
- **Center Island (Music + Date/Time):**
  - **Music Pill:** Reads live **Spotify** and **Windows System Media (SMTC)** sessions across 3 states (**Playing** with live equalizer, **Paused** with dimmed art/flat equalizer, and **Compact Idle Pill** when nothing is playing). Hovering opens the pill-shaped control box on top of fullscreen apps.
  - **Date & Time Pill:** Click-only (does not open on hover) to open an interactive monthly calendar.
- **Right Island (Hardware & Status):**
  - **Brightness:** Scroll directly or hover to drag slider (DDC/CI external monitors + WMI internal laptop displays).
  - **Volume:** Scroll directly or hover to drag slider / mute via Windows Core Audio (`IAudioEndpointVolume`).
  - **Wi-Fi:** Shows live connected SSID & signal, hover to see nearby networks and connect.
  - **Battery:** Shows live charge %, AC status, remaining time, and switches Windows Power Mode (`Saver` / `Balanced` / `Turbo`).

## Build & Run

1. Install Rust (if not already installed):
   ```powershell
   winget install Rustlang.Rustup
   ```
   *(Restart your terminal after installing so `cargo` is on `PATH`, and ensure Visual Studio "Desktop development with C++" build tools are installed.)*

2. Build and run:
   ```powershell
   cd aurabar
   cargo run --release
   ```
