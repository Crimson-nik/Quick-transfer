//! Shared desktop application state, DTOs, helpers, and engine event forwarding.

use crate::config::{host_device_name, DesktopConfig};
use crate::keep_awake::KeepAwakeManager;
use serde::Serialize;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast::error::RecvError;
use tokio_util::sync::CancellationToken;
use transfer_core::{EngineConfig, EngineEvent, QuickTransferEngine};
use transfer_protocol::{PairRequestStatus, DEFAULT_PORT};
use transfer_storage::{ChatMessage, ChatThreadSummary, TrustedPeer};

pub struct AppState {
    pub engine: Mutex<Option<Arc<QuickTransferEngine>>>,
    pub startup_error: Mutex<Option<String>>,
    pub config: Mutex<DesktopConfig>,
    pub event_cancel: Mutex<CancellationToken>,
    pub active_cancels: Mutex<HashMap<String, CancellationToken>>,
    pub keep_awake: KeepAwakeManager,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppSnapshot {
    pub ready: bool,
    pub app_version: String,
    pub startup_error: Option<String>,
    pub theme: String,
    pub theme_material: String,
    pub theme_palette: String,
    pub particle_count: u32,
    pub conflict_policy: String,
    pub onboarding_done: bool,
    pub auto_accept: bool,
    pub keep_awake: bool,
    pub close_to_tray: bool,
    pub device_name: String,
    pub device_id: String,
    pub fingerprint: String,
    pub port: u16,
    pub lan_ips: Vec<String>,
    pub vault_root: String,
    pub vault_free_bytes: u64,
    pub peers: Vec<TrustedPeer>,
    pub threads: Vec<ChatThreadSummary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChatMessageView {
    pub msg: ChatMessage,
    pub accessible_path: Option<String>,
    pub has_vault_copy: bool,
    pub otp_code: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct QrResponse {
    pub pin: String,
    pub uri: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FirewallStatus {
    pub allowed: bool,
    pub profile: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutgoingPairResponse {
    pub request_id: String,
    pub sas_code: String,
    pub pinned_fp: String,
    pub addr: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PairPollResult {
    pub status: PairRequestStatus,
    pub peer: Option<TrustedPeer>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToastEvent {
    pub title: String,
    pub description: String,
    pub peer_id: Option<String>,
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProgressEvent {
    pub job_id: String,
    pub peer_id: String,
    pub direction: String,
    pub filename: String,
    pub bytes_done: u64,
    pub total_bytes: u64,
    pub bytes_per_sec: f64,
    pub eta_secs: Option<u64>,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PeerPresence {
    pub device_id: String,
    pub online: bool,
    pub latency_ms: Option<u64>,
    pub ip: Option<String>,
    pub port: Option<u16>,
}

pub fn format_bytes(bytes: u64) -> String {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const KIB: f64 = 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.0} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

pub fn normalize_local_path(raw: &str) -> PathBuf {
    let mut s = raw.trim().to_owned();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        s = stripped.to_owned();
    }
    #[cfg(windows)]
    {
        s = s.replace('/', "\\");
    }
    PathBuf::from(s)
}

pub fn get_engine(state: &AppState) -> Result<Arc<QuickTransferEngine>, String> {
    state
        .engine
        .lock()
        .map_err(|_| "App state lock unavailable.".to_owned())?
        .clone()
        .ok_or_else(|| {
            state
                .startup_error
                .lock()
                .ok()
                .and_then(|g| g.clone())
                .unwrap_or_else(|| "Engine not ready yet. Pick a storage folder in File Manager.".into())
        })
}

pub fn resolve_peer_addr(engine: &QuickTransferEngine, peer: &TrustedPeer) -> Result<SocketAddr, String> {
    if let Some(found) = engine
        .discovered_peers()
        .into_iter()
        .find(|p| p.device_id == peer.device_id)
    {
        return Ok(SocketAddr::new(found.ip, found.port));
    }
    if let Some(ip_str) = &peer.last_ip {
        let port = peer.last_port.unwrap_or(DEFAULT_PORT);
        if let Ok(ip) = ip_str.parse() {
            return Ok(SocketAddr::new(ip, port));
        }
    }
    Err(format!(
        "{} isn't reachable on Wi-Fi right now. Make sure both devices are on the same network.",
        peer.display_name
    ))
}

pub fn find_peer(engine: &QuickTransferEngine, peer_id: &str) -> Result<TrustedPeer, String> {
    let store = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?;
    store
        .get_peer(peer_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Device is no longer paired.".to_owned())
}

pub fn parse_socket_addr(input: &str) -> Result<SocketAddr, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Enter the device IP address (for example 192.168.1.42:53318).".into());
    }
    if let Ok(addr) = trimmed.parse::<SocketAddr>() {
        return Ok(addr);
    }
    format!("{trimmed}:{DEFAULT_PORT}")
        .parse::<SocketAddr>()
        .map_err(|_| {
            format!("Invalid address '{trimmed}'. Expected format IP:PORT (e.g. 192.168.1.42:53318).")
        })
}

pub async fn boot_engine(vault_root: PathBuf) -> Result<Arc<QuickTransferEngine>, String> {
    let mut cfg = EngineConfig::default_with_name(host_device_name());
    cfg.vault_root = vault_root;
    QuickTransferEngine::start(cfg)
        .await
        .map(Arc::new)
        .map_err(|e| e.to_string())
}

pub fn spawn_event_forwarder(
    app: AppHandle,
    engine: Arc<QuickTransferEngine>,
    cancel: CancellationToken,
) {
    let mut rx = engine.subscribe();
    tauri::async_runtime::spawn(async move {
        let mut recv_rates: HashMap<String, (Instant, u64)> = HashMap::new();
        loop {
            tokio::select! {
                () = cancel.cancelled() => break,
                evt = rx.recv() => {
                    match evt {
                        Ok(EngineEvent::PeerPaired { peer }) => {
                            let _ = app.emit("qt-event", ToastEvent {
                                title: "Device connected".into(),
                                description: peer.display_name,
                                peer_id: Some(peer.device_id),
                                kind: Some("paired".into()),
                            });
                        }
                        Ok(EngineEvent::PairRequestReceived { request }) => {
                            let _ = app.emit("qt-event", ToastEvent {
                                title: format!("{} wants to connect", request.display_name),
                                description: format!("Confirm code {}", request.sas_code),
                                peer_id: None,
                                kind: Some("pair_request".into()),
                            });
                        }
                        Ok(EngineEvent::ChatMessageReceived { message }) => {
                            let preview: String = message.body.chars().take(60).collect();
                            let _ = app.emit("qt-event", ToastEvent {
                                title: format!("Message from {}", message.peer_name),
                                description: preview,
                                peer_id: Some(message.peer_id),
                                kind: Some("chat".into()),
                            });
                        }
                        Ok(EngineEvent::TransferCompleted { job_id, peer_id, rel_path, total_bytes, .. }) => {
                            recv_rates.remove(&job_id);
                            let name = rel_path.rsplit('/').next().unwrap_or(&rel_path).to_owned();
                            let _ = app.emit("qt-progress", ProgressEvent {
                                job_id,
                                peer_id: peer_id.clone(),
                                direction: "recv".into(),
                                filename: name,
                                bytes_done: total_bytes,
                                total_bytes,
                                bytes_per_sec: 0.0,
                                eta_secs: Some(0),
                                done: true,
                            });
                            let _ = app.emit("qt-event", ToastEvent {
                                title: "File received".into(),
                                description: format!("{rel_path} ({})", format_bytes(total_bytes)),
                                peer_id: Some(peer_id),
                                kind: Some("file".into()),
                            });
                        }
                        Ok(EngineEvent::ClipboardReceived { peer_name, preview, .. }) => {
                            let _ = app.emit("qt-event", ToastEvent {
                                title: format!("Clipboard from {peer_name}"),
                                description: preview,
                                peer_id: None,
                                kind: Some("clipboard".into()),
                            });
                        }
                        Ok(EngineEvent::TransferProgress { job_id, peer_id, rel_path, verified_bytes, total_bytes }) => {
                            let now = Instant::now();
                            let entry = recv_rates.entry(job_id.clone()).or_insert((now, verified_bytes));
                            let elapsed = now.duration_since(entry.0).as_secs_f64();
                            if elapsed >= 0.12 || verified_bytes >= total_bytes {
                                let delta_bytes = verified_bytes.saturating_sub(entry.1);
                                let bps = if elapsed > 0.0 { delta_bytes as f64 / elapsed } else { 0.0 };
                                let eta = if bps > 1.0 && total_bytes > verified_bytes {
                                    Some(((total_bytes - verified_bytes) as f64 / bps).ceil() as u64)
                                } else {
                                    Some(0)
                                };
                                *entry = (now, verified_bytes);
                                let name = rel_path.rsplit('/').next().unwrap_or(&rel_path).to_owned();
                                let _ = app.emit("qt-progress", ProgressEvent {
                                    job_id,
                                    peer_id,
                                    direction: "recv".into(),
                                    filename: name,
                                    bytes_done: verified_bytes,
                                    total_bytes,
                                    bytes_per_sec: bps,
                                    eta_secs: eta,
                                    done: verified_bytes >= total_bytes,
                                });
                            }
                        }
                        Err(RecvError::Lagged(_)) => continue,
                        Err(RecvError::Closed) => break,
                    }
                }
            }
        }
    });
}
