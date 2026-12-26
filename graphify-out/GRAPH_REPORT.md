# Graph Report - QuickTransfer  (2026-12-26)

## Corpus Check
- Corpus is ~36,464 words - fits in a single context window. You may not need a graph.

## Summary
- 881 nodes · 2144 edges · 50 communities (39 shown, 11 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 113 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Community 0
- Community 1
- Community 2
- Community 3
- Community 4
- Community 5
- Community 6
- Community 7
- Community 8
- Community 9
- Community 10
- Community 11
- Community 12
- Community 13
- Community 14
- Community 15
- Community 16
- Community 17
- Community 18
- Community 19
- Community 20
- Community 21
- Community 22
- Community 23
- Community 24
- Community 25
- Community 26
- Community 27
- Community 28
- Community 29
- Community 30
- Community 31
- Community 32
- Community 33
- Community 34
- Community 35
- Community 36
- Community 37
- Community 38
- Community 39
- Community 41
- Community 42
- Community 43
- Community 45
- Community 49

## God Nodes (most connected - your core abstractions)
1. `Storage` - 68 edges
2. `EngineError` - 60 edges
3. `Message` - 54 edges
4. `StorageError` - 53 edges
5. `TrustedPeer` - 35 edges
6. `QuickTransferEngine` - 34 edges
7. `send_file()` - 30 edges
8. `QuickTransferApp` - 27 edges
9. `Vault` - 25 edges
10. `pair_with_peer()` - 23 edges

## Surprising Connections (you probably didn't know these)
- `run()` --calls--> `should_show_ap_isolation_hint()`  [INFERRED]
  crates/transfer-cli/src/main.rs → crates/transfer-discovery/src/lib.rs
- `run()` --calls--> `list_lan_ipv4_strings()`  [INFERRED]
  crates/transfer-cli/src/main.rs → crates/transfer-discovery/src/lib.rs
- `run()` --calls--> `parse_manual_addr()`  [INFERRED]
  crates/transfer-cli/src/main.rs → crates/transfer-discovery/src/lib.rs
- `run()` --calls--> `scan_local_subnets_for_port()`  [INFERRED]
  crates/transfer-cli/src/main.rs → crates/transfer-discovery/src/lib.rs
- `resolve_peer_and_addr()` --calls--> `parse_manual_addr()`  [INFERRED]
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

## Communities (50 total, 11 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.05
Nodes (65): find_trusted_peer(), format_bytes(), main(), resolve_peer_and_addr(), run(), start_client_engine(), bundle_roundtrip_and_corruption_detection(), collect_directory_files() (+57 more)

### Community 1 - "Community 1"
Cohesion: 0.05
Nodes (6): ChatItem, formatBytes(), MainActivity, PeerItem, QuickTransferScreen(), QuickTransferBridge

### Community 2 - "Community 2"
Cohesion: 0.12
Nodes (8): StorageError, InvalidInteger, NotFound, Sqlite, chat_messages_threads_and_export_fallback_work(), migrations_are_idempotent_and_identity_persists(), peer_trust_crud_and_fingerprint_lookup(), Storage

### Community 3 - "Community 3"
Cohesion: 0.06
Nodes (34): Message, ChatSent, CleanupVault, ClipboardResult, ComposerChanged, CopyFirewallCmd, CopyQrUri, CustomVaultPicked (+26 more)

### Community 4 - "Community 4"
Cohesion: 0.10
Nodes (7): build_server_tls_config(), crypto_provider(), ensure_crypto_provider(), generate_self_signed_identity(), ObservedFingerprint, PinnedFingerprintVerifier, sha256_fingerprint_hex()

### Community 5 - "Community 5"
Cohesion: 0.26
Nodes (23): ENGINE, engine_slot(), ErrResp, find_peer(), get_engine(), get_str(), Java_app_quicktransfer_QuickTransferBridge_nativeDoctor(), Java_app_quicktransfer_QuickTransferBridge_nativeGetQr() (+15 more)

### Community 6 - "Community 6"
Cohesion: 0.10
Nodes (17): adaptive_chunk_size(), adaptive_sizes_match_thresholds(), bitmap_roundtrip_and_bytes_completed(), BitmapError, InvalidBase64, chunk_count(), chunk_range(), CHUNK_SIZE_HUGE (+9 more)

### Community 7 - "Community 7"
Cohesion: 0.11
Nodes (10): ActivePin, PairingManager, pin_is_single_use_and_locks_after_max_attempts(), qr_payload_json_and_uri_roundtrip(), QrPairingPayload, .URI_PREFIX, QrPayloadError, InvalidJson (+2 more)

### Community 8 - "Community 8"
Cohesion: 0.08
Nodes (24): name, runs-on, steps, ANDROID_NDK_HOME, jobs, build-apk, name, on (+16 more)

### Community 9 - "Community 9"
Cohesion: 0.29
Nodes (17): api_error(), authenticate_peer(), handle_cancel(), handle_chat_message(), handle_clipboard(), handle_commit(), handle_health(), handle_info() (+9 more)

### Community 10 - "Community 10"
Cohesion: 0.10
Nodes (4): build_router(), generate_auth_token(), start_https_server(), write_chunk_at_offset()

### Community 11 - "Community 11"
Cohesion: 0.11
Nodes (7): EngineNotice, format_bytes(), format_speed(), open_target(), read_clipboard_text(), show_in_folder(), write_clipboard_text()

### Community 12 - "Community 12"
Cohesion: 0.08
Nodes (23): env, CARGO_TERM_COLOR, jobs, test-and-lint, os, name, on, pull_request (+15 more)

### Community 13 - "Community 13"
Cohesion: 0.15
Nodes (21): APP_NAME, BUNDLE_STREAM_MAGIC, CLI_NAME, DEFAULT_PORT, DISK_SPACE_SAFETY_MARGIN_BYTES, HEADER_AUTH_TOKEN, HEADER_CHUNK_BLAKE3, HEADER_CHUNK_INDEX (+13 more)

### Community 15 - "Community 15"
Cohesion: 0.24
Nodes (9): badge_style(), bubble_style(), chip_button(), drop_overlay_style(), input_style(), nav_button(), Palette, primary_button() (+1 more)

### Community 17 - "Community 17"
Cohesion: 0.12
Nodes (17): BundleFileEntry, CancelRequest, ChatMessageRequest, ChunkAck, CommitRequest, CommitResponse, ErrorResponse, extract_otp_code() (+9 more)

### Community 18 - "Community 18"
Cohesion: 0.16
Nodes (6): ActiveTransfer, ChatRow, MaintenanceDone, SendPaths, QuickTransferApp, default_device_name()

### Community 19 - "Community 19"
Cohesion: 0.14
Nodes (7): AP_ISOLATION_HINT_SECS, BEACON_MAGIC, build_multicast_socket(), instance_name_sanitizes_spaces_and_unicode(), sanitize_instance(), should_show_ap_isolation_hint(), UDP_MULTICAST_GROUP

### Community 20 - "Community 20"
Cohesion: 0.12
Nodes (16): Cli, Commands, Chat, Clipboard, Devices, Discover, Doctor, Msg (+8 more)

### Community 23 - "Community 23"
Cohesion: 0.25
Nodes (12): current_year_month(), accepts_normal_and_unicode_paths(), blocks_traversal_and_absolute_paths(), conflict_rename_handles_compound_and_dotfiles(), is_reserved_windows_name(), is_windows_drive_prefix(), resolve_conflict_path(), sanitize_filename() (+4 more)

### Community 24 - "Community 24"
Cohesion: 0.24
Nodes (5): DiscoveredPeer, DiscoveryService, LocalAdvertisement, now_unix_secs(), run_udp_discovery()

### Community 25 - "Community 25"
Cohesion: 0.16
Nodes (9): ClipboardKind, Image, Text, Url, clipboard_and_settings_persist(), ClipboardEntry, TransferDirection, Recv (+1 more)

### Community 26 - "Community 26"
Cohesion: 0.15
Nodes (5): CURRENT_SCHEMA_VERSION, SCHEMA_V1, SCHEMA_V2, SCHEMA_V3, u64_to_i64()

### Community 27 - "Community 27"
Cohesion: 0.17
Nodes (8): ChatMessageKind, File, Image, System, Text, Url, Video, ChatThreadSummary

### Community 28 - "Community 28"
Cohesion: 0.20
Nodes (6): CheckStatus, Fail, Pass, Warn, DoctorCheck, VerifiedChunk

### Community 29 - "Community 29"
Cohesion: 0.17
Nodes (6): ChatMessage, MessageDeliveryStatus, Delivered, Failed, Queued, Sending

### Community 30 - "Community 30"
Cohesion: 0.17
Nodes (9): JobStatus, Active, Cancelled, Done, Failed, Paused, Queued, Skipped (+1 more)

### Community 31 - "Community 31"
Cohesion: 0.20
Nodes (9): current_platform(), UdpBeacon, PairResponse, Platform, Android, Linux, Macos, Other (+1 more)

### Community 32 - "Community 32"
Cohesion: 0.24
Nodes (6): ExportResult, move_file_cross_device(), ExportMode, Copy, Move, FileExport

### Community 33 - "Community 33"
Cohesion: 0.22
Nodes (6): SanitizeError, AbsolutePath, DrivePrefix, Empty, NullByte, PathTraversal

### Community 34 - "Community 34"
Cohesion: 0.42
Nodes (3): OpenAttachment, ShowAttachmentInFolder, card_style()

### Community 35 - "Community 35"
Cohesion: 0.22
Nodes (9): Capability, BundleStream, ChatMessages, ChunkResume, Clipboard, DeltaSkip, LocalSendV2Compat, VaultStorage (+1 more)

### Community 36 - "Community 36"
Cohesion: 0.22
Nodes (7): ConflictPolicy, Ask, AutoRename, Overwrite, Skip, TransferFileRequest, TransferInitRequest

### Community 37 - "Community 37"
Cohesion: 0.25
Nodes (3): i64_to_u64(), resumable_job_chunk_bitmap_and_cascade_delete(), TransferJob

### Community 38 - "Community 38"
Cohesion: 0.32
Nodes (7): build_mdns_service_info(), DiscoveryError, InvalidAddress, Io, Mdns, parse_manual_addr(), parses_manual_addresses_with_and_without_port()

### Community 39 - "Community 39"
Cohesion: 0.29
Nodes (4): list_lan_ipv4_strings(), list_local_interfaces(), NetworkInterfaceInfo, scan_local_subnets_for_port()

### Community 41 - "Community 41"
Cohesion: 0.81
Nodes (7): transfer-cli, transfer-core, transfer-desktop, transfer-discovery, transfer-ffi, transfer-protocol, transfer-storage

### Community 42 - "Community 42"
Cohesion: 0.47
Nodes (3): DoctorReport, run_doctor(), probe_multicast_support()

### Community 43 - "Community 43"
Cohesion: 0.40
Nodes (5): ActiveView, Chat, Connect, MyFiles, Settings

## Knowledge Gaps
- **127 isolated node(s):** `Recv`, `Pair`, `Send`, `SendDir`, `Discover` (+122 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 307 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **11 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Storage` connect `Community 2` to `Community 0`, `Community 4`, `Community 9`, `Community 10`, `Community 21`, `Community 22`, `Community 25`, `Community 26`, `Community 29`, `Community 30`, `Community 32`, `Community 37`, `Community 40`?**
  _High betweenness centrality (0.083) - this node is a cross-community bridge._
- **What connects `Recv`, `Pair`, `Send` to the rest of the system?**
  _127 weakly-connected nodes found - possible missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.05157232704402516 - nodes in this community are weakly interconnected._
- **Why does `Message` connect `Community 3` to `Community 0`, `Community 11`, `Community 15`, `Community 18`, `Community 32`, `Community 34`, `Community 43`?**
  _High betweenness centrality (0.082) - this node is a cross-community bridge._
- **Should `Community 1` be split into smaller, more focused modules?**
  _Cohesion score 0.05263157894736842 - nodes in this community are weakly interconnected._
- **Why does `EngineError` connect `Community 0` to `Community 2`, `Community 4`, `Community 10`, `Community 21`, `Community 22`, `Community 23`, `Community 32`, `Community 33`?**
  _High betweenness centrality (0.070) - this node is a cross-community bridge._
- **Should `Community 2` be split into smaller, more focused modules?**
  _Cohesion score 0.12063492063492064 - nodes in this community are weakly interconnected._