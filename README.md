<div align="center">

<img src="crates/transfer-desktop/icons/icon.png" alt="QuickTransfer Logo" width="112" />

# QuickTransfer

**Fast, encrypted, resumable LAN file transfer with device-to-device chat, a sorted Vault, Samsung My Files–style Android browser, and RustyFiles-inspired themes — built in Rust.**

[![CI](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/ci.yml/badge.svg)](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/ci.yml)
[![Build Android APK](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/android-apk.yml/badge.svg)](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/android-apk.yml)
[![Desktop Release](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/desktop-release.yml/badge.svg)](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/desktop-release.yml)
[![Built in Rust](https://img.shields.io/badge/Built%20in-Rust-orange.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

[**Download Windows / Linux Installers**](https://github.com/Crimson-nik/Quick-transfer/releases/tag/desktop-latest) · [**Download Android APK**](https://github.com/Crimson-nik/Quick-transfer/releases/tag/android-latest) · [Architecture](#workspace-architecture) · [Custom Themes](#custom-themes-themetoml) · [Build from Source](#build-from-source)

</div>

---

## Downloads (Ready to Install)

| Platform | Download | In-App Updates |
| --- | --- | --- |
| **Windows (x64)** | [Latest NSIS Setup `.exe` / `.msi`](https://github.com/Crimson-nik/Quick-transfer/releases/tag/desktop-latest) — installs per-user to `%LOCALAPPDATA%\Programs\QuickTransfer` (no admin required) | **Settings → App Updates → Check** (`desktop-update.json` + SHA-256 verification) |
| **Linux (x64)** | [Latest `.AppImage` / `.deb`](https://github.com/Crimson-nik/Quick-transfer/releases/tag/desktop-latest) | **Settings → App Updates → Check** |
| **Android (arm64-v8a)** | [Latest signed `.apk`](https://github.com/Crimson-nik/Quick-transfer/releases/tag/android-latest) | **Settings → App Updates → Check** (`update.json`, resumable background downloads + sticky `Install` button) |

> **First-time Windows SmartScreen note:** Release builds are currently unsigned open-source binaries. On the first launch of the installer, click **More info → Run anyway** once — every launch afterwards opens cleanly with zero warnings. See [`docs/SIGNPATH_SETUP.md`](docs/SIGNPATH_SETUP.md) for free SignPath Foundation OSS code signing setup.

---

## Key Features

### Encrypted, Resumable Core (Pure Rust, `unsafe_code = "forbid"`)
- **Zero-cloud TLS 1.3 transport** with ECDSA P-256 self-signed certificates, SHA-256 fingerprint pinning, and per-pair 256-bit `X-Auth-Token` authentication.
- **Byte-exact crash-safe resume** with adaptive chunks (`1 / 4 / 8 / 16 MiB`) and SQLite WAL verified-chunk bitmaps.
- **Zero-overhead folder bundling (`QTBUNDL1`)** streams folders with 100+ small files in a single pass.
- **`BLAKE3` duplicate handling** — choose **Auto-rename**, **Skip**, or **Overwrite** in Settings on both PC and Android.
- **4-tier LAN / Hotspot discovery** — mDNS-SD → UDP multicast/broadcast → bounded `/24` subnet sweep → QR / 6-digit PIN / manual `IP:PORT` fallback, with **TTL pruning and full fresh-list `Scan`**.
- **Public Wi-Fi & Windows Firewall hardening** — path-traversal & Windows reserved-name sanitization (`CON`, `PRN`, `AUX`, `NUL`), single-use PIN lockout, registry-based firewall verification, and **Connected / Disconnect** firewall controls inside Settings.

### Desktop App (Windows & Linux — Tauri v2 + React + Rust)
- **RustyFiles-inspired theme engine** — **6 built-in palettes** (`Midnight`, `Obsidian`, `Nord`, `Solarized`, `Catppuccin`, `Emerald`), Dark/Light modes, and **4 materials**: `Solid` (~0% idle GPU, default), `Mica`, `Frosted Glass`, and lazy-loaded opt-in 30 FPS WebGL2 **`Live Rays`** (`ParticleRays`).
- **All-Drives File Manager** — browse `C:\`, `D:\`, `E:\`, USB drives, Linux `/proc/mounts`, and sorted Vault categories (`Images`, `Videos`, `Documents`, `Audio`, `Archives`, `Apps`, `Other`); breadcrumbs, sort, List/Grid toggle, New Folder / Rename / Safe Delete (`AgentGate`), **pure-Rust recursive `Deep` search**, and **drag-and-drop straight onto sidebar peers**.
- **Device-to-Device Chat & Clipboard** — live online/offline + latency badge, inline photo previews with lightbox, `Open` / `In Files` / `Save Copy` / `Move…`, search/pin/OTP copy, **clipboard text + image (BMP) push**, and pause/resume/cancel `Transfers` queue.
- **Power-User Essentials** — **system tray** minimize-to-background (`Close to tray` toggle), **keep-awake** during active transfers (zero idle processes), **Keyboard Shortcuts** modal (`Ctrl+/`, `Ctrl+1..4`, `F5`, `Esc`), low-RAM WebView2 tuning + preview cache auto-trim, and **in-app auto-updater**.

### Android App (Native Kotlin + Jetpack Compose + Rust JNI)
- **Samsung My Files–style `Files` tab** — Recent files carousel with thumbnails, 2×4 Categories grid, auto-detected **Shortcuts** (`WhatsApp Images/Video/Docs/Audio`, `WA Business`, `Camera`, `Screenshots`, `Telegram`, `Downloads`, `QT Saved`, `App Vault`), live `StatFs` storage bars (Internal + SD card), clickable breadcrumbs, native **`BackHandler`** navigation, **shared pure-Rust recursive search** with `ms` timing readout, and spring-animated **Vault Storage Dial** (`ContextMeter`).
- **Floating Pill UI & Full Animations** — translucent floating capsule bottom bar, pill chips/controls, matching 6 themes + Dark/Light, and opt-in **OpenGL ES 3.00 `#version 300 es` `ParticleRays`** live shader (`Eco 2.5k` / `Balanced 6k` / `Full 16.5k`) with lifecycle pause/resume.
- **Always-on Background Transfers & Updates** — `QuickTransferService` foreground service + `BackgroundTransferManager` keep big file sends alive when minimized or locked, and `UpdateDownloadManager` downloads APK updates to persistent `filesDir/updates/` with HTTP `Range` resume and a sticky **`Install`** button.
- **System Integration** — Share Sheet receiver (`ACTION_SEND` / `ACTION_SEND_MULTIPLE`), `quicktransfer://` deep link camera pairing, `MediaStore.Downloads` export + `Open` via `FileProvider`, clipboard send, and first-run **Quick Setup** permission guide.

---

## Custom Themes (`theme.toml`)

On Desktop, open **Settings → Appearance & Theme → Open Themes Folder** (creates `<config>/themes/Custom_Example/theme.toml`). Add a folder per theme:

```toml
name = "Tokyo Night"

[dark]
window_bg  = "#1a1b26"
content_bg = "#24283b"
sidebar_bg = "#16161e"
accent     = "#7aa2f7"
text       = "#c0caf5"
muted      = "#565f89"
border     = "#3b4261"

[light]
window_bg  = "#d5d6db"
content_bg = "#e9e9ed"
sidebar_bg = "#cbccd1"
accent     = "#34548a"
text       = "#343b58"
muted      = "#565a6e"
border     = "#b4b5b9"
```

Click **Refresh** in Settings to load it immediately.

---

## Workspace Architecture

| Crate / Folder | Purpose |
| --- | --- |
| [`crates/transfer-protocol`](crates/transfer-protocol) | Wire DTOs, QR/PIN URI codec, adaptive chunking, base64 resume bitmaps, path sanitizer, OTP extractor |
| [`crates/transfer-storage`](crates/transfer-storage) | Bundled SQLite WAL (Schema V3): identity, trusted peers (`auth_token`), resumable jobs, chunks, chat messages, exports, clipboard |
| [`crates/transfer-discovery`](crates/transfer-discovery) | mDNS-SD (`_quicktransfer._tcp.local.`), UDP multicast/broadcast fallback, TTL pruning, fresh `/24` subnet scan |
| [`crates/transfer-core`](crates/transfer-core) | TLS 1.3 pinned server & client, `QTBUNDL1` bundler, sorted `Vault`, Smart Save As, offline chat queue, shared **`fs_search`**, `doctor` |
| [`crates/transfer-cli`](crates/transfer-cli) | Headless `quicktransfer` CLI (`recv`, `pair`, `send`, `send-dir`, `msg`, `chat`, `save-as`, `relocate`, `clipboard`, `discover`, `vault`, `doctor`) |
| [`crates/transfer-desktop`](crates/transfer-desktop) | Tauri v2 desktop app (Rust backend, system tray, keep-awake, desktop auto-updater, React/Vite UI, lazy WebGL2 `ParticleRays`) |
| [`crates/transfer-ffi`](crates/transfer-ffi) | Android JNI bridge exposing `QuickTransferEngine` + `search_files` (`libtransfer_ffi.so`, `arm64-v8a`) |
| [`android/`](android) | Native Kotlin + Jetpack Compose Android app |

---

## Build from Source

```bash
# 1. Build desktop frontend
cd crates/transfer-desktop/frontend
npm install
npm run build

# 2. Build Rust workspace release binaries
cd ../../..
cargo build --release -p transfer-desktop -p transfer-cli
```

> **Linux dependencies** (Ubuntu/Debian):
> `sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libgtk-3-dev libssl-dev pkg-config libxcb-shape0-dev libxcb-xfixes0-dev libxdo-dev`

> **Windows note**: Run Cargo from **Developer PowerShell / x64 Native Tools Command Prompt** for Visual Studio Build Tools if `link.exe` is not on your default `PATH`.

### Tests & Lint

```bash
cargo test -p transfer-protocol -p transfer-storage -p transfer-discovery -p transfer-core -p transfer-ffi
cargo clippy --workspace --all-targets -- -D warnings
```

---

## License

Licensed under the [MIT License](LICENSE).
