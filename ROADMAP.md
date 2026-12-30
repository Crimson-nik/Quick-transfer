# QuickTransfer v2 Master Architecture & Phased Roadmap

> Updated 2026-12-29 — Adds RustyFiles-inspired Theme Engine (`Solid` default at ~0% GPU, `Mica`, `Frosted Glass`, optional `Live Rays`), custom `theme.toml` folder support, silent Windows Firewall setup with clean home screen, and automatic Android APK builds on every `feat/**` push.

---

## Phases

### Phase 1 — Desktop Template Kit, Onboarding & All-Drives Browser *(Done)*
- Tauri v2 + exact verbatim React Bits components (`ParticleRays`, `ContextMeter`, `GhostComplete`, `AgentGate`).
- First-run Firewall onboarding via `AgentGate` (asks once on fresh install).
- All-Drives File Manager (`C:\`, `D:\`, `E:\`, USB, Linux `/proc/mounts`, Quick Places, `ContextMeter`).
- Direct 1-tap `Connect` button on saved paired devices.

### Phase 2 — RustyFiles Theme Engine (PC + Android), Silent Firewall, Clean Home & Auto APK CI *(Active)*
- **CI**: Update `.github/workflows/android-apk.yml` to trigger automatically on `feat/**` pushes so every push builds `QuickTransfer-arm64-debug-apk`.
- **Firewall UX Fix**:
  - Run elevated firewall rules with `-WindowStyle Hidden` and fast `netsh advfirewall` so no blue PowerShell window flashes after UAC approval; verify real exit code before showing `"Firewall ready!"`.
  - Remove the persistent orange Firewall banner from `Connect Device` (keep it neatly inside **Settings → Network & Firewall** after first-run onboarding).
- **RustyFiles-Style Theme System (fixes 85% integrated GPU usage!)**:
  - **Default**: **`Midnight` + `Solid`** (~0% idle GPU, crisp RustyFiles deep navy!).
  - **Background Materials** (Settings → Appearance): `Solid` (0% GPU), `Mica` (static silky aurora gradient, <1% GPU), `Frosted Glass` (macOS/RustyFiles translucent glass over static nebula, ~1–3% GPU), `Live Rays (WebGL2)` (optional, 30 FPS cap + `Eco 2.5k` / `Balanced 6k` / `Full 16.5k` particle presets!).
  - **6 Built-in Palettes** (synced identically across **PC & Android**, each with Dark + Light modes): `Midnight`, `Obsidian`, `Nord`, `Solarized`, `Catppuccin`, `Emerald`.
  - **Custom `theme.toml` folders on PC** (RustyFiles format: `<config>/themes/<Name>/theme.toml` with `[dark]`/`[light]` tables) + **"Open Themes Folder"** button.
- **Android Theme Parity**: Add `ThemeSystem.kt` with all 6 palettes, Dark/Light mode, `Solid`/`Mica`/`Frosted Glass` materials, `SharedPreferences` persistence, and a live Appearance picker inside Android Settings.

### Phase 3 — Transfer Architecture, Live Presence, Auto-Reconnect & Transfer Queue
- Background `/v1/health` presence prober with automatic DHCP IP updates in SQLite.
- Exponential-backoff auto-reconnect + automatic flush of queued messages & resume of paused/failed transfers.
- Live **Transfer Queue Drawer**: per-file progress, MB/s, ETA, chunk bitmap bar, Pause / Resume / Cancel / Retry, folder batch summary.
- Session-scoped trust (`Just once` / `This session` / `Always trust`), Forget/Revoke device, conflict policy (`AutoRename`/`Skip`/`Overwrite`/`Ask`), keep-awake, clipboard image sync, optional system tray minimize-to-background.

### Phase 4 — Full Cross-Platform File Manager (Windows & Linux)
- Sortable columns (`Name`, `Size`, `Modified`, `Type`), List/Grid toggle, clickable breadcrumb segments.
- Create Folder, Rename, Safe Delete (`AgentGate`), drag-onto-peer card in sidebar, deep recursive `ContextMeter` breakdown.

### Phase 5 — Android Full Animations (`GLES 3.00` 16,500-particle `ParticleRays`), Onboarding & Fast File Manager
- OpenGL ES 3.00 `GLSurfaceView` running the exact `#version 300 es` `ParticleRays` shader (selectable inside Android Theme Settings!).
- Jetpack Compose spring-animated `ContextMeter`, `GhostComplete`, and `AgentGate`.
- First-run `AgentGate` permission wizard (Notifications, Wi-Fi/Nearby, All Files Access, Battery Optimization opt-out, optional Camera).
- Fast Android File Manager (Internal + SD, MediaStore category tabs, thumbnails, multi-select send, create/rename/delete).

### Phase 6 — Packaging, Cross-Platform QA & Release *(Done — ready for final device QA)*
- Fixed Windows Firewall `-File` space-quoting bug + added program-scoped `QuickTransfer App` rule.
- Added zero-dep, ref-counted `keep_awake.rs` (Windows `SetThreadExecutionState`, Linux `systemd-inhibit`, macOS `caffeinate`) + Settings toggle.
- Added `Ctrl+/` Keyboard Shortcuts palette (`CrudModals.jsx`).
- Added `.github/workflows/desktop-release.yml` (Windows NSIS/MSI/portable + Linux AppImage/deb/binary on `v*` tags or `workflow_dispatch`).
- Remaining optional polish: LocalSend v2 interop toggle, system tray (`tray-icon` crate when online), final E2E QA matrix (home Wi-Fi, hotspot, public Wi-Fi, airplane-mode resume, 100+ small-file bundle).
