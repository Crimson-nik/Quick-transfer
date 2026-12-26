//! Domain models persisted by `transfer-storage`.

use serde::{Deserialize, Serialize};
use transfer_protocol::{ClipboardKind, ConflictPolicy, Platform};

/// Local device identity and TLS certificate material.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalIdentity {
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    pub cert_pem: String,
    pub key_pem: String,
    pub cert_sha256: String,
    pub default_save_dir: String,
    pub listen_port: u16,
    pub created_at: u64,
    pub updated_at: u64,
}

/// Trusted paired peer with pinned certificate fingerprint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedPeer {
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    pub cert_sha256: String,
    pub auto_accept: bool,
    pub save_dir: Option<String>,
    pub last_ip: Option<String>,
    pub last_port: Option<u16>,
    pub last_seen_at: u64,
}

/// Direction of a transfer job or clipboard event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransferDirection {
    Send,
    Recv,
}

impl TransferDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Send => "send",
            Self::Recv => "recv",
        }
    }

    pub fn from_wire(s: &str) -> Self {
        match s {
            "send" => Self::Send,
            _ => Self::Recv,
        }
    }
}

/// Lifecycle state of a persisted transfer job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Active,
    Paused,
    WaitingNetwork,
    Done,
    Skipped,
    Failed,
    Cancelled,
}

impl JobStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Active => "active",
            Self::Paused => "paused",
            Self::WaitingNetwork => "waiting_network",
            Self::Done => "done",
            Self::Skipped => "skipped",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_wire(s: &str) -> Self {
        match s {
            "queued" => Self::Queued,
            "active" => Self::Active,
            "paused" => Self::Paused,
            "waiting_network" => Self::WaitingNetwork,
            "done" => Self::Done,
            "skipped" => Self::Skipped,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            _ => Self::Failed,
        }
    }

    /// Returns `true` if a job in this state may hold an active `.part` staging file.
    pub fn is_resumable(self) -> bool {
        matches!(
            self,
            Self::Queued | Self::Active | Self::Paused | Self::WaitingNetwork | Self::Failed
        )
    }
}

/// Persisted record for a single file transfer job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferJob {
    pub job_id: String,
    pub batch_id: String,
    pub resume_key: String,
    pub peer_id: String,
    pub peer_name: String,
    pub direction: TransferDirection,
    pub rel_path: String,
    pub local_path: Option<String>,
    pub total_bytes: u64,
    pub chunk_size: u64,
    pub header_blake3: String,
    pub file_blake3: Option<String>,
    pub bytes_verified: u64,
    pub conflict_policy: ConflictPolicy,
    pub status: JobStatus,
    pub error_message: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
}

/// Verified chunk record stored in `transfer_chunks`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedChunk {
    pub job_id: String,
    pub chunk_index: u64,
    pub verified_hash: String,
}

/// Persisted clipboard snippet history item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardEntry {
    pub id: i64,
    pub peer_id: String,
    pub peer_name: String,
    pub direction: TransferDirection,
    pub kind: ClipboardKind,
    pub content_preview: String,
    pub text_body: Option<String>,
    pub payload_path: Option<String>,
    pub created_at: u64,
}
