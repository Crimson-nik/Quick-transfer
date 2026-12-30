//! File Manager, Vault, export, preview, and OS file-launch commands.

use crate::fs_cmds::{self, DirListing, DriveInfo, QuickPlace, StorageBreakdown};
use crate::state::{get_engine, normalize_local_path, AppState};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::State;
use transfer_storage::ExportMode;

type DrivesCache = Mutex<Option<(Instant, Vec<DriveInfo>)>>;
static DRIVES_CACHE: OnceLock<DrivesCache> = OnceLock::new();

#[tauri::command]
pub async fn list_drives() -> Vec<DriveInfo> {
    tokio::task::spawn_blocking(|| {
        let cache = DRIVES_CACHE.get_or_init(|| Mutex::new(None));
        if let Ok(guard) = cache.lock() {
            if let Some((ts, ref cached)) = *guard {
                if ts.elapsed() < Duration::from_secs(15) {
                    return cached
                        .iter()
                        .cloned()
                        .map(|mut d| {
                            let p = Path::new(&d.root);
                            if p.exists() {
                                if let Ok(free) = fs2::available_space(p) {
                                    d.free_bytes = free;
                                }
                            }
                            d
                        })
                        .collect();
                }
            }
        }
        let fresh = fs_cmds::list_system_drives();
        if let Ok(mut guard) = cache.lock() {
            *guard = Some((Instant::now(), fresh.clone()));
        }
        fresh
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
pub fn list_quick_places(state: State<'_, AppState>) -> Vec<QuickPlace> {
    let vault = state
        .engine
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|e| e.vault.root().to_path_buf()))
        .or_else(|| state.config.lock().ok().and_then(|c| c.vault_root.clone()));
    fs_cmds::list_quick_places(vault.as_deref())
}

#[tauri::command]
pub async fn list_directory(path: String, show_hidden: bool) -> Result<DirListing, String> {
    tokio::task::spawn_blocking(move || fs_cmds::list_directory(&path, show_hidden))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn search_files(
    root: String,
    query: String,
    max_results: Option<usize>,
    category: Option<String>,
) -> Result<transfer_core::SearchResponse, String> {
    let root_path = normalize_local_path(&root);
    if !root_path.exists() || !root_path.is_dir() {
        return Err("Folder not found or inaccessible.".into());
    }
    let limit = max_results.unwrap_or(100).clamp(1, 300);
    let cat = category.unwrap_or_default();
    tokio::task::spawn_blocking(move || transfer_core::search_files(&root_path, &query, limit, &cat))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn scan_vault_breakdown(state: State<'_, AppState>) -> Result<StorageBreakdown, String> {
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
pub async fn create_folder(parent: String, name: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || fs_cmds::create_folder(&parent, &name))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn rename_entry(path: String, new_name: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || fs_cmds::rename_entry(&path, &new_name))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn delete_entry(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || fs_cmds::delete_entry(&path))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_media_preview(
    state: State<'_, AppState>,
    msg_id: String,
) -> Result<Option<String>, String> {
    let engine = get_engine(&state)?;
    let path_opt = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?
        .resolve_accessible_path(&msg_id)
        .map_err(|e| e.to_string())?;
    let Some(raw) = path_opt else {
        return Ok(None);
    };
    tokio::task::spawn_blocking(move || {
        let clean = normalize_local_path(&raw);
        if !std::fs::metadata(&clean).is_ok_and(|m| m.is_file() && m.len() <= 5 * 1024 * 1024) {
            return Ok(None);
        }
        let ext = clean
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let mime = match ext.as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "png" => "image/png",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "bmp" => "image/bmp",
            _ => return Ok(None),
        };
        let bytes = std::fs::read(&clean).map_err(|e| e.to_string())?;
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        Ok(Some(format!("data:{mime};base64,{b64}")))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn open_path(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        if path.trim().is_empty() {
            return Err("No path provided.".into());
        }
        let clean = normalize_local_path(&path);
        if !clean.exists() {
            return Err(format!("File not found on disk: {}", clean.display()));
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            use std::process::Stdio;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let parent = clean.parent().unwrap_or_else(|| Path::new("C:\\"));
            let escaped = clean.to_string_lossy().replace('"', "");
            let rundll = std::process::Command::new(r"C:\Windows\System32\rundll32.exe")
                .current_dir(parent)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .raw_arg(format!("url.dll,FileProtocolHandler \"{escaped}\""))
                .spawn();
            if rundll.is_ok() {
                return Ok(());
            }
            if open::that_detached(&clean).is_ok() {
                return Ok(());
            }
            std::process::Command::new(r"C:\Windows\System32\cmd.exe")
                .creation_flags(CREATE_NO_WINDOW)
                .current_dir(parent)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .raw_arg(format!("/c start \"\" \"{escaped}\""))
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("Could not open '{}': {e}", clean.display()))
        }
        #[cfg(not(windows))]
        {
            open::that_detached(&clean)
                .map_err(|e| format!("Could not open '{}': {e}", clean.display()))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn show_in_folder(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let target = normalize_local_path(&path);
        if !target.exists() {
            return Err("File no longer exists on disk.".into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            use std::process::Stdio;
            let parent = target.parent().unwrap_or_else(|| Path::new("C:\\"));
            let parent_str = parent.to_string_lossy().replace('"', "");
            std::process::Command::new(r"C:\Windows\System32\rundll32.exe")
                .current_dir(parent)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .raw_arg(format!("url.dll,FileProtocolHandler \"{parent_str}\""))
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("Could not reveal folder: {e}"))
        }
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .args(["-R", &target.to_string_lossy()])
                .spawn()
                .map_err(|e| e.to_string())?;
            Ok(())
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            let parent = target.parent().unwrap_or(&target);
            open::that_detached(parent).map_err(|e| e.to_string())
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_as(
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
    let dest_path: PathBuf = dest.path().to_path_buf();
    let res = engine
        .save_as(&msg_id, &dest_path, mode)
        .map_err(|e| e.to_string())?;
    Ok(Some(res.saved_path.to_string_lossy().to_string()))
}
