//! QuickTransfer wire protocol types, adaptive chunking, resume bitmaps,
//! QR pairing payloads, and cross-platform filename/path sanitization.

pub mod chunking;
pub mod constants;
pub mod dto;
pub mod sanitize;

pub use chunking::{
    adaptive_chunk_size, chunk_count, chunk_range, compute_resume_key, ChunkBitmap,
    HEADER_SAMPLE_BYTES,
};
pub use constants::{
    APP_NAME, BUNDLE_STREAM_MAGIC, CLI_NAME, DEFAULT_PORT, HEADER_AUTH_TOKEN, HEADER_CHUNK_BLAKE3,
    HEADER_CHUNK_INDEX, HEADER_CHUNK_OFFSET, HEADER_DEVICE_ID, HEADER_FILE_ID,
    HEADER_PROTOCOL_VERSION, MAX_BUNDLE_PAYLOAD_BYTES, MDNS_SERVICE_TYPE, PROTOCOL_VERSION,
    SMALL_FILE_BUNDLE_THRESHOLD_BYTES, STALE_PART_MAX_AGE_SECS, TRANSFER_TMP_DIR,
    UDP_DISCOVERY_PORT,
};
pub use dto::{
    compute_sas_code, extract_otp_code, BundleFileEntry, BundleTransferResponse, CancelRequest,
    Capability, ChatMessageAck, ChatMessageKind, ChatMessageRequest, ChunkAck, ClipboardKind,
    ClipboardPayload, CommitRequest, CommitResponse, ConflictPolicy, DeviceInfo, ErrorResponse,
    FileInitDecision, FileInitStatus, HealthResponse, PairInitRequest, PairInitResponse,
    PairRequest, PairRequestStatus, PairResponse, PairStatusResponse, PendingPairRequestView,
    Platform, QrPairingPayload, TransferFileRequest, TransferInitRequest, TransferInitResponse,
};
pub use sanitize::{
    resolve_conflict_path, sanitize_filename, sanitize_relative_path, SanitizeError,
};
