# Graph Report - QuickTransfer  (2026-12-26)

## Corpus Check
- Corpus is ~26,160 words - fits in a single context window. You may not need a graph.

## Summary
- 612 nodes · 1500 edges · 26 communities (23 shown, 3 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 90 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Small-File Bundle Streaming
- Small-File Bundle Streaming
- Path Sanitization & Safety
- Small-File Bundle Streaming
- TLS 1.3 Pinning & Pairing
- Vault & Smart Save-As
- Chunking & Resume Math
- TLS 1.3 Pinning & Pairing
- Core Module 8
- Small-File Bundle Streaming
- Discovery & Diagnostics
- Discovery & Diagnostics
- Path Sanitization & Safety
- SQLite Storage & Schema
- Vault & Smart Save-As
- Device Chat Threads
- Device Chat Threads
- Core Module 17
- Small-File Bundle Streaming
- Core Module 19
- SQLite Storage & Schema
- Streaming Client & CLI
- Path Sanitization & Safety
- Core Module 23
- Discovery & Diagnostics

## God Nodes (most connected - your core abstractions)
1. `Storage` - 65 edges
2. `EngineError` - 60 edges
3. `StorageError` - 50 edges
4. `send_file()` - 26 edges
5. `QuickTransferEngine` - 26 edges
6. `Vault` - 26 edges
7. `TrustedPeer` - 25 edges
8. `Platform` - 23 edges
9. `LocalIdentity` - 23 edges
10. `ServerState` - 21 edges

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
- 2-file cycle: `crates/transfer-core/src/bundle.rs -> crates/transfer-core/src/lib.rs -> crates/transfer-core/src/bundle.rs`
- 2-file cycle: `crates/transfer-protocol/src/chunking.rs -> crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/chunking.rs`
- 2-file cycle: `crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/sanitize.rs -> crates/transfer-protocol/src/lib.rs`
- 3-file cycle: `crates/transfer-core/src/bundle.rs -> crates/transfer-core/src/lib.rs -> crates/transfer-core/src/client.rs -> crates/transfer-core/src/bundle.rs`
- 3-file cycle: `crates/transfer-core/src/bundle.rs -> crates/transfer-core/src/lib.rs -> crates/transfer-core/src/server.rs -> crates/transfer-core/src/bundle.rs`
- 3-file cycle: `crates/transfer-core/src/lib.rs -> crates/transfer-core/src/server.rs -> crates/transfer-core/src/pairing.rs -> crates/transfer-core/src/lib.rs`

## Communities (26 total, 3 thin omitted)

### Community 0 - "Small-File Bundle Streaming"
Cohesion: 0.06
Nodes (47): find_trusted_peer(), format_bytes(), main(), resolve_peer_and_addr(), run(), start_client_engine(), base_url(), deliver_chat_payload() (+39 more)

### Community 1 - "Small-File Bundle Streaming"
Cohesion: 0.06
Nodes (53): APP_NAME, BUNDLE_STREAM_MAGIC, CLI_NAME, DEFAULT_PORT, DISK_SPACE_SAFETY_MARGIN_BYTES, HEADER_CHUNK_BLAKE3, HEADER_CHUNK_INDEX, HEADER_CHUNK_OFFSET (+45 more)

### Community 2 - "Path Sanitization & Safety"
Cohesion: 0.07
Nodes (28): AP_ISOLATION_HINT_SECS, BEACON_MAGIC, build_mdns_service_info(), build_multicast_socket(), DiscoveredPeer, DiscoveryError, InvalidAddress, Io (+20 more)

### Community 3 - "Small-File Bundle Streaming"
Cohesion: 0.12
Nodes (20): api_error(), build_router(), handle_cancel(), handle_chat_message(), handle_clipboard(), handle_commit(), handle_health(), handle_info() (+12 more)

### Community 4 - "TLS 1.3 Pinning & Pairing"
Cohesion: 0.09
Nodes (10): build_server_tls_config(), crypto_provider(), current_platform(), ensure_crypto_provider(), generate_self_signed_identity(), load_or_create_identity(), ObservedFingerprint, PinnedFingerprintVerifier (+2 more)

### Community 5 - "Vault & Smart Save-As"
Cohesion: 0.12
Nodes (8): StorageError, InvalidInteger, NotFound, Sqlite, chat_messages_threads_and_export_fallback_work(), migrations_are_idempotent_and_identity_persists(), peer_trust_crud_and_fingerprint_lookup(), Storage

### Community 6 - "Chunking & Resume Math"
Cohesion: 0.10
Nodes (18): adaptive_chunk_size(), adaptive_sizes_match_thresholds(), bitmap_roundtrip_and_bytes_completed(), BitmapError, InvalidBase64, chunk_count(), chunk_range(), CHUNK_SIZE_HUGE (+10 more)

### Community 7 - "TLS 1.3 Pinning & Pairing"
Cohesion: 0.10
Nodes (11): ActivePin, PairingManager, pin_is_single_use_and_locks_after_max_attempts(), list_lan_ipv4_strings(), qr_payload_json_and_uri_roundtrip(), QrPairingPayload, .URI_PREFIX, QrPayloadError (+3 more)

### Community 8 - "Core Module 8"
Cohesion: 0.09
Nodes (22): env, CARGO_TERM_COLOR, jobs, test-and-lint, os, name, on, pull_request (+14 more)

### Community 9 - "Small-File Bundle Streaming"
Cohesion: 0.12
Nodes (21): 4-Tier Network Fallback Chain, Android File Manager (Kotlin + Compose + UniFFI), QTBUNDL1 Small-File Bundle Streaming, Desktop App (Pure Rust iced + wgpu Animations), Adaptive Chunked Resumable Transfer, TLS 1.3 Pinning & TOFU Pairing, Dedicated Vault + Chat-First Transfers + Smart Save As, FileExport (+13 more)

### Community 10 - "Discovery & Diagnostics"
Cohesion: 0.12
Nodes (15): EngineError, Cancelled, Discovery, DiskFull, FingerprintMismatch, Integrity, InvalidPath, Io (+7 more)

### Community 11 - "Discovery & Diagnostics"
Cohesion: 0.12
Nodes (16): Cli, Commands, Chat, Clipboard, Devices, Discover, Doctor, Msg (+8 more)

### Community 12 - "Path Sanitization & Safety"
Cohesion: 0.23
Nodes (12): current_year_month(), accepts_normal_and_unicode_paths(), blocks_traversal_and_absolute_paths(), conflict_rename_handles_compound_and_dotfiles(), is_reserved_windows_name(), is_windows_drive_prefix(), resolve_conflict_path(), sanitize_filename() (+4 more)

### Community 13 - "SQLite Storage & Schema"
Cohesion: 0.14
Nodes (5): CURRENT_SCHEMA_VERSION, i64_to_u64(), SCHEMA_V1, SCHEMA_V2, u64_to_i64()

### Community 15 - "Device Chat Threads"
Cohesion: 0.15
Nodes (8): ChatMessageKind, File, Image, System, Text, Url, Video, ChatThreadSummary

### Community 16 - "Device Chat Threads"
Cohesion: 0.15
Nodes (7): ChatMessage, MessageDeliveryStatus, Delivered, Failed, Queued, Sending, VerifiedChunk

### Community 17 - "Core Module 17"
Cohesion: 0.17
Nodes (9): JobStatus, Active, Cancelled, Done, Failed, Paused, Queued, Skipped (+1 more)

### Community 18 - "Small-File Bundle Streaming"
Cohesion: 0.25
Nodes (6): bundle_roundtrip_and_corruption_detection(), collect_directory_files(), collect_recursive(), decode_bundle(), DecodedBundleFile, encode_bundle()

### Community 20 - "SQLite Storage & Schema"
Cohesion: 0.22
Nodes (5): resumable_job_chunk_bitmap_and_cascade_delete(), TransferDirection, Recv, Send, TransferJob

### Community 21 - "Streaming Client & CLI"
Cohesion: 0.22
Nodes (6): ClipboardKind, Image, Text, Url, clipboard_and_settings_persist(), ClipboardEntry

### Community 22 - "Path Sanitization & Safety"
Cohesion: 0.22
Nodes (6): SanitizeError, AbsolutePath, DrivePrefix, Empty, NullByte, PathTraversal

### Community 23 - "Core Module 23"
Cohesion: 0.28
Nodes (5): ExportResult, move_file_cross_device(), ExportMode, Copy, Move

### Community 25 - "Discovery & Diagnostics"
Cohesion: 0.90
Nodes (5): transfer-cli, transfer-core, transfer-discovery, transfer-protocol, transfer-storage

## Knowledge Gaps
- **96 isolated node(s):** `Recv`, `Pair`, `Send`, `SendDir`, `Discover` (+91 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 206 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **3 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Storage` connect `Vault & Smart Save-As` to `Small-File Bundle Streaming`, `Small-File Bundle Streaming`, `Small-File Bundle Streaming`, `TLS 1.3 Pinning & Pairing`, `SQLite Storage & Schema`, `Vault & Smart Save-As`, `Device Chat Threads`, `Device Chat Threads`, `Core Module 17`, `Core Module 19`, `SQLite Storage & Schema`, `Streaming Client & CLI`, `Core Module 23`, `Core Module 24`?**
  _High betweenness centrality (0.118) - this node is a cross-community bridge._
- **Are the 12 inferred relationships involving `send_file()` (e.g. with `run()` and `base_url()`) actually correct?**
  _`send_file()` has 12 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Recv`, `Pair`, `Send` to the rest of the system?**
  _96 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Small-File Bundle Streaming` be split into smaller, more focused modules?**
  _Cohesion score 0.061122538936232734 - nodes in this community are weakly interconnected._
- **Why does `EngineError` connect `Discovery & Diagnostics` to `Small-File Bundle Streaming`, `Small-File Bundle Streaming`, `Small-File Bundle Streaming`, `TLS 1.3 Pinning & Pairing`, `Vault & Smart Save-As`, `Path Sanitization & Safety`, `Vault & Smart Save-As`, `Small-File Bundle Streaming`, `Core Module 19`, `Path Sanitization & Safety`, `Core Module 23`?**
  _High betweenness centrality (0.105) - this node is a cross-community bridge._
- **Should `Small-File Bundle Streaming` be split into smaller, more focused modules?**
  _Cohesion score 0.06398809523809523 - nodes in this community are weakly interconnected._
- **Why does `Platform` connect `Path Sanitization & Safety` to `Small-File Bundle Streaming`, `Small-File Bundle Streaming`, `TLS 1.3 Pinning & Pairing`, `TLS 1.3 Pinning & Pairing`, `SQLite Storage & Schema`, `Device Chat Threads`, `Device Chat Threads`?**
  _High betweenness centrality (0.060) - this node is a cross-community bridge._