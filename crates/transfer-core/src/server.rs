//! HTTPS (TLS 1.3) Axum server implementing pairing, resumable chunk transfers,
//! Vault commits, device-to-device chat messages, and clipboard push.

use crate::bundle::decode_bundle;
use crate::error::EngineError;
use crate::identity::build_server_tls_config;
use crate::pairing::PairingManager;
use crate::vault::{compute_file_blake3, guess_mime_type, write_chunk_at_offset, Vault};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path as AxumPath, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as ConnBuilder;
use hyper_util::service::TowerToHyperService;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tokio_rustls::TlsAcceptor;
use tokio_util::sync::CancellationToken;
use transfer_protocol::constants::{
    HEADER_AUTH_TOKEN, HEADER_CHUNK_BLAKE3, HEADER_CHUNK_INDEX, HEADER_CHUNK_OFFSET,
    HEADER_DEVICE_ID, PROTOCOL_VERSION,
};
use transfer_protocol::{
    adaptive_chunk_size, chunk_range, compute_resume_key, sanitize_relative_path, BundleFileEntry,
    BundleTransferResponse, CancelRequest, Capability, ChatMessageAck, ChatMessageKind,
    ChatMessageRequest, ChunkAck, ClipboardPayload, CommitRequest, CommitResponse, ConflictPolicy,
    DeviceInfo, ErrorResponse, FileInitDecision, FileInitStatus, HealthResponse, PairInitRequest,
    PairInitResponse, PairRequest, PairRequestStatus, PairResponse, PendingPairRequestView,
    TransferInitRequest, TransferInitResponse,
};
use transfer_storage::{
    now_unix_secs, ChatMessage, JobStatus, LocalIdentity, MessageDeliveryStatus, Storage,
    TransferDirection, TransferJob, TrustedPeer,
};
use uuid::Uuid;

/// Live events emitted by the engine server for CLI / Desktop / Android UIs.
#[derive(Debug, Clone)]
pub enum EngineEvent {
    PeerPaired {
        peer: TrustedPeer,
    },
    PairRequestReceived {
        request: PendingPairRequestView,
    },
    ChatMessageReceived {
        message: ChatMessage,
    },
    TransferProgress {
        job_id: String,
        peer_id: String,
        rel_path: String,
        verified_bytes: u64,
        total_bytes: u64,
    },
    TransferCompleted {
        job_id: String,
        msg_id: Option<String>,
        peer_id: String,
        rel_path: String,
        vault_path: String,
        total_bytes: u64,
    },
    ClipboardReceived {
        peer_name: String,
        kind: transfer_protocol::ClipboardKind,
        preview: String,
    },
}

/// Shared state passed to every Axum route handler.
#[derive(Debug, Clone)]
pub struct ServerState {
    pub identity: LocalIdentity,
    pub bound_port: u16,
    pub storage: Arc<Mutex<Storage>>,
    pub vault: Vault,
    pub pairing: PairingManager,
    pub events: broadcast::Sender<EngineEvent>,
    pub default_auto_accept: bool,
}

fn api_error(
    status: StatusCode,
    code: &str,
    message: impl Into<String>,
    hint: Option<&str>,
) -> Response {
    (status, Json(ErrorResponse::new(code, message, hint))).into_response()
}

fn header_str(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Injected TCP remote IP so pairing endpoints remember the peer's real Wi-Fi/Hotspot IP.
#[derive(Debug, Clone, Copy)]
pub struct PeerRemoteIp(pub IpAddr);

/// Generates a cryptographically random 256-bit hex auth token issued during TLS pairing.
pub(crate) fn generate_auth_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Constant-time token equality check preventing timing leaks on public Wi-Fi.
fn verify_peer_auth_token(peer: &TrustedPeer, headers: &HeaderMap) -> bool {
    if peer.auth_token.is_empty() {
        return false;
    }
    let Some(provided) = header_str(headers, HEADER_AUTH_TOKEN) else {
        return false;
    };
    let a = blake3::hash(peer.auth_token.as_bytes());
    let b = blake3::hash(provided.as_bytes());
    // Constant-time comparison via `blake3::Hash::eq` (uses constant_time_eq internally).
    a == b
}

/// Resolves and authenticates a paired peer from `X-Device-Id` + `X-Auth-Token`.
#[allow(clippy::result_large_err)]
fn authenticate_peer(
    state: &ServerState,
    headers: &HeaderMap,
    fallback_device_id: Option<&str>,
) -> Result<TrustedPeer, Response> {
    let device_id = header_str(headers, HEADER_DEVICE_ID)
        .or_else(|| fallback_device_id.map(str::to_owned))
        .ok_or_else(|| {
            api_error(
                StatusCode::UNAUTHORIZED,
                "MISSING_DEVICE_ID",
                "Missing X-Device-Id header.",
                None,
            )
        })?;
    let peer = {
        let storage = state.storage.lock().map_err(|_| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_LOCK",
                "Local database is temporarily busy.",
                None,
            )
        })?;
        storage.get_peer(&device_id).ok().flatten()
    };
    let Some(peer) = peer else {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "UNTRUSTED_PEER",
            "Pair this device before communicating.",
            Some("Connect both devices with a 6-digit code or QR link first."),
        ));
    };
    if !verify_peer_auth_token(&peer, headers) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "INVALID_AUTH_TOKEN",
            "Missing or invalid peer authentication token.",
            Some("Re-pair these devices to refresh their encrypted trust token."),
        ));
    }
    Ok(peer)
}

/// Builds the Axum router with all `/v1/*` QuickTransfer endpoints.
pub fn build_router(state: ServerState) -> Router {
    Router::new()
        .route("/v1/health", get(handle_health))
        .route("/v1/info", get(handle_info))
        .route("/v1/pair", post(handle_pair))
        .route("/v1/pair/request", post(handle_pair_request))
        .route("/v1/pair/request/:request_id", get(handle_pair_status))
        .route("/v1/transfer/init", post(handle_transfer_init))
        .route(
            "/v1/transfer/bundle",
            post(handle_transfer_bundle).layer(DefaultBodyLimit::max(68 * 1024 * 1024)),
        )
        .route(
            "/v1/transfer/:job_id/chunk",
            put(handle_upload_chunk).layer(DefaultBodyLimit::max(32 * 1024 * 1024)),
        )
        .route("/v1/transfer/:job_id/commit", post(handle_commit))
        .route("/v1/transfer/:job_id/cancel", post(handle_cancel))
        .route("/v1/chat/message", post(handle_chat_message))
        .route("/v1/clipboard", post(handle_clipboard))
        .with_state(state)
}

/// Binds a TCP listener (falling back to ephemeral port `0` if preferred port is taken)
/// and runs the TLS 1.3 Axum server until `cancel` is triggered.
pub async fn start_https_server(
    preferred_port: u16,
    state_factory: impl FnOnce(u16) -> ServerState,
    cancel: CancellationToken,
) -> Result<(SocketAddr, tokio::task::JoinHandle<()>), EngineError> {
    let listener = match TcpListener::bind(("0.0.0.0", preferred_port)).await {
        Ok(l) => l,
        Err(_) if preferred_port != 0 => TcpListener::bind(("0.0.0.0", 0)).await?,
        Err(e) => return Err(EngineError::Io(e)),
    };
    let local_addr = listener.local_addr()?;
    let state = state_factory(local_addr.port());
    let tls_config = build_server_tls_config(&state.identity)?;
    let acceptor = TlsAcceptor::from(tls_config);
    let router = build_router(state);

    let handle = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = cancel.cancelled() => break,
                accepted = listener.accept() => {
                    let Ok((stream, remote_addr)) = accepted else { continue };
                    let _ = stream.set_nodelay(true);
                    let acceptor = acceptor.clone();
                    let router = router
                        .clone()
                        .layer(axum::Extension(PeerRemoteIp(remote_addr.ip())));
                    tokio::spawn(async move {
                        let Ok(tls_stream) = acceptor.accept(stream).await else { return };
                        let io = TokioIo::new(tls_stream);
                        let svc = TowerToHyperService::new(router);
                        let _ = ConnBuilder::new(TokioExecutor::new())
                            .serve_connection(io, svc)
                            .await;
                    });
                }
            }
        }
    });

    Ok((local_addr, handle))
}

async fn handle_health(State(state): State<ServerState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        ok: true,
        device_id: state.identity.device_id,
        protocol_version: PROTOCOL_VERSION,
    })
}

async fn handle_info(State(state): State<ServerState>) -> Json<DeviceInfo> {
    Json(DeviceInfo {
        device_id: state.identity.device_id,
        display_name: state.identity.display_name,
        platform: state.identity.platform,
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        protocol_version: PROTOCOL_VERSION,
        capabilities: vec![
            Capability::ChunkResume,
            Capability::DeltaSkip,
            Capability::BundleStream,
            Capability::Clipboard,
            Capability::ChatMessages,
            Capability::VaultStorage,
        ],
        cert_sha256: state.identity.cert_sha256,
        port: state.bound_port,
    })
}

async fn handle_pair(
    State(state): State<ServerState>,
    remote_ip: Option<axum::Extension<PeerRemoteIp>>,
    Json(req): Json<PairRequest>,
) -> Response {
    if let Err(reason) = state.pairing.verify_and_consume(&req.one_time_pin) {
        return api_error(
            StatusCode::UNAUTHORIZED,
            "INVALID_PIN",
            reason,
            Some("Generate a fresh QR/PIN on the receiving device and try again."),
        );
    }
    if req.device_id.trim().is_empty() || req.cert_sha256.trim().is_empty() {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_PAIR_REQUEST",
            "Missing device ID or certificate fingerprint.",
            None,
        );
    }

    let auth_token = generate_auth_token();
    let peer = TrustedPeer {
        device_id: req.device_id,
        display_name: req.display_name,
        platform: req.platform,
        cert_sha256: req.cert_sha256,
        auth_token: auth_token.clone(),
        auto_accept: state.default_auto_accept,
        save_dir: None,
        last_ip: remote_ip.map(|ext| ext.0 .0.to_string()),
        last_port: Some(req.listen_port),
        last_seen_at: now_unix_secs(),
    };

    {
        let Ok(storage) = state.storage.lock() else {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_LOCK",
                "Local database is temporarily busy.",
                None,
            );
        };
        if let Err(e) = storage.upsert_peer(&peer) {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_ERROR",
                e.to_string(),
                None,
            );
        }
    }

    let _ = state.events.send(EngineEvent::PeerPaired { peer: peer.clone() });

    (
        StatusCode::OK,
        Json(PairResponse {
            accepted: true,
            device_id: state.identity.device_id,
            display_name: state.identity.display_name,
            platform: state.identity.platform,
            cert_sha256: state.identity.cert_sha256,
            listen_port: state.bound_port,
            auto_accept_enabled: peer.auto_accept,
            auth_token,
        }),
    )
        .into_response()
}

async fn handle_pair_request(
    State(state): State<ServerState>,
    remote_ip: Option<axum::Extension<PeerRemoteIp>>,
    Json(req): Json<PairInitRequest>,
) -> Response {
    if req.device_id.trim().is_empty() || req.cert_sha256.trim().is_empty() {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_PAIR_REQUEST",
            "Missing device ID or certificate fingerprint.",
            None,
        );
    }
    let ip = remote_ip.map(|ext| ext.0 .0);
    match state
        .pairing
        .submit_request(&state.identity.cert_sha256, req, ip)
    {
        Ok(view) => {
            let _ = state.events.send(EngineEvent::PairRequestReceived {
                request: view.clone(),
            });
            (
                StatusCode::OK,
                Json(PairInitResponse {
                    request_id: view.request_id,
                    sas_code: view.sas_code,
                    status: PairRequestStatus::Pending,
                }),
            )
                .into_response()
        }
        Err(reason) => api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "PAIR_BUSY",
            reason,
            Some("Wait a few seconds and try connecting again."),
        ),
    }
}

async fn handle_pair_status(
    State(state): State<ServerState>,
    AxumPath(request_id): AxumPath<String>,
) -> Response {
    let status = state.pairing.poll_status(&request_id);
    (StatusCode::OK, Json(status)).into_response()
}

async fn handle_transfer_init(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<TransferInitRequest>,
) -> Response {
    let peer = match authenticate_peer(&state, &headers, Some(&req.sender_device_id)) {
        Ok(p) => p,
        Err(resp) => return resp,
    };

    let free_space_bytes = state.vault.available_space_bytes().ok();
    let total_requested: u64 = req.files.iter().map(|f| f.total_bytes).sum();
    if let Err(e) = state.vault.ensure_free_space(total_requested) {
        return api_error(
            StatusCode::INSUFFICIENT_STORAGE,
            "DISK_FULL",
            e.to_string(),
            Some("Free disk space or export/move large files out of the QuickTransfer Vault."),
        );
    }

    let mut decisions = Vec::with_capacity(req.files.len());
    for file in req.files {
        let safe_rel = match sanitize_relative_path(&file.rel_path) {
            Ok(p) => p,
            Err(e) => {
                decisions.push(FileInitDecision {
                    client_job_id: file.job_id,
                    job_id: String::new(),
                    status: FileInitStatus::Rejected,
                    chunk_size: file.chunk_size,
                    resume_bitmap: None,
                    verified_bytes: 0,
                    reason: Some(e.to_string()),
                });
                continue;
            }
        };

        let chunk_size = if file.chunk_size > 0 {
            file.chunk_size
        } else {
            adaptive_chunk_size(file.total_bytes)
        };
        let resume_key = compute_resume_key(
            &req.sender_device_id,
            &safe_rel,
            file.total_bytes,
            &file.header_blake3,
        );

        let decision = {
            let Ok(storage) = state.storage.lock() else {
                return api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "STORAGE_LOCK",
                    "Local database is temporarily busy.",
                    None,
                );
            };

            // 1. Check for exact resumable interrupted job!
            if let Ok(Some(existing)) =
                storage.find_resumable_job(&resume_key, TransferDirection::Recv)
            {
                let part_path = state.vault.staging_part_path(&existing.job_id);
                let part_valid = part_path
                    .metadata()
                    .map(|m| m.len() == file.total_bytes)
                    .unwrap_or(false);

                if part_valid {
                    let bitmap = storage
                        .load_chunk_bitmap(&existing.job_id, file.total_bytes, existing.chunk_size)
                        .unwrap_or_else(|_| transfer_protocol::ChunkBitmap::new(0));
                    let verified_bytes = bitmap.bytes_completed(file.total_bytes, existing.chunk_size);
                    let _ = storage.update_job_status(&existing.job_id, JobStatus::Active, None);
                    decisions.push(FileInitDecision {
                        client_job_id: file.job_id,
                        job_id: existing.job_id,
                        status: FileInitStatus::Accepted,
                        chunk_size: existing.chunk_size,
                        resume_bitmap: Some(bitmap.to_base64()),
                        verified_bytes,
                        reason: Some("Resuming interrupted transfer".into()),
                    });
                    continue;
                }
            }

            // 2. Duplicate / delta skip if an identical verified file already exists in Vault.
            let already_done = storage
                .list_jobs(500)
                .ok()
                .and_then(|jobs| {
                    jobs.into_iter().find(|j| {
                        j.direction == TransferDirection::Recv
                            && j.status == JobStatus::Done
                            && j.resume_key == resume_key
                            && file
                                .file_blake3
                                .as_deref()
                                .map(|h| j.file_blake3.as_deref() == Some(h))
                                .unwrap_or(true)
                            && j.local_path
                                .as_deref()
                                .map(|p| std::path::Path::new(p).exists())
                                .unwrap_or(false)
                    })
                });

            if let Some(done_job) = already_done {
                let msg_id = Uuid::new_v4().to_string();
                let filename = safe_rel.rsplit('/').next().unwrap_or(&safe_rel).to_owned();
                let now = now_unix_secs();
                let _ = storage.insert_chat_message(&ChatMessage {
                    msg_id,
                    peer_id: peer.device_id.clone(),
                    peer_name: peer.display_name.clone(),
                    direction: TransferDirection::Recv,
                    kind: ChatMessageKind::from_filename(&filename),
                    body: filename.clone(),
                    job_id: Some(done_job.job_id),
                    original_filename: Some(filename.clone()),
                    mime_type: Some(guess_mime_type(&filename)),
                    total_bytes: Some(file.total_bytes),
                    file_blake3: done_job.file_blake3.clone(),
                    vault_path: done_job.local_path,
                    delivery_status: MessageDeliveryStatus::Delivered,
                    is_pinned: false,
                    reply_to_msg_id: None,
                    created_at: now,
                    updated_at: now,
                });
                FileInitDecision {
                    client_job_id: file.job_id.clone(),
                    job_id: file.job_id,
                    status: FileInitStatus::Skipped,
                    chunk_size,
                    resume_bitmap: None,
                    verified_bytes: file.total_bytes,
                    reason: Some("Identical file already stored in QuickTransfer Vault.".into()),
                }
            } else {
                // 3. Allocate fresh staging .part file + job row + chat attachment bubble.
                if let Err(e) = state.vault.prepare_staging_file(&file.job_id, file.total_bytes) {
                    return api_error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "STAGING_ERROR",
                        e.to_string(),
                        None,
                    );
                }
                let now = now_unix_secs();
                let job = TransferJob {
                    job_id: file.job_id.clone(),
                    batch_id: req.batch_id.clone(),
                    resume_key,
                    peer_id: peer.device_id.clone(),
                    peer_name: peer.display_name.clone(),
                    direction: TransferDirection::Recv,
                    rel_path: safe_rel.clone(),
                    local_path: None,
                    total_bytes: file.total_bytes,
                    chunk_size,
                    header_blake3: file.header_blake3,
                    file_blake3: file.file_blake3,
                    bytes_verified: 0,
                    conflict_policy: file.conflict_policy,
                    status: JobStatus::Active,
                    error_message: None,
                    created_at: now,
                    updated_at: now,
                };
                if let Err(e) = storage.create_job(&job) {
                    return api_error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "STORAGE_ERROR",
                        e.to_string(),
                        None,
                    );
                }
                let filename = safe_rel.rsplit('/').next().unwrap_or(&safe_rel).to_owned();
                let _ = storage.insert_chat_message(&ChatMessage {
                    msg_id: Uuid::new_v4().to_string(),
                    peer_id: peer.device_id.clone(),
                    peer_name: peer.display_name.clone(),
                    direction: TransferDirection::Recv,
                    kind: ChatMessageKind::from_filename(&filename),
                    body: filename.clone(),
                    job_id: Some(file.job_id.clone()),
                    original_filename: Some(filename.clone()),
                    mime_type: Some(guess_mime_type(&filename)),
                    total_bytes: Some(file.total_bytes),
                    file_blake3: None,
                    vault_path: None,
                    delivery_status: MessageDeliveryStatus::Sending,
                    is_pinned: false,
                    reply_to_msg_id: None,
                    created_at: now,
                    updated_at: now,
                });

                FileInitDecision {
                    client_job_id: file.job_id.clone(),
                    job_id: file.job_id,
                    status: FileInitStatus::Accepted,
                    chunk_size,
                    resume_bitmap: None,
                    verified_bytes: 0,
                    reason: None,
                }
            }
        };

        decisions.push(decision);
    }

    (
        StatusCode::OK,
        Json(TransferInitResponse {
            batch_id: req.batch_id,
            accepted: true,
            decisions,
            free_space_bytes,
        }),
    )
        .into_response()
}

async fn handle_transfer_bundle(
    State(state): State<ServerState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let peer = match authenticate_peer(&state, &headers, None) {
        Ok(p) => p,
        Err(resp) => return resp,
    };

    let decoded = match tokio::task::spawn_blocking(move || decode_bundle(&body)).await {
        Ok(Ok(files)) => files,
        Ok(Err(e)) => {
            return api_error(
                StatusCode::BAD_REQUEST,
                "INVALID_BUNDLE",
                e.to_string(),
                Some("Retry sending the folder; corrupted bundle data was rejected safely."),
            );
        }
        Err(_) => {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "BUNDLE_DECODE_PANIC",
                "Failed to decode incoming bundle.",
                None,
            );
        }
    };

    let total_needed: u64 = decoded.iter().map(|f| f.data.len() as u64).sum();
    if let Err(e) = state.vault.ensure_free_space(total_needed) {
        return api_error(StatusCode::INSUFFICIENT_STORAGE, "DISK_FULL", e.to_string(), None);
    }

    let batch_id = Uuid::new_v4().to_string();
    let mut entries = Vec::with_capacity(decoded.len());
    let mut received_count = 0usize;
    let mut skipped_count = 0usize;
    let mut rejected_count = 0usize;

    for file in decoded {
        let total_bytes = file.data.len() as u64;
        let msg_id = Uuid::new_v4().to_string();
        let job_id = Uuid::new_v4().to_string();
        let dest_path = match state
            .vault
            .allocate_media_path(&peer.device_id, &msg_id, &file.rel_path)
        {
            Ok(p) => p,
            Err(e) => {
                rejected_count += 1;
                entries.push(BundleFileEntry {
                    rel_path: file.rel_path,
                    status: FileInitStatus::Rejected,
                    total_bytes,
                    file_blake3: None,
                    reason: Some(e.to_string()),
                });
                continue;
            }
        };

        let header_hash = blake3::hash(&file.data).to_hex().to_string();
        let resume_key = compute_resume_key(&peer.device_id, &file.rel_path, total_bytes, &header_hash);

        // Check if an identical verified file already exists in Vault.
        let existing_dup = state.storage.lock().ok().and_then(|store| {
            store.list_jobs(500).ok().and_then(|jobs| {
                jobs.into_iter().find(|j| {
                    j.direction == TransferDirection::Recv
                        && j.status == JobStatus::Done
                        && j.file_blake3.as_deref() == Some(file.blake3_hex.as_str())
                        && j.rel_path == file.rel_path
                        && j.local_path
                            .as_deref()
                            .map(|p| std::path::Path::new(p).exists())
                            .unwrap_or(false)
                })
            })
        });

        if existing_dup.is_some() {
            skipped_count += 1;
            entries.push(BundleFileEntry {
                rel_path: file.rel_path,
                status: FileInitStatus::Skipped,
                total_bytes,
                file_blake3: Some(file.blake3_hex),
                reason: Some("Already stored in Vault.".into()),
            });
            continue;
        }

        // Write via temp file inside staging then rename atomically into Vault media.
        let part_path = state.vault.staging_part_path(&job_id);
        let write_ok = std::fs::write(&part_path, &file.data).is_ok()
            && state.vault.commit_part_to_media(&part_path, &dest_path).is_ok();
        if !write_ok {
            let _ = std::fs::remove_file(&part_path);
            rejected_count += 1;
            entries.push(BundleFileEntry {
                rel_path: file.rel_path,
                status: FileInitStatus::Rejected,
                total_bytes,
                file_blake3: None,
                reason: Some("Failed to write file into QuickTransfer Vault.".into()),
            });
            continue;
        }

        let dest_str = dest_path.to_string_lossy().to_string();
        let filename = file
            .rel_path
            .rsplit('/')
            .next()
            .unwrap_or(&file.rel_path)
            .to_owned();
        let now = now_unix_secs();

        if let Ok(storage) = state.storage.lock() {
            let _ = storage.create_job(&TransferJob {
                job_id: job_id.clone(),
                batch_id: batch_id.clone(),
                resume_key,
                peer_id: peer.device_id.clone(),
                peer_name: peer.display_name.clone(),
                direction: TransferDirection::Recv,
                rel_path: file.rel_path.clone(),
                local_path: Some(dest_str.clone()),
                total_bytes,
                chunk_size: total_bytes.max(1),
                header_blake3: header_hash,
                file_blake3: Some(file.blake3_hex.clone()),
                bytes_verified: total_bytes,
                conflict_policy: ConflictPolicy::AutoRename,
                status: JobStatus::Done,
                error_message: None,
                created_at: now,
                updated_at: now,
            });
            let _ = storage.insert_chat_message(&ChatMessage {
                msg_id: msg_id.clone(),
                peer_id: peer.device_id.clone(),
                peer_name: peer.display_name.clone(),
                direction: TransferDirection::Recv,
                kind: ChatMessageKind::from_filename(&filename),
                body: file.rel_path.clone(),
                job_id: Some(job_id.clone()),
                original_filename: Some(filename.clone()),
                mime_type: Some(guess_mime_type(&filename)),
                total_bytes: Some(total_bytes),
                file_blake3: Some(file.blake3_hex.clone()),
                vault_path: Some(dest_str.clone()),
                delivery_status: MessageDeliveryStatus::Delivered,
                is_pinned: false,
                reply_to_msg_id: None,
                created_at: now,
                updated_at: now,
            });
        }

        let _ = state.events.send(EngineEvent::TransferCompleted {
            job_id,
            msg_id: Some(msg_id),
            peer_id: peer.device_id.clone(),
            rel_path: file.rel_path.clone(),
            vault_path: dest_str,
            total_bytes,
        });

        received_count += 1;
        entries.push(BundleFileEntry {
            rel_path: file.rel_path,
            status: FileInitStatus::Accepted,
            total_bytes,
            file_blake3: Some(file.blake3_hex),
            reason: None,
        });
    }

    (
        StatusCode::OK,
        Json(BundleTransferResponse {
            batch_id,
            received_count,
            skipped_count,
            rejected_count,
            files: entries,
        }),
    )
        .into_response()
}

async fn handle_upload_chunk(
    State(state): State<ServerState>,
    AxumPath(job_id): AxumPath<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(resp) = authenticate_peer(&state, &headers, None) {
        return resp;
    }
    let Some(chunk_index) = header_str(&headers, HEADER_CHUNK_INDEX).and_then(|s| s.parse::<u64>().ok()) else {
        return api_error(
            StatusCode::BAD_REQUEST,
            "MISSING_CHUNK_INDEX",
            "Missing or invalid X-Chunk-Index header.",
            None,
        );
    };
    let Some(expected_hash) = header_str(&headers, HEADER_CHUNK_BLAKE3) else {
        return api_error(
            StatusCode::BAD_REQUEST,
            "MISSING_CHUNK_HASH",
            "Missing X-Chunk-Blake3 header.",
            None,
        );
    };

    let job = {
        let Ok(storage) = state.storage.lock() else {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_LOCK",
                "Local database is temporarily busy.",
                None,
            );
        };
        storage.get_job(&job_id).ok().flatten()
    };
    let Some(job) = job else {
        return api_error(
            StatusCode::NOT_FOUND,
            "JOB_NOT_FOUND",
            format!("Transfer job '{job_id}' does not exist."),
            None,
        );
    };

    let Some((expected_offset, expected_len)) =
        chunk_range(job.total_bytes, job.chunk_size, chunk_index)
    else {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_CHUNK_INDEX",
            format!("Chunk index {chunk_index} is out of bounds."),
            None,
        );
    };

    if let Some(hdr_offset) =
        header_str(&headers, HEADER_CHUNK_OFFSET).and_then(|s| s.parse::<u64>().ok())
    {
        if hdr_offset != expected_offset {
            return api_error(
                StatusCode::BAD_REQUEST,
                "INVALID_CHUNK_OFFSET",
                "Chunk offset does not match index * chunk_size.",
                None,
            );
        }
    }

    if body.len() as u64 != expected_len {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_CHUNK_LENGTH",
            format!(
                "Chunk {chunk_index} length mismatch: expected {expected_len} bytes, got {}.",
                body.len()
            ),
            None,
        );
    }

    let actual_hash = blake3::hash(&body).to_hex().to_string();
    if !actual_hash.eq_ignore_ascii_case(&expected_hash) {
        return api_error(
            StatusCode::BAD_REQUEST,
            "CHUNK_HASH_MISMATCH",
            format!("Chunk {chunk_index} failed BLAKE3 integrity verification."),
            Some("Sender will retry this chunk automatically."),
        );
    }

    // Write bytes to pre-allocated staging .part file on blocking pool.
    let part_path = state.vault.staging_part_path(&job_id);
    let write_res = tokio::task::spawn_blocking(move || {
        write_chunk_at_offset(&part_path, expected_offset, &body)
    })
    .await;
    if !matches!(write_res, Ok(Ok(()))) {
        return api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "CHUNK_WRITE_FAILED",
            "Failed to write chunk to Vault staging file.",
            Some("Check disk space and permissions on the QuickTransfer Vault folder."),
        );
    }

    let (inserted, verified_bytes) = {
        let Ok(storage) = state.storage.lock() else {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_LOCK",
                "Local database is temporarily busy.",
                None,
            );
        };
        let inserted = match storage.record_verified_chunk(&job_id, chunk_index, &actual_hash, expected_len) {
            Ok(v) => v,
            Err(e) => {
                return api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "STORAGE_ERROR",
                    e.to_string(),
                    None,
                );
            }
        };
        let vb = storage
            .get_job(&job_id)
            .ok()
            .flatten()
            .map(|j| j.bytes_verified)
            .unwrap_or(0);
        (inserted, vb)
    };

    let _ = state.events.send(EngineEvent::TransferProgress {
        job_id: job_id.clone(),
        peer_id: job.peer_id,
        rel_path: job.rel_path,
        verified_bytes,
        total_bytes: job.total_bytes,
    });

    (
        StatusCode::OK,
        Json(ChunkAck {
            job_id,
            chunk_index,
            verified_hash: actual_hash,
            verified_bytes,
            already_verified: !inserted,
        }),
    )
        .into_response()
}

async fn handle_commit(
    State(state): State<ServerState>,
    AxumPath(job_id): AxumPath<String>,
    headers: HeaderMap,
    Json(req): Json<CommitRequest>,
) -> Response {
    if let Err(resp) = authenticate_peer(&state, &headers, None) {
        return resp;
    }
    let (job, msg_id) = {
        let Ok(storage) = state.storage.lock() else {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_LOCK",
                "Local database is temporarily busy.",
                None,
            );
        };
        let job = storage.get_job(&job_id).ok().flatten();
        let msg_id = storage
            .get_chat_message_by_job(&job_id)
            .ok()
            .flatten()
            .map(|m| m.msg_id);
        (job, msg_id)
    };

    let Some(job) = job else {
        return api_error(
            StatusCode::NOT_FOUND,
            "JOB_NOT_FOUND",
            format!("Transfer job '{job_id}' does not exist."),
            None,
        );
    };

    // Ensure every chunk is verified before committing (0-byte files have 0 chunks).
    {
        let Ok(storage) = state.storage.lock() else {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_LOCK",
                "Local database is temporarily busy.",
                None,
            );
        };
        let bitmap = match storage.load_chunk_bitmap(&job_id, job.total_bytes, job.chunk_size) {
            Ok(bm) => bm,
            Err(e) => {
                return api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "STORAGE_ERROR",
                    e.to_string(),
                    None,
                );
            }
        };
        if !bitmap.is_complete() {
            return api_error(
                StatusCode::CONFLICT,
                "INCOMPLETE_CHUNKS",
                format!(
                    "Cannot commit yet: {} chunk(s) still missing.",
                    bitmap.missing_indices().len()
                ),
                Some("Resume the transfer to upload the remaining chunks."),
            );
        }
    }

    let part_path = state.vault.staging_part_path(&job_id);
    if !part_path.exists() {
        let _ = state.vault.prepare_staging_file(&job_id, job.total_bytes);
    }

    let part_for_hash = part_path.clone();
    let computed_hash = match tokio::task::spawn_blocking(move || compute_file_blake3(&part_for_hash)).await {
        Ok(Ok(h)) => h,
        _ => {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "HASH_ERROR",
                "Could not verify staged file integrity.",
                None,
            );
        }
    };

    if !computed_hash.eq_ignore_ascii_case(&req.file_blake3) {
        if let Ok(storage) = state.storage.lock() {
            let _ = storage.update_job_status(
                &job_id,
                JobStatus::Failed,
                Some("Full-file BLAKE3 verification failed."),
            );
        }
        return api_error(
            StatusCode::BAD_REQUEST,
            "FILE_HASH_MISMATCH",
            "Full-file BLAKE3 integrity verification failed.",
            Some("Retry the transfer to re-verify chunks."),
        );
    }

    let msg_id_for_name = msg_id.clone().unwrap_or_else(|| job_id.clone());
    let dest_path = match state
        .vault
        .allocate_media_path(&job.peer_id, &msg_id_for_name, &job.rel_path)
    {
        Ok(p) => p,
        Err(e) => {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "VAULT_ALLOC_ERROR",
                e.to_string(),
                None,
            );
        }
    };

    if let Err(e) = state.vault.commit_part_to_media(&part_path, &dest_path) {
        return api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "COMMIT_ERROR",
            e.to_string(),
            None,
        );
    }

    let dest_str = dest_path.to_string_lossy().to_string();
    {
        let Ok(storage) = state.storage.lock() else {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_LOCK",
                "Local database is temporarily busy.",
                None,
            );
        };
        if let Err(e) =
            storage.mark_job_done(&job_id, &job.rel_path, &dest_str, &computed_hash, job.total_bytes)
        {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_ERROR",
                e.to_string(),
                None,
            );
        }
        let _ = storage.update_chat_attachment_ready(
            &job_id,
            Some(&dest_str),
            &computed_hash,
            job.total_bytes,
        );
    }

    let _ = state.events.send(EngineEvent::TransferCompleted {
        job_id: job_id.clone(),
        msg_id,
        peer_id: job.peer_id,
        rel_path: job.rel_path.clone(),
        vault_path: dest_str,
        total_bytes: job.total_bytes,
    });

    (
        StatusCode::OK,
        Json(CommitResponse {
            job_id,
            saved_rel_path: job.rel_path,
            file_blake3: computed_hash,
            total_bytes: job.total_bytes,
        }),
    )
        .into_response()
}

async fn handle_cancel(
    State(state): State<ServerState>,
    AxumPath(job_id): AxumPath<String>,
    headers: HeaderMap,
    Json(req): Json<CancelRequest>,
) -> Response {
    if let Err(resp) = authenticate_peer(&state, &headers, None) {
        return resp;
    }
    if let Ok(storage) = state.storage.lock() {
        let _ = storage.update_job_status(&job_id, JobStatus::Cancelled, Some("Cancelled by peer."));
    }
    if req.delete_partial {
        let _ = std::fs::remove_file(state.vault.staging_part_path(&job_id));
    }
    StatusCode::OK.into_response()
}

async fn handle_chat_message(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<ChatMessageRequest>,
) -> Response {
    let peer = match authenticate_peer(&state, &headers, Some(&req.sender_device_id)) {
        Ok(p) => p,
        Err(resp) => return resp,
    };

    let now = now_unix_secs();
    let msg = ChatMessage {
        msg_id: req.msg_id.clone(),
        peer_id: peer.device_id,
        peer_name: peer.display_name,
        direction: TransferDirection::Recv,
        kind: req.kind,
        body: req.body,
        job_id: None,
        original_filename: None,
        mime_type: None,
        total_bytes: None,
        file_blake3: None,
        vault_path: None,
        delivery_status: MessageDeliveryStatus::Delivered,
        is_pinned: false,
        reply_to_msg_id: None,
        created_at: if req.sent_at > 0 { req.sent_at } else { now },
        updated_at: now,
    };

    let inserted = {
        let Ok(storage) = state.storage.lock() else {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STORAGE_LOCK",
                "Local database is temporarily busy.",
                None,
            );
        };
        match storage.insert_chat_message(&msg) {
            Ok(v) => v,
            Err(e) => {
                return api_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "STORAGE_ERROR",
                    e.to_string(),
                    None,
                );
            }
        }
    };

    if inserted {
        let _ = state.events.send(EngineEvent::ChatMessageReceived { message: msg });
    }

    (
        StatusCode::OK,
        Json(ChatMessageAck {
            msg_id: req.msg_id,
            received_at: now,
            duplicate: !inserted,
        }),
    )
        .into_response()
}

async fn handle_clipboard(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Json(payload): Json<ClipboardPayload>,
) -> Response {
    let peer = match authenticate_peer(&state, &headers, None) {
        Ok(p) => p,
        Err(resp) => return resp,
    };

    let preview = payload
        .text
        .as_deref()
        .map(|s| s.chars().take(120).collect::<String>())
        .unwrap_or_else(|| "[image]".to_owned());

    if let Ok(storage) = state.storage.lock() {
        let _ = storage.insert_clipboard_entry(
            &peer.device_id,
            &peer.display_name,
            TransferDirection::Recv,
            payload.kind,
            payload.text.as_deref(),
            None,
        );
    }

    let _ = state.events.send(EngineEvent::ClipboardReceived {
        peer_name: peer.display_name,
        kind: payload.kind,
        preview,
    });

    StatusCode::OK.into_response()
}
