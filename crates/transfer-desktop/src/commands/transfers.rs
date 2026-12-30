//! Chat messages, clipboard push, file/folder transfers, and resumable queue commands.

use crate::config::parse_conflict_policy;
use crate::state::{find_peer, get_engine, resolve_peer_addr, AppState, ChatMessageView, ProgressEvent};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio_util::sync::CancellationToken;
use transfer_core::{
    send_clipboard, send_directory, send_file, QuickTransferEngine, SendOptions, TransferProgress,
};
use transfer_protocol::{
    extract_otp_code, ChatMessageKind, ClipboardKind, ClipboardPayload, ConflictPolicy,
    DEFAULT_PORT,
};
use transfer_storage::TransferJob;

pub async fn send_paths_internal(
    app: &AppHandle,
    engine: &QuickTransferEngine,
    peer_id: &str,
    paths: Vec<PathBuf>,
    conflict_policy: ConflictPolicy,
) -> Result<String, String> {
    if paths.is_empty() {
        return Err("No files selected.".into());
    }
    let peer = find_peer(engine, peer_id)?;
    let addr = resolve_peer_addr(engine, &peer)?;
    let keep_awake_state = app.try_state::<AppState>();
    let keep_awake_enabled = keep_awake_state
        .as_ref()
        .and_then(|s| s.config.lock().ok().map(|c| c.keep_awake))
        .unwrap_or(false);
    let _awake_guard = keep_awake_state
        .as_ref()
        .map(|s| s.keep_awake.acquire(keep_awake_enabled));
    let mut files_sent = 0usize;
    let mut folders_sent = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut last_err: Option<String> = None;

    let set_cancel = |key: &str, token: Option<&CancellationToken>| {
        if let Some(state) = app.try_state::<AppState>() {
            if let Ok(mut map) = state.active_cancels.lock() {
                if let Some(t) = token {
                    map.insert(key.to_owned(), t.clone());
                } else {
                    map.remove(key);
                }
            }
        }
    };

    let emit_progress = |app_h: &AppHandle, pid: &str, p: TransferProgress| {
        let eta = if p.bytes_per_sec > 1.0 && p.total_bytes > p.bytes_sent {
            Some(((p.total_bytes - p.bytes_sent) as f64 / p.bytes_per_sec).ceil() as u64)
        } else {
            Some(0)
        };
        let name = p.rel_path.rsplit('/').next().unwrap_or(&p.rel_path).to_owned();
        let _ = app_h.emit(
            "qt-progress",
            ProgressEvent {
                job_id: p.job_id,
                peer_id: pid.to_owned(),
                direction: "send".into(),
                filename: name,
                bytes_done: p.bytes_sent,
                total_bytes: p.total_bytes,
                bytes_per_sec: p.bytes_per_sec,
                eta_secs: eta,
                done: p.bytes_sent >= p.total_bytes,
            },
        );
    };

    for path in paths {
        let cancel_tok = CancellationToken::new();
        let fallback_key = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "transfer".to_owned());
        set_cancel(&fallback_key, Some(&cancel_tok));
        let registered_job = Arc::new(Mutex::new(None::<String>));

        let app_c = app.clone();
        let pid_c = peer_id.to_owned();
        let reg_c = Arc::clone(&registered_job);
        let tok_c = cancel_tok.clone();
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        let mut on_prog = |p: TransferProgress| {
            if let Ok(mut g) = reg_c.lock() {
                if g.as_deref() != Some(p.job_id.as_str()) {
                    *g = Some(p.job_id.clone());
                    if let Some(st) = app_c.try_state::<AppState>() {
                        if let Ok(mut map) = st.active_cancels.lock() {
                            map.insert(p.job_id.clone(), tok_c.clone());
                        }
                    }
                }
            }
            let now = Instant::now();
            if now.duration_since(last_emit).as_millis() >= 120 || p.bytes_sent >= p.total_bytes {
                last_emit = now;
                emit_progress(&app_c, &pid_c, p);
            }
        };

        if path.is_dir() {
            match send_directory(
                &engine.identity,
                &engine.storage,
                &peer,
                addr,
                &path,
                SendOptions {
                    conflict_policy,
                    ..Default::default()
                },
                cancel_tok.clone(),
                &mut on_prog,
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
                SendOptions {
                    conflict_policy,
                    ..Default::default()
                },
                cancel_tok.clone(),
                &mut on_prog,
            )
            .await
            {
                Ok(res) if res.skipped_duplicate => skipped += 1,
                Ok(res) => {
                    files_sent += 1;
                    let name = res.rel_path.rsplit('/').next().unwrap_or(&res.rel_path).to_owned();
                    let _ = app.emit(
                        "qt-progress",
                        ProgressEvent {
                            job_id: res.job_id,
                            peer_id: peer_id.to_owned(),
                            direction: "send".into(),
                            filename: name,
                            bytes_done: res.total_bytes,
                            total_bytes: res.total_bytes,
                            bytes_per_sec: 0.0,
                            eta_secs: Some(0),
                            done: true,
                        },
                    );
                }
                Err(e) => {
                    failed += 1;
                    last_err = Some(e.to_string());
                }
            }
        }

        set_cancel(&fallback_key, None);
        if let Ok(g) = registered_job.lock() {
            if let Some(jid) = g.as_deref() {
                set_cancel(jid, None);
            }
        };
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
pub fn list_messages(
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
        "links" => {
            m.kind == ChatMessageKind::Url
                || m.body.contains("http://")
                || m.body.contains("https://")
        }
        "pinned" => m.is_pinned,
        _ => true,
    });

    Ok(rows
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
        .collect())
}

#[tauri::command]
pub async fn send_chat(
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

fn current_conflict_policy(state: &AppState) -> ConflictPolicy {
    state
        .config
        .lock()
        .map(|c| parse_conflict_policy(&c.conflict_policy))
        .unwrap_or_default()
}

#[tauri::command]
pub async fn send_paths(
    app: AppHandle,
    state: State<'_, AppState>,
    peer_id: String,
    paths: Vec<String>,
) -> Result<String, String> {
    let engine = get_engine(&state)?;
    let policy = current_conflict_policy(&state);
    let path_bufs = paths.into_iter().map(PathBuf::from).collect();
    send_paths_internal(&app, &engine, &peer_id, path_bufs, policy).await
}

#[tauri::command]
pub async fn pick_and_send_files(
    app: AppHandle,
    state: State<'_, AppState>,
    peer_id: String,
) -> Result<Option<String>, String> {
    let engine = get_engine(&state)?;
    let policy = current_conflict_policy(&state);
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Select files to send")
        .pick_files()
        .await;
    let Some(handles) = picked else {
        return Ok(None);
    };
    let paths = handles.into_iter().map(|h| h.path().to_path_buf()).collect();
    send_paths_internal(&app, &engine, &peer_id, paths, policy)
        .await
        .map(Some)
}

#[tauri::command]
pub async fn pick_and_send_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    peer_id: String,
) -> Result<Option<String>, String> {
    let engine = get_engine(&state)?;
    let policy = current_conflict_policy(&state);
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Select folder to send (no zip needed)")
        .pick_folder()
        .await;
    let Some(handle) = picked else {
        return Ok(None);
    };
    send_paths_internal(&app, &engine, &peer_id, vec![handle.path().to_path_buf()], policy)
        .await
        .map(Some)
}

#[tauri::command]
pub fn cancel_transfer(state: State<'_, AppState>, job_id: String) -> bool {
    if let Ok(map) = state.active_cancels.lock() {
        if let Some(tok) = map.get(&job_id) {
            tok.cancel();
            return true;
        }
    }
    false
}

#[tauri::command]
pub fn list_transfer_jobs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<TransferJob>, String> {
    let engine = get_engine(&state)?;
    let store = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?;
    store
        .list_jobs(limit.unwrap_or(40))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_transfer_job(state: State<'_, AppState>, job_id: String) -> Result<bool, String> {
    let engine = get_engine(&state)?;
    let store = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?;
    store.delete_job(&job_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn retry_transfer_job(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
) -> Result<String, String> {
    let engine = get_engine(&state)?;
    let job = {
        let store = engine
            .storage
            .lock()
            .map_err(|_| "Storage lock poisoned.".to_owned())?;
        store
            .get_job(&job_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Transfer job not found.".to_owned())?
    };
    let Some(local_path) = job.local_path else {
        return Err("Original file path is unavailable for retry.".to_owned());
    };
    if !Path::new(&local_path).exists() {
        return Err("Original file was moved or deleted.".to_owned());
    }
    let policy = current_conflict_policy(&state);
    send_paths_internal(&app, &engine, &job.peer_id, vec![PathBuf::from(local_path)], policy).await
}

fn encode_rgba_to_bmp(width: usize, height: usize, rgba: &[u8]) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 || rgba.len() < width * height * 4 {
        return Err("Clipboard image buffer was empty or invalid.".into());
    }
    let row_raw = width * 3;
    let row_pad = (4 - (row_raw % 4)) % 4;
    let stride = row_raw + row_pad;
    let pixel_bytes = stride
        .checked_mul(height)
        .ok_or_else(|| "Clipboard image too large.".to_owned())?;
    let file_size = 54u32
        .checked_add(u32::try_from(pixel_bytes).map_err(|_| "Clipboard image too large.")?)
        .ok_or_else(|| "Clipboard image too large.".to_owned())?;

    let mut out = Vec::with_capacity(file_size as usize);
    // BITMAPFILEHEADER (14 bytes)
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&file_size.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    // BITMAPINFOHEADER (40 bytes)
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    let pad = [0u8; 3];
    for y in (0..height).rev() {
        let row_start = y * width * 4;
        for x in 0..width {
            let i = row_start + x * 4;
            out.push(rgba[i + 2]);
            out.push(rgba[i + 1]);
            out.push(rgba[i]);
        }
        out.extend_from_slice(&pad[..row_pad]);
    }
    Ok(out)
}

#[tauri::command]
pub async fn push_clipboard(
    app: AppHandle,
    state: State<'_, AppState>,
    peer_id: String,
) -> Result<String, String> {
    let engine = get_engine(&state)?;
    let peer = find_peer(&engine, &peer_id)?;
    let addr = resolve_peer_addr(&engine, &peer)?;

    let mut cb = arboard::Clipboard::new()
        .map_err(|e| format!("Could not access clipboard: {e}"))?;

    if let Ok(text) = cb.get_text() {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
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
                .map_err(|e| e.to_string())?;
            return Ok(if kind == ClipboardKind::Url {
                "Sent clipboard link".into()
            } else {
                "Sent clipboard text".into()
            });
        }
    }

    if let Ok(img) = cb.get_image() {
        let (w, h) = (img.width, img.height);
        let bmp = encode_rgba_to_bmp(w, h, &img.bytes)?;
        let ts = transfer_storage::now_unix_secs();
        let tmp_path = crate::config::config_dir().join(format!("clipboard_{ts}.bmp"));
        std::fs::write(&tmp_path, &bmp).map_err(|e| format!("Could not stage image: {e}"))?;
        let policy = current_conflict_policy(&state);
        let res = send_paths_internal(&app, &engine, &peer_id, vec![tmp_path.clone()], policy).await;
        let _ = std::fs::remove_file(&tmp_path);
        return res.map(|_| format!("Sent clipboard image ({w}×{h})"));
    }

    Err("Clipboard has no text or image.".into())
}

#[tauri::command]
pub fn toggle_pin(state: State<'_, AppState>, msg_id: String, pinned: bool) -> Result<(), String> {
    let engine = get_engine(&state)?;
    let store = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?;
    store
        .set_chat_pinned(&msg_id, pinned)
        .map_err(|e| e.to_string())
}
