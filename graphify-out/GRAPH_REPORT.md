# Graph Report - QuickTransfer  (2026-12-26)

## Corpus Check
- Corpus is ~35,663 words - fits in a single context window. You may not need a graph.

## Summary
- 874 nodes · 2110 edges · 39 communities (32 shown, 7 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 112 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Vault & Smart Save-As
- Path Sanitization & Safety
- Android Bridge & Compose App
- Vault & Smart Save-As
- Vault & Smart Save-As
- Android Bridge & Compose App
- Community 6
- Chunking & Resume Math
- Community 8
- Community 9
- Community 10
- Community 11
- Community 12
- Small-File Bundle Streaming
- Small-File Bundle Streaming
- Small-File Bundle Streaming
- Community 16
- Desktop Theme & Styles
- Desktop Theme & Styles
- Desktop GUI (iced + wgpu)
- Community 20
- Vault & Smart Save-As
- Vault & Smart Save-As
- Desktop GUI (iced + wgpu)
- Community 24
- Community 25
- Community 26
- Community 27
- Community 28
- Community 29
- Community 30
- Vault & Smart Save-As
- Community 32
- Discovery & Diagnostics
- Vault & Smart Save-As

## God Nodes (most connected - your core abstractions)
1. `Storage` - 65 edges
2. `EngineError` - 60 edges
3. `Message` - 54 edges
4. `StorageError` - 50 edges
5. `QuickTransferEngine` - 34 edges
6. `TrustedPeer` - 33 edges
7. `send_file()` - 30 edges
8. `QuickTransferApp` - 27 edges
9. `Vault` - 25 edges
10. `pair_with_peer()` - 23 edges

## Surprising Connections (you probably didn't know these)
- `PROJECT_STATE.md (Agent Handoff)` --tracks--> `Android JNI Bridge (transfer-ffi)`  [EXTRACTED]
  PROJECT_STATE.md → crates/transfer-ffi/src/lib.rs
- `PROJECT_STATE.md (Agent Handoff)` --tracks--> `GitHub Actions Android APK Builder (arm64-v8a)`  [EXTRACTED]
  PROJECT_STATE.md → .github/workflows/android-apk.yml
- `PROJECT_STATE.md (Agent Handoff)` --documents--> `Clean Studio UI (Dark/Light High Contrast)`  [EXTRACTED]
  PROJECT_STATE.md → crates/transfer-desktop/src/theme.rs
- `PROJECT_STATE.md (Agent Handoff)` --documents--> `Smart Writable Vault Fallback Chain`  [EXTRACTED]
  PROJECT_STATE.md → crates/transfer-core/src/vault.rs
- `run()` --calls--> `should_show_ap_isolation_hint()`  [INFERRED]
  crates/transfer-cli/src/main.rs → crates/transfer-discovery/src/lib.rs

## Import Cycles
- 2-file cycle: `crates/transfer-core/src/lib.rs -> crates/transfer-core/src/pairing.rs -> crates/transfer-core/src/lib.rs`
- 2-file cycle: `crates/transfer-protocol/src/dto.rs -> crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/dto.rs`
- 2-file cycle: `crates/transfer-core/src/bundle.rs -> crates/transfer-core/src/lib.rs -> crates/transfer-core/src/bundle.rs`
- 2-file cycle: `crates/transfer-protocol/src/chunking.rs -> crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/chunking.rs`
- 2-file cycle: `crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/sanitize.rs -> crates/transfer-protocol/src/lib.rs`
- 3-file cycle: `crates/transfer-core/src/bundle.rs -> crates/transfer-core/src/lib.rs -> crates/transfer-core/src/client.rs -> crates/transfer-core/src/bundle.rs`
- 3-file cycle: `crates/transfer-core/src/bundle.rs -> crates/transfer-core/src/lib.rs -> crates/transfer-core/src/server.rs -> crates/transfer-core/src/bundle.rs`
- 3-file cycle: `crates/transfer-core/src/lib.rs -> crates/transfer-core/src/server.rs -> crates/transfer-core/src/pairing.rs -> crates/transfer-core/src/lib.rs`

## Communities (39 total, 7 thin omitted)

### Community 0 - "Vault & Smart Save-As"
Cohesion: 0.05
Nodes (63): find_trusted_peer(), format_bytes(), main(), resolve_peer_and_addr(), run(), start_client_engine(), bundle_roundtrip_and_corruption_detection(), collect_directory_files() (+55 more)

### Community 1 - "Path Sanitization & Safety"
Cohesion: 0.05
Nodes (39): CheckStatus, Fail, Pass, Warn, DoctorCheck, DoctorReport, run_doctor(), current_platform() (+31 more)

### Community 2 - "Android Bridge & Compose App"
Cohesion: 0.05
Nodes (6): ChatItem, formatBytes(), MainActivity, PeerItem, QuickTransferScreen(), QuickTransferBridge

### Community 3 - "Vault & Smart Save-As"
Cohesion: 0.06
Nodes (22): current_year_month(), ExportResult, is_dir_writable(), move_file_cross_device(), Vault, accepts_normal_and_unicode_paths(), blocks_traversal_and_absolute_paths(), conflict_rename_handles_compound_and_dotfiles() (+14 more)

### Community 4 - "Vault & Smart Save-As"
Cohesion: 0.06
Nodes (33): Message, ChatSent, CleanupVault, ClipboardResult, ComposerChanged, CopyFirewallCmd, CopyQrUri, CustomVaultPicked (+25 more)

### Community 5 - "Android Bridge & Compose App"
Cohesion: 0.26
Nodes (23): ENGINE, engine_slot(), ErrResp, find_peer(), get_engine(), get_str(), Java_app_quicktransfer_QuickTransferBridge_nativeDoctor(), Java_app_quicktransfer_QuickTransferBridge_nativeGetQr() (+15 more)

### Community 6 - "Community 6"
Cohesion: 0.11
Nodes (6): build_server_tls_config(), crypto_provider(), generate_self_signed_identity(), ObservedFingerprint, PinnedFingerprintVerifier, sha256_fingerprint_hex()

### Community 7 - "Chunking & Resume Math"
Cohesion: 0.10
Nodes (18): adaptive_chunk_size(), adaptive_sizes_match_thresholds(), bitmap_roundtrip_and_bytes_completed(), BitmapError, InvalidBase64, chunk_count(), chunk_range(), CHUNK_SIZE_HUGE (+10 more)

### Community 8 - "Community 8"
Cohesion: 0.13
Nodes (8): StorageError, InvalidInteger, NotFound, Sqlite, i64_to_u64(), migrations_are_idempotent_and_identity_persists(), peer_trust_crud_and_fingerprint_lookup(), Storage

### Community 9 - "Community 9"
Cohesion: 0.11
Nodes (10): ActivePin, PairingManager, pin_is_single_use_and_locks_after_max_attempts(), qr_payload_json_and_uri_roundtrip(), QrPairingPayload, .URI_PREFIX, QrPayloadError, InvalidJson (+2 more)

### Community 10 - "Community 10"
Cohesion: 0.08
Nodes (24): name, runs-on, steps, ANDROID_NDK_HOME, jobs, build-apk, name, on (+16 more)

### Community 11 - "Community 11"
Cohesion: 0.08
Nodes (23): env, CARGO_TERM_COLOR, jobs, test-and-lint, os, name, on, pull_request (+15 more)

### Community 12 - "Community 12"
Cohesion: 0.10
Nodes (3): build_router(), start_https_server(), write_chunk_at_offset()

### Community 13 - "Small-File Bundle Streaming"
Cohesion: 0.29
Nodes (15): api_error(), handle_cancel(), handle_chat_message(), handle_clipboard(), handle_commit(), handle_health(), handle_info(), handle_pair() (+7 more)

### Community 14 - "Small-File Bundle Streaming"
Cohesion: 0.16
Nodes (20): APP_NAME, BUNDLE_STREAM_MAGIC, CLI_NAME, DEFAULT_PORT, DISK_SPACE_SAFETY_MARGIN_BYTES, HEADER_CHUNK_BLAKE3, HEADER_CHUNK_INDEX, HEADER_CHUNK_OFFSET (+12 more)

### Community 15 - "Small-File Bundle Streaming"
Cohesion: 0.11
Nodes (19): BundleFileEntry, BundleTransferResponse, CancelRequest, ChatMessageAck, ChatMessageRequest, ChunkAck, ClipboardPayload, CommitRequest (+11 more)

### Community 17 - "Desktop Theme & Styles"
Cohesion: 0.26
Nodes (9): badge_style(), bubble_style(), chip_button(), drop_overlay_style(), input_style(), nav_button(), Palette, primary_button() (+1 more)

### Community 20 - "Community 20"
Cohesion: 0.16
Nodes (8): MaintenanceDone, SendPaths, default_device_name(), format_speed(), open_target(), read_clipboard_text(), show_in_folder(), write_clipboard_text()

### Community 21 - "Vault & Smart Save-As"
Cohesion: 0.12
Nodes (16): Cli, Commands, Chat, Clipboard, Devices, Discover, Doctor, Msg (+8 more)

### Community 22 - "Vault & Smart Save-As"
Cohesion: 0.14
Nodes (5): chat_messages_threads_and_export_fallback_work(), CURRENT_SCHEMA_VERSION, SCHEMA_V1, SCHEMA_V2, ChatThreadSummary

### Community 23 - "Desktop GUI (iced + wgpu)"
Cohesion: 0.27
Nodes (4): OpenAttachment, ShowAttachmentInFolder, QuickTransferApp, card_style()

### Community 24 - "Community 24"
Cohesion: 0.18
Nodes (7): ChatMessageKind, File, Image, System, Text, Url, Video

### Community 25 - "Community 25"
Cohesion: 0.17
Nodes (7): u64_to_i64(), ChatMessage, MessageDeliveryStatus, Delivered, Failed, Queued, Sending

### Community 26 - "Community 26"
Cohesion: 0.17
Nodes (9): JobStatus, Active, Cancelled, Done, Failed, Paused, Queued, Skipped (+1 more)

### Community 27 - "Community 27"
Cohesion: 0.18
Nodes (8): ActiveView, Chat, Connect, MyFiles, Settings, EngineNotice, SelectPeer, format_bytes()

### Community 28 - "Community 28"
Cohesion: 0.22
Nodes (5): resumable_job_chunk_bitmap_and_cascade_delete(), TransferDirection, Recv, Send, TransferJob

### Community 29 - "Community 29"
Cohesion: 0.22
Nodes (6): ClipboardKind, Image, Text, Url, clipboard_and_settings_persist(), ClipboardEntry

### Community 30 - "Community 30"
Cohesion: 0.24
Nodes (5): ExportMode, Copy, Move, FileExport, VerifiedChunk

### Community 31 - "Vault & Smart Save-As"
Cohesion: 0.22
Nodes (9): Capability, BundleStream, ChatMessages, ChunkResume, Clipboard, DeltaSkip, LocalSendV2Compat, VaultStorage (+1 more)

### Community 32 - "Community 32"
Cohesion: 0.22
Nodes (7): ConflictPolicy, Ask, AutoRename, Overwrite, Skip, TransferFileRequest, TransferInitRequest

### Community 34 - "Discovery & Diagnostics"
Cohesion: 0.81
Nodes (7): transfer-cli, transfer-core, transfer-desktop, transfer-discovery, transfer-ffi, transfer-protocol, transfer-storage

### Community 35 - "Vault & Smart Save-As"
Cohesion: 0.50
Nodes (5): Android JNI Bridge (transfer-ffi), GitHub Actions Android APK Builder (arm64-v8a), Clean Studio UI (Dark/Light High Contrast), Smart Writable Vault Fallback Chain, PROJECT_STATE.md (Agent Handoff)

## Knowledge Gaps
- **126 isolated node(s):** `Recv`, `Pair`, `Send`, `SendDir`, `Discover` (+121 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 305 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **7 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Message` connect `Vault & Smart Save-As` to `Vault & Smart Save-As`, `Desktop Theme & Styles`, `Community 20`, `Desktop GUI (iced + wgpu)`, `Community 27`, `Community 30`?**
  _High betweenness centrality (0.083) - this node is a cross-community bridge._
- **What connects `Recv`, `Pair`, `Send` to the rest of the system?**
  _126 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Vault & Smart Save-As` be split into smaller, more focused modules?**
  _Cohesion score 0.05121293800539083 - nodes in this community are weakly interconnected._
- **Why does `Storage` connect `Community 8` to `Vault & Smart Save-As`, `Vault & Smart Save-As`, `Community 6`, `Community 12`, `Small-File Bundle Streaming`, `Vault & Smart Save-As`, `Community 25`, `Community 26`, `Community 28`, `Community 29`, `Community 30`, `Community 33`?**
  _High betweenness centrality (0.081) - this node is a cross-community bridge._
- **Should `Path Sanitization & Safety` be split into smaller, more focused modules?**
  _Cohesion score 0.05070422535211268 - nodes in this community are weakly interconnected._
- **Why does `EngineError` connect `Vault & Smart Save-As` to `Vault & Smart Save-As`, `Community 6`, `Community 8`, `Community 12`?**
  _High betweenness centrality (0.071) - this node is a cross-community bridge._
- **Should `Android Bridge & Compose App` be split into smaller, more focused modules?**
  _Cohesion score 0.05388471177944862 - nodes in this community are weakly interconnected._