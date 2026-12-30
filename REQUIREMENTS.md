# QuickTransfer — Master Requirements Tracker (Every Prompt)

> Created 2026-12-29 per user request so **nothing from earlier prompts is ever lost**.
> Updated at the end of every phase. Companion roadmap: `ROADMAP.md`. Handoff state: `PROJECT_STATE.md`.

Status legend: **Done** · **In Progress** · **Partial** · **Pending**

---

## Prompt 1 — Core Architecture, RAM/Theme, Transfer Workflow, Rust, All-Drives File Manager, React Bits Kit
- [x] **Done** — Pure-Rust core engine (`unsafe_code = "forbid"`): TLS 1.3 pinned transport, 256-bit `X-Auth-Token`, `blake3`, adaptive chunked resume, small-file bundle streaming, SQLite WAL (`cache_size = -2000`, `mmap_size = 0`).
- [x] **Done** — Separate Git branch workflow (`feat/native-rust-ui-phase1`, `main` untouched at `91b1a21`) with manual push commands given after each phase.
- [x] **Done** — React Bits template kit implemented on PC (`ParticleRays`, `ContextMeter`, `GhostComplete`, `AgentGate`).
- [x] **Done** — First-run Firewall onboarding (`AgentGate`) asked once at fresh start (`onboarding_done=true`).
- [x] **Done** — All-Drives File Manager on PC (`C:\`, `D:\`, `E:\`, USB, Linux `/proc/mounts`, Quick Places, `ContextMeter`, multi-select send) — fixes "only E drive".
- [x] **Done** — Direct 1-tap `Connect` button on saved paired devices.
- [ ] **Superseded (Prompt 5 → Prompt 6)** — *30–50 MB Windows RAM target*: pure-Rust `iced` prototype reached 11–14 MB PrivateWS, then user prioritized exact WebGL2 / real frosted glass visuals over RAM; Prompt 6 moved live WebGL2 behind an opt-in theme option so default `Solid` mode uses ~0% iGPU.
- [ ] **Pending (Phase 5)** — Full Android animations: OpenGL ES 3.00 `#version 300 es` `ParticleRays` (16,500 particles), spring-animated `ContextMeter`, `GhostComplete`, `AgentGate`, first-run permissions wizard, and full Android File Manager (Internal + SD, MediaStore tabs, thumbnails, multi-select).
- [ ] **In Progress (Phase 3)** — Complete transfer workflow: live online/offline presence prober, automatic DHCP IP refresh, transfer speed (`MB/s`), progress bars & ETA, `Sent`/`Received`/`Queued` badges (being shipped now), plus Transfer Queue drawer (Pause/Resume/Cancel/Retry), conflict policy, keep-awake, clipboard image sync, session-scoped trust & revoke, and optional system tray.
- [ ] **Pending (Phase 4)** — Full PC File Manager CRUD (sortable columns, Grid/List toggle, clickable breadcrumbs, New Folder, Rename, Safe Delete with `AgentGate`, drag onto sidebar peer, deep recursive `ContextMeter`).

## Prompts 2 & 3 — Rendering Glitch & Windows Security Warning
- [x] **Done** — Black alpha accumulation glitch on `iced_tiny_skia` eliminated (pivoted to Tauri v2 with clean GPU/CSS compositing).
- [x] **Done (Documented + Script)** — Windows `"Open File - Security Warning (Unknown Publisher)"` helper script `scripts/trust-local-build.ps1` + PowerShell launch option (never silently modifies OS security settings).

## Prompts 4 & 5 — Exact Template Match & True Frosted Glass
- [x] **Done** — Exact verbatim WebGL2 `ParticleRays` (`#version 300 es`, 16,500 instanced particles, intro reveal, hover sparkle, click refraction waves), exact `ContextMeter`, exact `GhostComplete`, exact `AgentGate`, real GPU `backdrop-filter: blur(...)` frosted glass, rounded floating panels.

## Prompt 6 — Auto APK CI, 85% iGPU Fix, RustyFiles Theme Engine, Silent Firewall, Clean Home
- [x] **Done** — `.github/workflows/android-apk.yml` triggers automatically on `main`, `master`, and `"feat/**"`.
- [x] **Done** — RustyFiles-inspired Theme Engine on PC & Android:
  - Default **`Midnight + Solid`** (~0% iGPU, zero WebGL2 canvas, zero `backdrop-filter` blur).
  - Materials: `Solid` / `Mica` / `Frosted Glass` / opt-in 30 FPS `Live Rays` (`0` / `2.5k` / `6k` / `16.5k` particles) on PC; `Solid` / `Mica` / `Frosted` on Android.
  - 6 synced palettes (`Midnight`, `Obsidian`, `Nord`, `Solarized`, `Catppuccin`, `Emerald`) with Dark & Light modes.
  - Custom `<config>/themes/<Name>/theme.toml` folder support on PC + **Open Themes Folder** + **Refresh**.
- [x] **Done** — Firewall banner completely removed from Home / `Connect Device` screen; controls live only inside **Settings → Network & Firewall**.
- [x] **Done** — Silent post-UAC firewall rule creation & reliable verification (switched from broken `netsh advfirewall` to native PowerShell `NetSecurity` `Get-NetFirewallRule` / `New-NetFirewallRule` via hidden `-File` script with real error reporting).

## Prompt 7 (Current) — Real-Device QA Fixes, Sorted Vault, Chat Polish, APK Versioning/Logo, Graphify
- [x] **Done** — Fixed `"Firewall rules could not be verified. Please retry in Settings."` via native PowerShell `NetSecurity` `.ps1 -File` hidden elevation + error log capture.
- [x] **Done** — Android **All Files Access** button checks `Environment.isExternalStorageManager()` on start and `ON_RESUME`, showing green **`Granted`** badge instead of `"Allow"`.
- [x] **Done** — Android & PC Chat upgrade: `Sent` / `Received` / `Queued` / `Delivered` badges + timestamps, live peer **Online / Offline** status via `/v1/health` / `/v1/info` polling + DHCP IP refresh, live **transfer speed (`MB/s`), progress bar & ETA**, smooth animations, and `Forget` / unpair device.
- [x] **Done** — Fixed PC **`Open`**, **`Show`**, and **`Save Copy`** buttons below received images (Windows `raw_arg` quoting for Explorer `/select,"..."`, normalized `\\?\`-stripped path opening with `cmd /c start` fallback).
- [x] **Done** — Organized received **Vault** & Android **`Downloads/QuickTransfer/`** cleanly by file format (`Images/`, `Videos/`, `Documents/`, `Audio/`, `Archives/`, `Apps/`, `Other/`) without ugly UUID/year-month nested folders; added category quick-jump chips in PC File Manager.
- [x] **Done** — Android **in-place APK updates** (cached persistent debug signing keystore + `QT_KEYSTORE_B64` secret priority, auto-incrementing `versionCode`/`versionName` from `GITHUB_RUN_NUMBER`, versioned filename `QuickTransfer-v0.2.<run>-arm64.apk`).
- [x] **Done** — **Same logo on Android** matching the PC rounded cobalt chevron-cross icon (`ic_launcher` + `ic_launcher_round` adaptive vector XML + `AndroidManifest.xml`).
- [x] **Done** — Self-signed local trust helper script (`scripts/trust-local-build.ps1`) + note to accept the Root CA prompt (`Status: UnknownError` until `QuickTransfer Local Dev` is trusted in Root store).
- [x] **Done** — Updated **`graphify`** knowledge graph (`graphify-out/`, git-ignored).

## Prompt 8 (Current) — Android Crash Fix, Firewall `os error 5` Fix, `update.json` Auto-Updater
- [x] **Done** — **Fixed critical Android crash** right after pairing & 2s after relaunch: `tokio::time::timeout(...)` in `nativeCheckPeerOnline` was evaluated *outside* `rt().block_on(...)` on the raw JNI thread (no Tokio reactor → panic → `SIGABRT`). Moved inside `async move { ... }` AND wrapped JNI entrypoints in `jni_guard` (`std::panic::catch_unwind`) + Kotlin `try/catch` guards.
- [x] **Done** — **Fixed PC Firewall `os error 5`** (`Could not prepare firewall script`): stopped writing `.ps1`/`.err` to restricted `%LOCALAPPDATA%\Temp` and now uses the guaranteed-writable config dir (`resolve_writable_dir`).
- [x] **Done** — **GitHub Releases `update.json` Auto-Updater**: `.github/workflows/android-apk.yml` generates `update.json` (with `versionCode`, `versionName`, `apkUrl`, `sha256`, `notes`) and publishes to rolling `android-latest` GitHub Release. Added `UpdateChecker.kt`, `FileProvider`, `REQUEST_INSTALL_PACKAGES`, startup check, update banner, and **Settings → App Updates → Check / Download & Install** (with SHA-256 verification + progress bar).
## Prompt 9 (Current) — New Logo, Zero-Flash Theme, `0xc0000142` Fix, Android Downloads/Open, Phase 3b Conflict Policy
- [x] **Done** — Replaced PC (`icon.png`, multi-res `icon.ico`, in-app `logo.png`) & Android (`ic_launcher_art.png` adaptive icon + `mipmap-*` PNGs) with the new sharper magenta-to-violet silk-wave `X` logo.
- [x] **Done** — Eliminated PC startup blue→Emerald flash (`localStorage` theme cache + synchronous inline `<head>` script in `index.html` + synchronous initial React state).
- [x] **Done** — Fixed PC `explorer.exe 0xc0000142` on `Show` & broken `Open`: now uses `rundll32.exe url.dll,FileProtocolHandler` with null stdio handles & clean cwd, added **`In Files`** button jumping straight into the built-in File Manager's sorted Vault folder, and added **inline image photo previews** (`get_media_preview`) right inside PC chat bubbles! Also removed duplicate `delivered` text in chat bubbles.
- [x] **Done** — Fixed Android **`Save to Downloads`** & added **`Open`**: uses `MediaStore.Downloads` (`IS_PENDING` + `RELATIVE_PATH = Downloads/QuickTransfer/<Category>`) on Android 10+ (fallback `MediaScannerConnection.scanFile`) so Samsung My Files shows files immediately, adds visible `Toast` feedback inside chat, and adds an **`Open`** button via `FileProvider` (maps `.md` → `text/plain`).
- [x] **Done (Phase 3b)** — Added **Duplicate File Handling** (`Auto-rename` / `Skip` / `Overwrite`) selector in PC Settings wired to `SendOptions`.
## Prompt 10 (Current) — Identical Logo Parity, Phase 3c Queue/Cancel/Auto-Flush, Phase 4 PC File Manager CRUD, Android Files Tab & Permissions
- [x] **Done** — **Exact PC ↔ Android logo match**: generated identical master crop for PC (`icon.png`, `icon.ico`, `logo.png`) and Android adaptive icon (`ic_launcher_art.png` blurred bleed + `ic_launcher_fg.png` centered 68% safe zone) — verified visually side-by-side in `logo_pc_vs_android.png`.
- [x] **Done (Phase 3c)** — **Transfer Cancel/Pause + Resume Queue**: `active_cancels` `CancellationToken` registry on PC (`cancel_transfer`, `list_transfer_jobs`, `delete_transfer_job`, `retry_transfer_job`) & Android FFI (`nativeCancelTransfer`, `nativeListJobs`), plus live **Transfers** view in PC sidebar (badge count, Pause/Resume/Remove) and Pause `X` button on active transfer bars.
- [x] **Done (Phase 3c)** — **Auto-flush queued messages** whenever `probe_peers` (PC) or `nativeCheckPeerOnline` (Android) sees a paired peer online, plus Android **Clipboard Send** button (`nativeSendClipboardText`).
- [x] **Done (Phase 4)** — **Full PC File Manager CRUD**: clickable breadcrumb segments, sort pills (`Name` / `Size` / `Modified` / `Type` asc/desc), **List / Grid** toggle, **New Folder**, **Rename**, **Delete** (guarded by irreversible `AgentGate` confirmation), 1-click **Send** per row/card, and fixed `scan_vault_breakdown` to scan all sorted Vault category folders (`Images`/`Videos`/`Documents`/`Audio`/`Archives`/`Apps`/`Other` + legacy `media`).
- [x] **Done (Phase 5 Core)** — **Android `Files` tab** (quick roots: Downloads, QT Saved, App Vault, Documents, Pictures, Movies, Internal; Up/Refresh; multi-select **Send (N)**; tap to **Open**), **Notifications** & **Battery Optimization** live permission checks in Settings.

## Two-Phase Codebase & UX Audit (`audit_report.md` — Approved & Completed)
- [x] **Done (Audit Phase 1 — PC Windows/Linux)**:
  - Deleted dead React components (`FoldSend.*`, `Topography.*`, ~603 lines) and unused CSS selectors.
  - Modularized `crates/transfer-desktop/src/main.rs` (1,763 → ~130 lines) into `config.rs`, `state.rs`, `commands/{mod,files,pairing,transfers,system}.rs`, with `OnceLock` writable dir caching, `DrivesCache` (15s topology cache + live `fs2` free space), `spawn_blocking` for blocking I/O & firewall probes, skipped redundant SQLite writes in `probe_peers`, Linux `xdg-open` & `ufw`/`firewalld` detection, and `transfer_protocol::sanitize_filename` reuse in `fs_cmds.rs`.
  - Modularized `App.jsx` (1,735 → ~540 lines) into `utils/format.js`, `views/{ConnectView,ChatView,FilesView,TransfersView,SettingsView}.jsx`, and `components/CrudModals.jsx` (with `AgentGate` delete & unpair confirmations + full-size **Image Lightbox**).
  - Added global keyboard shortcuts (`Ctrl+1..4`, `Esc`, `F5`), bounded `imagePreviews` cache (30 items), `app_version` readout in Settings, and standardized empty-state cards.
  - Verified: `npm run build` clean, `cargo clippy --offline --workspace --all-targets -- -D warnings` (0 warnings), 26/26 core tests passed, release build succeeded.
- [x] **Done (Audit Phase 2 — Android Kotlin/Compose/FFI)**:
  - Deleted 3 unused legacy icon XMLs (`ic_launcher_background.xml`, `ic_launcher_foreground.xml`, `ic_launcher_empty.xml`).
  - Extracted modular Android packages: `data/Models.kt`, `util/FileActions.kt` (shared formatters, `resolveUriForSend` direct path avoidance + temp cleanup, `openFile`, `saveToPublicDownloads`, downsampled `loadThumbnail`), `ui/TransfersSheet.kt` (`TransfersDialog`).
  - Fixed critical **System Share Sheet (`ACTION_SEND` / `ACTION_SEND_MULTIPLE`)** flow (now handles `onNewIntent` and actually sends shared URIs when tapping a paired device or banner action) and fixed **multi-GB `cacheDir` temp leak** via direct path resolution + `try/finally` cleanup.
  - Hardened `UpdateChecker.kt` to reject non-HTTPS `apkUrl` downloads; upgraded `QuickTransferService.kt` with `R.mipmap.ic_launcher`, tap-to-open, `Stop` notification action, and live transfer status updates (throttled on change).
  - Added `nativeSetConflictPolicy` (single clean export, removed duplicates) + optimized `nativeCheckPeerOnline` SQLite writes/flush check; added Android **Duplicate File Handling** card in Settings, **Unpair confirmation dialog**, **Transfers button & modal**, **inline downsampled image thumbnails** in chat bubbles, and **`Files` tab** upgrades (search, sort by Name/Size/New, `+ Folder`, Delete confirm, and target peer picker when `>1` paired device).
  - Note: Rust FFI passes `cargo clippy --workspace -- -D warnings`; Android Kotlin compilation runs in GitHub Actions (`android-apk.yml`).

## Android Samsung My Files Overhaul, Rust File Search & Floating Pill UI
- [x] **Done** — **Pure-Rust recursive file search engine** (`crates/transfer-ffi/src/fs_search.rs` + `nativeSearchFiles` JNI): iterative DFS (no stack overflow), skips hidden dot-files & `Android/data`/`Android/obb`, exact/prefix/substring ranking + category filter, 2 unit tests passing.
- [x] **Done** — **Samsung My Files–style `Files` tab** (`ui/FilesTab.kt` + `util/MediaQuery.kt`):
  - **Recent files** horizontal carousel with real downsampled image thumbnails, relative timestamps, tap-to-open, corner multi-select circle.
  - **2×4 Categories grid** (`Images`, `Videos`, `Audio`, `Documents`, `Downloads`, `APKs`, `QT Saved`, `Archives`).
  - **Quick Shortcuts** auto-detected on device: `WhatsApp Images`, `WhatsApp Video`, `WhatsApp Docs`, `WhatsApp Audio`, `WA Business`, `Camera`, `Screenshots`, `Telegram`, `Downloads`, `QT Saved`, `App Vault`.
  - **Storage section**: live `StatFs` bar for `Internal storage` + auto-detected `SD card` + `QuickTransfer Vault`.
  - **Folder Browser**: clickable auto-scrolling breadcrumbs, native `BackHandler` walking cleanly up folders → My Files Home → Devices, Rust search toggle (`All` / `Here`) with `ms` timing readout, sort pills (`Name`/`Size`/`Date` ↑↓), `+ New` folder, `Rename`, `Delete` confirm, inline photo thumbnails.
- [x] **Done** — **Floating Pill UI** (`ui/FloatingUi.kt` + `MainActivity.kt`): floating translucent capsule `FloatingPillNavBar`, floating pill multi-select `FloatingSelectionPill`, pill chips/inputs/buttons, and `RoundedCornerShape(22.dp)` floating cards across Devices, Files, Connect, Chat, and Settings (content scrolls smoothly behind the bottom capsule!).

## Phase 5 & Desktop Polish (Shared Rust Search, Android GLES 3.00 ParticleRays, Spring Widgets & Onboarding, PC Drag-to-Peer & Clipboard Image)
- [x] **Done** — **Shared Pure-Rust File Search** moved to `crates/transfer-core/src/fs_search.rs` (reused identically by BOTH Android `nativeSearchFiles` AND PC `search_files` Tauri command — zero duplicate logic).
- [x] **Done** — **Android OpenGL ES 3.00 `ParticleRays`** (`ui/ParticleRaysView.kt`): exact `#version 300 es` beam & instanced particle shaders, intro reveal, touch sparkle + ripple waves, lifecycle pause/resume, selectable under **Settings → Appearance → Live Rays** (`Eco 2.5k` / `Balanced 6k` / `Full 16.5k`).
- [x] **Done** — **Android Spring Widgets & Onboarding**: `ui/ContextMeter.kt` (48-segment spring-animated Vault dial inside `FilesTab`), `ui/OnboardingDialog.kt` (tilting amber folder first-run permissions wizard + reopenable from **Settings → Setup Guide**).
- [x] **Done** — **PC File Manager & Clipboard Upgrades**: `Here` / `Deep` recursive pure-Rust search toggle with `ms` timing readout in `FilesView.jsx`, drag-and-drop files/selections from built-in File Manager onto sidebar peer cards to send immediately, and **`push_clipboard` image support** (lossless 24-bit BMP via `arboard::Clipboard::get_image`, delivered straight to receiver's `Vault/Images/` with inline preview).
## Real-Device QA Fixes — Persistent Resumable Updater, Background Transfers & Dark Theme Contrast
- [x] **Done** — **Persistent Resumable Background APK Updater** (`UpdateChecker.kt` + `UpdateDownloadManager` + `file_paths.xml` `<files-path>`):
  - Stores APKs in persistent `filesDir/updates/` (never auto-evicted by Android cache cleaner) with HTTP `Range` resume on `.part` files and SHA-256 verification.
  - Runs in process-scoped `CoroutineScope(SupervisorJob() + Dispatchers.IO)` backed by `QuickTransferService` foreground notification with live progress bar — minimizing the app, reading messages, or Play Protect scanning **never** cancels or restarts the download.
  - Persists pending update metadata in `SharedPreferences`; after downloading, **both** the top banner and **Settings → App Updates** stay on **`Install vX.Y.Z`** (plus optional **`Re-fetch`**) until the installed app `versionCode` catches up, then auto-cleans old APKs.
- [x] **Done** — **Background File Transfers** (`util/BackgroundTransferManager.kt`): moved `sendPaths` / `sendUris` out of Compose `rememberCoroutineScope()` into a process-scoped service-backed coordinator so large file transfers stay alive when minimized or screen-locked.
- [x] **Done** — **Dark Theme Invisible Text Fix**: root `Box` in `MainActivity.kt` and `FilesTab.kt` now wrap content in `CompositionLocalProvider(LocalContentColor provides tokens.text)`; added explicit `contentColor = tokens.text` on custom translucent `Surface(...)` cards, explicit `containerColor` / `titleContentColor` / `textContentColor` on every `AlertDialog`, and explicit `qtTextFieldColors(tokens)` on every `OutlinedTextField`.

## Phase 6 — Firewall "By Book" Root Fix, Keep-Awake, Shortcuts Palette & Release Packaging
- [x] **Done** — **Windows Firewall "By Book" Root-Cause Fix** (`crates/transfer-desktop/src/commands/system.rs`): fixed the unquoted space bug in `Start-Process -Verb RunAs -ArgumentList` (paths containing spaces like `Vibe-Coding Projects` previously broke `-File`), added a **program-scoped** inbound rule (`QuickTransfer App` pointing to `current_exe()`) alongside `TCP 53318`, `UDP 53317`, and `mDNS 5353`, and captured launcher error details instead of swallowing `exit 2`.
- [x] **Done** — **Keep-Awake During Transfers** (`crates/transfer-desktop/src/keep_awake.rs`, zero extra crates, zero `unsafe`): ref-counted sleep inhibitor (`SetThreadExecutionState` on Windows, `systemd-inhibit` on Linux, `caffeinate` on macOS) spawned **only** while `keep_awake == true` and at least one transfer is active — zero idle processes. Controlled via **Settings → Keep PC awake during transfers**.
- [x] **Done** — **Keyboard Shortcuts Palette** (`Ctrl+/` modal + button in Settings) documenting `Ctrl+1..4`, `Ctrl+/`, `F5`, and `Esc`.
- [x] **Done** — **Cross-Platform Desktop Release Workflow** (`.github/workflows/desktop-release.yml`): builds **Windows** (`.msi` / NSIS `.exe` / portable `.exe`) and **Linux** (`.AppImage` / `.deb` / binary) installers automatically on `v*` tags or manual `workflow_dispatch`.
## Phase 7 — Firewall Connected/Disconnect, Desktop Auto-Updater (`desktop-update.json`) & WebView2 Memory Tuning
- [x] **Done** — **Firewall `Connected` / `Disconnect` UX** (`crates/transfer-desktop/src/commands/system.rs` + `SettingsView.jsx`): shows green **`Connected · <Profile>`** listing all 4 rules (`QuickTransfer App`, `TCP 53318`, `UDP 53317`, `mDNS 5353`) with a **`Disconnect`** button (`remove_firewall`) that cleanly removes the rules via elevated hidden PowerShell and re-verifies via registry.
- [x] **Done** — **Desktop In-App Auto-Updater** (`crates/transfer-desktop/src/updater.rs` + `.github/workflows/desktop-release.yml` `publish-update-manifest` job): mirrors Android's `android-latest/update.json` using `desktop-latest/desktop-update.json`, HTTPS-only, resumable `.part` downloads with HTTP `Range`, SHA-256 verification, sticky **`Install vX.Y.Z`** state, and **`Settings → App Updates`**.
- [x] **Done** — **WebView2 Low-Memory Optimizations**:
  - Added Chromium memory & subprocess-consolidation flags in `tauri.conf.json` (`--renderer-process-limit=1`, `--disable-site-isolation-trials`, `--disk-cache-size=1048576`, `--media-cache-size=1048576`, `--js-flags=--max-old-space-size=64`, `--disable-breakpad`, `--disable-component-update`, `--disable-features=...,SpareRendererForSitePerProcess,BackForwardCache,AudioServiceOutOfProcess,...`).
  - Lazy-loaded `ParticleRays.jsx` (`React.lazy` + `Suspense`) into a separate Vite chunk so WebGL2 shader code doesn't load in `Solid`/`Mica`/`Frosted` modes.
  - Lowered `MAX_PREVIEW_CACHE` from 30 → 14, added automatic preview cache release 15 s after the window is hidden/minimized, and added **`Settings → Memory & Config`** (`Trim Cache` + `Config Folder`).
- [x] **Done** — **`TransfersView.jsx` `Clear Finished` button** to clear completed/skipped/cancelled transfer history entries in one click.

## Prompt 29 — Public GitHub Polish, Power-User Extras & Fresh Scan Deduplication
- [x] **Done** — **Showcase `README.md`**: badges, 1-click `desktop-latest` & `android-latest` links, SmartScreen note, full feature matrix, `theme.toml` example, workspace table, build & test instructions.
- [x] **Done** — **SignPath OSS Code-Signing Guide** (`docs/SIGNPATH_SETUP.md`): step-by-step free Windows signing setup for public releases.
- [x] **Done** — **PC System Tray & Minimize-to-Tray** (`crates/transfer-desktop/src/tray.rs` + `config.rs` + `SettingsView.jsx`): native Tauri v2 tray icon (`Open QuickTransfer` / `Quit QuickTransfer`, left-click restore) plus **`Minimize to system tray on close`** toggle (`close_to_tray`, default `true`).
- [x] **Done** — **Fresh Scan Deduplication & Unpaired-Only `Connect` Screen** (`crates/transfer-discovery/src/lib.rs`, `crates/transfer-core/src/lib.rs`, `MainActivity.kt`, `ConnectView.jsx`, `App.jsx`):
  - Added `PEER_TTL_SECS = 12` auto-pruning in `list_peers()`, `ServiceEvent::ServiceRemoved` handling (guarded against empty short IDs), `replace_peers()` on active `Scan`, and unit test `prunes_stale_peers_and_replaces_on_scan`.
  - Android `Scan` now clears stale entries immediately, parses `QuickTransferBridge.scanNetwork()` directly (fixing async refresh race), and reports accurate new vs. already-paired counts.
  - Both Android and PC `Connect` screens filter out already-paired `device_id`s so `Connect` shows only unpaired live devices while `Devices` / sidebar shows saved paired devices.

## Android Real-Device QA — Update Cert Diagnostics, App Info & Screenshot Clipboard Paste
- [x] **Done** — **Pre-install signing cert & downgrade diagnostics** (`UpdateChecker.kt`, `MainActivity.kt`, `android-apk.yml`): compares installed APK signing certificate SHA-256 vs downloaded APK archive before launching the Android package installer, surfacing an explicit mismatch dialog (`App Info` shortcut) instead of Samsung's generic `"App not installed"`. Workflow now logs signing cert SHA-256 and writes `certSha256` into `update.json`.
- [x] **Done** — **App Version & App Info UI** (`MainActivity.kt`): shows `v<name> · #<code>` pill right in **Settings → App Updates**, plus a dedicated **App Info** card displaying version, build number, package name, and signing key prefix.
- [x] **Done** — **Screenshot / Image Clipboard Send & Long-Press Paste** (`FileActions.kt`, `MainActivity.kt`): `FileActions.readClipboardPayload()` reads `content://` image/file URIs first (fixing Samsung screenshots reporting `"Clipboard is empty"`), auto-appends image extension from MIME type in `resolveUriForSend()` so screenshots route into `Vault/Images/`, and replaces chat composer `OutlinedTextField` with Compose 1.7 `BasicTextField(state)` + `Modifier.contentReceiver` so long-pressing **Paste** / keyboard clipboard stickers sends images directly.
- [ ] **Optional / Future** — LocalSend v2 interop toggle and real-device final E2E QA matrix.
