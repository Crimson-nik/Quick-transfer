# Graph Report - QuickTransfer  (2026-12-26)

## Corpus Check
- Corpus is ~7,756 words - fits in a single context window. You may not need a graph.

## Summary
- 225 nodes · 427 edges · 10 communities (9 shown, 1 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 17 edges (avg confidence: 0.69)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Wire Protocol DTOs
- Storage Persistence & Models
- Chunking & Resume Math
- Storage Persistence & Models
- Blueprint & Architecture Specs
- Path Sanitization & Safety
- Core Module 6
- Wire Protocol DTOs
- Core Module 8
- Storage Persistence & Models

## God Nodes (most connected - your core abstractions)
1. `StorageError` - 36 edges
2. `Storage` - 34 edges
3. `Platform` - 17 edges
4. `ChunkBitmap` - 15 edges
5. `JobStatus` - 15 edges
6. `ConflictPolicy` - 12 edges
7. `ClipboardKind` - 12 edges
8. `TransferJob` - 11 edges
9. `TransferDirection` - 10 edges
10. `TrustedPeer` - 9 edges

## Surprising Connections (you probably didn't know these)
- `Adaptive Chunked Resumable Transfer` --implemented_by--> `ChunkBitmap`  [INFERRED]
  LAN File Transfer & Android File Manager — Master Blueprint.pdf → crates/transfer-protocol/src/chunking.rs
- `TLS 1.3 Pinning & TOFU Pairing` --implemented_by--> `QrPairingPayload`  [INFERRED]
  LAN File Transfer & Android File Manager — Master Blueprint.pdf → crates/transfer-protocol/src/dto.rs
- `TLS 1.3 Pinning & TOFU Pairing` --implemented_by--> `PairRequest`  [INFERRED]
  LAN File Transfer & Android File Manager — Master Blueprint.pdf → crates/transfer-protocol/src/dto.rs
- `PROJECT_STATE.md (Agent Handoff)` --documents--> `SQLite Schema V1 (WAL)`  [EXTRACTED]
  PROJECT_STATE.md → crates/transfer-storage/src/schema.sql
- `table: trusted_peers` --stores_pins_for--> `TLS 1.3 Pinning & TOFU Pairing`  [EXTRACTED]
  crates/transfer-storage/src/schema.sql → LAN File Transfer & Android File Manager — Master Blueprint.pdf

## Import Cycles
- 2-file cycle: `crates/transfer-protocol/src/chunking.rs -> crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/chunking.rs`
- 2-file cycle: `crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/sanitize.rs -> crates/transfer-protocol/src/lib.rs`
- 2-file cycle: `crates/transfer-protocol/src/dto.rs -> crates/transfer-protocol/src/lib.rs -> crates/transfer-protocol/src/dto.rs`

## Communities (10 total, 1 thin omitted)

### Community 0 - "Wire Protocol DTOs"
Cohesion: 0.08
Nodes (38): APP_NAME, CLI_NAME, DEFAULT_PORT, DISK_SPACE_SAFETY_MARGIN_BYTES, HEADER_CHUNK_BLAKE3, HEADER_CHUNK_INDEX, HEADER_CHUNK_OFFSET, HEADER_DEVICE_ID (+30 more)

### Community 1 - "Storage Persistence & Models"
Cohesion: 0.11
Nodes (11): StorageError, InvalidInteger, NotFound, Sqlite, clipboard_and_settings_persist(), i64_to_u64(), migrations_are_idempotent_and_identity_persists(), peer_trust_crud_and_fingerprint_lookup() (+3 more)

### Community 2 - "Chunking & Resume Math"
Cohesion: 0.09
Nodes (19): adaptive_chunk_size(), adaptive_sizes_match_thresholds(), bitmap_roundtrip_and_bytes_completed(), BitmapError, InvalidBase64, chunk_count(), chunk_range(), CHUNK_SIZE_HUGE (+11 more)

### Community 3 - "Storage Persistence & Models"
Cohesion: 0.08
Nodes (15): ConflictPolicy, Ask, AutoRename, Overwrite, Skip, CURRENT_SCHEMA_VERSION, SCHEMA_V1, u64_to_i64() (+7 more)

### Community 4 - "Blueprint & Architecture Specs"
Cohesion: 0.10
Nodes (22): 4-Tier Network Fallback Chain, Android File Manager (Kotlin + Compose + UniFFI), Desktop Companion (Tauri v2 + Animations), Adaptive Chunked Resumable Transfer, TLS 1.3 Pinning & TOFU Pairing, PairRequest, PairResponse, Platform (+14 more)

### Community 5 - "Path Sanitization & Safety"
Cohesion: 0.15
Nodes (17): accepts_normal_and_unicode_paths(), blocks_traversal_and_absolute_paths(), conflict_rename_handles_compound_and_dotfiles(), is_reserved_windows_name(), is_windows_drive_prefix(), resolve_conflict_path(), sanitize_filename(), sanitize_relative_path() (+9 more)

### Community 6 - "Core Module 6"
Cohesion: 0.12
Nodes (9): JobStatus, Active, Cancelled, Done, Failed, Paused, Queued, Skipped (+1 more)

### Community 7 - "Wire Protocol DTOs"
Cohesion: 0.31
Nodes (7): qr_payload_json_and_uri_roundtrip(), QrPairingPayload, .URI_PREFIX, QrPayloadError, InvalidJson, MissingField, UnsupportedVersion

### Community 8 - "Core Module 8"
Cohesion: 0.29
Nodes (5): ClipboardKind, Image, Text, Url, ClipboardPayload

## Knowledge Gaps
- **44 isolated node(s):** `transfer-protocol`, `Android`, `Windows`, `Linux`, `Macos` (+39 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 78 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **1 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `StorageError` connect `Storage Persistence & Models` to `Chunking & Resume Math`, `Storage Persistence & Models`, `Blueprint & Architecture Specs`, `Core Module 6`?**
  _High betweenness centrality (0.136) - this node is a cross-community bridge._
- **What connects `transfer-protocol`, `Android`, `Windows` to the rest of the system?**
  _44 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Wire Protocol DTOs` be split into smaller, more focused modules?**
  _Cohesion score 0.08084163898117387 - nodes in this community are weakly interconnected._
- **Why does `ChunkBitmap` connect `Chunking & Resume Math` to `Wire Protocol DTOs`, `Storage Persistence & Models`, `Storage Persistence & Models`, `Blueprint & Architecture Specs`?**
  _High betweenness centrality (0.128) - this node is a cross-community bridge._
- **Should `Storage Persistence & Models` be split into smaller, more focused modules?**
  _Cohesion score 0.11411411411411411 - nodes in this community are weakly interconnected._
- **Why does `Platform` connect `Blueprint & Architecture Specs` to `Wire Protocol DTOs`, `Storage Persistence & Models`, `Storage Persistence & Models`, `Wire Protocol DTOs`, `Core Module 8`?**
  _High betweenness centrality (0.124) - this node is a cross-community bridge._
- **Should `Chunking & Resume Math` be split into smaller, more focused modules?**
  _Cohesion score 0.0928030303030303 - nodes in this community are weakly interconnected._