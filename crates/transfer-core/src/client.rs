//! Pinned TLS 1.3 client implementing pairing, chat messaging, clipboard push,
//! and adaptive chunked streaming with crash-safe resume & bandwidth capping.

use crate::bundle::{collect_directory_files, encode_bundle};
use crate::error::EngineError;
use crate::identity::build_pinned_http_client;
use crate::vault::{compute_file_blake3, compute_header_blake3, guess_mime_type};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::sync::CancellationToken;
use transfer_protocol::constants::{
    HEADER_AUTH_TOKEN, HEADER_CHUNK_BLAKE3, HEADER_CHUNK_INDEX, HEADER_CHUNK_OFFSET,
    HEADER_DEVICE_ID, HEADER_FILE_ID, HEADER_PROTOCOL_VERSION, MAX_BUNDLE_PAYLOAD_BYTES,
    PROTOCOL_VERSION, SMALL_FILE_BUNDLE_THRESHOLD_BYTES,
};
use transfer_protocol::{
    adaptive_chunk_size, chunk_count, chunk_range, compute_resume_key, sanitize_relative_path,
    BundleTransferResponse, ChatMessageAck, ChatMessageKind, ChatMessageRequest, ChunkAck,
    ChunkBitmap, ClipboardPayload, CommitRequest, CommitResponse, ConflictPolicy, DeviceInfo,
    FileInitStatus, PairInitRequest, PairInitResponse, PairRequest, PairRequestStatus,
    PairResponse, PairStatusResponse, QrPairingPayload, TransferFileRequest, TransferInitRequest,
    TransferInitResponse,
};
use transfer_storage::{
    now_unix_secs, ChatMessage, JobStatus, LocalIdentity, MessageDeliveryStatus, Storage,
    TransferDirection, TransferJob, TrustedPeer,
};
use uuid::Uuid;

/// Live progress snapshot emitted during `send_file`.
#[derive(Debug, Clone)]
pub struct TransferProgress {
    pub job_id: String,
    pub rel_path: String,
    pub bytes_sent: u64,
    pub total_bytes: u64,
    pub bytes_per_sec: f64,
    pub resumed_bytes: u64,
}

/// Summary returned when `send_file` completes or skips a duplicate.
#[derive(Debug, Clone)]
pub struct SendFileResult {
    pub job_id: String,
    pub msg_id: String,
    pub rel_path: String,
    pub total_bytes: u64,
    pub resumed_bytes: u64,
    pub skipped_duplicate: bool,
    pub file_blake3: Option<String>,
}

/// Optional tuning knobs for `send_file`.
#[derive(Debug, Clone, Default)]
pub struct SendOptions {
    pub conflict_policy: ConflictPolicy,
    /// Optional bandwidth ceiling in bytes per second (`None` = full LAN speed).
    pub bandwidth_cap_bps: Option<u64>,
    /// Override chunk size (used primarily for deterministic tests).
    pub chunk_size_override: Option<u64>,
    /// Abort after uploading N chunks (test hook for simulating Wi-Fi drops).
    pub stop_after_chunks: Option<u64>,
}

fn base_url(addr: SocketAddr) -> String {
    format!("https://{addr}")
}

/// Fetches a peer's `/v1/info` and returns `(DeviceInfo, observed_cert_sha256)`.
pub async fn fetch_peer_info(addr: SocketAddr) -> Result<(DeviceInfo, String), EngineError> {
    let (client, observed) = build_pinned_http_client(None)?;
    let url = format!("{}/v1/info", base_url(addr));
    let resp = client
        .get(&url)
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .map_err(|e| EngineError::Network(format!("Could not reach {addr}: {e:?}")))?;

    if !resp.status().is_success() {
        return Err(EngineError::Remote(format!("HTTP {}", resp.status())));
    }
    let info: DeviceInfo = resp
        .json()
        .await
        .map_err(|e| EngineError::Network(format!("Invalid /v1/info response: {e}")))?;
    let fp = observed
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .ok_or_else(|| EngineError::Tls("Missing peer certificate fingerprint.".into()))?;
    if !info.cert_sha256.eq_ignore_ascii_case(&fp) {
        return Err(EngineError::FingerprintMismatch {
            expected: info.cert_sha256,
            actual: fp,
        });
    }
    Ok((info, fp))
}

/// Pairs with a remote peer using a one-time 6-digit PIN and pins its TLS fingerprint in SQLite.
pub async fn pair_with_peer(
    identity: &LocalIdentity,
    storage: &Arc<Mutex<Storage>>,
    addr: SocketAddr,
    pin: &str,
    expected_fingerprint: Option<&str>,
) -> Result<TrustedPeer, EngineError> {
    let (info, actual_fp) = fetch_peer_info(addr).await?;
    if let Some(exp) = expected_fingerprint {
        if !exp.eq_ignore_ascii_case(&actual_fp) {
            return Err(EngineError::FingerprintMismatch {
                expected: exp.to_owned(),
                actual: actual_fp,
            });
        }
    }

    let (client, _) = build_pinned_http_client(Some(actual_fp.clone()))?;
    let req = PairRequest {
        device_id: identity.device_id.clone(),
        display_name: identity.display_name.clone(),
        platform: identity.platform,
        cert_sha256: identity.cert_sha256.clone(),
        one_time_pin: pin.trim().to_owned(),
        listen_port: identity.listen_port,
    };
    let resp = client
        .post(format!("{}/v1/pair", base_url(addr)))
        .header(HEADER_DEVICE_ID, &identity.device_id)
        .header(HEADER_PROTOCOL_VERSION, PROTOCOL_VERSION.to_string())
        .json(&req)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| EngineError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(EngineError::Pairing(text));
    }
    let pair_resp: PairResponse = resp
        .json()
        .await
        .map_err(|e| EngineError::Pairing(e.to_string()))?;

    let peer = TrustedPeer {
        device_id: pair_resp.device_id,
        display_name: pair_resp.display_name,
        platform: pair_resp.platform,
        cert_sha256: pair_resp.cert_sha256,
        auth_token: pair_resp.auth_token,
        auto_accept: pair_resp.auto_accept_enabled,
        save_dir: None,
        last_ip: Some(addr.ip().to_string()),
        last_port: Some(info.port),
        last_seen_at: now_unix_secs(),
    };

    if let Ok(store) = storage.lock() {
        store.upsert_peer(&peer)?;
    }
    Ok(peer)
}

/// Pairs using a `QrPairingPayload` (QR code or `quicktransfer://pair?data=...` URI),
/// trying every candidate IP in priority order with clear diagnostics on timeout.
pub async fn pair_with_payload(
    identity: &LocalIdentity,
    storage: &Arc<Mutex<Storage>>,
    payload: &QrPairingPayload,
) -> Result<TrustedPeer, EngineError> {
    if payload.ip_list.is_empty() {
        return Err(EngineError::Pairing(
            "Connect link contains no LAN IP addresses.".into(),
        ));
    }
    let mut errors = Vec::new();
    for ip_str in &payload.ip_list {
        let Ok(ip) = ip_str.parse() else { continue };
        let addr = SocketAddr::new(ip, payload.port);
        match pair_with_peer(
            identity,
            storage,
            addr,
            &payload.one_time_pin,
            Some(&payload.cert_sha256),
        )
        .await
        {
            Ok(peer) => return Ok(peer),
            Err(e) => errors.push(format!("{addr}: {e}")),
        }
    }
    let detail = if errors.is_empty() {
        "No valid IP addresses found in link.".to_owned()
    } else {
        errors.join(" | ")
    };
    Err(EngineError::Network(format!(
        "Could not reach {} on port {}. Make sure both devices are on the same Wi-Fi/hotspot and Windows Firewall allows TCP {}. Details: {detail}",
        payload.name, payload.port, payload.port
    )))
}

/// Sends a textbook 1-tap pairing request (`POST /v1/pair/request`) and returns
/// `(PairInitResponse, pinned_cert_sha256)` so the caller can show the matching SAS code.
pub async fn request_pair_with_peer(
    identity: &LocalIdentity,
    addr: SocketAddr,
    expected_fingerprint: Option<&str>,
) -> Result<(PairInitResponse, String), EngineError> {
    let (_info, actual_fp) = fetch_peer_info(addr).await?;
    if let Some(exp) = expected_fingerprint {
        if !exp.eq_ignore_ascii_case(&actual_fp) {
            return Err(EngineError::FingerprintMismatch {
                expected: exp.to_owned(),
                actual: actual_fp,
            });
        }
    }
    let (client, _) = build_pinned_http_client(Some(actual_fp.clone()))?;
    let req = PairInitRequest {
        device_id: identity.device_id.clone(),
        display_name: identity.display_name.clone(),
        platform: identity.platform,
        cert_sha256: identity.cert_sha256.clone(),
        listen_port: identity.listen_port,
    };
    let resp = client
        .post(format!("{}/v1/pair/request", base_url(addr)))
        .header(HEADER_DEVICE_ID, &identity.device_id)
        .header(HEADER_PROTOCOL_VERSION, PROTOCOL_VERSION.to_string())
        .json(&req)
        .timeout(Duration::from_secs(6))
        .send()
        .await
        .map_err(|e| EngineError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        return Err(EngineError::Pairing(resp.text().await.unwrap_or_default()));
    }
    let init: PairInitResponse = resp
        .json()
        .await
        .map_err(|e| EngineError::Pairing(e.to_string()))?;
    Ok((init, actual_fp))
}

/// Polls an outgoing 1-tap pairing request; on `Accepted`, stores the pinned `TrustedPeer`.
pub async fn poll_pair_request(
    storage: &Arc<Mutex<Storage>>,
    addr: SocketAddr,
    pinned_fingerprint: &str,
    request_id: &str,
) -> Result<(PairRequestStatus, Option<TrustedPeer>), EngineError> {
    let (client, _) = build_pinned_http_client(Some(pinned_fingerprint.to_owned()))?;
    let resp = client
        .get(format!("{}/v1/pair/request/{request_id}", base_url(addr)))
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .map_err(|e| EngineError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        return Err(EngineError::Pairing(resp.text().await.unwrap_or_default()));
    }
    let status_resp: PairStatusResponse = resp
        .json()
        .await
        .map_err(|e| EngineError::Pairing(e.to_string()))?;

    if status_resp.status == PairRequestStatus::Accepted {
        if let Some(pair_resp) = status_resp.pair_response {
            let peer = TrustedPeer {
                device_id: pair_resp.device_id,
                display_name: pair_resp.display_name,
                platform: pair_resp.platform,
                cert_sha256: pair_resp.cert_sha256,
                auth_token: pair_resp.auth_token,
                auto_accept: pair_resp.auto_accept_enabled,
                save_dir: None,
                last_ip: Some(addr.ip().to_string()),
                last_port: Some(pair_resp.listen_port),
                last_seen_at: now_unix_secs(),
            };
            if let Ok(store) = storage.lock() {
                store.upsert_peer(&peer)?;
            }
            return Ok((PairRequestStatus::Accepted, Some(peer)));
        }
    }
    Ok((status_resp.status, None))
}

/// Sweeps active Wi-Fi/Ethernet `/24` subnets for TCP `port`, probes `/v1/info`, and
/// returns verified `DiscoveredPeer` entries (bypasses multicast/broadcast blocks on hotspots).
pub async fn scan_lan_peers(
    port: u16,
    local_device_id: &str,
) -> Vec<transfer_discovery::DiscoveredPeer> {
    let addrs = transfer_discovery::scan_local_subnets_for_port(port, Duration::from_millis(260)).await;
    let mut found = Vec::new();
    for addr in addrs {
        if let Ok((info, fp)) = fetch_peer_info(addr).await {
            if info.device_id == local_device_id {
                continue;
            }
            found.push(transfer_discovery::DiscoveredPeer {
                device_id: info.device_id,
                display_name: info.display_name,
                platform: info.platform,
                cert_sha256: fp,
                ip: addr.ip(),
                port: info.port,
                protocol_version: info.protocol_version,
                source: "scan".into(),
                last_seen_at: now_unix_secs(),
            });
        }
    }
    found
}

/// Sends an encrypted chat message (or URL) to a paired peer.
/// If the peer is temporarily unreachable, persists it locally as `Queued` for retry!
pub async fn send_chat_message(
    identity: &LocalIdentity,
    storage: &Arc<Mutex<Storage>>,
    peer: &TrustedPeer,
    addr: SocketAddr,
    text: &str,
) -> Result<ChatMessage, EngineError> {
    let kind = if text.trim_start().starts_with("http://")
        || text.trim_start().starts_with("https://")
    {
        ChatMessageKind::Url
    } else {
        ChatMessageKind::Text
    };
    let now = now_unix_secs();
    let msg_id = Uuid::new_v4().to_string();
    let mut local_msg = ChatMessage {
        msg_id: msg_id.clone(),
        peer_id: peer.device_id.clone(),
        peer_name: peer.display_name.clone(),
        direction: TransferDirection::Send,
        kind,
        body: text.to_owned(),
        job_id: None,
        original_filename: None,
        mime_type: None,
        total_bytes: None,
        file_blake3: None,
        vault_path: None,
        delivery_status: MessageDeliveryStatus::Sending,
        is_pinned: false,
        reply_to_msg_id: None,
        created_at: now,
        updated_at: now,
    };
    if let Ok(store) = storage.lock() {
        store.insert_chat_message(&local_msg)?;
    }

    match deliver_chat_payload(identity, peer, addr, &local_msg).await {
        Ok(_) => {
            local_msg.delivery_status = MessageDeliveryStatus::Delivered;
            if let Ok(store) = storage.lock() {
                let _ = store.update_chat_delivery_status(&msg_id, MessageDeliveryStatus::Delivered);
            }
            Ok(local_msg)
        }
        Err(_) => {
            local_msg.delivery_status = MessageDeliveryStatus::Queued;
            if let Ok(store) = storage.lock() {
                let _ = store.update_chat_delivery_status(&msg_id, MessageDeliveryStatus::Queued);
            }
            Ok(local_msg)
        }
    }
}

/// Attempts to deliver any offline-queued chat messages for `peer`. Returns delivered count.
pub async fn flush_queued_messages(
    identity: &LocalIdentity,
    storage: &Arc<Mutex<Storage>>,
    peer: &TrustedPeer,
    addr: SocketAddr,
) -> usize {
    let queued = storage
        .lock()
        .ok()
        .and_then(|s| s.list_queued_messages(&peer.device_id).ok())
        .unwrap_or_default();

    let mut delivered = 0usize;
    for msg in queued {
        if deliver_chat_payload(identity, peer, addr, &msg).await.is_ok() {
            if let Ok(store) = storage.lock() {
                let _ = store.update_chat_delivery_status(&msg.msg_id, MessageDeliveryStatus::Delivered);
            }
            delivered += 1;
        }
    }
    delivered
}

async fn deliver_chat_payload(
    identity: &LocalIdentity,
    peer: &TrustedPeer,
    addr: SocketAddr,
    msg: &ChatMessage,
) -> Result<ChatMessageAck, EngineError> {
    let (client, _) = build_pinned_http_client(Some(peer.cert_sha256.clone()))?;
    let payload = ChatMessageRequest {
        msg_id: msg.msg_id.clone(),
        sender_device_id: identity.device_id.clone(),
        sender_name: identity.display_name.clone(),
        kind: msg.kind,
        body: msg.body.clone(),
        sent_at: msg.created_at,
    };
    let resp = client
        .post(format!("{}/v1/chat/message", base_url(addr)))
        .header(HEADER_DEVICE_ID, &identity.device_id)
        .header(HEADER_AUTH_TOKEN, &peer.auth_token)
        .header(HEADER_PROTOCOL_VERSION, PROTOCOL_VERSION.to_string())
        .json(&payload)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| EngineError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        return Err(EngineError::Remote(resp.text().await.unwrap_or_default()));
    }
    resp.json::<ChatMessageAck>()
        .await
        .map_err(|e| EngineError::Network(e.to_string()))
}

/// Pushes a clipboard item to a paired peer.
pub async fn send_clipboard(
    identity: &LocalIdentity,
    storage: &Arc<Mutex<Storage>>,
    peer: &TrustedPeer,
    addr: SocketAddr,
    payload: &ClipboardPayload,
) -> Result<(), EngineError> {
    let (client, _) = build_pinned_http_client(Some(peer.cert_sha256.clone()))?;
    let resp = client
        .post(format!("{}/v1/clipboard", base_url(addr)))
        .header(HEADER_DEVICE_ID, &identity.device_id)
        .header(HEADER_AUTH_TOKEN, &peer.auth_token)
        .header(HEADER_PROTOCOL_VERSION, PROTOCOL_VERSION.to_string())
        .json(payload)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| EngineError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        return Err(EngineError::Remote(resp.text().await.unwrap_or_default()));
    }
    if let Ok(store) = storage.lock() {
        let _ = store.insert_clipboard_entry(
            &peer.device_id,
            &peer.display_name,
            TransferDirection::Send,
            payload.kind,
            payload.text.as_deref(),
            None,
        );
    }
    Ok(())
}

/// Streams a local file to a paired peer over TLS 1.3 with adaptive chunking,
/// automatic resume from the receiver's chunk bitmap, duplicate skip, and chat bubble creation.
#[allow(clippy::too_many_arguments)]
pub async fn send_file<F>(
    identity: &LocalIdentity,
    storage: &Arc<Mutex<Storage>>,
    peer: &TrustedPeer,
    addr: SocketAddr,
    local_path: &Path,
    rel_path_override: Option<&str>,
    options: SendOptions,
    cancel: CancellationToken,
    mut on_progress: F,
) -> Result<SendFileResult, EngineError>
where
    F: FnMut(TransferProgress) + Send,
{
    let metadata = tokio::fs::metadata(local_path).await?;
    let total_bytes = metadata.len();
    let raw_name = rel_path_override.map(str::to_owned).unwrap_or_else(|| {
        local_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_owned()
    });
    let safe_rel = sanitize_relative_path(&raw_name)?;
    let filename = safe_rel.rsplit('/').next().unwrap_or(&safe_rel).to_owned();

    let path_for_hdr = local_path.to_path_buf();
    let header_blake3 =
        tokio::task::spawn_blocking(move || compute_header_blake3(&path_for_hdr))
            .await
            .map_err(|e| EngineError::Io(std::io::Error::other(e)))??;

    let path_for_full = local_path.to_path_buf();
    let file_blake3 =
        tokio::task::spawn_blocking(move || compute_file_blake3(&path_for_full))
            .await
            .map_err(|e| EngineError::Io(std::io::Error::other(e)))??;

    let chunk_size = options
        .chunk_size_override
        .unwrap_or_else(|| adaptive_chunk_size(total_bytes));
    let client_job_id = Uuid::new_v4().to_string();
    let batch_id = Uuid::new_v4().to_string();

    let (client, _) = build_pinned_http_client(Some(peer.cert_sha256.clone()))?;
    let init_req = TransferInitRequest {
        batch_id: batch_id.clone(),
        sender_device_id: identity.device_id.clone(),
        sender_name: identity.display_name.clone(),
        files: vec![TransferFileRequest {
            job_id: client_job_id.clone(),
            rel_path: safe_rel.clone(),
            total_bytes,
            chunk_size,
            header_blake3: header_blake3.clone(),
            file_blake3: Some(file_blake3.clone()),
            modified_at: None,
            conflict_policy: options.conflict_policy,
        }],
    };

    let init_resp = client
        .post(format!("{}/v1/transfer/init", base_url(addr)))
        .header(HEADER_DEVICE_ID, &identity.device_id)
        .header(HEADER_AUTH_TOKEN, &peer.auth_token)
        .header(HEADER_PROTOCOL_VERSION, PROTOCOL_VERSION.to_string())
        .json(&init_req)
        .send()
        .await
        .map_err(|e| EngineError::Network(format!("Transfer init failed: {e}")))?;

    if !init_resp.status().is_success() {
        return Err(EngineError::Remote(
            init_resp.text().await.unwrap_or_default(),
        ));
    }

    let init_body: TransferInitResponse = init_resp
        .json()
        .await
        .map_err(|e| EngineError::Network(e.to_string()))?;
    let decision = init_body
        .decisions
        .into_iter()
        .next()
        .ok_or_else(|| EngineError::Remote("Receiver returned no file decision.".into()))?;

    let job_id = decision.job_id.clone();
    let msg_id = Uuid::new_v4().to_string();
    let now = now_unix_secs();

    // Persist outbound job & chat bubble in sender's local Vault DB.
    if let Ok(store) = storage.lock() {
        let resume_key =
            compute_resume_key(&identity.device_id, &safe_rel, total_bytes, &header_blake3);
        let _ = store.create_job(&TransferJob {
            job_id: job_id.clone(),
            batch_id,
            resume_key,
            peer_id: peer.device_id.clone(),
            peer_name: peer.display_name.clone(),
            direction: TransferDirection::Send,
            rel_path: safe_rel.clone(),
            local_path: Some(local_path.to_string_lossy().to_string()),
            total_bytes,
            chunk_size: decision.chunk_size,
            header_blake3,
            file_blake3: Some(file_blake3.clone()),
            bytes_verified: decision.verified_bytes,
            conflict_policy: options.conflict_policy,
            status: match decision.status {
                FileInitStatus::Skipped => JobStatus::Skipped,
                FileInitStatus::Rejected => JobStatus::Failed,
                FileInitStatus::Accepted => JobStatus::Active,
            },
            error_message: decision.reason.clone(),
            created_at: now,
            updated_at: now,
        });
        let _ = store.insert_chat_message(&ChatMessage {
            msg_id: msg_id.clone(),
            peer_id: peer.device_id.clone(),
            peer_name: peer.display_name.clone(),
            direction: TransferDirection::Send,
            kind: ChatMessageKind::from_filename(&filename),
            body: filename.clone(),
            job_id: Some(job_id.clone()),
            original_filename: Some(filename),
            mime_type: Some(guess_mime_type(&safe_rel)),
            total_bytes: Some(total_bytes),
            file_blake3: Some(file_blake3.clone()),
            vault_path: Some(local_path.to_string_lossy().to_string()),
            delivery_status: if decision.status == FileInitStatus::Skipped {
                MessageDeliveryStatus::Delivered
            } else {
                MessageDeliveryStatus::Sending
            },
            is_pinned: false,
            reply_to_msg_id: None,
            created_at: now,
            updated_at: now,
        });
    }

    match decision.status {
        FileInitStatus::Rejected => {
            return Err(EngineError::Remote(
                decision
                    .reason
                    .unwrap_or_else(|| "Transfer rejected by receiver.".into()),
            ));
        }
        FileInitStatus::Skipped => {
            return Ok(SendFileResult {
                job_id,
                msg_id,
                rel_path: safe_rel,
                total_bytes,
                resumed_bytes: total_bytes,
                skipped_duplicate: true,
                file_blake3: Some(file_blake3),
            });
        }
        FileInitStatus::Accepted => {}
    }

    let eff_chunk_size = decision.chunk_size;
    let total_chunks = chunk_count(total_bytes, eff_chunk_size);
    let bitmap = match &decision.resume_bitmap {
        Some(encoded) => ChunkBitmap::from_base64(encoded, total_chunks)
            .unwrap_or_else(|_| ChunkBitmap::new(total_chunks)),
        None => ChunkBitmap::new(total_chunks),
    };
    let resumed_bytes = bitmap.bytes_completed(total_bytes, eff_chunk_size);
    let missing = bitmap.missing_indices();

    let mut file = File::open(local_path).await?;
    let started = Instant::now();
    let mut newly_sent: u64 = 0;
    let mut uploaded_chunks: u64 = 0;

    for idx in missing {
        if cancel.is_cancelled() {
            if let Ok(store) = storage.lock() {
                let _ = store.update_job_status(&job_id, JobStatus::Paused, Some("Paused by user."));
            }
            return Err(EngineError::Cancelled);
        }
        if let Some(limit) = options.stop_after_chunks {
            if uploaded_chunks >= limit {
                if let Ok(store) = storage.lock() {
                    let _ = store.update_job_status(
                        &job_id,
                        JobStatus::WaitingNetwork,
                        Some("Interrupted — waiting to resume."),
                    );
                }
                return Err(EngineError::Network("Simulated interruption after chunk limit.".into()));
            }
        }

        let Some((offset, len)) = chunk_range(total_bytes, eff_chunk_size, idx) else {
            continue;
        };
        file.seek(std::io::SeekFrom::Start(offset)).await?;
        let mut buf = vec![0u8; len as usize];
        file.read_exact(&mut buf).await?;
        let chunk_hash = blake3::hash(&buf).to_hex().to_string();

        // Retry transient chunk failures up to 3 times before surfacing an error.
        let mut last_err = None;
        for attempt in 0..3 {
            let resp = client
                .put(format!("{}/v1/transfer/{job_id}/chunk", base_url(addr)))
                .header(HEADER_DEVICE_ID, &identity.device_id)
                .header(HEADER_AUTH_TOKEN, &peer.auth_token)
                .header(HEADER_PROTOCOL_VERSION, PROTOCOL_VERSION.to_string())
                .header(HEADER_FILE_ID, &job_id)
                .header(HEADER_CHUNK_INDEX, idx.to_string())
                .header(HEADER_CHUNK_OFFSET, offset.to_string())
                .header(HEADER_CHUNK_BLAKE3, &chunk_hash)
                .body(buf.clone())
                .send()
                .await;

            match resp {
                Ok(r) if r.status().is_success() => {
                    let _ack: ChunkAck = r
                        .json()
                        .await
                        .map_err(|e| EngineError::Network(e.to_string()))?;
                    last_err = None;
                    break;
                }
                Ok(r) => {
                    last_err = Some(EngineError::Remote(r.text().await.unwrap_or_default()));
                }
                Err(e) => {
                    last_err = Some(EngineError::Network(e.to_string()));
                }
            }
            if attempt < 2 {
                tokio::time::sleep(Duration::from_millis(150 * (attempt + 1) as u64)).await;
            }
        }
        if let Some(e) = last_err {
            if let Ok(store) = storage.lock() {
                let _ = store.update_job_status(&job_id, JobStatus::WaitingNetwork, Some(&e.to_string()));
            }
            return Err(e);
        }

        newly_sent += len;
        uploaded_chunks += 1;

        if let Some(cap_bps) = options.bandwidth_cap_bps {
            if cap_bps > 0 {
                let expected = Duration::from_secs_f64(newly_sent as f64 / cap_bps as f64);
                let elapsed = started.elapsed();
                if expected > elapsed {
                    tokio::time::sleep(expected - elapsed).await;
                }
            }
        }

        let elapsed_secs = started.elapsed().as_secs_f64().max(0.001);
        on_progress(TransferProgress {
            job_id: job_id.clone(),
            rel_path: safe_rel.clone(),
            bytes_sent: resumed_bytes + newly_sent,
            total_bytes,
            bytes_per_sec: newly_sent as f64 / elapsed_secs,
            resumed_bytes,
        });
    }

    // Commit and verify full-file BLAKE3 on receiver.
    let commit_resp = client
        .post(format!("{}/v1/transfer/{job_id}/commit", base_url(addr)))
        .header(HEADER_DEVICE_ID, &identity.device_id)
        .header(HEADER_AUTH_TOKEN, &peer.auth_token)
        .header(HEADER_PROTOCOL_VERSION, PROTOCOL_VERSION.to_string())
        .json(&CommitRequest {
            file_blake3: file_blake3.clone(),
        })
        .send()
        .await
        .map_err(|e| EngineError::Network(format!("Commit failed: {e}")))?;

    if !commit_resp.status().is_success() {
        return Err(EngineError::Remote(
            commit_resp.text().await.unwrap_or_default(),
        ));
    }
    let committed: CommitResponse = commit_resp
        .json()
        .await
        .map_err(|e| EngineError::Network(e.to_string()))?;

    if let Ok(store) = storage.lock() {
        let local_str = local_path.to_string_lossy().to_string();
        let _ = store.mark_job_done(&job_id, &safe_rel, &local_str, &committed.file_blake3, total_bytes);
        let _ = store.update_chat_delivery_status(&msg_id, MessageDeliveryStatus::Delivered);
    }

    Ok(SendFileResult {
        job_id,
        msg_id,
        rel_path: safe_rel,
        total_bytes,
        resumed_bytes,
        skipped_duplicate: false,
        file_blake3: Some(committed.file_blake3),
    })
}

/// Summary returned when sending an entire folder (small-file bundling + resumable large files).
#[derive(Debug, Clone, Default)]
pub struct SendDirectorySummary {
    pub total_files: usize,
    pub bundled_received: usize,
    pub bundled_skipped: usize,
    pub large_files_sent: usize,
    pub large_files_skipped: usize,
    pub failed_files: usize,
}

/// Sends a batch of small files in a single `QTBUNDL1` TLS 1.3 stream (`POST /v1/transfer/bundle`).
pub async fn send_small_file_bundle(
    identity: &LocalIdentity,
    peer: &TrustedPeer,
    addr: SocketAddr,
    entries: &[(std::path::PathBuf, String)],
) -> Result<BundleTransferResponse, EngineError> {
    let owned = entries.to_vec();
    let payload = tokio::task::spawn_blocking(move || encode_bundle(&owned))
        .await
        .map_err(|e| EngineError::Io(std::io::Error::other(e)))??;

    let (client, _) = build_pinned_http_client(Some(peer.cert_sha256.clone()))?;
    let resp = client
        .post(format!("{}/v1/transfer/bundle", base_url(addr)))
        .header(HEADER_DEVICE_ID, &identity.device_id)
        .header(HEADER_AUTH_TOKEN, &peer.auth_token)
        .header(HEADER_PROTOCOL_VERSION, PROTOCOL_VERSION.to_string())
        .header("content-type", "application/octet-stream")
        .body(payload)
        .send()
        .await
        .map_err(|e| EngineError::Network(format!("Bundle transfer failed: {e}")))?;

    if !resp.status().is_success() {
        return Err(EngineError::Remote(resp.text().await.unwrap_or_default()));
    }
    resp.json::<BundleTransferResponse>()
        .await
        .map_err(|e| EngineError::Network(e.to_string()))
}

/// Sends a whole directory cleanly:
/// - Files `< 256 KiB` are batched into high-speed `QTBUNDL1` bundle streams (up to 64 MiB each).
/// - Files `>= 256 KiB` use the crash-safe adaptive chunked resumable engine.
#[allow(clippy::too_many_arguments)]
pub async fn send_directory<F>(
    identity: &LocalIdentity,
    storage: &Arc<Mutex<Storage>>,
    peer: &TrustedPeer,
    addr: SocketAddr,
    dir_path: &Path,
    options: SendOptions,
    cancel: CancellationToken,
    mut on_progress: F,
) -> Result<SendDirectorySummary, EngineError>
where
    F: FnMut(TransferProgress) + Send,
{
    let all_files = collect_directory_files(dir_path)?;
    let mut summary = SendDirectorySummary {
        total_files: all_files.len(),
        ..Default::default()
    };

    let mut small_batch: Vec<(std::path::PathBuf, String)> = Vec::new();
    let mut small_batch_bytes: u64 = 0;
    let mut large_files: Vec<(std::path::PathBuf, String)> = Vec::new();

    for (path, rel) in all_files {
        let len = tokio::fs::metadata(&path).await?.len();
        if len < SMALL_FILE_BUNDLE_THRESHOLD_BYTES {
            if !small_batch.is_empty() && small_batch_bytes + len > MAX_BUNDLE_PAYLOAD_BYTES {
                match send_small_file_bundle(identity, peer, addr, &small_batch).await {
                    Ok(res) => {
                        summary.bundled_received += res.received_count;
                        summary.bundled_skipped += res.skipped_count;
                        summary.failed_files += res.rejected_count;
                    }
                    Err(_) => summary.failed_files += small_batch.len(),
                }
                small_batch.clear();
                small_batch_bytes = 0;
            }
            small_batch_bytes += len;
            small_batch.push((path, rel));
        } else {
            large_files.push((path, rel));
        }
    }

    if !small_batch.is_empty() {
        let res = send_small_file_bundle(identity, peer, addr, &small_batch).await?;
        summary.bundled_received += res.received_count;
        summary.bundled_skipped += res.skipped_count;
        summary.failed_files += res.rejected_count;
    }

    for (path, rel) in large_files {
        match send_file(
            identity,
            storage,
            peer,
            addr,
            &path,
            Some(&rel),
            options.clone(),
            cancel.clone(),
            &mut on_progress,
        )
        .await
        {
            Ok(res) if res.skipped_duplicate => summary.large_files_skipped += 1,
            Ok(_) => summary.large_files_sent += 1,
            Err(EngineError::Cancelled) => return Err(EngineError::Cancelled),
            Err(_) => summary.failed_files += 1,
        }
    }

    Ok(summary)
}
