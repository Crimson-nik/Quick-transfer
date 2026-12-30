# QuickTransfer — Project State & Agent Handoff

> **READ THIS FIRST** if resuming this project in a new session or after hitting context limits.
> Full 5-phase plan lives in `ROADMAP.md`. Local knowledge graph lives in `graphify-out/` (git-ignored).

**Last Updated**: 2026-12-30 (**Android Persistent Resumable Updater, Background Transfers & Dark-Theme Text Contrast Fix** on `feat/native-rust-ui-phase1` — `main` untouched at `91b1a21`)
**Current Phase**: **Ready to push & test!** — Fixed all 3 real-device issues: (1) `UpdateDownloadManager` persists verified APKs in `filesDir/updates/` with HTTP `Range` resume, process-scoped background download + notification progress bar, and sticky **`Install vX.Y.Z`** state surviving messages / Play Protect; (2) `BackgroundTransferManager` keeps big file sends running when minimized; (3) Fixed dark-theme invisible black text caused by missing `LocalContentColor` after replacing `Scaffold` with `Box` — added `CompositionLocalProvider(LocalContentColor provides tokens.text)`, explicit `contentColor` on translucent `Surface`s, explicit `AlertDialog` colors, and `qtTextFieldColors(tokens)`. *(Also includes unpushed Phase 5 Android GLES 3.00 `ParticleRays`, `ContextMeter`, `OnboardingDialog`, shared `transfer-core/src/fs_search.rs`, PC `Here`/`Deep` search, drag-to-peer, and clipboard image push.)*

---

## Locked Product Decisions (Updated 2026-12-29)

| Decision | Choice | Notes |
| --- | --- | --- |
| Core Engine | **Pure Rust** (`unsafe_code = "forbid"`) | Zero-cloud TLS 1.3 (`rustls` + `ring` + `rcgen`), 256-bit `X-Auth-Token`, `blake3`, SQLite WAL (`cache_size = -2000`, `mmap_size = 0`) |
| Desktop UI Stack (Windows & Linux) | **Tauri v2 (Rust backend) + React 18 / Vite + opt-in WebGL2** | Hardware GPU enabled, but **no WebGL2 canvas or `backdrop-filter` blur** mounts in default `Solid` mode (~0% iGPU!). `Live Rays` is opt-in, capped at 30 FPS with particle presets (`0` / `2.5k` / `6k` / `16.5k`). |
| Theme Architecture | **RustyFiles-style Palette × Material** | **Default: `Midnight + Solid`**. 6 palettes (`Midnight`, `Obsidian`, `Nord`, `Solarized`, `Catppuccin`, `Emerald`), Dark/Light modes, Materials (`Solid` / `Mica` / `Frosted Glass` / `Live Rays` on PC; `Solid` / `Mica` / `Frosted` on Android), PC custom `<config>/themes/<Name>/theme.toml`. |
| Visual Components | **Exact verbatim React Bits template kit** | `ParticleRays` (`#version 300 es` WebGL2, opt-in 30 FPS), `ContextMeter` (48-seg SVG dial + springs), `GhostComplete` (caret-mirror inline blur-in autocomplete), `AgentGate` (tilting amber folder + segmented switch + seal) |
| Android UI Stack | Native **Kotlin + Jetpack Compose** over `libtransfer_ffi.so` | Phase 2 added `ThemeSystem.kt` (matching 6 palettes, Dark/Light, `Solid`/`Mica`/`Frosted`, `SharedPreferences` persistence). Phase 5 adds GLES 3.00 `ParticleRays`, spring widgets, onboarding & full File Manager. |
| Firewall UX | **Asked ONCE on fresh install (`AgentGate`), hidden post-UAC `netsh`, controls only in Settings** | Zero firewall banner on Home / `Connect Device`. Elevated `cmd.exe /c netsh ...` runs with `-WindowStyle Hidden -Wait -PassThru` and verifies `netsh` rules before reporting success. |
| CI / Android APK | **Auto-builds on `main`, `master`, and `feat/**`** | `.github/workflows/android-apk.yml` uploads `QuickTransfer-arm64-debug-apk`. |
| File Manager | **All Drives (`C:\`, `D:\`, `E:\`, USB, Linux `/proc/mounts`) + Quick Places + `ContextMeter`** | Multi-select batch **Send to `<Peer>`**. |

---

## Key Files in Phase 2 (`feat/native-rust-ui-phase1`)

- `.github/workflows/android-apk.yml` — added `"feat/**"` push trigger.
- `ROADMAP.md` — updated to 6 phases reflecting Theme Engine, Firewall UX, and Auto APK CI.
- `crates/transfer-desktop/src/themes.rs` — zero-dep RustyFiles `<config>/themes/<Name>/theme.toml` loader (auto-seeds `Custom_Example/theme.toml`).
- `crates/transfer-desktop/src/main.rs` — added `theme_material`, `theme_palette`, `particle_count`, `set_theme_prefs`, `list_custom_themes`, `open_themes_folder`; replaced PowerShell firewall queries with fast `netsh advfirewall` (~28 ms) and silent `-WindowStyle Hidden -PassThru` elevation with post-check verification.
- `crates/transfer-desktop/frontend/src/themePresets.js` — 6 built-in palettes, 4 materials, particle presets, dynamic CSS variable generator supporting custom `theme.toml` overrides.
- `crates/transfer-desktop/frontend/src/components/ParticleRays.jsx` — added `maxFps = 30` throttle cap.
- `crates/transfer-desktop/frontend/src/styles.css` & `App.jsx` — static zero-WebGL `.ambient-mesh`, `backdrop-filter: none` in `Solid`/`Mica`, palette-aware accent variables, full **Settings → Appearance & Theme** UI, removed firewall banner from `Connect Device` (moved status pill & controls to **Settings → Network & Firewall**).
- `android/app/src/main/java/app/quicktransfer/ThemeSystem.kt` & `MainActivity.kt` — matching 6 palettes, Dark/Light, `Solid`/`Mica`/`Frosted` materials, `SharedPreferences` persistence, and Settings Appearance picker.

---

## Verification (Phase 2)

- `npm run build` (Vite v6.4.6): built cleanly in `5.45s` (`dist/assets/index-C2KnF9sz.js` 426 kB, `index-DcE8sRpC.css` 36 kB).
- `cargo clippy --offline --workspace --all-targets -- -D warnings`: **0 warnings**.
- `cargo test --offline -p transfer-protocol -p transfer-storage -p transfer-discovery -p transfer-core`: **26/26 passed** (2 unit + 4 e2e + 3 discovery + 12 protocol + 5 storage).
- `cargo build --offline --release -p transfer-desktop`: built cleanly in `38.37s`.
- Visually verified `Midnight + Solid` (default, no firewall banner), `Midnight + Frosted Glass`, `Catppuccin + Mica`, and `netsh` check speed (`28 ms`).

---

## Next Step (Phase 3)

1. Push `feat/native-rust-ui-phase1` to GitHub (auto-triggers **Build Android APK** → download `QuickTransfer-arm64-debug-apk` from Actions).
2. Verify silent firewall prompt, GPU usage in `Solid` / `Frosted Glass` / `Live Rays`, and Android ThemeSystem on device.
3. Start **Phase 3**: background `/v1/health` live presence prober, exponential backoff auto-reconnect, Transfer Queue drawer (Pause/Resume/Cancel/Retry/MB/s/ETA), session-scoped trust & revoke, conflict policy, keep-awake, clipboard images, and optional system tray.
