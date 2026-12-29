//! QuickTransfer Desktop entry point (Tauri v2 shell over Rust `transfer-core`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod fs_cmds;
mod themes;

use fs_cmds::{DirListing, DriveInfo, QuickPlace, StorageBreakdown};
use themes::CustomThemeDef;
use serde::Serialize;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindowBuilder};
use tokio::sync::broadcast::error::RecvError;
use tokio_util::sync::CancellationToken;
use transfer_core::{
    fetch_peer_info, flush_queued_messages, pair_with_payload, pair_with_peer, poll_pair_request,
    request_pair_with_peer, send_clipboard, send_directory, send_file, short_fingerprint,
    DoctorReport, EngineConfig, EngineEvent, QuickTransferEngine, SendOptions, Vault,
};
use transfer_discovery::{list_lan_ipv4_strings, DiscoveredPeer};
use transfer_protocol::{
    extract_otp_code, ChatMessageKind, ClipboardKind, ClipboardPayload, PairRequestStatus,
    PendingPairRequestView, QrPairingPayload, DEFAULT_PORT,
};
use transfer_storage::{ChatMessage, ChatThreadSummary, ExportMode, TrustedPeer};

#[derive(Debug, Clone)]
struct DesktopConfig {
    theme: String,
    theme_material: String,
    theme_palette: String,
    particle_count: u32,
    vault_root: Option<PathBuf>,
    onboarding_done: bool,
    auto_accept: bool,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            theme: "dark".to_owned(),
            theme_material: "solid".to_owned(),
            theme_palette: "midnight".to_owned(),
            particle_count: 6000,
            vault_root: None,
            onboarding_done: false,
            auto_accept: true,
        }
    }
}

fn is_dir_writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".qt_write_probe");
    match std::fs::write(&probe, b"ok") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn resolve_writable_dir(candidates: Vec<PathBuf>) -> PathBuf {
    for candidate in &candidates {
        if is_dir_writable(candidate) {
            return candidate.clone();
        }
    }
    candidates
        .into_iter()
        .next()
        .unwrap_or_else(std::env::temp_dir)
}

fn resolve_webview_data_dir() -> PathBuf {
    let mut candidates = Vec::new();
    #[cfg(windows)]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local).join("app.quicktransfer.desktop"));
    }
    #[cfg(not(windows))]
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        candidates.push(PathBuf::from(xdg).join("app.quicktransfer.desktop"));
    } else if let Some(home) = std::env::var_os("HOME") {
        candidates.push(
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("app.quicktransfer.desktop"),
        );
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("QuickTransfer_WebView"));
        }
    }
    candidates.push(std::env::temp_dir().join("QuickTransfer_WebView"));
    resolve_writable_dir(candidates)
}

fn config_file_path() -> PathBuf {
    let mut candidates = Vec::new();
    #[cfg(windows)]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        candidates.push(PathBuf::from(appdata).join("QuickTransfer"));
    }
    #[cfg(not(windows))]
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        candidates.push(PathBuf::from(xdg).join("QuickTransfer"));
    } else if let Some(home) = std::env::var_os("HOME") {
        candidates.push(PathBuf::from(home).join(".config").join("QuickTransfer"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("QuickTransfer_Config"));
        }
    }
    candidates.push(std::env::temp_dir().join("QuickTransfer_Config"));
    resolve_writable_dir(candidates).join("desktop_config.txt")
}

fn load_config() -> DesktopConfig {
    let mut cfg = DesktopConfig::default();
    let Ok(raw) = std::fs::read_to_string(config_file_path()) else {
        return cfg;
    };
    for line in raw.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let val = v.trim();
        match k.trim() {
            "theme" if val == "light" || val == "dark" => cfg.theme = val.to_owned(),
            "theme_material" if matches!(val, "solid" | "mica" | "frosted" | "rays") => {
                cfg.theme_material = val.to_owned();
            }
            "theme_palette" if !val.is_empty() => cfg.theme_palette = val.to_owned(),
            "particle_count" => {
                if let Ok(n) = val.parse::<u32>() {
                    cfg.particle_count = n.min(16_500);
                }
            }
            "vault" if !val.is_empty() => cfg.vault_root = Some(PathBuf::from(val)),
            "onboarding_done" => cfg.onboarding_done = val == "true" || val == "1",
            "auto_accept" => cfg.auto_accept = val != "false" && val != "0",
            _ => {}
        }
    }
    cfg
}

fn save_config(cfg: &DesktopConfig) {
    let path = config_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut out = format!(
        "theme={}\ntheme_material={}\ntheme_palette={}\nparticle_count={}\nonboarding_done={}\nauto_accept={}\n",
        cfg.theme,
        cfg.theme_material,
        cfg.theme_palette,
        cfg.particle_count,
        cfg.onboarding_done,
        cfg.auto_accept
    );
    if let Some(vault) = &cfg.vault_root {
        out.push_str(&format!("vault={}\n", vault.display()));
    }
    let _ = std::fs::write(path, out);
}

fn host_device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "QuickTransfer PC".to_owned())
}

fn format_bytes(bytes: u64) -> String {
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

struct AppState {
    engine: Mutex<Option<Arc<QuickTransferEngine>>>,
    startup_error: Mutex<Option<String>>,
    config: Mutex<DesktopConfig>,
    event_cancel: Mutex<CancellationToken>,
}

#[derive(Debug, Clone, Serialize)]
struct AppSnapshot {
    ready: bool,
    startup_error: Option<String>,
    theme: String,
    theme_material: String,
    theme_palette: String,
    particle_count: u32,
    onboarding_done: bool,
    auto_accept: bool,
    device_name: String,
    device_id: String,
    fingerprint: String,
    port: u16,
    lan_ips: Vec<String>,
    vault_root: String,
    vault_free_bytes: u64,
    peers: Vec<TrustedPeer>,
    threads: Vec<ChatThreadSummary>,
}

#[derive(Debug, Clone, Serialize)]
struct ChatMessageView {
    msg: ChatMessage,
    accessible_path: Option<String>,
    has_vault_copy: bool,
    otp_code: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct QrResponse {
    pin: String,
    uri: String,
}

#[derive(Debug, Clone, Serialize)]
struct FirewallStatus {
    allowed: bool,
    profile: String,
    detail: String,
}

#[derive(Debug, Clone, Serialize)]
struct OutgoingPairResponse {
    request_id: String,
    sas_code: String,
    pinned_fp: String,
    addr: String,
}

#[derive(Debug, Clone, Serialize)]
struct PairPollResult {
    status: PairRequestStatus,
    peer: Option<TrustedPeer>,
}

#[derive(Debug, Clone, Serialize)]
struct ToastEvent {
    title: String,
    description: String,
    peer_id: Option<String>,
    kind: Option<String>,
}

fn get_engine(state: &AppState) -> Result<Arc<QuickTransferEngine>, String> {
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
                .unwrap_or_else(|| "Engine not ready yet. Pick a storage folder in My Files.".into())
        })
}

fn resolve_peer_addr(engine: &QuickTransferEngine, peer: &TrustedPeer) -> Result<SocketAddr, String> {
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

fn find_peer(engine: &QuickTransferEngine, peer_id: &str) -> Result<TrustedPeer, String> {
    let store = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?;
    store
        .get_peer(peer_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Device is no longer paired.".to_owned())
}

fn spawn_event_forwarder(
    app: AppHandle,
    engine: Arc<QuickTransferEngine>,
    cancel: CancellationToken,
) {
    let mut rx = engine.subscribe();
    tauri::async_runtime::spawn(async move {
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
                        Ok(EngineEvent::TransferCompleted { peer_id, rel_path, total_bytes, .. }) => {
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
                        Ok(EngineEvent::TransferProgress { .. }) => {}
                        Err(RecvError::Lagged(_)) => continue,
                        Err(RecvError::Closed) => break,
                    }
                }
            }
        }
    });
}

async fn boot_engine(vault_root: PathBuf) -> Result<Arc<QuickTransferEngine>, String> {
    let mut cfg = EngineConfig::default_with_name(host_device_name());
    cfg.vault_root = vault_root;
    QuickTransferEngine::start(cfg)
        .await
        .map(Arc::new)
        .map_err(|e| e.to_string())
}

fn parse_socket_addr(input: &str) -> Result<SocketAddr, String> {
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

async fn send_paths_internal(
    engine: &QuickTransferEngine,
    peer_id: &str,
    paths: Vec<PathBuf>,
) -> Result<String, String> {
    if paths.is_empty() {
        return Err("No files selected.".into());
    }
    let peer = find_peer(engine, peer_id)?;
    let addr = resolve_peer_addr(engine, &peer)?;
    let mut files_sent = 0usize;
    let mut folders_sent = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut last_err: Option<String> = None;

    for path in paths {
        if path.is_dir() {
            match send_directory(
                &engine.identity,
                &engine.storage,
                &peer,
                addr,
                &path,
                SendOptions::default(),
                CancellationToken::new(),
                |_| {},
            )
            .await
            {
                Ok(summary) => {
                    folders_sent += 1;
                    files_sent += summary.bundled_received + summary.large_files_sent;
                    skipped += summary.bundled_skipped + summary.large_files_skipped;
                    failed += summary.failed_files;
                }
                Err(e) => {
                    failed += 1;
                    last_err = Some(e.to_string());
                }
            }
        } else if path.is_file() {
            match send_file(
                &engine.identity,
                &engine.storage,
                &peer,
                addr,
                &path,
                None,
                SendOptions::default(),
                CancellationToken::new(),
                |_| {},
            )
            .await
            {
                Ok(res) if res.skipped_duplicate => skipped += 1,
                Ok(_) => files_sent += 1,
                Err(e) => {
                    failed += 1;
                    last_err = Some(e.to_string());
                }
            }
        }
    }

    if files_sent == 0 && skipped == 0 && failed > 0 {
        return Err(last_err.unwrap_or_else(|| "Transfer failed.".into()));
    }

    let mut parts = Vec::new();
    if folders_sent > 0 {
        parts.push(format!("{folders_sent} folder(s)"));
    }
    if files_sent > 0 {
        parts.push(format!("{files_sent} file(s) sent"));
    }
    if skipped > 0 {
        parts.push(format!("{skipped} duplicate(s) skipped"));
    }
    if failed > 0 {
        parts.push(format!("{failed} failed"));
    }
    Ok(parts.join(", "))
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppState>) -> AppSnapshot {
    let cfg = state
        .config
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    let startup_error = state.startup_error.lock().ok().and_then(|g| g.clone());
    let engine = state.engine.lock().ok().and_then(|g| g.clone());

    let Some(engine) = engine else {
        return AppSnapshot {
            ready: false,
            startup_error,
            theme: cfg.theme,
            theme_material: cfg.theme_material,
            theme_palette: cfg.theme_palette,
            particle_count: cfg.particle_count,
            onboarding_done: cfg.onboarding_done,
            auto_accept: cfg.auto_accept,
            device_name: host_device_name(),
            device_id: String::new(),
            fingerprint: String::new(),
            port: DEFAULT_PORT,
            lan_ips: list_lan_ipv4_strings(),
            vault_root: cfg
                .vault_root
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default(),
            vault_free_bytes: 0,
            peers: Vec::new(),
            threads: Vec::new(),
        };
    };

    let (peers, threads) = engine
        .storage
        .lock()
        .map(|s| {
            (
                s.list_peers().unwrap_or_default(),
                s.list_chat_threads().unwrap_or_default(),
            )
        })
        .unwrap_or_default();

    AppSnapshot {
        ready: true,
        startup_error: None,
        theme: cfg.theme,
        theme_material: cfg.theme_material,
        theme_palette: cfg.theme_palette,
        particle_count: cfg.particle_count,
        onboarding_done: cfg.onboarding_done,
        auto_accept: cfg.auto_accept,
        device_name: engine.identity.display_name.clone(),
        device_id: engine.identity.device_id.clone(),
        fingerprint: short_fingerprint(&engine.identity.cert_sha256),
        port: engine.bound_addr.port(),
        lan_ips: list_lan_ipv4_strings(),
        vault_root: engine.vault.root().to_string_lossy().to_string(),
        vault_free_bytes: engine.vault.available_space_bytes().unwrap_or(0),
        peers,
        threads,
    }
}

#[tauri::command]
fn list_messages(
    state: State<'_, AppState>,
    peer_id: String,
    query: String,
    filter: String,
) -> Result<Vec<ChatMessageView>, String> {
    let engine = get_engine(&state)?;
    let store = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?;

    let trimmed = query.trim();
    let mut rows = if !trimmed.is_empty() {
        let mut found = store
            .search_chat_messages(&peer_id, trimmed, 300)
            .map_err(|e| e.to_string())?;
        found.reverse();
        found
    } else if filter == "pinned" {
        let mut pinned = store
            .list_pinned_messages(&peer_id)
            .map_err(|e| e.to_string())?;
        pinned.reverse();
        pinned
    } else {
        store
            .list_chat_messages(&peer_id, 500)
            .map_err(|e| e.to_string())?
    };

    rows.retain(|m| match filter.as_str() {
        "files" => matches!(m.kind, ChatMessageKind::File),
        "media" => matches!(m.kind, ChatMessageKind::Image | ChatMessageKind::Video),
        "links" => m.kind == ChatMessageKind::Url || m.body.contains("http://") || m.body.contains("https://"),
        "pinned" => m.is_pinned,
        _ => true,
    });

    let views = rows
        .into_iter()
        .map(|msg| {
            let has_vault_copy = msg
                .vault_path
                .as_deref()
                .is_some_and(|p| Path::new(p).exists());
            let accessible_path = store.resolve_accessible_path(&msg.msg_id).ok().flatten();
            let otp_code = if matches!(msg.kind, ChatMessageKind::Text | ChatMessageKind::Url) {
                extract_otp_code(&msg.body)
            } else {
                None
            };
            ChatMessageView {
                msg,
                accessible_path,
                has_vault_copy,
                otp_code,
            }
        })
        .collect();

    Ok(views)
}

#[tauri::command]
fn generate_qr(state: State<'_, AppState>) -> Result<QrResponse, String> {
    let engine = get_engine(&state)?;
    let payload = engine.generate_pairing_qr();
    let uri = payload.to_uri().map_err(|e| e.to_string())?;
    Ok(QrResponse {
        pin: payload.one_time_pin,
        uri,
    })
}

#[tauri::command]
fn set_theme(state: State<'_, AppState>, theme: String) -> Result<(), String> {
    let normalized = if theme == "light" { "light" } else { "dark" };
    if let Ok(mut cfg) = state.config.lock() {
        cfg.theme = normalized.to_owned();
        save_config(&cfg);
    }
    Ok(())
}

#[tauri::command]
fn set_theme_prefs(
    state: State<'_, AppState>,
    theme: String,
    material: String,
    palette: String,
    particle_count: u32,
) -> Result<(), String> {
    let norm_theme = if theme == "light" { "light" } else { "dark" };
    let norm_mat = match material.as_str() {
        "solid" | "mica" | "frosted" | "rays" => material.as_str(),
        _ => "solid",
    };
    let norm_pal = palette.trim();
    if let Ok(mut cfg) = state.config.lock() {
        cfg.theme = norm_theme.to_owned();
        cfg.theme_material = norm_mat.to_owned();
        if !norm_pal.is_empty() {
            cfg.theme_palette = norm_pal.to_owned();
        }
        cfg.particle_count = particle_count.min(16_500);
        save_config(&cfg);
    }
    Ok(())
}

#[tauri::command]
fn list_custom_themes() -> Vec<CustomThemeDef> {
    let cfg_path = config_file_path();
    let cfg_dir = cfg_path.parent().unwrap_or_else(|| Path::new("."));
    themes::load_custom_themes(cfg_dir)
}

#[tauri::command]
fn open_themes_folder() -> Result<String, String> {
    let cfg_path = config_file_path();
    let cfg_dir = cfg_path.parent().unwrap_or_else(|| Path::new("."));
    let dir = themes::themes_dir(cfg_dir);
    let display = dir.to_string_lossy().to_string();
    open::that_detached(&dir).map_err(|e| format!("Could not open themes folder: {e}"))?;
    Ok(display)
}

#[tauri::command]
async fn send_chat(
    state: State<'_, AppState>,
    peer_id: String,
    text: String,
) -> Result<String, String> {
    let engine = get_engine(&state)?;
    let peer = find_peer(&engine, &peer_id)?;
    let addr = resolve_peer_addr(&engine, &peer).unwrap_or_else(|_| {
        SocketAddr::from(([127, 0, 0, 1], peer.last_port.unwrap_or(DEFAULT_PORT)))
    });
    let msg = engine
        .send_message(&peer, addr, &text)
        .await
        .map_err(|e| e.to_string())?;
    Ok(msg.delivery_status.as_str().to_owned())
}

#[tauri::command]
async fn send_paths(
    state: State<'_, AppState>,
    peer_id: String,
    paths: Vec<String>,
) -> Result<String, String> {
    let engine = get_engine(&state)?;
    let path_bufs = paths.into_iter().map(PathBuf::from).collect();
    send_paths_internal(&engine, &peer_id, path_bufs).await
}

#[tauri::command]
async fn pick_and_send_files(
    state: State<'_, AppState>,
    peer_id: String,
) -> Result<Option<String>, String> {
    let engine = get_engine(&state)?;
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Select files to send")
        .pick_files()
        .await;
    let Some(handles) = picked else {
        return Ok(None);
    };
    let paths = handles.into_iter().map(|h| h.path().to_path_buf()).collect();
    send_paths_internal(&engine, &peer_id, paths).await.map(Some)
}

#[tauri::command]
async fn pick_and_send_folder(
    state: State<'_, AppState>,
    peer_id: String,
) -> Result<Option<String>, String> {
    let engine = get_engine(&state)?;
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Select folder to send (no zip needed)")
        .pick_folder()
        .await;
    let Some(handle) = picked else {
        return Ok(None);
    };
    send_paths_internal(&engine, &peer_id, vec![handle.path().to_path_buf()])
        .await
        .map(Some)
}

#[tauri::command]
async fn pair_manual(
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
async fn pair_uri(state: State<'_, AppState>, uri: String) -> Result<TrustedPeer, String> {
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
fn list_discovered(state: State<'_, AppState>) -> Result<Vec<DiscoveredPeer>, String> {
    let engine = get_engine(&state)?;
    Ok(engine.discovered_peers())
}

#[tauri::command]
async fn scan_network(state: State<'_, AppState>) -> Result<Vec<DiscoveredPeer>, String> {
    let engine = get_engine(&state)?;
    Ok(engine.scan_nearby_peers().await)
}

#[tauri::command]
async fn request_pair(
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
async fn poll_pair_status(
    state: State<'_, AppState>,
    addr: String,
    pinned_fp: String,
    request_id: String,
) -> Result<PairPollResult, String> {
    let engine = get_engine(&state)?;
    let sock_addr = parse_socket_addr(&addr)?;
    let (status, peer) = poll_pair_request(&engine.storage, sock_addr, pinned_fp.trim(), request_id.trim())
        .await
        .map_err(|e| e.to_string())?;
    if let Some(ref p) = peer {
        let _ = flush_queued_messages(&engine.identity, &engine.storage, p, sock_addr).await;
    }
    Ok(PairPollResult { status, peer })
}

#[tauri::command]
fn list_pending_pairs(state: State<'_, AppState>) -> Result<Vec<PendingPairRequestView>, String> {
    let engine = get_engine(&state)?;
    Ok(engine.list_pending_pairs())
}

#[tauri::command]
fn respond_pair(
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

#[cfg(windows)]
fn netsh_rule_enabled(name: &str) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("netsh")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["advfirewall", "firewall", "show", "rule", &format!("name={name}")])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .is_some_and(|out| {
            let lower = out.to_ascii_lowercase();
            let has_enabled = lower.lines().any(|l| {
                let t = l.trim();
                t.starts_with("enabled:") && t.contains("yes")
            });
            let has_allow = lower.lines().any(|l| {
                let t = l.trim();
                t.starts_with("action:") && t.contains("allow")
            });
            has_enabled && has_allow
        })
}

#[tauri::command]
fn check_firewall() -> FirewallStatus {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let tcp_rule = format!("QuickTransfer TCP {DEFAULT_PORT}");
        let rules_ok = netsh_rule_enabled(&tcp_rule) && netsh_rule_enabled("QuickTransfer UDP 53317");

        let profile = std::process::Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-NoProfile",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "(Get-NetConnectionProfile | Select-Object -First 1 -ExpandProperty NetworkCategory) -as [string]",
            ])
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Active".to_owned());

        let detail = if rules_ok {
            format!("Allowed for TCP {DEFAULT_PORT} & UDP 53317 ({profile} network).")
        } else if profile.eq_ignore_ascii_case("Public") {
            "Windows Firewall blocks incoming phone connections on Public / Hotspot Wi-Fi.".to_owned()
        } else {
            format!("Add firewall rules so phones can reach port {DEFAULT_PORT} ({profile} network).")
        };

        FirewallStatus {
            allowed: rules_ok,
            profile,
            detail,
        }
    }
    #[cfg(not(windows))]
    {
        FirewallStatus {
            allowed: true,
            profile: "Linux/macOS".to_owned(),
            detail: format!("Ensure TCP {DEFAULT_PORT} and UDP 53317 are allowed if using ufw/firewalld."),
        }
    }
}

#[tauri::command]
fn allow_firewall() -> Result<String, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let cmd_script = format!(
            "netsh advfirewall firewall delete rule name=\"QuickTransfer TCP {DEFAULT_PORT}\" >nul 2>&1 & \
             netsh advfirewall firewall delete rule name=\"QuickTransfer UDP 53317\" >nul 2>&1 & \
             netsh advfirewall firewall delete rule name=\"QuickTransfer mDNS 5353\" >nul 2>&1 & \
             netsh advfirewall firewall add rule name=\"QuickTransfer TCP {DEFAULT_PORT}\" dir=in action=allow protocol=TCP localport={DEFAULT_PORT} profile=any >nul && \
             netsh advfirewall firewall add rule name=\"QuickTransfer UDP 53317\" dir=in action=allow protocol=UDP localport=53317 profile=any >nul && \
             netsh advfirewall firewall add rule name=\"QuickTransfer mDNS 5353\" dir=in action=allow protocol=UDP localport=5353 profile=any >nul"
        );
        let ps_launcher = format!(
            "try {{ $p = Start-Process -FilePath 'cmd.exe' -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '/c','{}'; if ($null -eq $p) {{ exit 1 }}; exit $p.ExitCode }} catch {{ exit 1 }}",
            cmd_script.replace('\'', "''")
        );
        let status = std::process::Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &ps_launcher,
            ])
            .status()
            .map_err(|e| format!("Could not launch firewall prompt: {e}"))?;
        if status.success() && check_firewall().allowed {
            Ok(format!("Windows Firewall updated for TCP {DEFAULT_PORT}, UDP 53317, and mDNS 5353."))
        } else if !status.success() {
            Err("Firewall permission was cancelled or failed.".to_owned())
        } else {
            Err("Firewall rules could not be verified. Please retry in Settings.".to_owned())
        }
    }
    #[cfg(not(windows))]
    {
        Ok(format!("Run: sudo ufw allow {DEFAULT_PORT}/tcp && sudo ufw allow 53317/udp"))
    }
}

#[tauri::command]
async fn push_clipboard(state: State<'_, AppState>, peer_id: String) -> Result<(), String> {
    let engine = get_engine(&state)?;
    let peer = find_peer(&engine, &peer_id)?;
    let addr = resolve_peer_addr(&engine, &peer)?;
    let text = arboard::Clipboard::new()
        .and_then(|mut cb| cb.get_text())
        .map_err(|e| format!("Could not read clipboard text: {e}"))?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Clipboard is empty.".into());
    }
    let kind = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        ClipboardKind::Url
    } else {
        ClipboardKind::Text
    };
    let payload = ClipboardPayload {
        kind,
        text: Some(text),
        image_base64: None,
        mime_type: Some("text/plain".into()),
        auto_open_url: false,
    };
    send_clipboard(&engine.identity, &engine.storage, &peer, addr, &payload)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn write_clipboard(text: String) -> Result<(), String> {
    arboard::Clipboard::new()
        .and_then(|mut cb| cb.set_text(text))
        .map_err(|e| format!("Clipboard write failed: {e}"))
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("No path provided.".into());
    }
    open::that_detached(&path).map_err(|e| format!("Could not open '{path}': {e}"))
}

#[tauri::command]
fn show_in_folder(path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err("File no longer exists on disk.".into());
    }
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(format!("/select,{}", target.display()))
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", &path])
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let parent = target.parent().unwrap_or(&target);
        open::that_detached(parent).map_err(|e| e.to_string())
    }
}

#[tauri::command]
async fn save_as(
    state: State<'_, AppState>,
    msg_id: String,
    filename: String,
    move_out: bool,
) -> Result<Option<String>, String> {
    let engine = get_engine(&state)?;
    let picked = rfd::AsyncFileDialog::new()
        .set_title(if move_out {
            "Move file to…"
        } else {
            "Save copy as…"
        })
        .set_file_name(&filename)
        .save_file()
        .await;
    let Some(dest) = picked else {
        return Ok(None);
    };
    let mode = if move_out {
        ExportMode::Move
    } else {
        ExportMode::Copy
    };
    let res = engine
        .save_as(&msg_id, dest.path(), mode)
        .map_err(|e| e.to_string())?;
    Ok(Some(res.saved_path.to_string_lossy().to_string()))
}

#[tauri::command]
async fn pick_vault_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Choose QuickTransfer Storage Folder")
        .pick_folder()
        .await;
    let Some(handle) = picked else {
        return Ok(None);
    };
    let chosen = handle.path().to_path_buf();
    let new_engine = boot_engine(chosen.clone()).await?;

    if let Ok(mut cancel_guard) = state.event_cancel.lock() {
        cancel_guard.cancel();
        let next_cancel = CancellationToken::new();
        spawn_event_forwarder(app, Arc::clone(&new_engine), next_cancel.clone());
        *cancel_guard = next_cancel;
    }

    if let Ok(mut eng_guard) = state.engine.lock() {
        *eng_guard = Some(new_engine);
    }
    if let Ok(mut err_guard) = state.startup_error.lock() {
        *err_guard = None;
    }
    if let Ok(mut cfg) = state.config.lock() {
        cfg.vault_root = Some(chosen.clone());
        save_config(&cfg);
    }

    Ok(Some(chosen.to_string_lossy().to_string()))
}

#[tauri::command]
fn reclaim_vault(state: State<'_, AppState>) -> Result<String, String> {
    let engine = get_engine(&state)?;
    let store = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?;
    let (count, bytes) = engine
        .vault
        .reclaim_exported_vault_copies(&store)
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "Freed {} across {count} exported file(s).",
        format_bytes(bytes)
    ))
}

#[tauri::command]
fn cleanup_vault(state: State<'_, AppState>) -> Result<String, String> {
    let engine = get_engine(&state)?;
    let active_ids = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?
        .active_resumable_job_ids()
        .map_err(|e| e.to_string())?;
    let removed = engine
        .vault
        .cleanup_default_stale(&active_ids)
        .map_err(|e| e.to_string())?;
    Ok(format!("Removed {removed} stale partial file(s)."))
}

#[tauri::command]
fn run_doctor(state: State<'_, AppState>) -> Result<DoctorReport, String> {
    let engine = get_engine(&state)?;
    Ok(engine.doctor())
}

#[tauri::command]
fn toggle_pin(state: State<'_, AppState>, msg_id: String, pinned: bool) -> Result<(), String> {
    let engine = get_engine(&state)?;
    let store = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?;
    store
        .set_chat_pinned(&msg_id, pinned)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_onboarding_done(state: State<'_, AppState>, done: bool) {
    if let Ok(mut cfg) = state.config.lock() {
        cfg.onboarding_done = done;
        save_config(&cfg);
    }
}

#[tauri::command]
fn set_auto_accept(state: State<'_, AppState>, enabled: bool) {
    if let Ok(mut cfg) = state.config.lock() {
        cfg.auto_accept = enabled;
        save_config(&cfg);
    }
}

#[tauri::command]
async fn list_drives() -> Vec<DriveInfo> {
    tokio::task::spawn_blocking(fs_cmds::list_system_drives)
        .await
        .unwrap_or_default()
}

#[tauri::command]
fn list_quick_places(state: State<'_, AppState>) -> Vec<QuickPlace> {
    let vault = state
        .engine
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|e| e.vault.root().to_path_buf()))
        .or_else(|| state.config.lock().ok().and_then(|c| c.vault_root.clone()));
    fs_cmds::list_quick_places(vault.as_deref())
}

#[tauri::command]
async fn list_directory(path: String, show_hidden: bool) -> Result<DirListing, String> {
    tokio::task::spawn_blocking(move || fs_cmds::list_directory(&path, show_hidden))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn scan_vault_breakdown(state: State<'_, AppState>) -> Result<StorageBreakdown, String> {
    let vault = state
        .engine
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|e| e.vault.root().to_path_buf()));
    let Some(root) = vault else {
        return Ok(StorageBreakdown::default());
    };
    tokio::task::spawn_blocking(move || fs_cmds::scan_vault_breakdown(&root))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn reconnect_peer(state: State<'_, AppState>, peer_id: String) -> Result<String, String> {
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
        let _ = store.upsert_peer(&updated);
    }
    let _ = flush_queued_messages(&engine.identity, &engine.storage, &peer, addr).await;
    Ok(addr.to_string())
}

fn install_crash_logger() {
    let log_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(std::env::temp_dir);
    let log_path = log_dir.join("quicktransfer-crash.log");
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::write(&log_path, format!("QuickTransfer panic: {info}\n"));
        default_hook(info);
    }));
}

fn main() {
    install_crash_logger();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    tauri::Builder::default()
        .manage(AppState {
            engine: Mutex::new(None),
            startup_error: Mutex::new(None),
            config: Mutex::new(load_config()),
            event_cancel: Mutex::new(CancellationToken::new()),
        })
        .setup(|app| {
            let handle = app.handle().clone();

            // Create the main window with a guaranteed-writable WebView2 data directory
            // (avoids `Access is denied. (os error 5)` when `%LOCALAPPDATA%` is restricted).
            let wv_data_dir = resolve_webview_data_dir();
            if let Some(win_cfg) = app.config().app.windows.first().cloned() {
                WebviewWindowBuilder::from_config(&handle, &win_cfg)?
                    .data_directory(wv_data_dir)
                    .build()?;
            }

            let cfg = load_config();
            let initial_vault = cfg.vault_root.clone().unwrap_or_else(Vault::default_root);

            let boot = tauri::async_runtime::block_on(boot_engine(initial_vault));
            let state = app.state::<AppState>();
            match boot {
                Ok(eng) => {
                    let cancel = CancellationToken::new();
                    spawn_event_forwarder(handle, Arc::clone(&eng), cancel.clone());
                    if let Ok(mut g) = state.engine.lock() {
                        *g = Some(eng);
                    }
                    if let Ok(mut c) = state.event_cancel.lock() {
                        *c = cancel;
                    }
                }
                Err(err) => {
                    if let Ok(mut e) = state.startup_error.lock() {
                        *e = Some(err);
                    }
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            list_messages,
            generate_qr,
            set_theme,
            set_theme_prefs,
            list_custom_themes,
            open_themes_folder,
            send_chat,
            send_paths,
            pick_and_send_files,
            pick_and_send_folder,
            pair_manual,
            pair_uri,
            list_discovered,
            scan_network,
            request_pair,
            poll_pair_status,
            list_pending_pairs,
            respond_pair,
            check_firewall,
            allow_firewall,
            push_clipboard,
            write_clipboard,
            open_path,
            show_in_folder,
            save_as,
            pick_vault_folder,
            reclaim_vault,
            cleanup_vault,
            run_doctor,
            toggle_pin,
            set_onboarding_done,
            set_auto_accept,
            list_drives,
            list_quick_places,
            list_directory,
            scan_vault_breakdown,
            reconnect_peer,
        ])
        .run(tauri::generate_context!())
        .expect("error while running QuickTransfer Desktop");
}
