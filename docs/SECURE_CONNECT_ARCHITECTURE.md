# Secure Connect — Full Architecture & Feature Specification

> **Status:** Draft Architecture Plan  
> **Companion Project to:** TopDeck (Windows 10 / 11 Pure Rust Taskbar)  
> **Core Principle:** **Standalone-first, zero bloat.** Secure Connect runs independently on Windows and mobile; when both Secure Connect and TopDeck are installed on the same PC, a small companion icon automatically appears in TopDeck with drag-and-drop file sending.

---

## 1. What We Are Trying to Build

**Secure Connect** is a lightweight, local-network (LAN) bridge between a **Windows 10/11 PC** and a **Mobile Phone (iOS / Android)** — combining the simplicity of **AirDrop / LocalSend** with the folder & clipboard control of **KDE Connect**.

### Goals
- **Direct local sharing:** Transfer files and folders over the same Wi-Fi network at full LAN speed with **zero cloud servers**, zero accounts, and zero file-size caps.
- **Controlled folder access:** Let a paired phone browse, download from, and optionally upload to **only explicitly allowed folders** on the PC.
- **Two-way opt-in clipboard sync:** Access the PC's clipboard from the phone and send the phone's clipboard back to the PC — strictly when paired and allowed.
- **Standalone + optional TopDeck integration:** Users can install and run Secure Connect with the normal Windows taskbar or alongside TopDeck. When both are present, TopDeck shows a minimal icon where users can **drag & drop any file** to send it straight to their paired phone.

### Non-Goals
- No cloud relay, remote internet access, or user accounts in v1 (local Wi-Fi / LAN only).
- No bundling of networking, TLS, QR generation, or HTTP server code directly into TopDeck's ~800 KB executable.
- No silent/unconsented access to PC folders or mobile clipboard data.

---

## 2. High-Level System Architecture

```mermaid
flowchart LR
    subgraph PC["Windows 10 / 11 PC"]
        SC["Secure Connect Daemon (Rust)"]
        FS["Folder Allowlist Sandbox"]
        CB["Windows Clipboard Engine"]
        DISC["mDNS / UDP Discovery"]
        STORE["Paired Devices & Keys (DPAPI)"]
        TD["TopDeck Taskbar (Optional)"]

        SC <--> FS
        SC <--> CB
        SC <--> DISC
        SC <--> STORE
        TD <-->|"Named Pipe IPC"| SC
    end

    subgraph LAN["Local Wi-Fi (Encrypted mTLS / TLS 1.3)"]
        LINK["HTTPS + WebSocket"]
    end

    subgraph Phone["Mobile Device (iOS / Android)"]
        UI["Phase 1: Mobile Web UI (PWA) / Phase 3: Native App"]
        MFS["Local Files / Share Sheet"]
        MCB["Mobile Clipboard (Explicit / Foreground)"]

        UI <--> MFS
        UI <--> MCB
    end

    SC <--> LINK <--> UI
```

### Component Responsibilities

| Component | Responsibility |
| --- | --- |
| **Secure Connect Daemon (Windows)** | Standalone pure-Rust tray app managing pairing, TLS server, discovery, permissions, file streaming, clipboard API, transfer queue, and IPC server. |
| **Folder Allowlist Sandbox** | Enforces exact directory boundaries (`canonicalize` + prefix check), `Read-Only` vs `Read/Write` modes, hidden/system file filtering, and optional max-upload size. |
| **Windows Clipboard Engine** | Watches clipboard changes (`AddClipboardFormatListener`), exposes text/URLs/images to authorized devices, and writes incoming phone clipboard items when permitted. |
| **Discovery Service** | Announces presence on the LAN via mDNS (`_secureconnect._tcp.local`) and lightweight UDP beacon, with QR code & manual IP fallback. |
| **Paired Devices & Keystore** | Stores device identity certificates, trusted peer fingerprints, folder grants, and clipboard toggles — encrypted at rest using Windows **DPAPI**. |
| **TopDeck Bridge (Optional)** | Minimal client inside TopDeck connecting to a local Windows Named Pipe (`\\.\pipe\secure-connect-ipc`). Shows the companion icon only when Secure Connect is active and accepts dragged files via `IDropTarget`. |
| **Mobile Client** | **Phase 1:** Responsive mobile web app (PWA) served directly from the PC over HTTPS — zero App Store wait. **Phase 3:** Native Flutter / React Native app adding OS Share Sheet, background notifications, and richer file browsing. |

---

## 3. How It Works End-to-End

### 3.1 Pairing & Connection Flow

```mermaid
sequenceDiagram
    participant PC as Secure Connect (PC)
    participant Phone as Mobile Phone
    participant TD as TopDeck (Optional)

    PC->>PC: Generate Ed25519/ECDSA identity cert & key (DPAPI)
    PC->>PC: Start TLS 1.3 listener on LAN port + mDNS announce
    TD->>PC: Connect Named Pipe IPC (auto-detected)
    PC-->>TD: State: Ready (no phone paired)

    Phone->>PC: Scan QR Code (IP, Port, Cert Fingerprint, 1-time Token)
    Note over PC,Phone: Or confirm 6-digit PIN via mDNS discovery
    PC->>PC: User clicks "Allow" & sets permissions (Folders + Clipboard)
    PC->>Phone: Issue pinned client identity / session token
    Phone-->>PC: Mutual-authenticated TLS 1.3 + WebSocket established
    PC-->>TD: State: Connected ("Pixel / iPhone")
```

### 3.2 Drag-and-Drop File Send (From PC to Phone via TopDeck)
1. User drags one or more files/folders from File Explorer (or Desktop) onto the **Secure Connect icon** in TopDeck.
2. TopDeck's `IDropTarget` highlights the icon during drag-hover and captures the dropped `HDROP` file paths.
3. TopDeck sends `{"cmd":"send_files","paths":[...],"target":"default"}` over the Named Pipe IPC to Secure Connect.
4. Secure Connect verifies the paired phone is connected, queues the files (streaming chunk-by-chunk, zero full-file RAM buffering), and pushes a real-time notification/download offer over WebSocket.
5. For folders, Secure Connect optionally streams a **ZIP archive on the fly** (or preserves folder hierarchy in the native mobile app).
6. Secure Connect emits progress events back over IPC; TopDeck renders a compact progress popover directly beneath the icon (matching TopDeck's theme, accent, and 3-second completion toast style).

### 3.3 Browsing Allowed PC Folders from Mobile
1. Phone opens the **Folders** tab and requests `GET /api/v1/folders`.
2. PC returns only explicitly shared folders with their IDs, friendly names, and access mode (`ro` / `rw`) — **never raw Windows paths** unless desired.
3. Phone browses a directory via `GET /api/v1/folders/{folder_id}/list?path=sub/dir`.
4. PC resolves `canonical_root.join(rel_path)`, verifies `resolved.starts_with(&canonical_root)` (blocking `..` traversal, symlinks escaping root, and reserved device names), and returns file metadata (name, size, modified time, MIME type, thumbnail availability).
5. Phone downloads any file via HTTP Range-capable streaming (`GET /api/v1/folders/{folder_id}/download?path=...`) or streams a whole folder as `.zip`.
6. If the folder is marked **Read/Write**, the phone can upload files into it (`POST /api/v1/folders/{folder_id}/upload`) with collision handling (`rename` / `overwrite` / `skip`).

### 3.4 Two-Way Clipboard Sync
- **PC → Phone (Automatic when allowed & app is open / Pull on demand):**
  - PC monitors clipboard via `AddClipboardFormatListener`.
  - When user copies text/URL (or optionally an image), PC pushes the update over the encrypted WebSocket **only** if `clipboard_pc_to_phone == true`.
  - On the phone, the latest PC clipboard appears live inside the app (with a one-tap **Copy** button) or updates immediately in foreground.
- **Phone → PC (Explicit Push when allowed):**
  - User taps **Send Phone Clipboard** inside the mobile app (or uses OS Share Sheet / iOS Action button).
  - If `clipboard_phone_to_pc == true`, PC writes the text/image to the Windows clipboard via `SetClipboardData` and optionally shows a subtle 2–3s toast (*"Clipboard received from iPhone"*).

---

## 4. Complete Feature List

### Phase 1 — Core MVP (Standalone PC + Mobile Web UI/PWA)
- **QR Code & 6-Digit PIN Pairing:** Zero-config onboarding on the same Wi-Fi, with manual IP:Port fallback.
- **Device Management:** List paired devices, rename friendly labels, pause/disconnect temporarily, or **Revoke/Forget** permanently.
- **Allowed Folders Manager (PC):**
  - Add/remove folders with drag-and-drop or native folder picker.
  - Per-folder permission: **Read-Only** vs **Read/Write**.
  - Optional toggle: *"Hide dotfiles / hidden system files"*.
- **Mobile Folder Browser:**
  - Browse allowed PC folders, sort by name/date/size, quick filename filter.
  - Streamed single-file download with **HTTP Range resume**.
  - On-the-fly **folder download as ZIP**.
  - Multi-file upload from phone into `Read/Write` folders.
- **Instant File Send (Push):**
  - PC → Phone push from Secure Connect tray window or Windows right-click **"Send to Phone"** context menu.
  - Phone → PC push saved to a configurable **Inbox Folder** (e.g., `Downloads\Secure Connect`).
- **Opt-In Clipboard Sync:**
  - Independent toggles: **`PC → Phone`** and **`Phone → PC`** (both configurable per device).
  - Supports plain text, URLs, and optional PNG/JPEG images.
  - One-click **Pause Clipboard** privacy switch.
- **Live Transfer Progress & History:**
  - Speed (MB/s), ETA, percentage, cancel button, and clearable recent transfer log.
- **Windows Tray App & Autostart:**
  - Runs silently in the background with minimal RAM/CPU; optional instant `ONLOGON` Task Scheduler startup (same pattern as TopDeck).

### Phase 2 — Optional TopDeck Taskbar Integration
- **Automatic Detection:** TopDeck checks the Named Pipe / install marker — shows **zero icon and zero overhead** when Secure Connect isn't running.
- **Companion Icon on Right Island:** Crisp phone/link icon with live status dot (Green = phone connected, Accent = transferring, Muted = idle/disconnected).
- **Direct Drag-and-Drop onto Bar Icon:** Drop single files, multiple files, or folders directly onto TopDeck to send instantly to the active paired phone.
- **Compact Popover Card:** Shows paired device name, connection status, quick **Send File**, **Send PC Clipboard**, **Pause Sync**, and **Open Secure Connect** actions.
- **Transfer Progress Toast:** Non-intrusive 3s completion/error toast below/above the icon (respecting TopDeck theme, accent, Top/Bottom docking, and auto-hide rules).

### Phase 3 — Native Mobile App (iOS & Android)
- **OS Share Sheet Integration:** Send photos, videos, PDFs, links, or text from *any* app straight to your PC.
- **Background Receive Notifications:** Native notification when the PC pushes a file with instant Save / Open / Preview.
- **Rich Previews:** Thumbnails for images/videos, inline PDF/text viewer, audio preview without downloading the full folder.
- **Folder Upload / Photo Backup:** Select multiple photos/videos (or entire folders) to upload cleanly with progress & retry.
- **Biometric App Lock (Optional):** Require Face ID / Touch ID / fingerprint before opening allowed PC folders.
- **Quick Actions / Widgets:** iOS Action Button / Shortcut & Android Quick Settings tile for *"Send Clipboard to PC"* or *"Send Latest Photo"*.

### Phase 4 — Power User Extras
- **Multiple Paired Devices:** Pair a phone, tablet, and second laptop with separate folder/clipboard permissions per device.
- **Temporary Guest Share Links:** One-time expiring QR link for a single file/folder without permanently pairing a friend's phone.
- **Clipboard History (Optional inside Secure Connect):** Keep the last N synced snippets cleanly inside the companion app (keeping TopDeck uncluttered).
- **Optional Sensitive-Content Filter:** Auto-skip clipboard sync when text looks like a password manager entry (honors Windows' `ExcludeClipboardContentFromMonitorProcessing` format!).

---

## 5. Security & Privacy Architecture

> **Rule #1:** Never trust a Wi-Fi network name (SSID) alone. Any router or hotspot can spoof an SSID. All access control is enforced cryptographically.

| Threat | Mitigation |
| --- | --- |
| **Passive sniffing on shared Wi-Fi** | All HTTP, WebSocket, and file streams run inside **TLS 1.3** with pinned certificates generated uniquely per installation. |
| **Rogue device on same Wi-Fi** | One-time high-entropy pairing token embedded in QR code (expires in 60s) + explicit user approval on PC. Subsequent connections require pinned client identity / mTLS. |
| **Path traversal (`../../Windows`)** | Never expose raw OS paths. Resolve every request with `std::fs::canonicalize`, reject symlinks/junctions escaping the allowlisted root, and validate against reserved Windows names (`CON`, `PRN`, `AUX`, `NUL`, etc.). |
| **Unintended clipboard leaks** | Separate `PC → Phone` and `Phone → PC` toggles, manual Pause button, and respect Windows' `ExcludeClipboardContentFromMonitorProcessing` / `CanIncludeInClipboardHistory` markers set by password managers (1Password, Bitwarden, KeePass). |
| **Unwanted writes/overwrites** | Folders default to **Read-Only**. Even in `Read/Write` mode, uploads default to safe auto-rename (`file (1).ext`) and reject executables if configured. |
| **Compromised / lost phone** | One-click **Revoke Device** immediately invalidates its certificate/token and closes active sockets. |
| **Unsecured local IPC** | Restrict the Windows Named Pipe DACL strictly to the **current user's SID** so no other local account can hijack `send_files` commands. |
| **Key storage on PC** | Private keys and paired-device tokens are protected with **Windows DPAPI** (`CryptProtectData`). |

---

## 6. TopDeck ↔ Secure Connect IPC Contract

Communication uses newline-delimited JSON over a user-scoped Windows Named Pipe:  
`\\.\pipe\topdeck-secure-connect-v1`

### Events (Secure Connect → TopDeck)
```json
{ "event": "status", "paired_device": "Aman's iPhone", "connected": true, "clipboard_paused": false }
{ "event": "transfer_progress", "id": "tx-42", "filename": "report.pdf", "pct": 64, "speed_bps": 18400000 }
{ "event": "transfer_done", "id": "tx-42", "filename": "report.pdf", "ok": true }
{ "event": "transfer_error", "id": "tx-42", "filename": "report.pdf", "error": "Phone disconnected" }
```

### Commands (TopDeck → Secure Connect)
```json
{ "cmd": "get_status" }
{ "cmd": "send_files", "paths": ["C:\\Users\\Aman\\Desktop\\photo.jpg"] }
{ "cmd": "send_clipboard" }
{ "cmd": "toggle_clipboard_pause" }
{ "cmd": "open_ui" }
```

### Failure & Decoupling Guarantees
- If Secure Connect is **not installed** or **not running**, TopDeck's non-blocking pipe check simply sees `NotFound`, hides the icon, and retries gently every few seconds (or on demand) with zero UI stutter.
- TopDeck never parses LAN sockets, TLS certs, or user folders — it only displays state and forwards dropped file paths.

---

## 7. Known Limitations & How We Work Through Them

| Limitation | Why It Happens | How We Work Around It |
| --- | --- | --- |
| **iOS & Android block silent background clipboard reading** | iOS 14+ shows an *"Allow Paste"* banner and freezes background apps; Android 10+ restricts background clipboard access. | Treat clipboard sync as **live while app is open + explicit push/pull** via in-app button, Share Sheet, or iOS Action Button / Android Tile. Keep **PC → Phone** push automatic when allowed. |
| **Same Wi-Fi can still block device-to-device traffic** | Campus, hotel, office, and guest routers often enable **AP / Client Isolation**. | Primary discovery via mDNS/UDP; show a clear diagnostic when blocked, with **QR + manual IP fallback** and tip to use **phone hotspot** or Private Wi-Fi. |
| **Windows Defender Firewall prompt** | Listening on a LAN port triggers a firewall dialog on first launch. | Bind strictly to LAN, detect blocked inbound state during onboarding, and show a concise prompt guiding the user to allow **Private networks** (or add an optional installer firewall rule). |
| **Self-signed HTTPS warnings in mobile browsers (Phase 1 PWA)** | iOS Safari / Chrome warn on unknown self-signed certificates when accessing `https://192.168.x.x`. | **Phase 1:** Offer a one-step local Root CA trust option (optional) or PIN-verified HTTP-only ephemeral fallback with app-layer ECDH/AES-GCM encryption (*Web Crypto*) so browsers never show scary warnings while keeping traffic 100% encrypted! **Phase 3 (Native App):** Pin certs silently inside the app — zero warnings ever. |
| **Drag-and-drop on layered Win32 windows (`TopDeck`)** | TopDeck uses `WS_EX_LAYERED` + `WS_EX_NOACTIVATE` + `UpdateLayeredWindow`. Standard `WM_DROPFILES` can behave inconsistently on transparent pixels. | Register a proper COM **`IDropTarget`** (`RegisterDragDrop`) on `bar_hwnd` (with `OleInitialize`) and hit-test the Secure Connect icon hitbox in `DragOver` / `Drop` — showing a crisp drop-zone highlight while dragging. |
| **Sending folders from Explorer or large multi-GB files** | Raw folders aren't single HTTP payloads, and buffering multi-GB files kills RAM. | Stream files in **64–256 KB chunks** directly from disk to TLS socket (`tokio::fs` + HTTP Range). For folders, **stream-ZIP on the fly** in Phase 1 PWA, and add recursive hierarchy sync with resume in Phase 3 native app. |
| **Wi-Fi drops / laptop sleep mid-transfer** | Laptops sleep, phones switch cellular/Wi-Fi or lock screen. | Use WebSocket heartbeats (ping/pong), exponential backoff auto-reconnect, HTTP `Range` byte-offset resume for downloads, and chunked resumable uploads. |
| **Wi-Fi SSID spoofing** | Matching SSID names alone provides zero real security. | Enforce **cryptographic device pairing** (QR token / pinned cert / mTLS). Use *"same LAN subnet"* only as a reachability optimization, never as trust. |
| **iOS Safari background tab pausing downloads** | Mobile browsers suspend background JS/sockets after ~30 seconds. | Keep downloads as **native browser HTTP downloads** (which continue outside JS), and solve background push/notifications completely in the **Phase 3 native app**. |
| **Password manager clipboard leaks** | Users copy passwords/OTPs without thinking about clipboard sync. | Respect Windows' `ExcludeClipboardContentFromMonitorProcessing` clipboard format, add a one-click **Pause Sync** switch, and optionally skip auto-syncing high-entropy short strings or allow an optional auto-clear timer. |
| **App Store / Play Store distribution friction** | Publishing native mobile apps takes review time and developer accounts ($99/yr Apple). | Launch **Phase 1 with the embedded Mobile Web UI (PWA)** served directly from the PC — works on iPhone & Android immediately with zero store approval, validating everything before building native apps. |
| **Different file types / iPhone HEIC photos** | Windows viewers sometimes stumble on `.heic` uploads from iPhone. | Offer an optional client-side setting on iOS (*"Convert photos to JPEG on upload"* vs *"Keep original HEIC"*). |

---

## 8. Recommended Tech Stack & Repo Layout

### Tech Stack
- **PC Daemon (`secure-connect-pc`):**
  - **Language:** Pure Rust (matching TopDeck's speed & low memory footprint).
  - **Async & Server:** `tokio`, `axum`, `rustls` (TLS 1.3 / mTLS), WebSockets (`tokio-tungstenite` / `axum::extract::ws`).
  - **Discovery:** `mdns-sd` + lightweight UDP broadcast fallback.
  - **Crypto & Pairing:** `rcgen` (per-device certs), `qrcode` (QR matrix rendering), Windows DPAPI (`windows` crate).
  - **Desktop Integration:** Win32 tray icon, `AddClipboardFormatListener`, `IDropTarget` (inside TopDeck only).
  - **Folder Streaming:** `async_zip` or custom streaming ZIP writer.
- **Mobile Phase 1 (Embedded PWA):**
  - Single lightweight, zero-CDN static HTML/CSS/JS bundle embedded right into the Rust binary via `include_bytes!`.
- **Mobile Phase 3 (Native App):**
  - **Flutter** (single codebase for iOS + Android, great Share Sheet / file picker / crypto libraries, crisp animations).
- **TopDeck Bridge (in existing `TopDeck` repo):**
  - ~150–250 lines inside a new `src/windows_api/secure_connect.rs` module using the existing `windows` crate (Named Pipe client + `IDropTarget`).

### Suggested Multi-Repo / Workspace Layout
```text
SecureConnect/
├── daemon/                    # Standalone Rust Windows app (tray + HTTPS/WS + IPC)
│   ├── src/
│   │   ├── main.rs            # Tray loop, single-instance lock, lifecycle
│   │   ├── server.rs          # axum TLS 1.3 API + WebSocket events
│   │   ├── discovery.rs       # mDNS + UDP beacon
│   │   ├── pairing.rs         # QR code token + 6-digit PIN verification
│   │   ├── sandbox.rs         # Folder allowlist, canonicalize, safe ZIP streaming
│   │   ├── clipboard.rs       # Windows clipboard listener + privacy filters
│   │   ├── ipc.rs             # User-SID-scoped Named Pipe server for TopDeck
│   │   └── keystore.rs        # DPAPI-encrypted certs & paired devices
│   └── web_ui/                # Embedded mobile-first PWA (Phase 1)
├── mobile/                    # Phase 3 Flutter app (iOS & Android)
└── docs/
    └── ARCHITECTURE.md        # Companion copy of this spec
```

---

## 9. Phased Implementation Roadmap

| Phase | Milestone | Deliverable | Key Risk Retired |
| --- | --- | --- | --- |
| **Phase 1** | **Standalone PC + Web/PWA MVP** | Pair via QR on same Wi-Fi, browse allowed folders (RO/RW), download/upload files & ZIP folders, push/pull clipboard. | Validates LAN reachability, security model, folder sandbox, and real daily UX with zero App Store delay. |
| **Phase 2** | **TopDeck Optional Bridge** | Named Pipe client in TopDeck, auto-hiding companion icon, `IDropTarget` drag-and-drop file sending, transfer progress popover. | Proves seamless drag-to-bar UX without bloating TopDeck when Secure Connect isn't installed. |
| **Phase 3** | **Native Mobile App (iOS / Android)** | Flutter app with Share Sheet (*"Send to Laptop"*), silent cert pinning, background receive notifications, media thumbnails, biometrics. | Removes mobile browser TLS warnings & background tab limits. |
| **Phase 4** | **Polish & Power Features** | Multi-device permission profiles, guest expiring QR share links, clipboard history drawer, auto-resumable folder sync. | Scales from single-user tool to full AirDrop/KDE Connect alternative. |

---

## 10. Open Decisions Before Starting Code

1. **Name & branding:** Stick with **Secure Connect** or pick a shorter name (e.g., *DeckLink*, *DeckDrop*, *TopDrop*)?
2. **Phase 1 transport:** Start with **local self-signed HTTPS** or **HTTP + Web Crypto (ECDH + AES-GCM)** to avoid Safari/Chrome certificate warnings in the browser MVP?
3. **Default folder policy:** Require every folder to be manually added (recommended), or offer quick presets for `Desktop`, `Downloads`, and `Pictures` as **Read-Only** during onboarding?
4. **TopDeck drop behavior:** Should dragging a file onto the TopDeck icon **send immediately** to the default paired phone, or pop a quick chooser if 2+ devices are paired?
