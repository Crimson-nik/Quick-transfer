//! Protocol constants, HTTP header names, ports, and service identifiers.

/// Human-readable application name.
pub const APP_NAME: &str = "QuickTransfer";

/// CLI binary name.
pub const CLI_NAME: &str = "quicktransfer";

/// Current wire protocol version.
pub const PROTOCOL_VERSION: u16 = 1;

/// Default HTTPS listen port for transfer and pairing endpoints.
pub const DEFAULT_PORT: u16 = 53318;

/// Default UDP multicast/broadcast discovery port.
pub const UDP_DISCOVERY_PORT: u16 = 53317;

/// mDNS-SD service type advertised on the local network.
pub const MDNS_SERVICE_TYPE: &str = "_quicktransfer._tcp.local.";

/// Hidden staging folder created inside the destination directory.
pub const TRANSFER_TMP_DIR: &str = ".transfer_tmp";

/// Age threshold (7 days) after which orphaned `.part` files are cleaned up.
pub const STALE_PART_MAX_AGE_SECS: u64 = 7 * 24 * 60 * 60;

/// Threshold (256 KiB) below which folder files are packed into a single bundle stream.
pub const SMALL_FILE_BUNDLE_THRESHOLD_BYTES: u64 = 256 * 1024;

/// Maximum single bundle payload size (64 MiB) before splitting into another bundle request.
pub const MAX_BUNDLE_PAYLOAD_BYTES: u64 = 64 * 1024 * 1024;

/// Magic header identifying QuickTransfer uncompressed v1 small-file bundle frames.
pub const BUNDLE_STREAM_MAGIC: &[u8; 8] = b"QTBUNDL1";

/// Minimum safety margin (64 MiB) kept free during pre-flight disk-space checks.
pub const DISK_SPACE_SAFETY_MARGIN_BYTES: u64 = 64 * 1024 * 1024;

/// Default pairing PIN lifetime in seconds (5 minutes).
pub const PAIRING_PIN_TTL_SECS: u64 = 5 * 60;

/// Maximum consecutive failed pairing attempts before temporary lockout.
pub const PAIRING_MAX_ATTEMPTS: u32 = 5;

/// HTTP header carrying the sender's unique device ID.
pub const HEADER_DEVICE_ID: &str = "x-device-id";

/// HTTP header carrying the per-pair 256-bit secret token (anti-spoofing on public Wi-Fi).
pub const HEADER_AUTH_TOKEN: &str = "x-auth-token";

/// HTTP header carrying the sender's protocol version.
pub const HEADER_PROTOCOL_VERSION: &str = "x-protocol-version";

/// HTTP header carrying the logical file/job ID for chunk uploads.
pub const HEADER_FILE_ID: &str = "x-file-id";

/// HTTP header carrying the zero-based chunk index.
pub const HEADER_CHUNK_INDEX: &str = "x-chunk-index";

/// HTTP header carrying the byte offset (`u64`) of the chunk within the file.
pub const HEADER_CHUNK_OFFSET: &str = "x-chunk-offset";

/// HTTP header carrying the hex-encoded BLAKE3 digest of the chunk payload.
pub const HEADER_CHUNK_BLAKE3: &str = "x-chunk-blake3";
