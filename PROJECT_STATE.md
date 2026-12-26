# QuickTransfer — Project State & Agent Handoff

> **READ THIS FIRST** if resuming this project in a new session or after hitting context limits.
> Local knowledge graph lives in `graphify-out/` (ignored by git so GitHub language stats stay accurate).

**Last Updated**: 2026-12-26 (Textbook 1-Tap Pairing + Hotspot Discovery + Android QR Scanner/Deep-Link + Frameless Titlebar + 97 MB Lean RAM Optimization)
**Current Phase**: Ready to push to GitHub (APK builds automatically in Actions) & test Windows ↔ Phone ↔ Linux!

---

## Locked Product Decisions

| Decision | Choice | Notes |
| --- | --- | --- |
| Product / CLI Name | `QuickTransfer` / `quicktransfer` | Matches workspace folder |
| Core Engine | **Built in Rust** (`unsafe_code = "forbid"` on core crates) | Zero-cloud TLS 1.3 (`rustls` + `ring` + `rcgen`), per-pair 256-bit `X-Auth-Token`, `blake3`, bundled SQLite WAL (`rusqlite`) |
| Desktop UI Stack (Phase 3) | **Tauri v2 (Rust backend) + React 18 / Vite + WebGL2** | Interactive 3D `<Topography />`, `<FoldSend />`, `<SwipeToast />`, CSS Grid (`268px minmax(0, 1fr)`), frosted glass Dark (`#4f7cff`) & Light (`#3358d4`), `custom-protocol` enabled so standalone `.exe` embeds `frontend/dist` |
| Android UI Stack (Phases 4–5) | Native **Kotlin + Jetpack Compose** via `transfer-ffi` JNI bridge | Synced Cobalt `#4F7CFF` Dark/Light palette, `arm64-v8a` APK built via GitHub Actions |
| Storage & Transfer Model | **Dedicated Vault + Chat-First Threads + Smart Save As** | Every paired device has a chat thread for text, URLs, & file attachments. Received files land atomically inside `<vault>/media/<peer>/<YM>/`. "Save As" supports **Copy** & **Move** while keeping chat links alive. |
| Knowledge Graph | **graphify** (`graphify-out/`, **local only**) | Ignored in `.gitignore` & untracked from GitHub so repo doesn't report 71% HTML |
| Continuity Log | This file (`PROJECT_STATE.md`) | Updated after every milestone with exact test results & next tasks |

---

## Dedicated Vault & Chat Workflow

```text
<vault_root>/
├── vault.db                  # SQLite WAL (Schema V3: identity, trusted_peers + auth_token, jobs, chunks, chat_messages + is_pinned/reply_to_msg_id, file_exports, clipboard_history, settings)
├── staging/                  # Crash-safe <job_id>.part files (pre-allocated, swept after 7d if orphaned)
├── media/<peer_id>/<YYYY-MM>/# Immutable verified files (<msg_short>__<sanitized_name>)
└── thumbnails/               # Reserved for fast chat image/video preview cache
```

---

## Environment & Tooling Notes

- **OS**: Windows (PowerShell 5.1)
- **Installed**: `rustc 1.100.1`, `cargo 1.100.1`, `node v24.14.0`, `npm 11.9.0`, `git 2.52.0`, `Python 3.14.4`, `uv 0.11.6`
- **MSVC Linker Note**: `link.exe` is NOT on default `PATH`. Always wrap Cargo build/test/clippy commands with:
  `cmd /c "call `"C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat`" >nul && cargo ..."`
- **Graphify Python**: `C:\Users\Nikunj J\AppData\Roaming\uv\tools\graphifyy\Scripts\python.exe`
- **Not installed locally**: `java` / JDK 17, Android SDK/NDK, `cargo-ndk` (APK compiles in GitHub Actions).
- **Sandbox Note**: HTTPS (`crates.io`, `npmjs.org`) requires `BypassSandbox: true` only for `cargo fetch` and `npm install`. Run `npm run build` and `cargo build/test/clippy --offline` inside the sandbox.
- **Tauri Packaging Note**:
  - `tauri = { version = "2", features = ["custom-protocol"] }` is required so plain `cargo build --release -p transfer-desktop` embeds `frontend/dist` inside `quicktransfer-desktop.exe`.
  - `app.windows[0].create = false` in `tauri.conf.json` + runtime-probed `WebviewWindowBuilder::data_directory(...)` (`%LOCALAPPDATA%\app.quicktransfer.desktop` → `<ExeDir>\QuickTransfer_WebView` → `%TEMP%\QuickTransfer_WebView`) prevents `Access is denied. (os error 5)` on Windows hosts that restrict `%LOCALAPPDATA%` writes from unsigned executables. Same fallback applies to `desktop_config.txt`, and panics log to `quicktransfer-crash.log`.
- **Proxy Note**: Always keep `.no_proxy()` on `reqwest::Client::builder()`.

---

## Implemented Crates (7 Total) + Android App

1. **`crates/transfer-protocol`** — Constants, headers, `/v1/*` DTOs, `QrPairingPayload`, adaptive chunking (1/4/8/16 MiB), `u64`-safe `ChunkBitmap`, `compute_resume_key`, cross-platform `sanitize_relative_path`, `resolve_conflict_path`, `extract_otp_code`.
2. **`crates/transfer-storage`** — Bundled SQLite WAL with idempotent V1 → V2 → V3 migrations (`auth_token`, `is_pinned`, `reply_to_msg_id`, `search_chat_messages`, `list_pinned_messages`, `set_chat_pinned`).
3. **`crates/transfer-discovery`** — `mdns-sd`, UDP multicast fallback, `/24` subnet sweep fallback, AP-isolation detection, local interface enumeration.
4. **`crates/transfer-core`** — TLS 1.3 pinned server & client, per-pair constant-time `X-Auth-Token` verification, `QTBUNDL1` small-file bundler, dedicated `Vault` (writable fallback chain across LocalAppData → Home → ExeDir → TempDir), Smart Save As (`Copy`/`Move`), `reclaim_exported_vault_copies`, `relocate_external_file`, offline chat queue, `doctor` diagnostics, e2e tests.
5. **`crates/transfer-cli`** — `quicktransfer` CLI.
6. **`crates/transfer-desktop`** — **Tauri v2 Rust backend + React 18/Vite animated frontend** (`quicktransfer-desktop`):
   - `src/main.rs`: 20 Tauri commands bridging `QuickTransferEngine`, `EngineEvent` → `"qt-event"` emitter, native file/folder dialogs (`rfd`), drag-and-drop directory/file dispatch, persistent `desktop_config.txt` (`theme`, `vault`), `arboard` clipboard, `open` / `explorer /select`.
   - `frontend/src/components/Topography.jsx`: Interactive 3D WebGL2 contour terrain (`hoverEffect="lift"`, `clickEffect="pulse"`, bloom, DoF, fog, morphing, Dark/Light modes).
   - `frontend/src/components/FoldSend.jsx`: Morphing paper-plane send button with flight trail + checkmark/retry.
   - `frontend/src/components/SwipeToast.jsx`: Physics swipe-to-dismiss toast with burning fuse bar.
   - `frontend/src/App.jsx` & `styles.css`: CSS Grid (`268px minmax(0, 1fr)`), zero clipping, Bento Grid My Files dashboard, chat search/filters/pin/OTP copy/Open/Show/Save Copy/Move, QR/PIN/URI Connect view, accordion Troubleshoot Connection inside Settings.
7. **`crates/transfer-ffi`** — Android JNI bridge (`cdylib` → `libtransfer_ffi.so`, `arm64-v8a`).
8. **`android/`** — Kotlin + Jetpack Compose Material 3 app synced to Cobalt `#4F7CFF` Dark/Light palette (Foreground Service, Share Sheet, `MANAGE_EXTERNAL_STORAGE`, `Icons.AutoMirrored.Filled.ArrowBack`, `Locale.US`).
9. **`.github/workflows/android-apk.yml`** — Fixed SDK setup (removed deprecated `android-actions/setup-android@v3`; uses pre-installed `$ANDROID_HOME/cmdline-tools/*/bin/sdkmanager` directly) + `Swatinem/rust-cache@v2`.
10. **`.github/workflows/ci.yml`** — Ubuntu (`libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `libxdo-dev`, etc.) + Windows Tauri v2 frontend build, core tests, and full workspace `clippy -- -D warnings`.

---

## Verification Log

| Date | Phase | Command | Result |
| --- | --- | --- | --- |
| 2026-12-26 | Phase 0 | `cargo test --offline --workspace` | PASS (14/14) |
| 2026-12-26 | Phase 1 | `cargo test --offline --workspace` | PASS (20/20) |
| 2026-12-26 | Phase 2 | `cargo test --offline --workspace` | PASS (23/23) |
| 2026-12-26 | Security/V3 | `cargo test` + `cargo clippy` (7 crates) | PASS (24/24, 0 warnings) |
| 2026-12-26 | Tauri v2 UI | `npm install` (`crates/transfer-desktop/frontend`) | PASS (104 packages, 0 vulnerabilities) |
| 2026-12-26 | Tauri v2 UI | `npm run build` (`crates/transfer-desktop/frontend`) | PASS (`dist/` built in 9.36s) |
| 2026-12-26 | Tauri v2 UI | `cargo test --offline -p transfer-protocol -p transfer-storage -p transfer-discovery -p transfer-core` | PASS (**24/24** — protocol 11, storage 5, discovery 2, core unit 2, core e2e 4) |
| 2026-12-26 | Tauri v2 UI | `cargo clippy --offline --workspace --all-targets -- -D warnings` | PASS (**0 warnings across all 7 crates**, `unsafe_code = "forbid"` preserved) |
| 2026-12-26 | Tauri v2 UI | `cargo build --offline --release -p transfer-desktop -p transfer-cli` (with `custom-protocol`) | PASS (`target/release/quicktransfer-desktop.exe` & `target/release/quicktransfer.exe`) |
| 2026-12-26 | 1-Tap Pairing + Hotspot + Lean RAM | `npm run build` (`crates/transfer-desktop/frontend`) | PASS (`dist/` 378 KB JS, built in 3.88s) |
| 2026-12-26 | 1-Tap Pairing + Hotspot + Lean RAM | `cargo clippy --offline --workspace --all-targets -- -D warnings` | PASS (**0 warnings across all 7 crates**) |
| 2026-12-26 | 1-Tap Pairing + Hotspot + Lean RAM | `cargo test --offline -p transfer-protocol -p transfer-storage -p transfer-discovery -p transfer-core` | PASS (**26/26** — protocol 12, storage 5, discovery 3, core unit 2, core e2e 4) |
| 2026-12-26 | 1-Tap Pairing + Hotspot + Lean RAM | Release exe PrivateWS RAM probe (`no env vars`, outside sandbox) | PASS (**97.1 MB total**, Rust core **4.7 MB**, GPU proc **16.8 MB** — down from 271–446 MB!) |

---

## Repo Hygiene

- `*.pdf` ignored via `.gitignore` (local reference blueprints never pushed).
- `graphify-out/` ignored via `.gitignore` and untracked from git (kept local only).
- `crates/transfer-desktop/gen/` ignored via `.gitignore` (auto-generated Tauri schemas).
- `.gitattributes` removed.
- `README.md` badge updated to **Built in Rust**.

---

## Next Steps (User Testing + Follow-ups)

1. Push to GitHub (`git push` from repo root) and verify **CI** & **Build Android APK** Actions pass.
2. Download `QuickTransfer-arm64-debug-apk` from Actions → unzip → install `app-debug.apk` on Android.
3. Run `target\release\quicktransfer-desktop.exe` on Windows, test pairing, chat, OTP copy, drag-and-drop file/folder transfers, Smart Save As Copy/Move, Light & Dark `<Topography />` themes, and `<FoldSend />` / `<SwipeToast />`.
4. Switch to Linux, build frontend + `cargo build --release -p transfer-desktop -p transfer-cli`, and test Phone ↔ Linux.
5. Future polish: Phase 5 Android Fast File Manager UI (MediaStore grid, breadcrumbs, swipe multi-select, thumbnails), animated mobile background, and LocalSend v2 compatibility toggle.
