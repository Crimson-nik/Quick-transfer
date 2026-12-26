//! Wire protocol data transfer objects (DTOs) shared across engine, CLI, desktop, and Android.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Operating system platform advertised by a peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Android,
    Windows,
    Linux,
    Macos,
    Other,
}

impl Platform {
    /// Returns the lowercase wire string for SQLite/JSON persistence.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Android => "android",
            Self::Windows => "windows",
            Self::Linux => "linux",
            Self::Macos => "macos",
            Self::Other => "other",
        }
    }

    /// Parses a platform string stored in SQLite or received over the wire.
    pub fn from_wire(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "android" => Self::Android,
            "windows" => Self::Windows,
            "linux" => Self::Linux,
            "macos" => Self::Macos,
            _ => Self::Other,
        }
    }
}

/// Optional engine capabilities negotiated via `/v1/info`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    ChunkResume,
    DeltaSkip,
    BundleStream,
    Clipboard,
    ChatMessages,
    VaultStorage,
    LocalSendV2Compat,
}

/// Response payload for `GET /v1/info`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    pub app_version: String,
    pub protocol_version: u16,
    pub capabilities: Vec<Capability>,
    pub cert_sha256: String,
    pub port: u16,
}

/// Response payload for `GET /v1/health`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub ok: bool,
    pub device_id: String,
    pub protocol_version: u16,
}

/// Error body returned by all HTTP endpoints. Always human-readable with an actionable hint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl ErrorResponse {
    /// Creates a new structured error response.
    pub fn new(
        code: impl Into<String>,
        message: impl Into<String>,
        hint: Option<impl Into<String>>,
    ) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            hint: hint.map(Into::into),
        }
    }
}

/// Request payload for `POST /v1/pair`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairRequest {
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    pub cert_sha256: String,
    pub one_time_pin: String,
    pub listen_port: u16,
}

/// Response payload for `POST /v1/pair`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairResponse {
    pub accepted: bool,
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    pub cert_sha256: String,
    pub listen_port: u16,
    pub auto_accept_enabled: bool,
    /// Per-pair 256-bit hex secret authenticating future requests over public Wi-Fi.
    #[serde(default)]
    pub auth_token: String,
}

/// Request payload for textbook 1-tap LAN pairing (`POST /v1/pair/request`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairInitRequest {
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    pub cert_sha256: String,
    pub listen_port: u16,
}

/// Status of a pending in-app pairing request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PairRequestStatus {
    Pending,
    Accepted,
    Declined,
    Expired,
}

/// Immediate response returned by `POST /v1/pair/request`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairInitResponse {
    pub request_id: String,
    /// Symmetric 6-digit visual verification code displayed identically on both screens.
    pub sas_code: String,
    pub status: PairRequestStatus,
}

/// Poll response returned by `GET /v1/pair/request/:request_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairStatusResponse {
    pub request_id: String,
    pub status: PairRequestStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pair_response: Option<PairResponse>,
}

/// UI-friendly snapshot of an incoming 1-tap pairing prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingPairRequestView {
    pub request_id: String,
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    pub cert_sha256: String,
    pub sas_code: String,
    pub remote_ip: Option<String>,
    pub listen_port: u16,
    pub created_at: u64,
}

/// Computes a symmetric 6-digit Short Authentication String (SAS) from both TLS
/// certificate SHA-256 fingerprints so users can visually confirm no MITM is present.
pub fn compute_sas_code(fp_a: &str, fp_b: &str) -> String {
    let a = fp_a.trim().to_ascii_lowercase();
    let b = fp_b.trim().to_ascii_lowercase();
    let (first, second) = if a <= b { (a, b) } else { (b, a) };
    let hash = blake3::hash(format!("{first}|{second}").as_bytes());
    let bytes = hash.as_bytes();
    let n = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % 1_000_000;
    format!("{n:06}")
}

/// Errors produced when decoding a QR pairing payload.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum QrPayloadError {
    #[error("QR pairing payload is malformed JSON: {0}")]
    InvalidJson(String),
    #[error("QR pairing payload uses unsupported protocol version {0}")]
    UnsupportedVersion(u16),
    #[error("QR pairing payload is missing required field '{0}'")]
    MissingField(&'static str),
}

/// Payload encoded into a pairing QR code (and copyable pairing URI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QrPairingPayload {
    pub protocol_version: u16,
    pub device_id: String,
    pub name: String,
    pub platform: Platform,
    pub ip_list: Vec<String>,
    pub port: u16,
    pub cert_sha256: String,
    pub one_time_pin: String,
    pub expires_at: u64,
}

impl QrPairingPayload {
    /// URI prefix used when sharing pairing payloads as text or deep links.
    pub const URI_PREFIX: &'static str = "quicktransfer://pair?data=";

    /// Encodes this payload to compact JSON for QR rendering.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Parses a QR payload from raw JSON or a `quicktransfer://pair?data=...` URI.
    pub fn parse(input: &str) -> Result<Self, QrPayloadError> {
        let trimmed = input.trim();
        let json_str = if let Some(encoded) = trimmed.strip_prefix(Self::URI_PREFIX) {
            use base64::engine::general_purpose::URL_SAFE_NO_PAD;
            use base64::Engine;
            let bytes = URL_SAFE_NO_PAD
                .decode(encoded)
                .map_err(|e| QrPayloadError::InvalidJson(e.to_string()))?;
            String::from_utf8(bytes).map_err(|e| QrPayloadError::InvalidJson(e.to_string()))?
        } else {
            trimmed.to_owned()
        };

        let payload: Self = serde_json::from_str(&json_str)
            .map_err(|e| QrPayloadError::InvalidJson(e.to_string()))?;
        if payload.protocol_version != crate::constants::PROTOCOL_VERSION {
            return Err(QrPayloadError::UnsupportedVersion(payload.protocol_version));
        }
        if payload.device_id.trim().is_empty() {
            return Err(QrPayloadError::MissingField("device_id"));
        }
        if payload.cert_sha256.trim().is_empty() {
            return Err(QrPayloadError::MissingField("cert_sha256"));
        }
        if payload.one_time_pin.trim().is_empty() {
            return Err(QrPayloadError::MissingField("one_time_pin"));
        }
        if payload.port == 0 {
            return Err(QrPayloadError::MissingField("port"));
        }
        Ok(payload)
    }

    /// Encodes this payload as a shareable `quicktransfer://pair?data=...` URI.
    pub fn to_uri(&self) -> Result<String, serde_json::Error> {
        use base64::engine::general_purpose::URL_SAFE_NO_PAD;
        use base64::Engine;
        let json = self.to_json()?;
        let encoded = URL_SAFE_NO_PAD.encode(json.as_bytes());
        Ok(format!("{}{}", Self::URI_PREFIX, encoded))
    }
}

/// Destination filename conflict policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    #[default]
    AutoRename,
    Overwrite,
    Skip,
    Ask,
}

impl ConflictPolicy {
    /// Returns the wire string for persistence.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AutoRename => "auto_rename",
            Self::Overwrite => "overwrite",
            Self::Skip => "skip",
            Self::Ask => "ask",
        }
    }

    /// Parses a conflict policy from persistence.
    pub fn from_wire(s: &str) -> Self {
        match s {
            "overwrite" => Self::Overwrite,
            "skip" => Self::Skip,
            "ask" => Self::Ask,
            _ => Self::AutoRename,
        }
    }
}

/// Single file entry within a `POST /v1/transfer/init` batch manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferFileRequest {
    pub job_id: String,
    pub rel_path: String,
    pub total_bytes: u64,
    pub chunk_size: u64,
    pub header_blake3: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_blake3: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified_at: Option<u64>,
    #[serde(default)]
    pub conflict_policy: ConflictPolicy,
}

/// Request payload for `POST /v1/transfer/init`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferInitRequest {
    pub batch_id: String,
    pub sender_device_id: String,
    pub sender_name: String,
    pub files: Vec<TransferFileRequest>,
}

/// Receiver decision for a single file during `/v1/transfer/init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileInitStatus {
    Accepted,
    Skipped,
    Rejected,
}

/// Per-file response from `POST /v1/transfer/init`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileInitDecision {
    /// Original client-requested `job_id`.
    pub client_job_id: String,
    /// Authoritative `job_id` to use for chunk uploads and commit (reused on resume).
    pub job_id: String,
    pub status: FileInitStatus,
    /// Chunk size confirmed by the receiver.
    pub chunk_size: u64,
    /// Compact base64-encoded bitmap of already-verified chunks for resume.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume_bitmap: Option<String>,
    /// Number of bytes already verified on disk for this file.
    pub verified_bytes: u64,
    /// Human-readable reason when `status` is `Skipped` or `Rejected`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Response payload for `POST /v1/transfer/init`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferInitResponse {
    pub batch_id: String,
    pub accepted: bool,
    pub decisions: Vec<FileInitDecision>,
    pub free_space_bytes: Option<u64>,
}

/// Response payload for `PUT /v1/transfer/{job_id}/chunk`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkAck {
    pub job_id: String,
    pub chunk_index: u64,
    pub verified_hash: String,
    pub verified_bytes: u64,
    pub already_verified: bool,
}

/// Request payload for `POST /v1/transfer/{job_id}/commit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitRequest {
    pub file_blake3: String,
}

/// Response payload for `POST /v1/transfer/{job_id}/commit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitResponse {
    pub job_id: String,
    pub saved_rel_path: String,
    pub file_blake3: String,
    pub total_bytes: u64,
}

/// Request payload for `POST /v1/transfer/{job_id}/cancel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CancelRequest {
    #[serde(default)]
    pub delete_partial: bool,
}

/// Kind of clipboard payload pushed via `POST /v1/clipboard`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipboardKind {
    Text,
    Url,
    Image,
}

impl ClipboardKind {
    /// Returns the lowercase wire string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Url => "url",
            Self::Image => "image",
        }
    }

    /// Parses a clipboard kind string.
    pub fn from_wire(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "url" => Self::Url,
            "image" => Self::Image,
            _ => Self::Text,
        }
    }
}

/// Payload for `POST /v1/clipboard`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardPayload {
    pub kind: ClipboardKind,
    /// UTF-8 text or URL content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Optional base64-encoded image bytes (for `ClipboardKind::Image`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_base64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(default)]
    pub auto_open_url: bool,
}

/// Kind of entry in a device-to-device chat thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatMessageKind {
    Text,
    Url,
    Image,
    Video,
    File,
    System,
}

impl ChatMessageKind {
    /// Returns the lowercase wire string for persistence.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Url => "url",
            Self::Image => "image",
            Self::Video => "video",
            Self::File => "file",
            Self::System => "system",
        }
    }

    /// Parses a stored chat message kind string.
    pub fn from_wire(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "url" => Self::Url,
            "image" => Self::Image,
            "video" => Self::Video,
            "file" => Self::File,
            "system" => Self::System,
            _ => Self::Text,
        }
    }

    /// Classifies a file into `Image`, `Video`, or `File` based on filename extension.
    pub fn from_filename(filename: &str) -> Self {
        let lower = filename.to_ascii_lowercase();
        if let Some((_, ext)) = lower.rsplit_once('.') {
            match ext {
                "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "heif" | "avif"
                | "svg" => return Self::Image,
                "mp4" | "mkv" | "mov" | "avi" | "webm" | "m4v" | "3gp" => return Self::Video,
                _ => {}
            }
        }
        Self::File
    }
}

/// Payload for `POST /v1/chat/message` (idempotent by `msg_id`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessageRequest {
    pub msg_id: String,
    pub sender_device_id: String,
    pub sender_name: String,
    pub kind: ChatMessageKind,
    pub body: String,
    pub sent_at: u64,
}

/// Acknowledgement returned by `POST /v1/chat/message`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessageAck {
    pub msg_id: String,
    pub received_at: u64,
    pub duplicate: bool,
}

/// Extracts a likely 4–8 digit OTP / verification code from a message when context words
/// (`otp`, `code`, `pin`, `verification`, `verify`) appear nearby.
pub fn extract_otp_code(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let has_hint = ["otp", "code", "pin", "verif", "passcode", "token", "2fa"]
        .iter()
        .any(|kw| lower.contains(kw));
    if !has_hint {
        return None;
    }
    text.split(|c: char| !c.is_ascii_digit())
        .find(|seg| (4..=8).contains(&seg.len()))
        .map(str::to_owned)
}

/// Summary of one file accepted/skipped/rejected inside `POST /v1/transfer/bundle`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleFileEntry {
    pub rel_path: String,
    pub status: FileInitStatus,
    pub total_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_blake3: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Response payload returned by `POST /v1/transfer/bundle`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleTransferResponse {
    pub batch_id: String,
    pub received_count: usize,
    pub skipped_count: usize,
    pub rejected_count: usize,
    pub files: Vec<BundleFileEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::PROTOCOL_VERSION;

    #[test]
    fn qr_payload_json_and_uri_roundtrip() {
        let payload = QrPairingPayload {
            protocol_version: PROTOCOL_VERSION,
            device_id: "dev-123".into(),
            name: "Pixel 9".into(),
            platform: Platform::Android,
            ip_list: vec!["192.168.1.42".into()],
            port: 53318,
            cert_sha256: "abcdef0123456789".into(),
            one_time_pin: "482910".into(),
            expires_at: 1_800_000_000,
        };
        let json = payload.to_json().unwrap();
        assert_eq!(QrPairingPayload::parse(&json).unwrap(), payload);

        let uri = payload.to_uri().unwrap();
        assert!(uri.starts_with(QrPairingPayload::URI_PREFIX));
        assert_eq!(QrPairingPayload::parse(&uri).unwrap(), payload);
    }

    #[test]
    fn qr_payload_rejects_bad_version_and_missing_fields() {
        let bad_ver = r#"{"protocol_version":99,"device_id":"a","name":"b","platform":"linux","ip_list":[],"port":53318,"cert_sha256":"abc","one_time_pin":"123456","expires_at":0}"#;
        assert_eq!(
            QrPairingPayload::parse(bad_ver),
            Err(QrPayloadError::UnsupportedVersion(99))
        );

        let missing_pin = r#"{"protocol_version":1,"device_id":"a","name":"b","platform":"linux","ip_list":[],"port":53318,"cert_sha256":"abc","one_time_pin":"","expires_at":0}"#;
        assert_eq!(
            QrPairingPayload::parse(missing_pin),
            Err(QrPayloadError::MissingField("one_time_pin"))
        );
    }

    #[test]
    fn otp_extractor_detects_codes_with_context_only() {
        assert_eq!(extract_otp_code("Your login OTP is 482910."), Some("482910".into()));
        assert_eq!(extract_otp_code("Verification code: 9124"), Some("9124".into()));
        assert_eq!(extract_otp_code("Meeting at 2026 tomorrow"), None);
    }

    #[test]
    fn sas_code_is_symmetric_six_digits() {
        let a = compute_sas_code("AABB11", "CCDD22");
        let b = compute_sas_code("ccdd22", "aabb11");
        assert_eq!(a, b);
        assert_eq!(a.len(), 6);
        assert!(a.chars().all(|c| c.is_ascii_digit()));
    }
}
