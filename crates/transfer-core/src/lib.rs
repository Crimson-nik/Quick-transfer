//! QuickTransfer shared core engine: TLS 1.3 pinned transport, adaptive chunked
//! resume, dedicated Vault storage, device-to-device chat, pairing, discovery,
//! and network diagnostics.

pub mod bundle;
pub mod client;
pub mod doctor;
pub mod error;
pub mod fs_search;
pub mod identity;
pub mod pairing;
pub mod server;
pub mod vault;

pub use bundle::{collect_directory_files, decode_bundle, encode_bundle, DecodedBundleFile};
pub use client::{
    fetch_peer_info, flush_queued_messages, pair_with_payload, pair_with_peer, poll_pair_request,
    request_pair_with_peer, scan_lan_peers, send_chat_message, send_clipboard, send_directory,
    send_file, send_small_file_bundle, SendDirectorySummary, SendFileResult, SendOptions,
    TransferProgress,
};
pub use doctor::{run_doctor, CheckStatus, DoctorCheck, DoctorReport};
pub use error::EngineError;
pub use fs_search::{search_files, SearchEntry, SearchResponse};
pub use identity::{
    ensure_crypto_provider, load_or_create_identity, short_fingerprint, sha256_fingerprint_hex,
};
pub use pairing::PairingManager;
pub use server::{start_https_server, EngineEvent, ServerState};
pub use vault::{
    category_folder, compute_file_blake3, compute_header_blake3, guess_mime_type, ExportResult,
    Vault,
};

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;
use transfer_discovery::{DiscoveryService, LocalAdvertisement};
use transfer_protocol::{
    PairResponse, PendingPairRequestView, QrPairingPayload, DEFAULT_PORT,
};
use transfer_storage::{
    now_unix_secs, ChatMessage, ExportMode, LocalIdentity, Storage, TrustedPeer,
};

/// Configuration options for starting a `QuickTransferEngine` instance.
#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub display_name: String,
    pub vault_root: PathBuf,
    pub listen_port: u16,
    pub default_auto_accept: bool,
    pub enable_discovery: bool,
}

impl EngineConfig {
    /// Creates a default config rooted at the OS local app-data QuickTransfer Vault.
    pub fn default_with_name(display_name: impl Into<String>) -> Self {
        Self {
            display_name: display_name.into(),
            vault_root: Vault::default_root(),
            listen_port: DEFAULT_PORT,
            default_auto_accept: true,
            enable_discovery: true,
        }
    }
}

/// High-level runtime facade owning identity, Vault, SQLite storage, pairing, server, and discovery.
#[derive(Debug)]
pub struct QuickTransferEngine {
    pub identity: LocalIdentity,
    pub vault: Vault,
    pub storage: Arc<Mutex<Storage>>,
    pub pairing: PairingManager,
    pub events: broadcast::Sender<EngineEvent>,
    pub bound_addr: SocketAddr,
    discovery: Option<DiscoveryService>,
    cancel: CancellationToken,
    server_task: tokio::task::JoinHandle<()>,
}

impl QuickTransferEngine {
    /// Opens the Vault + SQLite DB, sweeps stale `.part` files, starts the TLS 1.3 server,
    /// and optionally starts mDNS + UDP LAN discovery.
    pub async fn start(config: EngineConfig) -> Result<Self, EngineError> {
        ensure_crypto_provider();
        let vault = Vault::open(&config.vault_root)?;
        let storage_raw = Storage::open(vault.db_path())?;
        let vault_str = vault.root().to_string_lossy().to_string();
        let mut identity = load_or_create_identity(
            &storage_raw,
            &config.display_name,
            &vault_str,
            config.listen_port,
        )?;
        if !config.display_name.is_empty() && identity.display_name != config.display_name {
            identity.display_name = config.display_name.clone();
            let _ = storage_raw.save_identity(&identity);
        }

        // Sweep orphaned `.part` files older than 7 days (keeping resumable jobs intact).
        if let Ok(active_ids) = storage_raw.active_resumable_job_ids() {
            let _ = vault.cleanup_default_stale(&active_ids);
        }

        let storage = Arc::new(Mutex::new(storage_raw));
        let pairing = PairingManager::new();
        let (events, _) = broadcast::channel(256);
        let cancel = CancellationToken::new();

        let id_clone = identity.clone();
        let storage_clone = Arc::clone(&storage);
        let vault_clone = vault.clone();
        let pairing_clone = pairing.clone();
        let events_clone = events.clone();
        let auto_accept = config.default_auto_accept;

        let (bound_addr, server_task) = start_https_server(
            config.listen_port,
            move |actual_port| ServerState {
                identity: id_clone,
                bound_port: actual_port,
                storage: storage_clone,
                vault: vault_clone,
                pairing: pairing_clone,
                events: events_clone,
                default_auto_accept: auto_accept,
            },
            cancel.clone(),
        )
        .await?;

        identity.listen_port = bound_addr.port();
        if let Ok(store) = storage.lock() {
            let _ = store.save_identity(&identity);
        }

        let discovery = if config.enable_discovery {
            Some(DiscoveryService::start(
                LocalAdvertisement {
                    device_id: identity.device_id.clone(),
                    display_name: identity.display_name.clone(),
                    platform: identity.platform,
                    cert_sha256: identity.cert_sha256.clone(),
                    port: bound_addr.port(),
                },
                cancel.clone(),
            ))
        } else {
            None
        };

        Ok(Self {
            identity,
            vault,
            storage,
            pairing,
            events,
            bound_addr,
            discovery,
            cancel,
            server_task,
        })
    }

    /// Generates a fresh QR pairing payload with a single-use 6-digit PIN.
    pub fn generate_pairing_qr(&self) -> QrPairingPayload {
        self.pairing
            .create_qr_payload(&self.identity, self.bound_addr.port())
    }

    /// Subscribes to live engine events.
    pub fn subscribe(&self) -> broadcast::Receiver<EngineEvent> {
        self.events.subscribe()
    }

    /// Lists currently discovered LAN peers.
    pub fn discovered_peers(&self) -> Vec<transfer_discovery::DiscoveredPeer> {
        self.discovery
            .as_ref()
            .map(DiscoveryService::list_peers)
            .unwrap_or_default()
    }

    /// Runs an active `/24` subnet scan and registers any discovered QuickTransfer peers.
    pub async fn scan_nearby_peers(&self) -> Vec<transfer_discovery::DiscoveredPeer> {
        let found = scan_lan_peers(self.bound_addr.port(), &self.identity.device_id).await;
        if let Some(disc) = &self.discovery {
            for p in &found {
                disc.upsert_manual_peer(p.clone());
            }
        }
        self.discovered_peers()
    }

    /// Lists active incoming 1-tap pairing prompts waiting for approval.
    pub fn list_pending_pairs(&self) -> Vec<PendingPairRequestView> {
        self.pairing.list_pending()
    }

    /// Accepts an incoming 1-tap pairing request, generating a 256-bit `auth_token` and pinning the peer.
    pub fn accept_pair_request(&self, request_id: &str) -> Result<TrustedPeer, EngineError> {
        let pending = self
            .pairing
            .list_pending()
            .into_iter()
            .find(|r| r.request_id == request_id)
            .ok_or_else(|| EngineError::Pairing("Pairing request expired or already handled.".into()))?;

        let auth_token = server::generate_auth_token();
        let peer = TrustedPeer {
            device_id: pending.device_id.clone(),
            display_name: pending.display_name.clone(),
            platform: pending.platform,
            cert_sha256: pending.cert_sha256.clone(),
            auth_token: auth_token.clone(),
            auto_accept: true,
            save_dir: None,
            last_ip: pending.remote_ip.clone(),
            last_port: Some(pending.listen_port),
            last_seen_at: now_unix_secs(),
        };
        {
            let store = self
                .storage
                .lock()
                .map_err(|_| EngineError::NotFound("Storage lock poisoned.".into()))?;
            store.upsert_peer(&peer)?;
        }
        let resp = PairResponse {
            accepted: true,
            device_id: self.identity.device_id.clone(),
            display_name: self.identity.display_name.clone(),
            platform: self.identity.platform,
            cert_sha256: self.identity.cert_sha256.clone(),
            listen_port: self.bound_addr.port(),
            auto_accept_enabled: true,
            auth_token,
        };
        let _ = self.pairing.approve_request(request_id, resp);
        let _ = self.events.send(EngineEvent::PeerPaired { peer: peer.clone() });
        Ok(peer)
    }

    /// Declines an incoming 1-tap pairing request.
    pub fn decline_pair_request(&self, request_id: &str) -> bool {
        self.pairing.decline_request(request_id)
    }

    /// Lists all paired trusted peers.
    pub fn trusted_peers(&self) -> Result<Vec<TrustedPeer>, EngineError> {
        let store = self
            .storage
            .lock()
            .map_err(|_| EngineError::NotFound("Storage lock poisoned.".into()))?;
        Ok(store.list_peers()?)
    }

    /// Sends a chat message or URL to a trusted peer (queues offline if unreachable).
    pub async fn send_message(
        &self,
        peer: &TrustedPeer,
        addr: SocketAddr,
        text: &str,
    ) -> Result<ChatMessage, EngineError> {
        send_chat_message(&self.identity, &self.storage, peer, addr, text).await
    }

    /// Smart "Save As" export from a chat message's Vault file (Copy or Move).
    pub fn save_as(
        &self,
        msg_id: &str,
        dest_path: &Path,
        mode: ExportMode,
    ) -> Result<ExportResult, EngineError> {
        let store = self
            .storage
            .lock()
            .map_err(|_| EngineError::NotFound("Storage lock poisoned.".into()))?;
        self.vault.export_save_as(&store, msg_id, dest_path, mode)
    }

    /// Runs live network, port, multicast, and Vault diagnostics.
    pub fn doctor(&self) -> DoctorReport {
        run_doctor(&self.vault, self.bound_addr.port())
    }

    /// Gracefully stops discovery and the HTTPS server.
    pub async fn shutdown(mut self) {
        self.cancel.cancel();
        if let Some(mut disc) = self.discovery.take() {
            disc.shutdown();
        }
        let _ = self.server_task.await;
    }
}
