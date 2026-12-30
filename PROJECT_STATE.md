# QuickTransfer — Project State & Agent Handoff

> **READ THIS FIRST** if resuming this project in a new session or after hitting context limits.
> Full 5-phase plan lives in `ROADMAP.md`. Local knowledge graph lives in `graphify-out/` (git-ignored).

**Last Updated**: 2026-12-30 (**Phase 8: Public GitHub Polish, System Tray, & Fresh Scan Deduplication** on `main` — fast-forward merged from `feat/native-rust-ui-phase1` at `5428386`)
**Current Phase**: **Phases 1–8 Complete — Ready to Push to `main`** — Rewrote `README.md` for public GitHub, added `docs/SIGNPATH_SETUP.md`, implemented native PC System Tray (`tray.rs` + `close_to_tray` toggle), fixed stale/duplicate `Scan` entries via `PEER_TTL_SECS = 12` + `ServiceRemoved` + `replace_peers()`, and filtered `Connect` on both PC & Android to show only unpaired live devices (`Devices` shows saved paired devices).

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

## Key Files in Phase 8 (`main`)

- `README.md` — full public GitHub showcase README (badges, `desktop-latest` / `android-latest` links, SmartScreen note, feature matrix, `theme.toml` example, workspace table, build/test instructions).
- `docs/SIGNPATH_SETUP.md` — step-by-step free SignPath Foundation OSS Windows code-signing guide.
- `crates/transfer-desktop/Cargo.toml`, `src/tray.rs`, `src/config.rs`, `src/state.rs`, `src/commands/system.rs`, `src/main.rs`, `frontend/src/views/SettingsView.jsx`, `frontend/src/App.jsx` — native Tauri v2 system tray icon (`Open QuickTransfer` / `Quit QuickTransfer`, left-click restore) with `close_to_tray` toggle (default `true`).
- `crates/transfer-discovery/src/lib.rs`, `crates/transfer-core/src/lib.rs` — `PEER_TTL_SECS = 12` pruning in `list_peers()`, `ServiceEvent::ServiceRemoved` handling, `replace_peers()` on active scan, and unit test `prunes_stale_peers_and_replaces_on_scan`.
- `android/app/src/main/java/app/quicktransfer/UpdateChecker.kt`, `MainActivity.kt`, `.github/workflows/android-apk.yml` — pre-install signing cert SHA-256 & downgrade checks with explicit mismatch dialog (`App Info` shortcut), `v<name> · #<code>` pill in App Updates, dedicated **App Info** card, and `certSha256` logged in CI & `update.json`.
- `android/app/src/main/java/app/quicktransfer/util/FileActions.kt`, `MainActivity.kt` — `readClipboardPayload()` handles screenshot/image `content://` URIs before text, MIME-based extension detection in `resolveUriForSend()`, and chat composer migrated to `BasicTextField(state)` + `Modifier.contentReceiver` for long-press/keyboard image paste.
- `android/app/src/main/java/app/quicktransfer/MainActivity.kt`, `crates/transfer-desktop/frontend/src/views/ConnectView.jsx`, `crates/transfer-desktop/frontend/src/App.jsx` — clear stale list before scan, parse fresh `scan_network` payload directly, report new vs. already-paired counts, and hide already-paired `device_id`s from `Connect`.

---

## Verification (Phase 8)

- `npm --prefix crates/transfer-desktop/frontend run build` (Vite v6.4.6): built cleanly in `4.55s` (`ParticleRays-Bp7U47Mq.js` `15.03 kB` lazy chunk, `index-C6E5c64s.js` `443.55 kB`, `index-BnpjM4Hj.css` `38.65 kB`).
- `cargo clippy --offline --workspace --all-targets -- -D warnings`: **0 warnings**.
- `cargo test --offline -p transfer-core -p transfer-protocol -p transfer-storage -p transfer-discovery -p transfer-ffi`: **29/29 passed** (`4` core unit + `4` e2e + `4` discovery incl. `prunes_stale_peers_and_replaces_on_scan` + `12` protocol + `5` storage).
- `cargo build --offline --release -p transfer-desktop`: built cleanly in `57.83s` (with `tray-icon v0.27.0`).
- Android `MainActivity.kt` delimiter/label static check: `0` unclosed, `0` mismatches (full Kotlin compile runs in GitHub Actions `android-apk.yml`).
- `git diff --check`: clean.

---

## Optional Future Work

1. Optional LocalSend v2 interoperability toggle.
2. Real-device final E2E QA matrix across Windows, Linux, and Android.
3. Optional SignPath Foundation OSS Windows code signing following `docs/SIGNPATH_SETUP.md`.
