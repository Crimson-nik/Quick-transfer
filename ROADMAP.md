# QuickTransfer v2 Master Architecture & Phased Roadmap

> Created 2026-12-28 to solve PC RAM usage (**30–50 MB target** on Windows using pure Rust + GPU VRAM shaders), adopt the new **ParticleRays / ContextMeter / GhostComplete / AgentGate** design system across Windows, Linux, and Android, harden the transfer/reconnect/firewall architecture, and add a **full cross-platform File Manager** (all drives, not just `E:\`).

---

## Core Architectural Decisions

| Area | Decision | Rationale |
| --- | --- | --- |
| **Desktop UI (Windows & Linux)** | Pure Rust **`iced 0.13` + `wgpu 0.19`** (`default-features = false`, no `tiny-skia` software rasterizer, no WebView2/Chromium) | Single OS process. Eliminates the ~85–110 MB WebView2 floor (and 270–446 MB WebGL2 spikes). Targets **30–50 MB normal RAM** while putting shaders strictly in **GPU VRAM**. |
| **Desktop Background Visuals** | **`ParticleRays` WGSL shader** (`iced::widget::shader`) | Procedural beam aperture + instanced particles computed in the vertex shader from `instance_index` — zero per-particle CPU RAM buffer! Runs smoothly on DirectX 12 / Vulkan / Metal. |
| **Android UI** | Native **Kotlin + Jetpack Compose** over `libtransfer_ffi.so` (`transfer-core`) | Native OpenGL ES 3.00 (`GLSurfaceView` running the exact `#version 300 es` ParticleRays shader with all 16,500 particles, intro reveal, touch sparkle, and tap ripples) + Compose spring animations. |
| **Visual System** | **Obsidian & Ray Crimson** (plus balanced Light mode) | Surfaces `#0a0a0c` / `#101012` / `#19191b` / `#2c2c30`, Ink `#fafafa`, Rays `#ff4d3d`, Particles `#ff9270`, Gate Folder `#ffbf4a`, Ghost Assist `#c3aeff`, Allow `#149766`, Deny `#df554e`. |
| **Security & Transfer** | Existing pure-Rust TLS 1.3 + pinned cert + 256-bit `X-Auth-Token` + `blake3` + chunk resume + `QTBUNDL1` folder bundling + SQLite WAL | Already battle-tested (`unsafe_code = "forbid"`). Extended with live presence, 1-tap reconnect, session-scoped trust, transfer queue, and first-run permission onboarding. |
| **First-Run Setup** | Ask firewall & OS permissions **once** on fresh install via `AgentGate` | Persists `onboarding_done=true`. Never nags again; always accessible in Settings. |
| **File Manager** | Pure-Rust cross-platform drive & folder browser (`C:\`, `D:\`, `E:\`, USB, Linux `/proc/mounts`) | Replaces the single-Vault-path screen so users can browse any drive and beam files/folders directly to any peer. |

---

## Phases

### Phase 1 — Pure-Rust Desktop Foundation, Template Kit, Onboarding & Drive Overview *(Active)*
- Branch safely onto `feat/native-rust-ui-phase1` (keeping `main` untouched).
- Replace Tauri v2 / WebView2 shell (`crates/transfer-desktop`) with pure Rust `iced 0.13` + `wgpu 0.19` (`unsafe_code = "forbid"`, lean Tokio runtime, bounded 2 MB SQLite cache).
- Remove unused Tauri/Node frontend assets on this branch (safely recoverable on `main`).
- Implement **`ParticleRays`** WGSL shader (`src/particle_rays.rs`) running in GPU VRAM with intro reveal, pointer sparkle, click ripples, and configurable quality (4,500 / 8,000 / 16,500 particles, Pause/Reduced Motion).
- Implement **`theme.rs`** Obsidian/Ray-Crimson Dark + Light palette tokens.
- Implement native Rust widgets matching the 4 React Bits templates:
  - `src/widgets/context_meter.rs` — 48-segment radial dial + expandable category breakdown.
  - `src/widgets/ghost_complete.rs` — Offline inline autocomplete composer (`Tab` / `→` word accept, `#c3aeff` Assist toggle, Undo, `Ctrl+Enter` send).
  - `src/widgets/agent_gate.rs` — Animated tilting amber folder permission card (`Just once` / `This session` segmented switch, emerald/red seal, Undo, `Allow` / `Deny`).
- Implement **First-Run Onboarding** (`AgentGate` firewall prompt on Windows / `ufw` copyable guide on Linux + Vault folder confirmation).
- Restore & upgrade all desktop views: Devices sidebar (with **direct Connect button**), Chat (with `GhostComplete`, search/filter/pin/OTP copy, Open/Show/Save Copy/Move), Connect (Nearby 1-tap SAS + native QR + Manual PIN/URI + Firewall status), Files (**all drives `C:\`, `D:\`, `E:\`, etc.** + `ContextMeter` breakdown + directory browser preview), Settings (Theme, Particle quality, Vault, Diagnostics).
- Update `.github/workflows/ci.yml` for pure Rust desktop builds (no Node/WebKitGTK needed!).
- Verify: `cargo test`, `cargo clippy -- -D warnings`, `cargo build --release`, and **measure real Windows RAM (Private Working Set)** to confirm **30–50 MB**!

### Phase 2 — Complete Transfer Architecture, Instant Reconnect & Queue Engine
- Add live presence probing (`/v1/health` + mDNS + UDP + `last_ip` fallback) with automatic DHCP IP updates in SQLite.
- Direct **Connect** button on every previously paired device: 1-click reconnect, flush offline queued messages, auto-resume paused/failed transfers.
- Background auto-reconnect loop with exponential backoff when Wi-Fi returns.
- Live **Transfer Queue Drawer**: per-file progress, MB/s speed, ETA, chunk bitmap bar, Pause / Resume / Cancel / Retry, folder batch summary.
- Session-scoped trust (`Just once` / `This session` / `Always trust`) + Revoke/Forget device + incoming receive consent toggle (`AgentGate`).
- Bandwidth cap control, file conflict policy (`AutoRename` / `Skip` / `Overwrite` / `Ask`), keep-awake during active transfers, clipboard image sync, and optional system-tray minimize-to-background.

### Phase 3 — Full Cross-Platform File Manager (Windows & Linux)
- Extract pure-Rust `crates/transfer-core/src/fs_browser.rs`: Windows all-drive enumeration with labels/type/free/total space (`C:\`, `D:\`, `E:\`, USB/removable, network shares), Linux `/proc/mounts` enumeration, Quick Places (`Home`, `Desktop`, `Downloads`, `Documents`, `Pictures`, `Videos`, `Music`, `Vault`).
- Full File Manager UI: breadcrumb bar, Back / Forward / Up / Refresh, instant search filter, sortable columns (`Name`, `Size`, `Modified`, `Type`), List / Grid toggle, Hidden files toggle.
- Multi-select checkboxes + batch **Send to `<Peer>`** + drag-and-drop onto any device card.
- Create Folder, Rename, Open, Show in Explorer/Files, Copy Path, Safe Delete (`AgentGate` confirmation), and live directory/drive `<ContextMeter />` category breakdown (Videos, Photos, Documents, Archives/Other).

### Phase 4 — Android Visual Overhaul (Full Animations!), Onboarding & Fast File Manager
- OpenGL ES 3.00 `GLSurfaceView` running the **exact `#version 300 es` `<ParticleRays />` shader** with all **16,500 instanced particles**, intro reveal + ripple, touch sparkle, and tap refraction waves.
- Native Jetpack Compose spring-animated ports of **`<ContextMeter />`**, **`<GhostComplete />`**, and **`<AgentGate />`**.
- First-run permission onboarding wizard (`AgentGate` flow): Notifications, Wi-Fi/Nearby, All Files Access (`MANAGE_EXTERNAL_STORAGE`), Battery Optimization exemption, Camera (optional for QR).
- Fast Android File Manager: Internal Storage + SD Card, MediaStore category tiles (Images, Videos, Audio, Documents, Downloads, APKs, Vault), thumbnails, breadcrumbs, multi-select send, create/rename/delete.
- Live presence + 1-tap Reconnect to saved PCs + foreground notification progress bar + quick Share Sheet target selection.

### Phase 5 — Packaging, Cross-Platform QA & Release
- Windows installer / portable zip, Linux binary/AppImage, Android APK verification via GitHub Actions.
- End-to-end QA matrix: Windows ↔ Android ↔ Linux over home Wi-Fi, mobile hotspot, public Wi-Fi, airplane-mode resume, 100+ small-file folder bundle.
- Optional LocalSend v2 compatibility toggle, keyboard shortcut cheat sheet, memory/GPU soak test, final README & docs polish.
