# QuickTransfer — Project State & Agent Handoff

> **READ THIS FIRST** if resuming this project in a new session or after hitting context limits.
> Full 5-phase plan lives in `ROADMAP.md`. Local knowledge graph lives in `graphify-out/` (git-ignored).

**Last Updated**: 2026-12-28 (**Phase 1 Complete** on branch `feat/native-rust-ui-phase1` — `main` untouched at `91b1a21`)
**Current Phase**: **Phase 1 DONE** — Exact React Bits WebGL2 template kit (`ParticleRays` 16,500 particles + `ContextMeter` + `GhostComplete` + `AgentGate`) + real GPU `backdrop-filter: blur(28px) saturate(185%)` frosted glass + First-run Firewall onboarding + All-Drives File Manager + 1-tap `Reconnect`!

---

## Locked Product Decisions (Updated 2026-12-28)

| Decision | Choice | Notes |
| --- | --- | --- |
| Core Engine | **Pure Rust** (`unsafe_code = "forbid"`) | Zero-cloud TLS 1.3 (`rustls` + `ring` + `rcgen`), 256-bit `X-Auth-Token`, `blake3`, SQLite WAL (`cache_size = -2000`, `mmap_size = 0`) |
| Desktop UI Stack (Windows & Linux) | **Tauri v2 (Rust backend) + React 18 / Vite + WebGL2** | Hardware GPU enabled (removed `--disable-gpu`) so all **16,500 `<ParticleRays />` instanced particles** and real CSS **`backdrop-filter: blur(28px) saturate(185%)` frosted glass** run at 60 FPS! |
| Visual Components | **Exact verbatim React Bits template kit** | `ParticleRays` (`#version 300 es` WebGL2), `ContextMeter` (48-seg SVG dial + springs), `GhostComplete` (caret-mirror inline blur-in autocomplete + `#c3aeff` Assist), `AgentGate` (tilting amber `#ffbf4a` folder + segmented switch + seal) |
| Android UI Stack | Native **Kotlin + Jetpack Compose** over `libtransfer_ffi.so` | Phase 4 adds verbatim OpenGL ES 3.00 `#version 300 es` `ParticleRays` (16,500 particles), spring-animated `ContextMeter`, `GhostComplete`, `AgentGate`, first-run permissions & full File Manager. |
| First-Run Onboarding | **`AgentGate` asks Firewall ONCE on fresh install** | Persists `onboarding_done=true` in `desktop_config.txt`. Re-runnable from Settings. |
| File Manager | **All Drives (`C:\`, `D:\`, `E:\`, USB, Linux `/proc/mounts`) + Quick Places + `ContextMeter`** | Fixes the "only shows E drive" issue; multi-select batch **Send to `<Peer>`**. |
| Priority Shift Note | **Visual fidelity prioritized over 30–50 MB RAM** | Per user request: exact WebGL2 shader & true GPU frosted-glass blur over minimal-RAM `tiny-skia` software approximation. |

---

## Key Files in Phase 1 (`feat/native-rust-ui-phase1`)

- `ROADMAP.md` — 5-phase master roadmap.
- `crates/transfer-storage/src/lib.rs` — bounded SQLite memory pragmas (`cache_size = -2000`, `mmap_size = 0`).
- `crates/transfer-desktop/tauri.conf.json` — GPU & WebGL2 enabled (no `--disable-gpu`).
- `crates/transfer-desktop/Cargo.toml` — added `dirs` & `fs2`.
- `crates/transfer-desktop/src/fs_cmds.rs` — cross-platform All-Drives enumerator, Quick Places, directory listing, shallow category breakdown.
- `crates/transfer-desktop/src/main.rs` — added `onboarding_done`, `auto_accept`, `set_onboarding_done`, `set_auto_accept`, `list_drives`, `list_quick_places`, `list_directory`, `scan_vault_breakdown`, `reconnect_peer`.
- `crates/transfer-desktop/frontend/src/components/`:
  - `ParticleRays.jsx` / `ParticleRays.css` — exact verbatim WebGL2 shader (16,500 instanced particles, intro reveal + ripple, hover sparkle, click refraction waves).
  - `ContextMeter.jsx` / `ContextMeter.css` — exact verbatim 48-segment radial SVG dial + springs + `formatValue`/`unit` adapter.
  - `GhostComplete.jsx` / `GhostComplete.css` — exact verbatim caret-mirror inline blur-in autocomplete (`MailReply01Icon` for Hugeicons v1.0.15) + `leadingActions` slot for `+ File`/`+ Folder`.
  - `AgentGate.jsx` / `AgentGate.css` — exact verbatim tilting amber folder + sliding segmented switch + spring-scaled emerald/red seal + `badge` slot for SAS code.
- `crates/transfer-desktop/frontend/src/App.jsx` & `styles.css` — floating frosted-glass curved Obsidian UI (`backdrop-filter: blur(26–32px) saturate(180–185%)`), full-screen `AgentGate` onboarding & incoming pair stage, direct 1-tap `Connect` button on saved peers, All-Drives File Manager + `ContextMeter`, Chat + `GhostComplete`, Connect + QR, Settings + Doctor.

---

## Next Step (Phase 2)

1. Verify & push branch `feat/native-rust-ui-phase1` to GitHub (`main` remains untouched at `91b1a21`).
2. Start **Phase 2**: background live presence prober, exponential backoff auto-reconnect, Transfer Queue drawer (Pause/Resume/Cancel/Retry/MB/s/ETA), session-scoped trust & revoke, conflict policy, keep-awake, clipboard images, and optional system tray.
