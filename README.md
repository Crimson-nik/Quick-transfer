<div align="center">

<img src="crates/transfer-desktop/icons/icon.png" alt="QuickTransfer Logo" width="112" />

# QuickTransfer

**Fast, private, resumable file transfer and chat between your phone and PC — right over your Wi-Fi or hotspot, with zero cloud uploads.**

[![CI](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/ci.yml/badge.svg)](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/ci.yml)
[![Build Android APK](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/android-apk.yml/badge.svg)](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/android-apk.yml)
[![Desktop Release](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/desktop-release.yml/badge.svg)](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/desktop-release.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

[**Download for Windows & Linux**](https://github.com/Crimson-nik/Quick-transfer/releases/tag/desktop-latest) · [**Download for Android**](https://github.com/Crimson-nik/Quick-transfer/releases/tag/android-latest) · [Features](#features) · [Custom Themes](#custom-themes) · [Build from Source](#build-from-source)

</div>

---

## Downloads

| Platform | Installer | Updates |
| --- | --- | --- |
| **Windows (x64)** | [Latest Setup `.exe` / `.msi`](https://github.com/Crimson-nik/Quick-transfer/releases/tag/desktop-latest) (installs per-user, no admin required) | **Settings → App Updates → Check** |
| **Linux (x64)** | [Latest `.AppImage` / `.deb`](https://github.com/Crimson-nik/Quick-transfer/releases/tag/desktop-latest) | **Settings → App Updates → Check** |
| **Android (arm64-v8a)** | [Latest `.apk`](https://github.com/Crimson-nik/Quick-transfer/releases/tag/android-latest) | **Settings → App Updates → Check** (background resumable download) |

> **First-time Windows note:** Because release builds are currently unsigned open-source installers, Windows SmartScreen may ask once on first install — click **More info → Run anyway**. Every launch after that opens normally. Contributors interested in automated OSS signing can see [`docs/SIGNPATH_SETUP.md`](docs/SIGNPATH_SETUP.md).

---

## Features

### Fast, Private Local Transfers
- **End-to-end encrypted over local Wi-Fi or hotspot** — direct device-to-device connections with no cloud account, no file size caps, and no compression.
- **Resumable transfers** — large files and folders automatically pick up where they left off if Wi-Fi drops or the app is closed.
- **Fast folder streaming** — send folders containing hundreds of small files in a single smooth pass.
- **Duplicate file handling** — choose **Auto-rename**, **Skip**, or **Overwrite** in Settings.
- **Smart nearby discovery** — finds devices automatically on the same network, with a fresh **Scan** refresh, QR code / 6-digit PIN pairing, and optional manual fallback.
- **Automatically sorted Vault** — received files stay cleanly organized by type (**Images**, **Videos**, **Documents**, **Audio**, **Archives**, **Apps**, **Other**).

### Desktop App (Windows & Linux)
- **Built-in File Manager** — browse every drive (`C:\`, `D:\`, `E:\`, external drives, Linux mounts), jump straight into sorted Vault categories, create/rename/delete folders, search across subfolders, and drag files onto any paired device to send immediately.
- **Device Chat & Clipboard** — live online indicator, inline photo previews with lightbox, one-click **Open**, **In Files**, **Save Copy**, and **Move**, plus clipboard text and screenshot/image sharing.
- **Transfer Queue** — track active speeds, pause/resume/cancel transfers, and clear finished history.
- **Personalization** — 6 built-in color palettes (`Midnight`, `Obsidian`, `Nord`, `Solarized`, `Catppuccin`, `Emerald`), Dark/Light modes, 4 background styles (`Solid`, `Mica`, `Frosted Glass`, `Live Rays`), and custom theme folders.
- **Everyday Polish** — minimize to system tray on close, keep PC awake during large transfers, keyboard shortcuts (`Ctrl+/`), and built-in app updates.

### Android App
- **Organized File Browser** — recent files strip with thumbnails, category grid, quick shortcuts (WhatsApp, Camera, Screenshots, Telegram, Downloads, Saved, Vault), live Internal/SD storage bars, breadcrumbs with one-tap Up navigation, fast subfolder search, and multi-select batch send.
- **Background Transfers & Updates** — sends and app updates continue running safely when minimized or when your screen locks.
- **Android Integration** — share directly from any app via the system Share Sheet, paste screenshots or images straight into chat (or tap the clipboard button), export received files straight to `Downloads/QuickTransfer/`, and open files with one tap.
- **Matching Themes & Smooth Animations** — the same 6 color palettes, Dark/Light modes, floating navigation capsule, and optional animated light rays backdrop.

---

## Custom Themes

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
