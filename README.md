# QuickTransfer

[![CI](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/ci.yml/badge.svg)](https://github.com/Crimson-nik/Quick-transfer/actions/workflows/ci.yml)
[![Built in Rust](https://img.shields.io/badge/Built%20in-Rust-orange.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Fast, encrypted, resumable LAN file transfer with a dedicated App Vault and device-to-device chat — built in Rust.**

No cloud servers, no accounts, no WhatsApp self-chats, no broken USB MTP cables. Pair two devices once over TLS 1.3 and enjoy:

- **High-speed Wi-Fi transfers** with adaptive chunk sizing (`1 / 4 / 8 / 16 MiB`) and zero-overhead small-file bundling (`QTBUNDL1`) for folders of hundreds of small files.
- **Crash-safe resume from the exact byte** — every verified chunk hash is persisted in SQLite WAL. Kill Wi-Fi or restart the app mid-transfer and it picks up right where it left off.
- **Duplicate / delta skipping** using `BLAKE3` so re-sending identical files takes zero extra bandwidth.
- **Device-to-device chat threads** — send text messages, URLs, clipboard items, and files inside one persistent thread per paired device (with offline queueing, search, category filters, pins, and 1-tap OTP copy!).
- **Dedicated QuickTransfer Vault + Smart "Save As"**:
  - Incoming files land atomically inside `<vault_root>/media/<peer_id>/<YYYY-MM>/`.
  - **Save Copy** exports a copy wherever you want while keeping the Vault copy safe.
  - **Move to Folder** moves huge files out to save disk space while keeping the chat message linked — **you can always open it from chat**.
  - Reclaim Vault space anytime for files that already have a live exported copy.
- **4-tier network fallback** — mDNS-SD → UDP multicast → bounded `/24` subnet sweep → QR/PIN URI or manual `IP:PORT` (+ diagnostics inside Settings).
- **Public Wi-Fi hardening** — `unsafe_code = "forbid"` across core crates, ECDSA P-256 self-signed certs with SHA-256 fingerprint pinning, **per-pair 256-bit `X-Auth-Token` (constant-time anti-spoofing)**, single-use 6-digit PINs (5-min TTL, 5-attempt lockout), and full path-traversal / Windows reserved name (`CON`, `PRN`, `AUX`, `NUL`) sanitization.

---

## Workspace Architecture

| Crate / Folder | Purpose |
| --- | --- |
| [`crates/transfer-protocol`](crates/transfer-protocol) | Wire DTOs, headers, QR/PIN URI codec, adaptive chunking, base64 resume bitmaps, path sanitizer, OTP extractor |
| [`crates/transfer-storage`](crates/transfer-storage) | Bundled SQLite (WAL, Schema V3): identity, trusted peers (`auth_token`), resumable jobs, chunk bitmaps, chat messages (`is_pinned`, `reply_to_msg_id`), `file_exports`, clipboard history |
| [`crates/transfer-discovery`](crates/transfer-discovery) | mDNS-SD (`_quicktransfer._tcp.local.`), UDP multicast fallback, local interface enumeration, AP-isolation hint, `/24` subnet scanner |
| [`crates/transfer-core`](crates/transfer-core) | TLS 1.3 pinned server & client, `QTBUNDL1` small-file bundler, dedicated `Vault`, Smart Save As, offline chat queue, `doctor` diagnostics |
| [`crates/transfer-cli`](crates/transfer-cli) | Headless `quicktransfer` CLI (`recv`, `pair`, `send`, `send-dir`, `msg`, `chat`, `save-as`, `relocate`, `clipboard`, `discover`, `devices`, `status`, `vault`, `doctor`) |
| [`crates/transfer-desktop`](crates/transfer-desktop) | **Desktop App (Tauri v2 Rust backend + animated React/WebGL2 UI)** — interactive 3D `<Topography />` background, `<FoldSend />` & `<SwipeToast />` micro-interactions, frosted Dark & Light themes, drag-and-drop, QR pairing, chat search/pin/OTP, My Files Bento dashboard |
| [`crates/transfer-ffi`](crates/transfer-ffi) | Android JNI bridge exposing `QuickTransferEngine` (`libtransfer_ffi.so`, `arm64-v8a`) |
| [`android/`](android) | Native Kotlin + Jetpack Compose Android app (Foreground Service, Share Sheet, chat threads, Save to Downloads) |

---

## Android APK (Built Automatically on GitHub Actions)

1. Push this repo to GitHub.
2. Open the **Actions** tab → **Build Android APK** → download **`QuickTransfer-arm64-debug-apk`**.
3. Unzip and install `app-debug.apk` on your Android phone!

---

## Build & Run Desktop App (Windows & Linux)

```bash
# 1. Build frontend UI
cd crates/transfer-desktop/frontend
npm install
npm run build

# 2. Build Rust backend + desktop app
cd ../../..
cargo build --release -p transfer-desktop -p transfer-cli
```

> **Linux System Libraries** (Ubuntu/Debian for Tauri v2):
> `sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libgtk-3-dev libssl-dev pkg-config libxdo-dev`

> **Windows Note**: If `link.exe` is not on your default `PATH`, run Cargo inside **Developer PowerShell / x64 Native Tools Command Prompt** for Visual Studio Build Tools.

---

## Tests & Lint

```bash
cargo test -p transfer-protocol -p transfer-storage -p transfer-discovery -p transfer-core
cargo clippy -p transfer-protocol -p transfer-storage -p transfer-discovery -p transfer-core -p transfer-cli -p transfer-ffi --all-targets -- -D warnings
```

---

## License

Licensed under the [MIT License](LICENSE).
