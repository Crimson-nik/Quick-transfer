//! Pairing, LAN discovery, live peer presence probing, and reconnect commands.

use crate::state::{
    find_peer, get_engine, parse_socket_addr, resolve_peer_addr, AppState, OutgoingPairResponse,
    PairPollResult, PeerPresence, QrResponse,
};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::State;
use transfer_core::{
    fetch_peer_info, flush_queued_messages, pair_with_payload, pair_with_peer, poll_pair_request,
    request_pair_with_peer,
};
use transfer_discovery::DiscoveredPeer;
use transfer_protocol::{PendingPairRequestView, QrPairingPayload, DEFAULT_PORT};
use transfer_storage::{now_unix_secs, TrustedPeer};

#[tauri::command]
pub fn generate_qr(state: State<'_, AppState>) -> Result<QrResponse, String> {
    let engine = get_engine(&state)?;
    let payload = engine.generate_pairing_qr();
    let uri = payload.to_uri().map_err(|e| e.to_string())?;
    Ok(QrResponse {
        pin: payload.one_time_pin,
        uri,
    })
}

#[tauri::command]
pub async fn pair_manual(
    state: State<'_, AppState>,
    addr: String,
    pin: String,
) -> Result<TrustedPeer, String> {
    let engine = get_engine(&state)?;
    let sock_addr = parse_socket_addr(&addr)?;
    let peer = pair_with_peer(&engine.identity, &engine.storage, sock_addr, pin.trim(), None)
        .await
        .map_err(|e| e.to_string())?;
    let _ = flush_queued_messages(&engine.identity, &engine.storage, &peer, sock_addr).await;
    Ok(peer)
}

#[tauri::command]
pub async fn pair_uri(state: State<'_, AppState>, uri: String) -> Result<TrustedPeer, String> {
    let engine = get_engine(&state)?;
    let payload = QrPairingPayload::parse(&uri).map_err(|e| e.to_string())?;
    let peer = pair_with_payload(&engine.identity, &engine.storage, &payload)
        .await
        .map_err(|e| e.to_string())?;
    if let Some(ip_str) = &peer.last_ip {
        if let Ok(ip) = ip_str.parse() {
            let sock = SocketAddr::new(ip, peer.last_port.unwrap_or(payload.port));
            let _ = flush_queued_messages(&engine.identity, &engine.storage, &peer, sock).await;
        }
    }
    Ok(peer)
}

#[tauri::command]
pub fn list_discovered(state: State<'_, AppState>) -> Result<Vec<DiscoveredPeer>, String> {
    let engine = get_engine(&state)?;
    Ok(engine.discovered_peers())
}

#[tauri::command]
pub async fn scan_network(state: State<'_, AppState>) -> Result<Vec<DiscoveredPeer>, String> {
    let engine = get_engine(&state)?;
    Ok(engine.scan_nearby_peers().await)
}

#[tauri::command]
pub async fn request_pair(
    state: State<'_, AppState>,
    addr: String,
    expected_fp: String,
) -> Result<OutgoingPairResponse, String> {
    let engine = get_engine(&state)?;
    let sock_addr = parse_socket_addr(&addr)?;
    let fp_opt = if expected_fp.trim().is_empty() {
        None
    } else {
        Some(expected_fp.trim())
    };
    let (init, pinned_fp) = request_pair_with_peer(&engine.identity, sock_addr, fp_opt)
        .await
        .map_err(|e| e.to_string())?;
    Ok(OutgoingPairResponse {
        request_id: init.request_id,
        sas_code: init.sas_code,
        pinned_fp,
        addr: sock_addr.to_string(),
    })
}

#[tauri::command]
pub async fn poll_pair_status(
    state: State<'_, AppState>,
    addr: String,
    pinned_fp: String,
    request_id: String,
) -> Result<PairPollResult, String> {
    let engine = get_engine(&state)?;
    let sock_addr = parse_socket_addr(&addr)?;
    let (status, peer) =
        poll_pair_request(&engine.storage, sock_addr, pinned_fp.trim(), request_id.trim())
            .await
            .map_err(|e| e.to_string())?;
    if let Some(ref p) = peer {
        let _ = flush_queued_messages(&engine.identity, &engine.storage, p, sock_addr).await;
    }
    Ok(PairPollResult { status, peer })
}

#[tauri::command]
pub fn list_pending_pairs(state: State<'_, AppState>) -> Result<Vec<PendingPairRequestView>, String> {
    let engine = get_engine(&state)?;
    Ok(engine.list_pending_pairs())
}

#[tauri::command]
pub fn respond_pair(
    state: State<'_, AppState>,
    request_id: String,
    accept: bool,
) -> Result<Option<TrustedPeer>, String> {
    let engine = get_engine(&state)?;
    if accept {
        engine
            .accept_pair_request(request_id.trim())
            .map(Some)
            .map_err(|e| e.to_string())
    } else {
        engine.decline_pair_request(request_id.trim());
        Ok(None)
    }
}

#[tauri::command]
pub async fn probe_peers(state: State<'_, AppState>) -> Result<Vec<PeerPresence>, String> {
    let engine = get_engine(&state)?;
    let peers = engine.trusted_peers().map_err(|e| e.to_string())?;
    let discovered = engine.discovered_peers();
    let mut handles = Vec::new();

    for peer in peers {
        let identity = engine.identity.clone();
        let storage = Arc::clone(&engine.storage);
        let candidate = discovered
            .iter()
            .find(|d| d.device_id == peer.device_id)
            .map(|d| SocketAddr::new(d.ip, d.port))
            .or_else(|| {
                peer.last_ip.as_deref().and_then(|ip| {
                    ip.parse()
                        .ok()
                        .map(|parsed| SocketAddr::new(parsed, peer.last_port.unwrap_or(DEFAULT_PORT)))
                })
            });
        handles.push(tokio::spawn(async move {
            let Some(addr) = candidate else {
                return PeerPresence {
                    device_id: peer.device_id,
                    online: false,
                    latency_ms: None,
                    ip: peer.last_ip,
                    port: peer.last_port,
                };
            };
            let t0 = Instant::now();
            match tokio::time::timeout(Duration::from_millis(2200), fetch_peer_info(addr)).await {
                Ok(Ok((_info, fp))) if fp.eq_ignore_ascii_case(&peer.cert_sha256) => {
                    let ms = t0.elapsed().as_millis() as u64;
                    let new_ip = addr.ip().to_string();
                    let new_port = addr.port();
                    let now = now_unix_secs();
                    let needs_flush = {
                        if let Ok(store) = storage.lock() {
                            // Avoid pointless SQLite writes every 5s when IP/port haven't changed.
                            if peer.last_ip.as_deref() != Some(new_ip.as_str())
                                || peer.last_port != Some(new_port)
                                || now.saturating_sub(peer.last_seen_at) > 60
                            {
                                let mut updated = peer.clone();
                                updated.last_ip = Some(new_ip.clone());
                                updated.last_port = Some(new_port);
                                updated.last_seen_at = now;
                                let _ = store.upsert_peer(&updated);
                            }
                            store
                                .list_queued_messages(&peer.device_id)
                                .is_ok_and(|q| !q.is_empty())
                        } else {
                            false
                        }
                    };
                    if needs_flush {
                        let _ = flush_queued_messages(&identity, &storage, &peer, addr).await;
                    }
                    PeerPresence {
                        device_id: peer.device_id,
                        online: true,
                        latency_ms: Some(ms),
                        ip: Some(new_ip),
                        port: Some(new_port),
                    }
                }
                _ => PeerPresence {
                    device_id: peer.device_id,
                    online: false,
                    latency_ms: None,
                    ip: peer.last_ip,
                    port: peer.last_port,
                },
            }
        }));
    }

    let mut out = Vec::with_capacity(handles.len());
    for h in handles {
        if let Ok(p) = h.await {
            out.push(p);
        }
    }
    Ok(out)
}

#[tauri::command]
pub fn forget_peer(state: State<'_, AppState>, peer_id: String) -> Result<bool, String> {
    let engine = get_engine(&state)?;
    let store = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?;
    store.remove_peer(&peer_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn reconnect_peer(state: State<'_, AppState>, peer_id: String) -> Result<String, String> {
    let engine = get_engine(&state)?;
    let peer = find_peer(&engine, &peer_id)?;
    let addr = resolve_peer_addr(&engine, &peer)?;
    let (_info, fp) = fetch_peer_info(addr).await.map_err(|e| e.to_string())?;
    if !fp.eq_ignore_ascii_case(&peer.cert_sha256) {
        return Err("Device certificate changed — re-pair once for security.".to_owned());
    }
    if let Ok(store) = engine.storage.lock() {
        let mut updated = peer.clone();
        updated.last_ip = Some(addr.ip().to_string());
        updated.last_port = Some(addr.port());
        updated.last_seen_at = now_unix_secs();
        let _ = store.upsert_peer(&updated);
    }
    let _ = flush_queued_messages(&engine.identity, &engine.storage, &peer, addr).await;
    Ok(addr.to_string())
}
