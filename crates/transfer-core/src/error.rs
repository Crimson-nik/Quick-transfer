//! Human-readable engine errors with optional actionable fix hints.

use thiserror::Error;
use transfer_protocol::SanitizeError;
use transfer_storage::StorageError;

/// Errors returned by `transfer-core`. Messages are safe to display directly to users.
#[derive(Debug, Error)]
pub enum EngineError {
    #[error("Storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("Invalid file path: {0}")]
    InvalidPath(#[from] SanitizeError),
    #[error("File system error: {0}")]
    Io(#[from] std::io::Error),
    #[error("TLS configuration error: {0}")]
    Tls(String),
    #[error("Network request failed: {0}")]
    Network(String),
    #[error("Pairing rejected: {0}")]
    Pairing(String),
    #[error("Peer '{0}' is not paired or trusted yet.")]
    UntrustedPeer(String),
    #[error("Peer certificate fingerprint mismatch! Expected {expected}, got {actual}. Re-pair this device to continue.")]
    FingerprintMismatch { expected: String, actual: String },
    #[error("Not enough free disk space on the destination drive (need {needed_bytes} bytes, available {available_bytes} bytes).")]
    DiskFull {
        needed_bytes: u64,
        available_bytes: u64,
    },
    #[error("Integrity check failed: {0}")]
    Integrity(String),
    #[error("Transfer cancelled by user.")]
    Cancelled,
    #[error("Remote peer returned error: {0}")]
    Remote(String),
    #[error("{0}")]
    NotFound(String),
    #[error("Discovery error: {0}")]
    Discovery(#[from] transfer_discovery::DiscoveryError),
}
