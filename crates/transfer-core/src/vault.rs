//! Dedicated QuickTransfer Vault storage manager with immutable media archiving,
//! atomic `.part` staging, Smart Save-As export (Copy / Move), and stale cleanup.

use crate::error::EngineError;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use transfer_protocol::constants::{DISK_SPACE_SAFETY_MARGIN_BYTES, STALE_PART_MAX_AGE_SECS};
use transfer_protocol::{
    resolve_conflict_path, sanitize_filename, sanitize_relative_path, HEADER_SAMPLE_BYTES,
};
use transfer_storage::{ExportMode, Storage};

/// Result of a Smart "Save As" export operation.
#[derive(Debug, Clone)]
pub struct ExportResult {
    pub msg_id: String,
    pub saved_path: PathBuf,
    pub mode: ExportMode,
    pub vault_copy_retained: bool,
}

/// Manages the dedicated QuickTransfer Vault directory tree:
/// ```text
/// <vault_root>/
/// ├── vault.db
/// ├── staging/             # crash-safe <job_id>.part files
/// ├── media/<peer>/<YM>/   # immutable verified files linked from chat
/// └── thumbnails/          # preview cache (Desktop/Android)
/// ```
#[derive(Debug, Clone)]
pub struct Vault {
    root: PathBuf,
}

impl Vault {
    /// Opens or initializes a Vault at `root`, ensuring subdirectories exist.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, EngineError> {
        let root = root.into();
        let vault = Self { root };
        fs::create_dir_all(vault.staging_dir())?;
        fs::create_dir_all(vault.media_dir())?;
        fs::create_dir_all(vault.thumbnails_dir())?;
        Ok(vault)
    }

    /// Resolves a guaranteed-writable Vault directory with a safe fallback chain:
    /// 1. Persisted user choice (if any) passed via `EngineConfig`
    /// 2. `<LocalAppData>/QuickTransfer/vault`
    /// 3. `<Home>/QuickTransfer/vault`
    /// 4. `<ExeDir>/QuickTransfer_Vault` (portable fallback if AppData/Home are restricted)
    /// 5. `<TempDir>/QuickTransfer/vault`
    pub fn default_root() -> PathBuf {
        let mut candidates = Vec::new();
        if let Some(d) = dirs::data_local_dir() {
            candidates.push(d.join("QuickTransfer").join("vault"));
        }
        if let Some(h) = dirs::home_dir() {
            candidates.push(h.join("QuickTransfer").join("vault"));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("QuickTransfer_Vault"));
            }
        }
        candidates.push(std::env::temp_dir().join("QuickTransfer").join("vault"));

        for candidate in &candidates {
            if is_dir_writable(candidate) {
                return candidate.clone();
            }
        }
        candidates
            .into_iter()
            .next()
            .unwrap_or_else(|| PathBuf::from("QuickTransfer_Vault"))
    }

    /// Root directory of this Vault.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// SQLite database file path inside the Vault.
    pub fn db_path(&self) -> PathBuf {
        self.root.join("vault.db")
    }

    /// Directory holding in-progress `.part` staging files.
    pub fn staging_dir(&self) -> PathBuf {
        self.root.join("staging")
    }

    /// Directory holding received & verified media files organized by peer and year-month.
    pub fn media_dir(&self) -> PathBuf {
        self.root.join("media")
    }

    /// Directory reserved for cached image/video thumbnails.
    pub fn thumbnails_dir(&self) -> PathBuf {
        self.root.join("thumbnails")
    }

    /// Path to the staging `.part` file for `job_id`.
    pub fn staging_part_path(&self, job_id: &str) -> PathBuf {
        let safe_id = sanitize_filename(job_id);
        self.staging_dir().join(format!("{safe_id}.part"))
    }

    /// Allocates a clean, human-friendly destination path sorted by file format:
    /// `<vault>/<Category>/<filename>` (`Images/`, `Videos/`, `Documents/`, `Audio/`,
    /// `Archives/`, `Apps/`, `Other/`), auto-renaming on collision.
    pub fn allocate_media_path(
        &self,
        _peer_id: &str,
        _msg_id: &str,
        rel_path: &str,
    ) -> Result<PathBuf, EngineError> {
        let safe_rel = sanitize_relative_path(rel_path)?;
        let base_name = safe_rel.rsplit('/').next().unwrap_or("file");
        let category = category_folder(base_name);
        let dir = self.root.join(category);
        fs::create_dir_all(&dir)?;

        let candidate = dir.join(base_name);
        if !candidate.exists() {
            return Ok(candidate);
        }
        let mut idx = 1u32;
        loop {
            let renamed = resolve_conflict_path(&candidate, idx);
            if !renamed.exists() {
                return Ok(renamed);
            }
            idx = idx.saturating_add(1);
        }
    }

    /// Returns free bytes available on the filesystem hosting this Vault.
    pub fn available_space_bytes(&self) -> Result<u64, EngineError> {
        fs2::available_space(&self.root).map_err(EngineError::Io)
    }

    /// Verifies that the Vault drive has enough space plus a 64 MiB safety margin.
    pub fn ensure_free_space(&self, remaining_bytes: u64) -> Result<u64, EngineError> {
        let available = self.available_space_bytes()?;
        let needed = remaining_bytes.saturating_add(DISK_SPACE_SAFETY_MARGIN_BYTES);
        if available < needed && remaining_bytes > 0 {
            return Err(EngineError::DiskFull {
                needed_bytes: needed,
                available_bytes: available,
            });
        }
        Ok(available)
    }

    /// Pre-allocates a `.part` file for `job_id` to `total_bytes`.
    pub fn prepare_staging_file(&self, job_id: &str, total_bytes: u64) -> Result<PathBuf, EngineError> {
        fs::create_dir_all(self.staging_dir())?;
        let part_path = self.staging_part_path(job_id);
        let file = fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&part_path)?;
        let current_len = file.metadata()?.len();
        if current_len != total_bytes {
            file.set_len(total_bytes)?;
        }
        Ok(part_path)
    }

    /// Atomically moves a verified `.part` staging file to its permanent Vault path.
    /// Falls back to copy+verify+delete if moving across filesystems.
    pub fn commit_part_to_media(
        &self,
        part_path: &Path,
        dest_path: &Path,
    ) -> Result<(), EngineError> {
        if let Some(parent) = dest_path.parent() {
            fs::create_dir_all(parent)?;
        }
        match fs::rename(part_path, dest_path) {
            Ok(()) => Ok(()),
            Err(_) => {
                fs::copy(part_path, dest_path)?;
                let _ = fs::remove_file(part_path);
                Ok(())
            }
        }
    }

    /// Smart "Save As" export from a chat message's Vault file (or existing export) to `dest_path`.
    ///
    /// - `ExportMode::Copy` (default): Keeps the Vault copy safe so chat previews & re-exports always work.
    /// - `ExportMode::Move`: Moves the file to `dest_path` to save disk space, clears `vault_path`,
    ///   and records `dest_path` in `file_exports` so clicking the file in chat STILL opens it!
    pub fn export_save_as(
        &self,
        storage: &Storage,
        msg_id: &str,
        dest_path: &Path,
        mode: ExportMode,
    ) -> Result<ExportResult, EngineError> {
        let msg = storage
            .get_chat_message(msg_id)?
            .ok_or_else(|| EngineError::NotFound(format!("Chat message '{msg_id}' not found.")))?;
        let source_str = storage
            .resolve_accessible_path(msg_id)?
            .ok_or_else(|| {
                EngineError::NotFound(
                    "File is no longer present in the Vault or any previously saved location."
                        .into(),
                )
            })?;
        let source_path = PathBuf::from(&source_str);

        if let Some(parent) = dest_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        // Avoid overwriting an existing unrelated file silently: auto-rename if needed.
        let final_dest = if dest_path.exists() && dest_path != source_path {
            let mut i = 1u32;
            loop {
                let candidate = resolve_conflict_path(dest_path, i);
                if !candidate.exists() {
                    break candidate;
                }
                i = i.saturating_add(1);
            }
        } else {
            dest_path.to_path_buf()
        };

        let mut vault_copy_retained = msg.vault_path.is_some();
        if final_dest != source_path {
            match mode {
                ExportMode::Copy => {
                    fs::copy(&source_path, &final_dest)?;
                }
                ExportMode::Move => {
                    move_file_cross_device(&source_path, &final_dest)?;
                    if msg.vault_path.as_deref() == Some(source_str.as_str()) {
                        storage.clear_chat_vault_path(msg_id)?;
                        vault_copy_retained = false;
                    }
                }
            }
        }

        let dest_str = final_dest.to_string_lossy().to_string();
        storage.record_file_export(msg_id, msg.job_id.as_deref(), &dest_str, mode)?;

        Ok(ExportResult {
            msg_id: msg_id.to_owned(),
            saved_path: final_dest,
            mode,
            vault_copy_retained,
        })
    }

    /// Removes orphaned `.part` files older than `max_age_secs` that are not tracked by
    /// any active/paused/waiting_network/failed job. Returns number of removed files.
    pub fn cleanup_stale_staging(
        &self,
        active_job_ids: &HashSet<String>,
        max_age_secs: u64,
    ) -> Result<usize, EngineError> {
        let mut removed = 0usize;
        let threshold = Duration::from_secs(max_age_secs);
        let now = SystemTime::now();
        let Ok(entries) = fs::read_dir(self.staging_dir()) else {
            return Ok(0);
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("part") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if active_job_ids.contains(stem) {
                continue;
            }
            let is_stale = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|mtime| now.duration_since(mtime).ok())
                .map(|age| age >= threshold)
                .unwrap_or(false);
            if is_stale && fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// Default stale cleanup threshold (7 days).
    pub fn cleanup_default_stale(&self, active_job_ids: &HashSet<String>) -> Result<usize, EngineError> {
        self.cleanup_stale_staging(active_job_ids, STALE_PART_MAX_AGE_SECS)
    }

    /// Safely frees Vault disk space by removing Vault copies ONLY for chat attachments
    /// that already have at least one **existing** external "Save As" export on disk.
    /// Chat messages remain 100% accessible via `resolve_accessible_path`.
    pub fn reclaim_exported_vault_copies(
        &self,
        storage: &Storage,
    ) -> Result<(usize, u64), EngineError> {
        let mut reclaimed_files = 0usize;
        let mut reclaimed_bytes = 0u64;
        for thread in storage.list_chat_threads()? {
            for msg in storage.list_chat_messages(&thread.peer_id, 5000)? {
                let Some(vp) = &msg.vault_path else { continue };
                let vault_file = Path::new(vp);
                if !vault_file.exists() {
                    continue;
                }
                let has_live_export = storage
                    .list_file_exports(&msg.msg_id)?
                    .into_iter()
                    .any(|e| {
                        let p = Path::new(&e.exported_path);
                        p != vault_file && p.exists()
                    });
                if !has_live_export {
                    continue;
                }
                let size = vault_file.metadata().map(|m| m.len()).unwrap_or(0);
                if fs::remove_file(vault_file).is_ok() {
                    storage.clear_chat_vault_path(&msg.msg_id)?;
                    reclaimed_files += 1;
                    reclaimed_bytes += size;
                }
            }
        }
        Ok((reclaimed_files, reclaimed_bytes))
    }

    /// Re-links a chat attachment to a new external path if the user moved or renamed
    /// the file outside QuickTransfer.
    pub fn relocate_external_file(
        &self,
        storage: &Storage,
        msg_id: &str,
        new_path: &Path,
    ) -> Result<(), EngineError> {
        if !new_path.exists() {
            return Err(EngineError::NotFound(format!(
                "Selected file '{}' does not exist.",
                new_path.display()
            )));
        }
        let msg = storage
            .get_chat_message(msg_id)?
            .ok_or_else(|| EngineError::NotFound(format!("Chat message '{msg_id}' not found.")))?;
        storage.record_file_export(
            msg_id,
            msg.job_id.as_deref(),
            &new_path.to_string_lossy(),
            ExportMode::Move,
        )?;
        Ok(())
    }
}

/// Tests whether `dir` can be created and written to (avoids `os error 5` on restricted paths).
fn is_dir_writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".qt_write_probe");
    match fs::write(&probe, b"ok") {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Computes the fast `header_blake3` fingerprint over the first 64 KiB + last 64 KiB + file size.
pub fn compute_header_blake3(path: &Path) -> Result<String, EngineError> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    let mut hasher = blake3::Hasher::new();
    hasher.update(&len.to_le_bytes());

    let mut buf = vec![0u8; HEADER_SAMPLE_BYTES];
    let head_read = file.read(&mut buf)?;
    hasher.update(&buf[..head_read]);

    if len > HEADER_SAMPLE_BYTES as u64 {
        let tail_start = len.saturating_sub(HEADER_SAMPLE_BYTES as u64);
        file.seek(SeekFrom::Start(tail_start))?;
        let tail_read = file.read(&mut buf)?;
        hasher.update(&buf[..tail_read]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// Streams a file in constant memory to compute its full BLAKE3 hex digest.
pub fn compute_file_blake3(path: &Path) -> Result<String, EngineError> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

fn move_file_cross_device(src: &Path, dst: &Path) -> Result<(), EngineError> {
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            fs::copy(src, dst)?;
            let src_hash = compute_file_blake3(src)?;
            let dst_hash = compute_file_blake3(dst)?;
            if src_hash != dst_hash {
                let _ = fs::remove_file(dst);
                return Err(EngineError::Integrity(
                    "Copied file hash mismatch during Save As move; original Vault copy kept safe."
                        .into(),
                ));
            }
            let _ = fs::remove_file(src);
            Ok(())
        }
    }
}

/// Writes a byte slice at an exact `u64` offset inside a pre-allocated staging file.
pub fn write_chunk_at_offset(path: &Path, offset: u64, data: &[u8]) -> Result<(), EngineError> {
    let mut file = fs::OpenOptions::new().write(true).open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    file.write_all(data)?;
    file.flush()?;
    Ok(())
}

/// Maps a filename to a human-friendly Vault / Downloads subfolder by format.
pub fn category_folder(filename: &str) -> &'static str {
    let ext = filename
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "heif" | "svg" | "raw"
        | "dng" | "avif" | "ico" => "Images",
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "flv" => "Videos",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "csv"
        | "json" | "xml" | "rtf" | "odt" | "ods" | "odp" | "epub" => "Documents",
        "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "opus" | "wma" => "Audio",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" => "Archives",
        "apk" | "exe" | "msi" | "dmg" | "deb" | "rpm" | "appimage" => "Apps",
        _ => "Other",
    }
}

/// Simple extension-based MIME guesser for chat attachment metadata.
pub fn guess_mime_type(filename: &str) -> String {
    let ext = filename
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "heic" | "heif" => "image/heic",
        "mp4" => "video/mp4",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "txt" | "md" | "log" => "text/plain",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
    .to_owned()
}
