# QuickTransfer — Project State & Agent Handoff

> **READ THIS FIRST** if resuming this project in a new session or after hitting context limits.
> Also check [graphify-out/GRAPH_REPORT.md](graphify-out/GRAPH_REPORT.md) and [graphify-out/graph.json](graphify-out/graph.json) before broad code searches.

**Last Updated**: 2026-12-26 (Phase 0 complete & verified)
**Current Phase**: Phase 0 DONE → Next: Phase 1 (Core Engine + Discovery + CLI)

---

## Locked Product Decisions

| Decision | Choice | Notes |
| --- | --- | --- |
| Product / CLI Name | `QuickTransfer` / `quicktransfer` | Matches workspace folder |
| Core Engine | Shared Rust workspace (`unsafe_code = "forbid"`) | Zero-cloud TLS 1.3 (`rustls` + `ring` + `rcgen`), `blake3`, bundled SQLite (`rusqlite`) |
| Desktop UI Stack (Phase 3) | **Tauri v2** (React + TypeScript) | Selected because user wants rich animations & background effects later; Node `v24.14.0` ready |
| Android UI Stack (Phases 4–5) | Native **Kotlin + Jetpack Compose** via UniFFI | Smooth 120 Hz file manager, Direct Share, Foreground Service |
| Knowledge Graph | **graphify** (`graphify-out/`) | Must be kept updated as milestones progress |
| Continuity Log | This file (`PROJECT_STATE.md`) | Updated after every milestone with exact test results & next tasks |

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

---

## Source Blueprint & Key Files

- [LAN File Transfer & Android File Manager — Master Blueprint.pdf](LAN%20File%20Transfer%20%E2%80%94%20Master%20Blueprint.pdf) — Original 8-page product & architecture spec
- [Cargo.toml](Cargo.toml) — Workspace root (`resolver = "2"`, strict lints: `unsafe_code = "forbid"`, `clippy::all = "warn"`)
- [.gitignore](.gitignore) — Ignores `target/`, `*.part`, `.transfer_tmp/`, `*.db*`, `*.pem`, ephemeral graphify sidecars (keeps `graph.json`, `GRAPH_REPORT.md`, `graph.html`)

### Crates Implemented So Far

#### 1. `crates/transfer-protocol`
- `src/constants.rs` — `APP_NAME`, `CLI_NAME`, `PROTOCOL_VERSION = 1`, `DEFAULT_PORT = 53318`, `UDP_DISCOVERY_PORT = 53317`, `MDNS_SERVICE_TYPE = "_quicktransfer._tcp.local."`, `TRANSFER_TMP_DIR = ".transfer_tmp"`, `STALE_PART_MAX_AGE_SECS = 7d`, `DISK_SPACE_SAFETY_MARGIN_BYTES = 64 MiB`, pairing PIN TTL/max attempts, HTTP header constants.
- `src/dto.rs` — `Platform`, `Capability`, `DeviceInfo`, `HealthResponse`, `ErrorResponse`, `PairRequest`, `PairResponse`, `QrPairingPayload` (JSON + `quicktransfer://pair?data=...` URI encode/parse), `ConflictPolicy`, `TransferFileRequest`, `TransferInitRequest`, `FileInitStatus`, `FileInitDecision`, `TransferInitResponse`, `ChunkAck`, `CommitRequest`, `CommitResponse`, `CancelRequest`, `ClipboardKind`, `ClipboardPayload`.
- `src/chunking.rs` — `adaptive_chunk_size` (1/4/8/16 MiB), `chunk_count` (0-byte safe), `chunk_range` (`u64` safe for `> 4 GiB`), `compute_resume_key` (BLAKE3 over sender+path+size+header hash), `ChunkBitmap` (compact base64 encode/decode, missing indices, `bytes_completed`).
- `src/sanitize.rs` — `sanitize_filename`, `sanitize_relative_path` (blocks `..`, absolute paths, UNC, drive letters, null bytes; prefixes Windows reserved names `CON`/`PRN`/`AUX`/`NUL`/`COM1–9`/`LPT1–9`; strips trailing dots/spaces; preserves Unicode/emoji), `resolve_conflict_path` (handles `.tar.gz` and dotfiles).

#### 2. `crates/transfer-storage`
- `src/schema.sql` — Versioned SQLite V1 schema: `schema_version`, `identity`, `trusted_peers`, `transfer_jobs` (with `batch_id`, `resume_key`, `header_blake3`, `bytes_verified`, `local_path`, `conflict_policy`, `waiting_network`/`skipped`/`cancelled` states), `transfer_chunks` (FK cascade), `clipboard_history`, `settings`.
- `src/models.rs` — `LocalIdentity`, `TrustedPeer`, `TransferDirection`, `JobStatus`, `TransferJob`, `VerifiedChunk`, `ClipboardEntry`.
- `src/error.rs` — `StorageError`.
- `src/lib.rs` — `Storage::open` / `open_in_memory`, WAL mode, foreign keys, idempotent migrations, full CRUD for identity, peers (with fingerprint lookup, auto-accept, per-peer save dir), resumable jobs (`find_resumable_job`, `active_resumable_job_ids`, `mark_job_done`), chunk bitmap persistence (`record_verified_chunk`, `load_chunk_bitmap`, `has_verified_chunk`), clipboard history, settings.

---

## Verification Log

| Date | Phase | Command | Result |
| --- | --- | --- | --- |
| 2026-12-26 | Phase 0 | `cargo fetch` | PASS (50 crates locked) |
| 2026-12-26 | Phase 0 | `cargo test --offline --workspace` | PASS (`transfer-protocol`: 10/10, `transfer-storage`: 4/4) |
| 2026-12-26 | Phase 0 | `cargo clippy --offline --workspace --all-targets -- -D warnings` | PASS (0 warnings) |

---

## Knowledge Graph (`graphify`)

- **Status**: Initial graph built (`225` nodes, `427` edges) covering Rust AST (`transfer-protocol`, `transfer-storage`), SQLite schema tables, Master Blueprint PDF concepts, and `PROJECT_STATE.md`.
- **Outputs**: `graphify-out/graph.json`, `graphify-out/GRAPH_REPORT.md`, `graphify-out/graph.html`.
- **Rule**: After completing each phase/milestone, re-run graphify update so the graph stays synchronized with the codebase.

---

## Roadmap & Exact Next Steps

### Phase 0 (Complete)
- [x] Git init + `.gitignore`
- [x] Cargo workspace + `transfer-protocol` + `transfer-storage`
- [x] Pass `cargo test --offline --workspace` (`14/14` passed) and `cargo clippy --offline --workspace --all-targets -- -D warnings` (`0` warnings)
- [x] Run initial `graphify` build on the project (`225` nodes, `427` edges)

### Phase 1 — High-Speed Resumable Engine + Discovery + CLI (Next)
- [ ] Add `crates/transfer-discovery` (`mdns-sd` `_quicktransfer._tcp.local.`, UDP multicast/broadcast fallback, local IPv4/IPv6 enumeration, AP-isolation detection after 5 s with 0 peers, QR/manual address helpers).
- [ ] Add `crates/transfer-core`:
  - ECDSA P-256 self-signed cert generation (`rcgen`), SHA-256 fingerprint pinning (`rustls` + `ring`, custom verifier), persistent identity in SQLite.
  - Pairing PIN manager (6-digit, 5-min TTL, 5-attempt lockout).
  - `axum` HTTPS server (`/v1/health`, `/v1/info`, `/v1/pair`, `/v1/transfer/init`, `/v1/transfer/{job_id}/chunk`, `/v1/transfer/{job_id}/commit`, `/v1/transfer/{job_id}/cancel`, `/v1/clipboard`).
  - `reqwest` HTTPS pinned streaming client with keep-alive reuse, adaptive chunking, `blake3` header + per-chunk + full-file verification, atomic `.part` staging with `set_len`, free disk-space pre-flight check, duplicate/delta skipping, conflict policies, pause/resume/cancel via `CancellationToken`, optional bandwidth cap, auto-reconnect backoff (`WaitingNetwork` → `Active`).
  - Stale `.part` cleanup sweep (> 7 days, skipping active resumable job IDs).
  - Network diagnostics (`Doctor`) report (interfaces, port bind, multicast probe, copyable Windows/Linux firewall commands).
- [ ] Add `crates/transfer-cli` (`quicktransfer recv`, `send`, `pair`, `devices`, `status`, `clipboard`, `doctor`).
- [ ] Integration tests spinning up two isolated peer instances:
  - PIN pairing (valid, wrong, expired).
  - Large file transfer with forced mid-transfer abort → restart → resume skips verified chunks → matching `blake3`.
  - Corrupted chunk rejected & retried cleanly.
  - Duplicate file skip.
  - 0-byte, Unicode/emoji, Windows reserved name (`CON.txt`), path traversal blocked.
  - Clipboard push (trusted vs untrusted).
- [ ] Update `graphify` and `PROJECT_STATE.md`.

### Phase 2 — Multi-Tier Fallback, Small-File Bundling & Diagnostics
- [ ] Subnet probe fallback when multicast is blocked.
- [ ] Uncompressed framed bundle stream for batches of small files (`< 256 KB`).
- [ ] Real-world Hotspot / USB tethering / `adb reverse` guidance in `doctor`.

### Phase 3 — Desktop Companion App (`crates/transfer-desktop`, Tauri v2 + React + TS)
- [ ] Tray daemon, compact popover, main drag-and-drop + history window, live tabular-nums speed/ETA, QR pairing modal, auto-receive notifications, clipboard push, autostart, floating drop target, Explorer context menu hook.
- [ ] Rich animations & background effects layer (planned polish).

### Phase 4 — Android Bridge & Core (`crates/transfer-ffi` + `android/`)
- [ ] Install JDK 17, Android SDK/NDK, `cargo-ndk`.
- [ ] UniFFI bindings, Compose shell, Foreground Service, Wi-FiLock/WakeLock, Direct Share, Share Sheet receiver, Quick Settings tile, Doze/OEM battery prompt.

### Phase 5 — Android Fast File Manager
- [ ] `MANAGE_EXTERNAL_STORAGE` onboarding, MediaStore recent grid, breadcrumb browser, swipe multi-select, thumbnail cache, search, sort/filter, folder sizes, zip-on-the-fly.

### Phase 6 — Polish, LocalSend v2 Interop & Release
- [ ] Optional `LocalSend v2` compatibility toggle, empty/error states audit, signed installers & APK, LAN benchmark report.
