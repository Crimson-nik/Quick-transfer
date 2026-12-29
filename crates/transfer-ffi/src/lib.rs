//! Android JNI bridge wrapping `QuickTransferEngine`.
//!
//! All methods return JSON envelopes (`{"ok": true, "data": ...}` or `{"ok": false, "error": "..."}`)
//! so Kotlin/Jetpack Compose can interact cleanly without fragile generated binding skew.

mod fs_search;

use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use serde::Serialize;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;
use tokio::sync::broadcast::error::RecvError;
use tokio_util::sync::CancellationToken;
use transfer_core::{
    category_folder, fetch_peer_info, flush_queued_messages, pair_with_payload, pair_with_peer,
    poll_pair_request, request_pair_with_peer, send_file, EngineConfig, EngineEvent,
    QuickTransferEngine, SendOptions,
};
use transfer_discovery::{list_lan_ipv4_strings, parse_manual_addr};
use transfer_protocol::{ConflictPolicy, QrPairingPayload, DEFAULT_PORT};
use transfer_storage::{ExportMode, TrustedPeer};

#[derive(Debug, Clone, Serialize)]
struct TransferProgressItem {
    job_id: String,
    peer_id: String,
    direction: String,
    filename: String,
    bytes_done: u64,
    total_bytes: u64,
    bytes_per_sec: f64,
    eta_secs: u64,
    done: bool,
    #[serde(skip)]
    updated_at: Instant,
}

static RUNTIME: OnceLock<Runtime> = OnceLock::new();
static ENGINE: OnceLock<Mutex<Option<Arc<QuickTransferEngine>>>> = OnceLock::new();
static PROGRESS: OnceLock<Mutex<HashMap<String, TransferProgressItem>>> = OnceLock::new();
static CANCEL_MAP: OnceLock<Mutex<HashMap<String, CancellationToken>>> = OnceLock::new();
static CONFLICT_POLICY: OnceLock<Mutex<ConflictPolicy>> = OnceLock::new();

fn conflict_policy_slot() -> &'static Mutex<ConflictPolicy> {
    CONFLICT_POLICY.get_or_init(|| Mutex::new(ConflictPolicy::AutoRename))
}

fn cancel_map() -> &'static Mutex<HashMap<String, CancellationToken>> {
    CANCEL_MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn progress_map() -> &'static Mutex<HashMap<String, TransferProgressItem>> {
    PROGRESS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn record_progress(item: TransferProgressItem) {
    if let Ok(mut map) = progress_map().lock() {
        map.insert(item.job_id.clone(), item);
    }
}

fn spawn_ffi_event_listener(engine: Arc<QuickTransferEngine>) {
    let mut rx = engine.subscribe();
    rt().spawn(async move {
        let mut rates: HashMap<String, (Instant, u64)> = HashMap::new();
        loop {
            match rx.recv().await {
                Ok(EngineEvent::TransferProgress {
                    job_id,
                    peer_id,
                    rel_path,
                    verified_bytes,
                    total_bytes,
                }) => {
                    let now = Instant::now();
                    let entry = rates.entry(job_id.clone()).or_insert((now, verified_bytes));
                    let dt = now.duration_since(entry.0).as_secs_f64();
                    let bps = if dt > 0.05 {
                        let d = verified_bytes.saturating_sub(entry.1);
                        *entry = (now, verified_bytes);
                        d as f64 / dt
                    } else {
                        progress_map()
                            .lock()
                            .ok()
                            .and_then(|m| m.get(&job_id).map(|i| i.bytes_per_sec))
                            .unwrap_or(0.0)
                    };
                    let eta = if bps > 1.0 && total_bytes > verified_bytes {
                        ((total_bytes - verified_bytes) as f64 / bps).ceil() as u64
                    } else {
                        0
                    };
                    let name = rel_path.rsplit('/').next().unwrap_or(&rel_path).to_owned();
                    record_progress(TransferProgressItem {
                        job_id,
                        peer_id,
                        direction: "recv".into(),
                        filename: name,
                        bytes_done: verified_bytes,
                        total_bytes,
                        bytes_per_sec: bps,
                        eta_secs: eta,
                        done: verified_bytes >= total_bytes,
                        updated_at: now,
                    });
                }
                Ok(EngineEvent::TransferCompleted {
                    job_id,
                    peer_id,
                    rel_path,
                    total_bytes,
                    ..
                }) => {
                    rates.remove(&job_id);
                    let name = rel_path.rsplit('/').next().unwrap_or(&rel_path).to_owned();
                    record_progress(TransferProgressItem {
                        job_id,
                        peer_id,
                        direction: "recv".into(),
                        filename: name,
                        bytes_done: total_bytes,
                        total_bytes,
                        bytes_per_sec: 0.0,
                        eta_secs: 0,
                        done: true,
                        updated_at: Instant::now(),
                    });
                }
                Ok(_) => {}
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            }
        }
    });
}

fn rt() -> &'static Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Tokio runtime init failed")
    })
}

fn engine_slot() -> &'static std::sync::Mutex<Option<Arc<QuickTransferEngine>>> {
    ENGINE.get_or_init(|| std::sync::Mutex::new(None))
}

fn get_engine() -> Result<Arc<QuickTransferEngine>, String> {
    engine_slot()
        .lock()
        .map_err(|_| "Engine lock busy.".to_owned())?
        .clone()
        .ok_or_else(|| "Engine is not started yet.".to_owned())
}

#[derive(Serialize)]
struct OkResp<T: Serialize> {
    ok: bool,
    data: T,
}

#[derive(Serialize)]
struct ErrResp {
    ok: bool,
    error: String,
}

fn json_ok<T: Serialize>(data: T) -> String {
    serde_json::to_string(&OkResp { ok: true, data })
        .unwrap_or_else(|e| json_err(format!("JSON encode error: {e}")))
}

fn json_err(msg: impl Into<String>) -> String {
    serde_json::to_string(&ErrResp {
        ok: false,
        error: msg.into(),
    })
    .unwrap_or_else(|_| r#"{"ok":false,"error":"serialization error"}"#.to_owned())
}

fn to_jstring(env: &mut JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map(|js| js.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

fn jni_guard(env: &mut JNIEnv, f: impl FnOnce(&mut JNIEnv) -> String) -> jstring {
    let out = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(env))) {
        Ok(s) => s,
        Err(_) => json_err("Internal engine error (recovered safely without crashing)."),
    };
    to_jstring(env, &out)
}

fn get_str(env: &mut JNIEnv, s: &JString) -> Result<String, String> {
    env.get_string(s)
        .map(Into::into)
        .map_err(|e| format!("Invalid string argument: {e}"))
}

fn peer_addr(peer: &TrustedPeer) -> Result<SocketAddr, String> {
    let ip = peer
        .last_ip
        .as_deref()
        .ok_or_else(|| format!("No IP address known for '{}'.", peer.display_name))?;
    let port = peer.last_port.unwrap_or(DEFAULT_PORT);
    format!("{ip}:{port}")
        .parse()
        .map_err(|e| format!("Invalid saved peer address: {e}"))
}

fn find_peer(engine: &QuickTransferEngine, peer_id: &str) -> Result<TrustedPeer, String> {
    let store = engine
        .storage
        .lock()
        .map_err(|_| "Storage busy.".to_owned())?;
    store
        .get_peer(peer_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Peer '{peer_id}' not found."))
}

/// Starts (or returns running) `QuickTransferEngine` rooted at `vault_dir`.
#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeStart(
    mut env: JNIEnv,
    _class: JClass,
    display_name: JString,
    vault_dir: JString,
) -> jstring {
    let name = match get_str(&mut env, &display_name) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let dir = match get_str(&mut env, &vault_dir) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };

    let res = rt().block_on(async move {
        if let Some(existing) = engine_slot().lock().ok().and_then(|g| g.clone()) {
            return Ok::<_, String>(serde_json::json!({
                "device_id": existing.identity.device_id,
                "display_name": existing.identity.display_name,
                "port": existing.bound_addr.port(),
                "vault_root": existing.vault.root().to_string_lossy(),
            }));
        }
        let engine = QuickTransferEngine::start(EngineConfig {
            display_name: name,
            vault_root: PathBuf::from(dir),
            listen_port: DEFAULT_PORT,
            default_auto_accept: true,
            enable_discovery: true,
        })
        .await
        .map_err(|e| e.to_string())?;

        let info = serde_json::json!({
            "device_id": engine.identity.device_id,
            "display_name": engine.identity.display_name,
            "port": engine.bound_addr.port(),
            "vault_root": engine.vault.root().to_string_lossy(),
        });
        let arc_engine = Arc::new(engine);
        spawn_ffi_event_listener(Arc::clone(&arc_engine));
        if let Ok(mut slot) = engine_slot().lock() {
            *slot = Some(arc_engine);
        }
        Ok(info)
    });

    let out = match res {
        Ok(v) => json_ok(v),
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeGetQr(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let out = match get_engine() {
        Ok(engine) => {
            let qr = engine.generate_pairing_qr();
            let uri = qr.to_uri().unwrap_or_default();
            json_ok(serde_json::json!({ "payload": qr, "uri": uri }))
        }
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativePairManual(
    mut env: JNIEnv,
    _class: JClass,
    addr_str: JString,
    pin_str: JString,
) -> jstring {
    let addr_raw = match get_str(&mut env, &addr_str) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let pin = match get_str(&mut env, &pin_str) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let out = match get_engine() {
        Ok(engine) => match parse_manual_addr(&addr_raw, DEFAULT_PORT) {
            Ok(addr) => match rt().block_on(pair_with_peer(
                &engine.identity,
                &engine.storage,
                addr,
                &pin,
                None,
            )) {
                Ok(peer) => json_ok(peer),
                Err(e) => json_err(e.to_string()),
            },
            Err(e) => json_err(e.to_string()),
        },
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativePairUri(
    mut env: JNIEnv,
    _class: JClass,
    uri_str: JString,
) -> jstring {
    let uri = match get_str(&mut env, &uri_str) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let out = match (get_engine(), QrPairingPayload::parse(&uri)) {
        (Ok(engine), Ok(payload)) => {
            match rt().block_on(pair_with_payload(&engine.identity, &engine.storage, &payload)) {
                Ok(peer) => json_ok(peer),
                Err(e) => json_err(e.to_string()),
            }
        }
        (Err(e), _) => json_err(e),
        (_, Err(e)) => json_err(e.to_string()),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeGetLocalIps(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    to_jstring(&mut env, &json_ok(list_lan_ipv4_strings()))
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeListDiscovered(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let out = match get_engine() {
        Ok(engine) => json_ok(engine.discovered_peers()),
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeScanNetwork(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let out = match get_engine() {
        Ok(engine) => {
            let found = rt().block_on(engine.scan_nearby_peers());
            json_ok(found)
        }
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeRequestPair(
    mut env: JNIEnv,
    _class: JClass,
    addr_str: JString,
    expected_fp: JString,
) -> jstring {
    let addr_raw = match get_str(&mut env, &addr_str) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let fp_raw = get_str(&mut env, &expected_fp).unwrap_or_default();
    let fp_opt = if fp_raw.trim().is_empty() {
        None
    } else {
        Some(fp_raw.trim())
    };
    let out = match (get_engine(), parse_manual_addr(&addr_raw, DEFAULT_PORT)) {
        (Ok(engine), Ok(addr)) => match rt().block_on(request_pair_with_peer(
            &engine.identity,
            addr,
            fp_opt,
        )) {
            Ok((init, pinned_fp)) => json_ok(serde_json::json!({
                "request_id": init.request_id,
                "sas_code": init.sas_code,
                "status": init.status,
                "pinned_fp": pinned_fp,
                "addr": addr.to_string(),
            })),
            Err(e) => json_err(e.to_string()),
        },
        (Err(e), _) => json_err(e),
        (_, Err(e)) => json_err(e.to_string()),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativePollPairStatus(
    mut env: JNIEnv,
    _class: JClass,
    addr_str: JString,
    pinned_fp: JString,
    request_id: JString,
) -> jstring {
    let addr_raw = match get_str(&mut env, &addr_str) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let fp = match get_str(&mut env, &pinned_fp) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let req_id = match get_str(&mut env, &request_id) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let out = match (get_engine(), parse_manual_addr(&addr_raw, DEFAULT_PORT)) {
        (Ok(engine), Ok(addr)) => match rt().block_on(poll_pair_request(
            &engine.storage,
            addr,
            fp.trim(),
            req_id.trim(),
        )) {
            Ok((status, peer_opt)) => {
                if let Some(ref peer) = peer_opt {
                    let _ = rt().block_on(flush_queued_messages(
                        &engine.identity,
                        &engine.storage,
                        peer,
                        addr,
                    ));
                }
                json_ok(serde_json::json!({
                    "status": status,
                    "peer": peer_opt,
                }))
            }
            Err(e) => json_err(e.to_string()),
        },
        (Err(e), _) => json_err(e),
        (_, Err(e)) => json_err(e.to_string()),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeListPendingPairs(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let out = match get_engine() {
        Ok(engine) => json_ok(engine.list_pending_pairs()),
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeRespondPair(
    mut env: JNIEnv,
    _class: JClass,
    request_id: JString,
    accept: jni::sys::jboolean,
) -> jstring {
    let req_id = match get_str(&mut env, &request_id) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let out = match get_engine() {
        Ok(engine) => {
            if accept != 0 {
                match engine.accept_pair_request(req_id.trim()) {
                    Ok(peer) => json_ok(serde_json::json!({ "accepted": true, "peer": peer })),
                    Err(e) => json_err(e.to_string()),
                }
            } else {
                let declined = engine.decline_pair_request(req_id.trim());
                json_ok(serde_json::json!({ "accepted": false, "declined": declined }))
            }
        }
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeListPeers(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let out = match get_engine() {
        Ok(engine) => match engine.trusted_peers() {
            Ok(peers) => json_ok(peers),
            Err(e) => json_err(e.to_string()),
        },
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeListMessages(
    mut env: JNIEnv,
    _class: JClass,
    peer_id: JString,
) -> jstring {
    let pid = match get_str(&mut env, &peer_id) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let out = match get_engine() {
        Ok(engine) => match engine.storage.lock() {
            Ok(store) => match store.list_chat_messages(&pid, 200) {
                Ok(msgs) => {
                    let enriched: Vec<_> = msgs
                        .into_iter()
                        .map(|m| {
                            let resolved = store.resolve_accessible_path(&m.msg_id).ok().flatten();
                            serde_json::json!({
                                "msg": m,
                                "accessible_path": resolved,
                            })
                        })
                        .collect();
                    json_ok(enriched)
                }
                Err(e) => json_err(e.to_string()),
            },
            Err(_) => json_err("Storage busy."),
        },
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeSendMessage(
    mut env: JNIEnv,
    _class: JClass,
    peer_id: JString,
    text: JString,
) -> jstring {
    let pid = match get_str(&mut env, &peer_id) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let body = match get_str(&mut env, &text) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let out = match get_engine() {
        Ok(engine) => match find_peer(&engine, &pid).and_then(|p| Ok((peer_addr(&p)?, p))) {
            Ok((addr, peer)) => match rt().block_on(engine.send_message(&peer, addr, &body)) {
                Ok(msg) => json_ok(msg),
                Err(e) => json_err(e.to_string()),
            },
            Err(e) => json_err(e),
        },
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeSendFile(
    mut env: JNIEnv,
    _class: JClass,
    peer_id: JString,
    file_path: JString,
) -> jstring {
    let pid = match get_str(&mut env, &peer_id) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let path_str = match get_str(&mut env, &file_path) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let out = match get_engine() {
        Ok(engine) => match find_peer(&engine, &pid).and_then(|p| Ok((peer_addr(&p)?, p))) {
            Ok((addr, peer)) => {
                let p = PathBuf::from(&path_str);
                let pid_copy = pid.clone();
                let cancel_tok = CancellationToken::new();
                let fname_key = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "file".to_owned());
                if let Ok(mut cm) = cancel_map().lock() {
                    cm.insert(fname_key.clone(), cancel_tok.clone());
                }
                let tracked_job = Arc::new(Mutex::new(None::<String>));
                let tracked_c = Arc::clone(&tracked_job);
                let tok_c = cancel_tok.clone();
                let active_policy = conflict_policy_slot()
                    .lock()
                    .map(|g| *g)
                    .unwrap_or(ConflictPolicy::AutoRename);
                let res = rt().block_on(send_file(
                    &engine.identity,
                    &engine.storage,
                    &peer,
                    addr,
                    &p,
                    None,
                    SendOptions {
                        conflict_policy: active_policy,
                        ..Default::default()
                    },
                    cancel_tok,
                    move |prog| {
                        if let Ok(mut g) = tracked_c.lock() {
                            if g.as_deref() != Some(prog.job_id.as_str()) {
                                *g = Some(prog.job_id.clone());
                                if let Ok(mut cm) = cancel_map().lock() {
                                    cm.insert(prog.job_id.clone(), tok_c.clone());
                                }
                            }
                        }
                        let eta = if prog.bytes_per_sec > 1.0 && prog.total_bytes > prog.bytes_sent {
                            ((prog.total_bytes - prog.bytes_sent) as f64 / prog.bytes_per_sec).ceil() as u64
                        } else {
                            0
                        };
                        let name = prog.rel_path.rsplit('/').next().unwrap_or(&prog.rel_path).to_owned();
                        record_progress(TransferProgressItem {
                            job_id: prog.job_id,
                            peer_id: pid_copy.clone(),
                            direction: "send".into(),
                            filename: name,
                            bytes_done: prog.bytes_sent,
                            total_bytes: prog.total_bytes,
                            bytes_per_sec: prog.bytes_per_sec,
                            eta_secs: eta,
                            done: prog.bytes_sent >= prog.total_bytes,
                            updated_at: Instant::now(),
                        });
                    },
                ));
                if let Ok(mut cm) = cancel_map().lock() {
                    cm.remove(&fname_key);
                    if let Ok(g) = tracked_job.lock() {
                        if let Some(jid) = g.as_deref() {
                            cm.remove(jid);
                        }
                    }
                }
                match res {
                    Ok(res) => {
                        let name = res.rel_path.rsplit('/').next().unwrap_or(&res.rel_path).to_owned();
                        record_progress(TransferProgressItem {
                            job_id: res.job_id.clone(),
                            peer_id: pid.clone(),
                            direction: "send".into(),
                            filename: name,
                            bytes_done: res.total_bytes,
                            total_bytes: res.total_bytes,
                            bytes_per_sec: 0.0,
                            eta_secs: 0,
                            done: true,
                            updated_at: Instant::now(),
                        });
                        json_ok(serde_json::json!({
                            "job_id": res.job_id,
                            "msg_id": res.msg_id,
                            "rel_path": res.rel_path,
                            "total_bytes": res.total_bytes,
                            "resumed_bytes": res.resumed_bytes,
                            "skipped_duplicate": res.skipped_duplicate,
                        }))
                    }
                    Err(e) => json_err(e.to_string()),
                }
            }
            Err(e) => json_err(e),
        },
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeSaveAs(
    mut env: JNIEnv,
    _class: JClass,
    msg_id: JString,
    dest_path: JString,
    move_out: jni::sys::jboolean,
) -> jstring {
    let mid = match get_str(&mut env, &msg_id) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let dest = match get_str(&mut env, &dest_path) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &json_err(e)),
    };
    let mode = if move_out != 0 {
        ExportMode::Move
    } else {
        ExportMode::Copy
    };
    let out = match get_engine() {
        Ok(engine) => match engine.save_as(&mid, &PathBuf::from(&dest), mode) {
            Ok(res) => json_ok(serde_json::json!({
                "saved_path": res.saved_path.to_string_lossy(),
                "vault_copy_retained": res.vault_copy_retained,
            })),
            Err(e) => json_err(e.to_string()),
        },
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeDoctor(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let out = match get_engine() {
        Ok(engine) => json_ok(engine.doctor()),
        Err(e) => json_err(e),
    };
    to_jstring(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativePollTransferProgress(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    jni_guard(&mut env, |_| {
        let now = Instant::now();
        let items: Vec<TransferProgressItem> = progress_map()
            .lock()
            .map(|mut map| {
                map.retain(|_, v| !v.done || now.duration_since(v.updated_at) < Duration::from_secs(3));
                map.values().cloned().collect()
            })
            .unwrap_or_default();
        json_ok(items)
    })
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeCheckPeerOnline(
    mut env: JNIEnv,
    _class: JClass,
    peer_id: JString,
) -> jstring {
    jni_guard(&mut env, |env| {
        let pid = match get_str(env, &peer_id) {
            Ok(s) => s,
            Err(e) => return json_err(e),
        };
        match get_engine().and_then(|e| Ok((find_peer(&e, &pid)?, e))) {
            Ok((peer, engine)) => {
                let discovered = engine.discovered_peers();
                let candidate = discovered
                    .iter()
                    .find(|d| d.device_id == peer.device_id)
                    .map(|d| SocketAddr::new(d.ip, d.port))
                    .or_else(|| peer_addr(&peer).ok());
                match candidate {
                    Some(addr) => {
                        let t0 = Instant::now();
                        // CRITICAL: create tokio::time::timeout INSIDE async block so the Tokio reactor is active!
                        let res = rt().block_on(async move {
                            tokio::time::timeout(
                                Duration::from_millis(2200),
                                fetch_peer_info(addr),
                            )
                            .await
                        });
                        match res {
                            Ok(Ok((_info, fp))) if fp.eq_ignore_ascii_case(&peer.cert_sha256) => {
                                let ms = t0.elapsed().as_millis() as u64;
                                let new_ip = addr.ip().to_string();
                                let new_port = addr.port();
                                let now = transfer_storage::now_unix_secs();
                                let needs_flush = if let Ok(store) = engine.storage.lock() {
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
                                };
                                if needs_flush {
                                    let _ = rt().block_on(flush_queued_messages(
                                        &engine.identity,
                                        &engine.storage,
                                        &peer,
                                        addr,
                                    ));
                                }
                                json_ok(serde_json::json!({
                                    "online": true,
                                    "latency_ms": ms,
                                    "ip": new_ip,
                                    "port": new_port,
                                }))
                            }
                            _ => json_ok(serde_json::json!({ "online": false })),
                        }
                    }
                    None => json_ok(serde_json::json!({ "online": false })),
                }
            }
            Err(e) => json_err(e),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeForgetPeer(
    mut env: JNIEnv,
    _class: JClass,
    peer_id: JString,
) -> jstring {
    jni_guard(&mut env, |env| {
        let pid = match get_str(env, &peer_id) {
            Ok(s) => s,
            Err(e) => return json_err(e),
        };
        match get_engine() {
            Ok(engine) => match engine.storage.lock() {
                Ok(store) => match store.remove_peer(&pid) {
                    Ok(removed) => json_ok(removed),
                    Err(e) => json_err(e.to_string()),
                },
                Err(_) => json_err("Storage busy."),
            },
            Err(e) => json_err(e),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeCategoryFolder(
    mut env: JNIEnv,
    _class: JClass,
    filename: JString,
) -> jstring {
    jni_guard(&mut env, |env| {
        let name = get_str(env, &filename).unwrap_or_default();
        json_ok(category_folder(&name))
    })
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeCancelTransfer(
    mut env: JNIEnv,
    _class: JClass,
    job_id: JString,
) -> jstring {
    jni_guard(&mut env, |env| {
        let jid = get_str(env, &job_id).unwrap_or_default();
        let found = cancel_map()
            .lock()
            .ok()
            .and_then(|map| map.get(&jid).cloned())
            .map(|tok| {
                tok.cancel();
                true
            })
            .unwrap_or(false);
        json_ok(found)
    })
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeListJobs(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    jni_guard(&mut env, |_| match get_engine() {
        Ok(engine) => match engine.storage.lock() {
            Ok(store) => match store.list_jobs(30) {
                Ok(jobs) => json_ok(jobs),
                Err(e) => json_err(e.to_string()),
            },
            Err(_) => json_err("Storage busy."),
        },
        Err(e) => json_err(e),
    })
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeSendClipboardText(
    mut env: JNIEnv,
    _class: JClass,
    peer_id: JString,
    text: JString,
) -> jstring {
    jni_guard(&mut env, |env| {
        let pid = match get_str(env, &peer_id) {
            Ok(s) => s,
            Err(e) => return json_err(e),
        };
        let body = match get_str(env, &text) {
            Ok(s) => s,
            Err(e) => return json_err(e),
        };
        let trimmed = body.trim();
        if trimmed.is_empty() {
            return json_err("Clipboard is empty.");
        }
        let kind = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            transfer_protocol::ClipboardKind::Url
        } else {
            transfer_protocol::ClipboardKind::Text
        };
        let payload = transfer_protocol::ClipboardPayload {
            kind,
            text: Some(body),
            image_base64: None,
            mime_type: Some("text/plain".into()),
            auto_open_url: false,
        };
        match get_engine().and_then(|e| {
            let p = find_peer(&e, &pid)?;
            let a = peer_addr(&p)?;
            Ok((e, p, a))
        }) {
            Ok((engine, peer, addr)) => match rt().block_on(transfer_core::send_clipboard(
                &engine.identity,
                &engine.storage,
                &peer,
                addr,
                &payload,
            )) {
                Ok(()) => json_ok(true),
                Err(e) => json_err(e.to_string()),
            },
            Err(e) => json_err(e),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeSearchFiles(
    mut env: JNIEnv,
    _class: JClass,
    root_dir: JString,
    query: JString,
    max_results: jni::sys::jint,
    category: JString,
) -> jstring {
    jni_guard(&mut env, |env| {
        let root_str = match get_str(env, &root_dir) {
            Ok(s) => s,
            Err(e) => return json_err(e),
        };
        let q = get_str(env, &query).unwrap_or_default();
        let cat = get_str(env, &category).unwrap_or_default();
        let root = PathBuf::from(root_str.trim());
        if !root.exists() || !root.is_dir() {
            return json_err("Folder not found or inaccessible.");
        }
        let limit = (max_results.max(1) as usize).min(300);
        let resp = fs_search::search_files(&root, &q, limit, &cat);
        json_ok(resp)
    })
}

#[no_mangle]
pub extern "system" fn Java_app_quicktransfer_QuickTransferBridge_nativeSetConflictPolicy(
    mut env: JNIEnv,
    _class: JClass,
    policy: JString,
) -> jstring {
    jni_guard(&mut env, |env| {
        let raw = get_str(env, &policy).unwrap_or_default();
        let parsed = match raw.as_str() {
            "skip" => ConflictPolicy::Skip,
            "overwrite" => ConflictPolicy::Overwrite,
            _ => ConflictPolicy::AutoRename,
        };
        if let Ok(mut slot) = conflict_policy_slot().lock() {
            *slot = parsed;
        }
        json_ok(raw)
    })
}
