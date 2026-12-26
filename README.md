# QuickTransfer

[![CI](https://github.com/OWNER/QuickTransfer/actions/workflows/ci.yml/badge.svg)](https://github.com/OWNER/QuickTransfer/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-100%25%20pure-orange.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Fast, encrypted, resumable LAN file transfer with a dedicated App Vault and device-to-device chat — written in pure Rust.**

No cloud servers, no accounts, no WhatsApp self-chats, no broken USB MTP cables. Pair two devices once over TLS 1.3 and enjoy:

- **High-speed Wi-Fi transfers** with adaptive chunk sizing (`1 / 4 / 8 / 16 MiB`) and zero-overhead small-file bundling (`QTBUNDL1`) for folders of hundreds of small files.
- **Crash-safe resume from the exact byte** — every verified chunk hash is persisted in SQLite WAL. Kill Wi-Fi or restart the app mid-transfer and it picks up right where it left off.
- **Duplicate / delta skipping** using `BLAKE3` so re-sending identical files takes zero extra bandwidth.
- **Device-to-device chat threads** — send text messages, URLs, clipboard items, and files inside one persistent thread per paired device (with offline message queueing!).
- **Dedicated QuickTransfer Vault + Smart "Save As"**:
  - Incoming files land atomically inside `<vault_root>/media/<peer_id>/<YYYY-MM>/`.
  - **Save As (Copy)** exports a copy wherever you want while keeping the Vault copy safe.
  - **Save As (Move)** moves huge files out to save disk space while keeping the chat message linked — **you can always open it from chat**.
  - Reclaim Vault space anytime for files that already have a live exported copy.
- **4-tier network fallback** — mDNS-SD → UDP multicast → bounded `/24` subnet sweep → QR/PIN URI or manual `IP:PORT` (+ `quicktransfer doctor` diagnostics with copyable firewall commands).
- **Zero-trust hardening** — `unsafe_code = "forbid"`, ECDSA P-256 self-signed certs with SHA-256 fingerprint pinning, single-use 6-digit PINs (5-min TTL, 5-attempt lockout), full path-traversal / Windows reserved name (`CON`, `PRN`, `AUX`, `NUL`) sanitization.

---

## Workspace Architecture

| Crate | Purpose |
| --- | --- |
| [`crates/transfer-protocol`](crates/transfer-protocol) | Wire DTOs, headers, QR/PIN URI codec, adaptive chunking, base64 resume bitmaps, path sanitizer |
| [`crates/transfer-storage`](crates/transfer-storage) | Bundled SQLite (WAL, Schema V2): identity, trusted peers, resumable jobs, chunk bitmaps, chat messages, `file_exports`, clipboard history |
| [`crates/transfer-discovery`](crates/transfer-discovery) | mDNS-SD (`_quicktransfer._tcp.local.`), UDP multicast fallback, local interface enumeration, AP-isolation hint, `/24` subnet scanner |
| [`crates/transfer-core`](crates/transfer-core) | TLS 1.3 pinned server & client, `QTBUNDL1` small-file bundler, dedicated `Vault`, Smart Save As, offline chat queue, `doctor` diagnostics |
| [`crates/transfer-cli`](crates/transfer-cli) | Headless `quicktransfer` CLI (`recv`, `pair`, `send`, `send-dir`, `msg`, `chat`, `save-as`, `relocate`, `clipboard`, `discover`, `devices`, `status`, `vault`, `doctor`) |
| [`crates/transfer-desktop`](crates/transfer-desktop) | **Pure Rust Desktop App** (`iced` + `wgpu`): chat-first UI, crisp Dark/Light modes, native QR code renderer, drag-and-drop, Smart Save As (Copy / Move), **Devices / My Files / Settings** navigation (Windows & Linux!) |
| [`crates/transfer-ffi`](crates/transfer-ffi) | Android JNI bridge exposing `QuickTransferEngine` (`libtransfer_ffi.so`, `arm64-v8a`) |
| [`android/`](android) | Native Kotlin + Jetpack Compose Android app (Foreground Service, Share Sheet, chat threads, Save to Downloads) |

---

## Android APK (Built Automatically on GitHub Actions)

1. Push this repo to GitHub.
2. Open the **Actions** tab → **Build Android APK** → download **`QuickTransfer-arm64-debug-apk`**.
3. Transfer & install `app-debug.apk` on your Android phone!

---

## Run the Desktop App (Windows & Linux)

```bash
# Release build (optimized, no console window on Windows)
cargo build --release -p transfer-desktop -p transfer-cli

# Run desktop GUI
cargo run --release -p transfer-desktop
```

> **Linux System Libraries** (Ubuntu/Debian):
> `sudo apt install libxkbcommon-dev libwayland-dev libgtk-3-dev libxcb-shape0-dev libxcb-xfixes0-dev pkg-config`

---

## Build & Test

```bash
# Run unit + end-to-end TLS 1.3 integration tests
cargo test --workspace

# Strict lint check (zero warnings)
cargo clippy --workspace --all-targets -- -D warnings
```

> **Windows Note**: If `link.exe` is not on your default `PATH`, run Cargo inside **Developer PowerShell / x64 Native Tools Command Prompt** for Visual Studio Build Tools.

---

## Quick Hands-On Test (2 Terminals on One PC or Across Same Wi-Fi)

### Terminal 1 — Start Receiver
```bash
cargo run -p transfer-cli -- --vault ./test_recv_vault --name "PC-Receiver" recv
```
Copy the printed **Listen Port**, **Pairing PIN**, and **Pairing URI**.

### Terminal 2 — Pair, Chat, Send File, Send Folder, Smart Save As
```bash
# 1. Pair (replace PORT and PIN from Terminal 1)
cargo run -p transfer-cli -- --vault ./test_send_vault --name "Sender" pair 127.0.0.1:PORT --pin PIN

# 2. Send an encrypted chat message
cargo run -p transfer-cli -- --vault ./test_send_vault msg "PC-Receiver" "Hello from QuickTransfer!"

# 3. Send a file (try Ctrl+C mid-transfer, then re-run to watch resume skip verified chunks!)
cargo run -p transfer-cli -- --vault ./test_send_vault send "PC-Receiver" path/to/file.bin

# 4. Send a whole folder (small files bundled automatically!)
cargo run -p transfer-cli -- --vault ./test_send_vault send-dir "PC-Receiver" path/to/folder

# 5. View chat thread on Receiver & copy a msg_id
cargo run -p transfer-cli -- --vault ./test_recv_vault chat "Sender"

# 6. Smart Save As (copy keeps Vault copy; add --move to move out while staying linked in chat!)
cargo run -p transfer-cli -- --vault ./test_recv_vault save-as <MSG_ID> ./exported_copy.bin

# 7. Inspect Vault space & run network diagnostics
cargo run -p transfer-cli -- --vault ./test_recv_vault vault
cargo run -p transfer-cli -- doctor
```

---

## Roadmap

- [x] **Phase 0**: Cargo workspace, protocol DTOs, path sanitizer, SQLite storage
- [x] **Phase 1**: Pure Rust TLS 1.3 engine, chunk resume across restarts, Vault, chat threads, Smart Save As, discovery, CLI
- [x] **Phase 2**: Small-file bundle streaming (`QTBUNDL1`), `/24` subnet scan fallback, Vault reclaim/relocate, security negative tests, GitHub CI
- [x] **Phase 3**: Pure Rust Desktop App (`iced` + `wgpu`) — chat-first UI, drag-and-drop, native QR pairing, Smart Save As (Copy/Move), Vault dashboard, Network Doctor, ambient animated background canvas (Windows & Linux!)
- [ ] **Phase 4**: Android bridge (`transfer-ffi` via UniFFI) + Kotlin/Jetpack Compose core, Foreground Service, Direct Share
- [ ] **Phase 5**: Android 120 Hz fast file manager (`MANAGE_EXTERNAL_STORAGE`, MediaStore, multi-select, thumbnails)
- [ ] **Phase 6**: Optional LocalSend v2 interop, installers, signed APK, real-LAN benchmark report

See [PROJECT_STATE.md](PROJECT_STATE.md) for the live engineering log and [CONTRIBUTING.md](CONTRIBUTING.md) to contribute.

## License

Licensed under the [MIT License](LICENSE).
