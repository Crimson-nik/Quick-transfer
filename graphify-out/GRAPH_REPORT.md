# Graph Report - QuickTransfer  (2026-12-26)

## Corpus Check
- Corpus is ~21,976 words - fits in a single context window. You may not need a graph.

## Summary
- 559 nodes · 1357 edges · 17 communities (15 shown, 2 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 73 edges (avg confidence: 0.82)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Device Chat Threads
- Vault & Smart Save-As
- Device Chat Threads
- Path Sanitization & Safety
- Device Chat Threads
- TLS 1.3 Pinning & Pairing
- Chunking & Resume Math
- TLS 1.3 Pinning & Pairing
- Vault & Smart Save-As
- Discovery & Diagnostics
- Core Module 10
- Path Sanitization & Safety
- Discovery & Diagnostics
- Core Module 13
- Core Module 14
- Path Sanitization & Safety
- Discovery & Diagnostics

## God Nodes (most connected - your core abstractions)
1. `Storage` - 62 edges
2. `EngineError` - 51 edges
3. `StorageError` - 50 edges
4. `QuickTransferEngine` - 26 edges
5. `send_file()` - 25 edges
6. `Vault` - 24 edges
7. `Platform` - 23 edges
8. `TrustedPeer` - 23 edges
9. `LocalIdentity` - 21 edges
10. `ServerState` - 20 edges

## Surprising Connections (you probably didn't know these)
- `4-Tier Network Fallback Chain` --implemented_by--> `DiscoveryService`  [INFERRED]
  LAN File Transfer & Android File Manager — Master Blueprint.pdf → crates/transfer-discovery/src/lib.rs
- `TLS 1.3 Pinning & TOFU Pairing` --implemented_by--> `PairingManager`  [INFERRED]
  LAN File Transfer & Android File Manager — Master Blueprint.pdf → crates/transfer-core/src/pairing.rs
- `Dedicated Vault + Chat-First Transfers + Smart Save As` --implemented_by--> `Vault`  [INFERRED]
  PROJECT_STATE.md → crates/transfer-core/src/vault.rs
- `Adaptive Chunked Resumable Transfer` --implemented_by--> `ChunkBitmap`  [INFERRED]
  LAN File Transfer & Android File Manager — Master Blueprint.pdf → crates/transfer-protocol/src/chunking.rs
- `Dedicated Vault + Chat-First Transfers + Smart Save As` --implemented_by--> `ChatMessage`  [INFERRED]
  PROJECT_STATE.md → crates/transfer-storage/src/models.rs

## Import Cycles
- 2-file cycle: `crates/transfer-core/src/lib.rs -> crates/transfer-core/src/pairing.rs -> crates/transfer-core/src/lib.rs`
- 2-file cycle: `crates/transfer-protocol/src/dto.rs -> crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/dto.rs`
- 2-file cycle: `crates/transfer-protocol/src/chunking.rs -> crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/chunking.rs`
- 2-file cycle: `crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/sanitize.rs -> crates/transfer-protocol/src/lib.rs`
- 3-file cycle: `crates/transfer-core/src/lib.rs -> crates/transfer-core/src/server.rs -> crates/transfer-core/src/pairing.rs -> crates/transfer-core/src/lib.rs`

## Communities (17 total, 2 thin omitted)

### Community 0 - "Device Chat Threads"
Cohesion: 0.05
Nodes (59): api_error(), build_router(), handle_cancel(), handle_chat_message(), handle_clipboard(), handle_commit(), handle_health(), handle_info() (+51 more)

### Community 1 - "Vault & Smart Save-As"
Cohesion: 0.05
Nodes (26): StorageError, InvalidInteger, NotFound, Sqlite, chat_messages_threads_and_export_fallback_work(), clipboard_and_settings_persist(), CURRENT_SCHEMA_VERSION, i64_to_u64() (+18 more)

### Community 2 - "Device Chat Threads"
Cohesion: 0.07
Nodes (35): find_trusted_peer(), format_bytes(), main(), resolve_peer_and_addr(), run(), start_client_engine(), base_url(), deliver_chat_payload() (+27 more)

### Community 3 - "Path Sanitization & Safety"
Cohesion: 0.07
Nodes (31): DoctorReport, run_doctor(), AP_ISOLATION_HINT_SECS, BEACON_MAGIC, build_mdns_service_info(), build_multicast_socket(), DiscoveredPeer, DiscoveryError (+23 more)

### Community 4 - "Device Chat Threads"
Cohesion: 0.05
Nodes (32): CheckStatus, Fail, Pass, Warn, DoctorCheck, ChatMessageKind, File, Image (+24 more)

### Community 5 - "TLS 1.3 Pinning & Pairing"
Cohesion: 0.10
Nodes (9): build_server_tls_config(), crypto_provider(), current_platform(), ensure_crypto_provider(), generate_self_signed_identity(), load_or_create_identity(), ObservedFingerprint, PinnedFingerprintVerifier (+1 more)

### Community 6 - "Chunking & Resume Math"
Cohesion: 0.10
Nodes (19): adaptive_chunk_size(), adaptive_sizes_match_thresholds(), bitmap_roundtrip_and_bytes_completed(), BitmapError, InvalidBase64, chunk_count(), chunk_range(), CHUNK_SIZE_HUGE (+11 more)

### Community 7 - "TLS 1.3 Pinning & Pairing"
Cohesion: 0.11
Nodes (10): ActivePin, PairingManager, pin_is_single_use_and_locks_after_max_attempts(), qr_payload_json_and_uri_roundtrip(), QrPairingPayload, .URI_PREFIX, QrPayloadError, InvalidJson (+2 more)

### Community 8 - "Vault & Smart Save-As"
Cohesion: 0.15
Nodes (18): 4-Tier Network Fallback Chain, Android File Manager (Kotlin + Compose + UniFFI), Desktop App (Pure Rust iced + wgpu Animations), Adaptive Chunked Resumable Transfer, TLS 1.3 Pinning & TOFU Pairing, Dedicated Vault + Chat-First Transfers + Smart Save As, Master Blueprint PDF, PROJECT_STATE.md (Agent Handoff) (+10 more)

### Community 9 - "Discovery & Diagnostics"
Cohesion: 0.12
Nodes (15): EngineError, Cancelled, Discovery, DiskFull, FingerprintMismatch, Integrity, InvalidPath, Io (+7 more)

### Community 11 - "Path Sanitization & Safety"
Cohesion: 0.25
Nodes (12): current_year_month(), accepts_normal_and_unicode_paths(), blocks_traversal_and_absolute_paths(), conflict_rename_handles_compound_and_dotfiles(), is_reserved_windows_name(), is_windows_drive_prefix(), resolve_conflict_path(), sanitize_filename() (+4 more)

### Community 12 - "Discovery & Diagnostics"
Cohesion: 0.15
Nodes (13): Cli, Commands, Chat, Clipboard, Devices, Doctor, Msg, Pair (+5 more)

### Community 14 - "Core Module 14"
Cohesion: 0.24
Nodes (6): ExportResult, move_file_cross_device(), ExportMode, Copy, Move, FileExport

### Community 15 - "Path Sanitization & Safety"
Cohesion: 0.22
Nodes (6): SanitizeError, AbsolutePath, DrivePrefix, Empty, NullByte, PathTraversal

### Community 16 - "Discovery & Diagnostics"
Cohesion: 0.90
Nodes (5): transfer-cli, transfer-core, transfer-discovery, transfer-protocol, transfer-storage

## Knowledge Gaps
- **91 isolated node(s):** `Recv`, `Pair`, `Send`, `Msg`, `Chat` (+86 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 189 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **2 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Storage` connect `Vault & Smart Save-As` to `Device Chat Threads`, `Device Chat Threads`, `TLS 1.3 Pinning & Pairing`, `Core Module 13`, `Core Module 14`?**
  _High betweenness centrality (0.130) - this node is a cross-community bridge._
- **Are the 12 inferred relationships involving `send_file()` (e.g. with `run()` and `base_url()`) actually correct?**
  _`send_file()` has 12 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Recv`, `Pair`, `Send` to the rest of the system?**
  _91 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Device Chat Threads` be split into smaller, more focused modules?**
  _Cohesion score 0.05307017543859649 - nodes in this community are weakly interconnected._
- **Why does `EngineError` connect `Discovery & Diagnostics` to `Device Chat Threads`, `Vault & Smart Save-As`, `Device Chat Threads`, `TLS 1.3 Pinning & Pairing`, `Core Module 10`, `Path Sanitization & Safety`, `Core Module 13`, `Core Module 14`, `Path Sanitization & Safety`?**
  _High betweenness centrality (0.111) - this node is a cross-community bridge._
- **Should `Vault & Smart Save-As` be split into smaller, more focused modules?**
  _Cohesion score 0.05359831376091539 - nodes in this community are weakly interconnected._
- **Why does `Platform` connect `Path Sanitization & Safety` to `Device Chat Threads`, `Vault & Smart Save-As`, `Device Chat Threads`, `Device Chat Threads`, `TLS 1.3 Pinning & Pairing`, `TLS 1.3 Pinning & Pairing`?**
  _High betweenness centrality (0.070) - this node is a cross-community bridge._