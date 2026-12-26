# QuickTransfer — Project State & Agent Handoff

> **READ THIS FIRST** if resuming this project in a new session or after hitting context limits.
> Also check [graphify-out/GRAPH_REPORT.md](graphify-out/GRAPH_REPORT.md) and [graphify-out/graph.json](graphify-out/graph.json) before broad code searches.

**Last Updated**: 2026-12-26 (Bottle-Green Frosted-Glass UI Overhaul complete & release-built!)
**Current Phase**: Ready to push to GitHub (APK builds automatically in Actions) & test Windows ↔ Phone ↔ Linux!

---

## Locked Product Decisions

| Decision | Choice | Notes |
| --- | --- | --- |
| Product / CLI Name | `QuickTransfer` / `quicktransfer` | Matches workspace folder |
| Language & Core | **100% Pure Rust** workspace (`unsafe_code = "forbid"`) | Zero-cloud TLS 1.3 (`rustls` + `ring` + `rcgen`), `blake3`, bundled SQLite (`rusqlite`) |
| Desktop UI Stack (Phase 3) | **Pure Rust (`iced` with `wgpu` backend)** | Zero WebView; supports 120 Hz spring animations, glass effects & custom background shaders |
| Android UI Stack (Phases 4–5) | Native **Kotlin + Jetpack Compose** via `transfer-ffi` JNI bridge | JSON-over-JNI (`jni = "0.21"`) for zero version-skew CI builds; `arm64-v8a` APK built via GitHub Actions |
| Storage & Transfer Model | **Dedicated Vault + Chat-First Threads + Smart Save As** | Every paired device has a chat thread for text, URLs, & file attachments. Received files land atomically inside `<vault>/media/<peer>/<YM>/`. "Save As" supports **Copy** (default, keeps Vault copy) & **Move** (saves disk space, records export path so chat STILL opens it!). |
| Knowledge Graph | **graphify** (`graphify-out/`) | Must be kept updated as milestones progress |
| Continuity Log | This file (`PROJECT_STATE.md`) | Updated after every milestone with exact test results & next tasks |

---

## Dedicated Vault & Chat Workflow

```text
<vault_root>/
├── vault.db                  # SQLite WAL (Schema V2: identity, peers, jobs, chunks, chat_messages, file_exports, clipboard_history, settings)
├── staging/                  # Crash-safe <job_id>.part files (pre-allocated, swept after 7d if orphaned)
├── media/<peer_id>/<YYYY-MM>/# Immutable verified files (<msg_short>__<sanitized_name>)
└── thumbnails/               # Reserved for fast chat image/video preview cache (Phase 3/5)
```

- **Send a text/URL**: Encrypted `POST /v1/chat/message` (idempotent by `msg_id`). If peer is offline, stored locally as `delivery_status = 'queued'` and auto-delivered on reconnect via `flush_queued_messages`.
- **Send a file**: Creates BOTH a `transfer_jobs` row (chunked resume) and a `chat_messages` attachment bubble (`image` | `video` | `file`).
- **Interrupt & resume**: Receiver persists every verified chunk hash in `transfer_chunks`. On reconnect (even after full process restart!), `/v1/transfer/init` returns the compact base64 `ChunkBitmap` so verified bytes are skipped completely.
- **Smart "Save As"**:
  - `ExportMode::Copy` — Copies from Vault to user's chosen destination, keeps Vault copy safe, logs row in `file_exports`.
  - `ExportMode::Move` — Moves file (rename or copy+BLAKE3 verify+delete across drives), clears `chat_messages.vault_path`, logs row in `file_exports`.
  - `storage.resolve_accessible_path(msg_id)` checks `vault_path` first, then newest existing `file_exports` entry — so clicking a file in chat ALWAYS opens it!

---

## Environment & Tooling Notes

- **OS**: Windows (PowerShell 5.1)
- **Installed**: `rustc 1.100.1`, `cargo 1.100.1`, `node v24.14.0`, `npm 11.9.0`, `git 2.52.0`, `Python 3.14.4`, `uv 0.11.6`
- **MSVC Linker Note**: `link.exe` is NOT on default `PATH`. Always wrap Cargo build/test commands with:
  `cmd /c "call `"C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat`" >nul && cargo ..."`
- **Graphify Python**: Already installed at `C:\Users\Nikunj J\AppData\Roaming\uv\tools\graphifyy\Scripts\python.exe`
- **Not yet on PATH**: `java` / JDK 17, Android SDK/NDK, `cargo-ndk` (needed starting Phase 4)
- **Rust 1.100 Lint Note**: `cargo::unused_workspace_dependencies` and `cargo::unused_workspace_package_fields` warn by default — only add workspace deps/fields once a crate uses them.
- **Sandbox Note**: `crates.io` HTTPS requires `BypassSandbox: true` only for `cargo fetch` (then `cargo test --offline` / `cargo clippy --offline` run cleanly inside the sandbox).
- **Proxy Note**: Always keep `.no_proxy()` on `reqwest::Client::builder()` so corporate/system proxies never intercept LAN/loopback transfers.

---

## Implemented Crates (7 Total) + Android App

1. **`crates/transfer-protocol`** — Constants, headers, `/v1/*` DTOs, `QrPairingPayload`, adaptive chunking (1/4/8/16 MiB), `u64`-safe `ChunkBitmap`, `compute_resume_key`, cross-platform `sanitize_relative_path`, `resolve_conflict_path`.
2. **`crates/transfer-storage`** — Bundled SQLite WAL with idempotent V1 → V2 migration (`identity`, `trusted_peers`, `transfer_jobs`, `transfer_chunks`, `clipboard_history`, `settings`, `chat_messages`, `file_exports`).
3. **`crates/transfer-discovery`** — `mdns-sd`, UDP multicast/broadcast fallback, `/24` subnet sweep fallback, AP-isolation detection, local interface enumeration.
4. **`crates/transfer-core`** — TLS 1.3 pinned server & client, `QTBUNDL1` small-file bundler, dedicated `Vault` (with **smart writable fallback chain** probing writability across LocalAppData → Home → ExeDir → TempDir!), Smart Save As (`Copy`/`Move`), `reclaim_exported_vault_copies`, `relocate_external_file`, offline chat queue, `doctor` diagnostics, e2e tests.
5. **`crates/transfer-cli`** — `quicktransfer` CLI.
6. **`crates/transfer-desktop`** — **Pure Rust `iced` (`0.13`) + `wgpu` GUI** (`quicktransfer-desktop`):
   - `theme.rs`: Real `iced::Theme::custom` Dark & Light themes with crisp WCAG text contrast on every widget.
   - `ambient.rs`: Minimal studio `CleanBackground` (subtle dot grid — removed concentric circles!) + native `QrCanvas`.
   - `platform.rs`: Cross-platform open file, `explorer /select` / `xdg-open` reveal, `arboard` clipboard, human byte/speed formatters.
   - `app.rs`: Plain-English human-friendly nav (**Devices**, **My Files**, **Settings**), custom storage folder picker, drag-and-drop, **Open / Show / Save a Copy / Move to Folder** buttons inside chat bubbles, and **Troubleshoot Connection** neatly tucked inside Settings.
7. **`crates/transfer-ffi`** — Android JNI bridge (`cdylib` → `libtransfer_ffi.so`, `arm64-v8a`) exposing `QuickTransferEngine` cleanly to Kotlin/Compose.
8. **`android/`** — Kotlin + Jetpack Compose Material 3 app (`MainActivity.kt`, `QuickTransferBridge.kt`, `QuickTransferService.kt` with `WifiLock` + `MulticastLock` + `WakeLock`, Share Sheet `SEND`/`SEND_MULTIPLE`, `MANAGE_EXTERNAL_STORAGE` onboarding, Dark/Light themes, chat threads, Connect & Settings tabs).
9. **`.github/workflows/android-apk.yml`** — Automated GitHub Actions workflow compiling `libtransfer_ffi.so` (`cargo-ndk`) + building & uploading **`QuickTransfer-arm64-debug-apk`**.

---

## Verification Log

| Date | Phase | Command | Result |
| --- | --- | --- | --- |
| 2026-12-26 | Phase 0 | `cargo test --offline --workspace` | PASS (14/14) |
| 2026-12-26 | Phase 0 | `cargo clippy --offline --workspace --all-targets -- -D warnings` | PASS (0 warnings) |
| 2026-12-26 | Phase 1 | `cargo fetch` | PASS (220 packages locked) |
| 2026-12-26 | Phase 1 | `cargo test --offline --workspace` | PASS (**20/20** — protocol 10, storage 5, discovery 2, core unit 1, core e2e 2) |
| 2026-12-26 | Phase 1 | `cargo clippy --offline --workspace --all-targets -- -D warnings` | PASS (0 warnings) |
| 2026-12-26 | Phase 1 | `quicktransfer.exe doctor` | PASS (4/4 checks `[PASS]`: interfaces, port 53318, multicast, Vault) |
| 2026-12-26 | Phase 1 | `graphify` rebuild | PASS (**559 nodes, 1,357 edges, 17 communities**) |
| 2026-12-26 | Phase 2 | `cargo test --offline --workspace` | PASS (**23/23** — protocol 10, storage 5, discovery 2, core unit 2, core e2e 4) |
| 2026-12-26 | Phase 2 | `cargo clippy --offline --workspace --all-targets -- -D warnings` | PASS (0 warnings) |
| 2026-12-26 | Phase 2 | `graphify` rebuild | PASS (**612 nodes, 1,500 edges, 26 communities**) |
| 2026-12-26 | Phase 3 | `cargo clippy --offline -p transfer-desktop --all-targets -- -D warnings` | PASS (0 warnings) |
| 2026-12-26 | Phase 3 | `cargo build --offline --release -p transfer-desktop -p transfer-cli` | PASS (`target/release/quicktransfer-desktop.exe` & `quicktransfer.exe`) |
| 2026-12-26 | Phase 3 | `graphify` rebuild | PASS (**739 nodes, 1,804 edges, 29 communities**) |
| 2026-12-26 | Phase 3.5 | `cargo clippy --offline -p transfer-core -p transfer-desktop --all-targets -- -D warnings` | PASS (0 warnings — UI overhaul + Light mode + writable Vault fallback) |
| 2026-12-26 | Phase 3.5 | `cargo build --offline --release -p transfer-desktop` | PASS (`target/release/quicktransfer-desktop.exe`) |
| 2026-12-26 | Phase 4 | `cargo clippy --offline -p transfer-ffi --all-targets -- -D warnings` | PASS (0 warnings) |
| 2026-12-26 | Phase 4 | `cargo test --offline -p transfer-core` | PASS (6/6 — unit 2, e2e 4) |
| 2026-12-26 | Phase 4 | `graphify` rebuild | PASS (**874 nodes, 2,110 edges, 39 communities**) |
| 2026-12-26 | Security/V3 | `cargo test --offline -p transfer-protocol -p transfer-storage -p transfer-discovery -p transfer-core` | PASS (**24/24** incl. public Wi-Fi spoof rejection, Schema V3 pin/search/reply, OTP extractor) |
| 2026-12-26 | Security/V3 | `cargo clippy --offline` (all 7 crates `--all-targets -- -D warnings`) | PASS (0 warnings) |
| 2026-12-26 | Security/V3 | `graphify` rebuild | PASS (**881 nodes, 2,144 edges, 50 communities**) |
| 2026-12-26 | Bottle-Green UI | `cargo clippy --offline -p transfer-desktop --all-targets -- -D warnings` | PASS (0 warnings) |
| 2026-12-26 | Bottle-Green UI | `cargo build --offline --release -p transfer-desktop -p transfer-cli` | PASS (`target/release/quicktransfer-desktop.exe` & `quicktransfer.exe`) |
| 2026-12-26 | Bottle-Green UI | `graphify` rebuild | PASS (**904 nodes, 2,199 edges, 46 communities**) |

### End-to-End Scenarios Verified in `tests/e2e_engine.rs`
- Wrong PIN rejected; valid PIN succeeds; reused PIN rejected.
- 5.25 MiB chunked transfer interrupted after 2 chunks → **full receiver engine shutdown & restart** → resumed transfer skips exact 2 MiB → final `blake3` matches.
- File stored in dedicated Vault & linked to peer's chat thread.
- Smart Save As `Copy` keeps Vault copy intact + exports copy.
- Smart Save As `Move` moves file out of Vault, clears `vault_path`, and `resolve_accessible_path` STILL resolves the moved file from chat!
- 0-byte file transfer & duplicate skip without re-sending bytes.
- Chat text, URL classification, and trusted clipboard push.
- Offline queued message auto-flushes on peer reconnect.

---

## Roadmap & Exact Next Steps

### Phase 2 — Multi-Tier Fallback, Small-File Bundling & GitHub Readiness (Complete)
- [x] Added `QTBUNDL1` uncompressed framed streaming (`crates/transfer-core/src/bundle.rs` + `POST /v1/transfer/bundle` with 68 MiB body limit; 32 MiB on chunk route) for folders of hundreds of small files (`< 256 KiB`).
- [x] Added bounded `/24` subnet TCP port sweep fallback + `should_show_ap_isolation_hint` in `transfer-discovery`.
- [x] Added `Vault::reclaim_exported_vault_copies` & `Vault::relocate_external_file` so Vault space can be reclaimed while chat links stay 100% live.
- [x] Added CLI commands: `send-dir`, `discover [--scan-subnet]`, `vault [--cleanup] [--reclaim-exported]`, `relocate`.
- [x] Added end-to-end tests: 120-file bundle + 120 duplicate skip + reclaim-exported keeping chat live; untrusted peer `403` rejection on chat/clipboard; path traversal `../../windows/evil.exe` rejection; corrupt chunk `400` rejection + clean retry; `CON.txt` safe sanitization.
- [x] GitHub-ready repo: `README.md`, `LICENSE` (MIT), `CONTRIBUTING.md`, `.github/workflows/ci.yml` (Ubuntu + Windows).

### Phase 3 — Pure Rust Desktop App (`crates/transfer-desktop`, `iced` + `wgpu`) (Complete)
- [x] Chat-first split view: paired devices sidebar, encrypted chat bubbles, attachment cards with **Open**, **Show**, **Save As… (Copy)**, **Move to…**, live `EngineEvent` broadcast updates.
- [x] Drag-and-drop overlay anywhere on the window for sending files & folders immediately.
- [x] GPU-accelerated drifting ambient background canvas (`AmbientBackground`) + dark/light theme toggle.
- [x] Native `QrCanvas` pairing screen (`IP:PORT + PIN` & `quicktransfer://pair?data=...` URI).
- [x] Vault dashboard (free space, per-peer usage, Open Vault, Clean Stale `.part`, Reclaim Exported Copies).
- [x] Network Doctor screen with copyable Windows/Linux firewall command & 4-tier fallback guide.
- [x] Release binaries built: `target/release/quicktransfer-desktop.exe` & `target/release/quicktransfer.exe` (`windows_subsystem = "windows"`).
- [x] Ubuntu CI updated with Linux GUI dev libraries (`libxkbcommon-dev`, `libwayland-dev`, `libgtk-3-dev`, etc.).

### Phase 4 — Android Bridge & Core (`crates/transfer-ffi` + `android/`)
- [ ] Install JDK 17, Android SDK/NDK, `cargo-ndk`.
- [ ] UniFFI bindings exposing `QuickTransferEngine`, chat threads, Vault, and Save As to Kotlin.
- [ ] Jetpack Compose UI matching Desktop's chat-first model + Foreground Service + Wi-FiLock/WakeLock + Direct Share + Quick Settings tile.

### Phase 5 — Android Fast File Manager
- [ ] `MANAGE_EXTERNAL_STORAGE` flow, MediaStore recent grid, breadcrumb browser, swipe multi-select, thumbnail cache, search, folder sizes, zip-on-the-fly.

### Phase 6 — Polish, LocalSend v2 Interop & Release
- [ ] Optional `LocalSend v2` compatibility toggle, empty/error states audit, OEM battery optimization prompt, signed installers & APK, real-LAN throughput benchmark report.
