# Graph Report - QuickTransfer  (2026-12-26)

## Corpus Check
- Corpus is ~31,165 words - fits in a single context window. You may not need a graph.

## Summary
- 739 nodes · 1804 edges · 29 communities (28 shown, 1 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 112 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Small-File Bundle Streaming
- Path Sanitization & Safety
- Path Sanitization & Safety
- TLS 1.3 Pinning & Pairing
- Vault & Smart Save-As
- Vault & Smart Save-As
- Chunking & Resume Math
- Desktop GUI (iced + wgpu)
- Vault & Smart Save-As
- Small-File Bundle Streaming
- Community 10
- Desktop Theme & Styles
- TLS 1.3 Pinning & Pairing
- Community 13
- TLS 1.3 Pinning & Pairing
- Small-File Bundle Streaming
- Small-File Bundle Streaming
- Desktop GUI (iced + wgpu)
- Device Chat Threads
- Device Chat Threads
- Community 20
- SQLite Storage & Schema
- Vault & Smart Save-As
- Small-File Bundle Streaming
- Community 24
- Community 25
- Community 26
- Discovery & Diagnostics
- Community 28

## God Nodes (most connected - your core abstractions)
1. `Storage` - 65 edges
2. `EngineError` - 60 edges
3. `Message` - 50 edges
4. `StorageError` - 50 edges
5. `TrustedPeer` - 30 edges
6. `QuickTransferEngine` - 29 edges
7. `send_file()` - 28 edges
8. `QuickTransferApp` - 27 edges
9. `Vault` - 25 edges
10. `Platform` - 23 edges

## Surprising Connections (you probably didn't know these)
- `Desktop App (Pure Rust iced + wgpu Animations)` --implemented_by--> `QuickTransferApp`  [INFERRED]
  PROJECT_STATE.md → crates/transfer-desktop/src/app.rs
- `Dedicated Vault + Chat-First Transfers + Smart Save As` --implemented_by--> `ChatMessage`  [INFERRED]
  PROJECT_STATE.md → crates/transfer-storage/src/models.rs
- `Desktop App (Pure Rust iced + wgpu Animations)` --renders--> `AmbientBackground`  [INFERRED]
  PROJECT_STATE.md → crates/transfer-desktop/src/ambient.rs
- `Desktop App (Pure Rust iced + wgpu Animations)` --renders--> `QrCanvas`  [INFERRED]
  PROJECT_STATE.md → crates/transfer-desktop/src/ambient.rs
- `Dedicated Vault + Chat-First Transfers + Smart Save As` --implemented_by--> `Vault`  [INFERRED]
  PROJECT_STATE.md → crates/transfer-desktop/src/app.rs

## Import Cycles
- 2-file cycle: `crates/transfer-core/src/lib.rs -> crates/transfer-core/src/pairing.rs -> crates/transfer-core/src/lib.rs`
- 2-file cycle: `crates/transfer-protocol/src/dto.rs -> crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/dto.rs`
- 2-file cycle: `crates/transfer-core/src/bundle.rs -> crates/transfer-core/src/lib.rs -> crates/transfer-core/src/bundle.rs`
- 2-file cycle: `crates/transfer-protocol/src/chunking.rs -> crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/chunking.rs`
- 2-file cycle: `crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/sanitize.rs -> crates/transfer-protocol/src/lib.rs`
- 3-file cycle: `crates/transfer-core/src/bundle.rs -> crates/transfer-core/src/lib.rs -> crates/transfer-core/src/server.rs -> crates/transfer-core/src/bundle.rs`
- 3-file cycle: `crates/transfer-core/src/lib.rs -> crates/transfer-core/src/server.rs -> crates/transfer-core/src/pairing.rs -> crates/transfer-core/src/lib.rs`
- 3-file cycle: `crates/transfer-core/src/bundle.rs -> crates/transfer-core/src/lib.rs -> crates/transfer-core/src/client.rs -> crates/transfer-core/src/bundle.rs`

## Communities (29 total, 1 thin omitted)

### Community 0 - "Small-File Bundle Streaming"
Cohesion: 0.06
Nodes (52): bundle_roundtrip_and_corruption_detection(), collect_directory_files(), collect_recursive(), decode_bundle(), DecodedBundleFile, encode_bundle(), base_url(), deliver_chat_payload() (+44 more)

### Community 1 - "Path Sanitization & Safety"
Cohesion: 0.05
Nodes (38): CheckStatus, Fail, Pass, Warn, DoctorCheck, DoctorReport, run_doctor(), AP_ISOLATION_HINT_SECS (+30 more)

### Community 2 - "Path Sanitization & Safety"
Cohesion: 0.05
Nodes (27): compute_header_blake3(), current_year_month(), ExportResult, move_file_cross_device(), Vault, write_chunk_at_offset(), accepts_normal_and_unicode_paths(), blocks_traversal_and_absolute_paths() (+19 more)

### Community 3 - "TLS 1.3 Pinning & Pairing"
Cohesion: 0.09
Nodes (10): build_server_tls_config(), crypto_provider(), current_platform(), ensure_crypto_provider(), generate_self_signed_identity(), load_or_create_identity(), ObservedFingerprint, PinnedFingerprintVerifier (+2 more)

### Community 4 - "Vault & Smart Save-As"
Cohesion: 0.07
Nodes (24): Cli, Commands, Chat, Clipboard, Devices, Discover, Doctor, Msg (+16 more)

### Community 5 - "Vault & Smart Save-As"
Cohesion: 0.12
Nodes (8): StorageError, InvalidInteger, NotFound, Sqlite, chat_messages_threads_and_export_fallback_work(), peer_trust_crud_and_fingerprint_lookup(), Storage, u64_to_i64()

### Community 6 - "Chunking & Resume Math"
Cohesion: 0.10
Nodes (19): adaptive_chunk_size(), adaptive_sizes_match_thresholds(), bitmap_roundtrip_and_bytes_completed(), BitmapError, InvalidBase64, chunk_count(), chunk_range(), CHUNK_SIZE_HUGE (+11 more)

### Community 7 - "Desktop GUI (iced + wgpu)"
Cohesion: 0.09
Nodes (13): 4-Tier Network Fallback Chain, Android File Manager (Kotlin + Compose + UniFFI), QTBUNDL1 Small-File Bundle Streaming, Desktop App (Pure Rust iced + wgpu Animations), Adaptive Chunked Resumable Transfer, TLS 1.3 Pinning & TOFU Pairing, Dedicated Vault + Chat-First Transfers + Smart Save As, AmbientBackground (+5 more)

### Community 8 - "Vault & Smart Save-As"
Cohesion: 0.07
Nodes (30): Message, ChatSent, CleanupVault, ClipboardResult, ComposerChanged, CopyFirewallCmd, CopyQrUri, EngineStarted (+22 more)

### Community 9 - "Small-File Bundle Streaming"
Cohesion: 0.11
Nodes (20): BundleFileEntry, BundleTransferResponse, CancelRequest, ChatMessageAck, ChatMessageRequest, ChunkAck, ClipboardPayload, CommitRequest (+12 more)

### Community 10 - "Community 10"
Cohesion: 0.10
Nodes (8): EngineNotice, default_device_name(), format_bytes(), format_speed(), open_target(), read_clipboard_text(), show_in_folder(), write_clipboard_text()

### Community 11 - "Desktop Theme & Styles"
Cohesion: 0.18
Nodes (10): SelectPeer, badge_style(), bubble_style(), chip_button(), drop_overlay_style(), input_style(), Palette, primary_button() (+2 more)

### Community 12 - "TLS 1.3 Pinning & Pairing"
Cohesion: 0.11
Nodes (10): ActivePin, PairingManager, pin_is_single_use_and_locks_after_max_attempts(), qr_payload_json_and_uri_roundtrip(), QrPairingPayload, .URI_PREFIX, QrPayloadError, InvalidJson (+2 more)

### Community 13 - "Community 13"
Cohesion: 0.08
Nodes (23): env, CARGO_TERM_COLOR, jobs, test-and-lint, os, name, on, pull_request (+15 more)

### Community 14 - "TLS 1.3 Pinning & Pairing"
Cohesion: 0.10
Nodes (3): build_router(), start_https_server(), ErrorResponse

### Community 15 - "Small-File Bundle Streaming"
Cohesion: 0.16
Nodes (20): APP_NAME, BUNDLE_STREAM_MAGIC, CLI_NAME, DEFAULT_PORT, DISK_SPACE_SAFETY_MARGIN_BYTES, HEADER_CHUNK_BLAKE3, HEADER_CHUNK_INDEX, HEADER_CHUNK_OFFSET (+12 more)

### Community 16 - "Small-File Bundle Streaming"
Cohesion: 0.30
Nodes (14): api_error(), handle_cancel(), handle_chat_message(), handle_clipboard(), handle_commit(), handle_health(), handle_info(), handle_pair() (+6 more)

### Community 17 - "Desktop GUI (iced + wgpu)"
Cohesion: 0.13
Nodes (9): ActiveTransfer, ActiveView, Chat, Doctor, Pair, ChatRow, MaintenanceDone, SendPaths (+1 more)

### Community 18 - "Device Chat Threads"
Cohesion: 0.12
Nodes (10): ChatMessage, ClipboardEntry, MessageDeliveryStatus, Delivered, Failed, Queued, Sending, TransferDirection (+2 more)

### Community 19 - "Device Chat Threads"
Cohesion: 0.12
Nodes (12): ChatMessageKind, File, Image, System, Text, Url, Video, ClipboardKind (+4 more)

### Community 20 - "Community 20"
Cohesion: 0.12
Nodes (9): JobStatus, Active, Cancelled, Done, Failed, Paused, Queued, Skipped (+1 more)

### Community 21 - "SQLite Storage & Schema"
Cohesion: 0.18
Nodes (3): CURRENT_SCHEMA_VERSION, SCHEMA_V1, SCHEMA_V2

### Community 22 - "Vault & Smart Save-As"
Cohesion: 0.36
Nodes (3): OpenAttachment, ShowAttachmentInFolder, card_style()

### Community 23 - "Small-File Bundle Streaming"
Cohesion: 0.22
Nodes (9): Capability, BundleStream, ChatMessages, ChunkResume, Clipboard, DeltaSkip, LocalSendV2Compat, VaultStorage (+1 more)

### Community 24 - "Community 24"
Cohesion: 0.25
Nodes (3): i64_to_u64(), resumable_job_chunk_bitmap_and_cascade_delete(), TransferJob

### Community 25 - "Community 25"
Cohesion: 0.29
Nodes (5): ConflictPolicy, Ask, AutoRename, Overwrite, Skip

### Community 27 - "Discovery & Diagnostics"
Cohesion: 0.87
Nodes (6): transfer-cli, transfer-core, transfer-desktop, transfer-discovery, transfer-protocol, transfer-storage

### Community 28 - "Community 28"
Cohesion: 0.50
Nodes (4): SQLite Schema V1 (WAL), SQLite Schema V2 (Chat + Exports), table: chat_messages, table: file_exports

## Knowledge Gaps
- **129 isolated node(s):** `Recv`, `Pair`, `Send`, `SendDir`, `Discover` (+124 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 261 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **1 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Storage` connect `Vault & Smart Save-As` to `Small-File Bundle Streaming`, `Path Sanitization & Safety`, `TLS 1.3 Pinning & Pairing`, `Vault & Smart Save-As`, `Small-File Bundle Streaming`, `TLS 1.3 Pinning & Pairing`, `Small-File Bundle Streaming`, `Device Chat Threads`, `Community 20`, `SQLite Storage & Schema`, `Community 24`, `Community 26`?**
  _High betweenness centrality (0.093) - this node is a cross-community bridge._
- **What connects `Recv`, `Pair`, `Send` to the rest of the system?**
  _129 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Small-File Bundle Streaming` be split into smaller, more focused modules?**
  _Cohesion score 0.06493506493506493 - nodes in this community are weakly interconnected._
- **Why does `Message` connect `Vault & Smart Save-As` to `Small-File Bundle Streaming`, `Path Sanitization & Safety`, `Community 10`, `Desktop Theme & Styles`, `Desktop GUI (iced + wgpu)`, `Vault & Smart Save-As`?**
  _High betweenness centrality (0.093) - this node is a cross-community bridge._
- **Should `Path Sanitization & Safety` be split into smaller, more focused modules?**
  _Cohesion score 0.05150905432595573 - nodes in this community are weakly interconnected._
- **Why does `EngineError` connect `Small-File Bundle Streaming` to `Path Sanitization & Safety`, `TLS 1.3 Pinning & Pairing`, `Vault & Smart Save-As`, `Small-File Bundle Streaming`, `TLS 1.3 Pinning & Pairing`?**
  _High betweenness centrality (0.083) - this node is a cross-community bridge._
- **Should `Path Sanitization & Safety` be split into smaller, more focused modules?**
  _Cohesion score 0.05081967213114754 - nodes in this community are weakly interconnected._