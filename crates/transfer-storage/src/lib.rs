//! Bundled SQLite storage layer for QuickTransfer.
//!
//! Uses WAL journaling, foreign keys with cascading chunk cleanup, and idempotent
//! versioned schema migrations so resume state survives crashes and restarts.

pub mod error;
pub mod models;

pub use error::StorageError;
pub use models::{
    ClipboardEntry, JobStatus, LocalIdentity, TransferDirection, TransferJob, TrustedPeer,
    VerifiedChunk,
};

use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use transfer_protocol::{chunk_count, ChunkBitmap, ClipboardKind, ConflictPolicy, Platform};

const SCHEMA_V1: &str = include_str!("schema.sql");
const CURRENT_SCHEMA_VERSION: i64 = 1;

/// Returns current UNIX epoch time in seconds.
pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn u64_to_i64(val: u64, field: &'static str) -> Result<i64, StorageError> {
    i64::try_from(val).map_err(|_| StorageError::InvalidInteger(field))
}

fn i64_to_u64(val: i64, field: &'static str) -> Result<u64, StorageError> {
    u64::try_from(val).map_err(|_| StorageError::InvalidInteger(field))
}

/// Handle to the local QuickTransfer SQLite database.
///
/// Wrapping `Connection` inside a `Storage` struct keeps database logic isolated;
/// async callers should hold it behind a `tokio::sync::Mutex` or dedicated worker.
#[derive(Debug)]
pub struct Storage {
    conn: Connection,
}

impl Storage {
    /// Opens (or creates) a SQLite database at `path` and applies migrations.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let conn = Connection::open(path)?;
        let storage = Self { conn };
        storage.configure_and_migrate()?;
        Ok(storage)
    }

    /// Opens an isolated in-memory database (ideal for unit and integration tests).
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        let storage = Self { conn };
        storage.configure_and_migrate()?;
        Ok(storage)
    }

    fn configure_and_migrate(&self) -> Result<(), StorageError> {
        self.conn.pragma_update(None, "journal_mode", "WAL")?;
        self.conn.pragma_update(None, "synchronous", "NORMAL")?;
        self.conn.pragma_update(None, "foreign_keys", "ON")?;
        self.conn.busy_timeout(std::time::Duration::from_secs(5))?;

        let current_version: i64 = self
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='schema_version')",
                [],
                |row| row.get::<_, bool>(0),
            )
            .and_then(|exists| {
                if exists {
                    self.conn.query_row(
                        "SELECT COALESCE(MAX(version), 0) FROM schema_version",
                        [],
                        |row| row.get(0),
                    )
                } else {
                    Ok(0)
                }
            })?;

        if current_version < CURRENT_SCHEMA_VERSION {
            let tx = self.conn.unchecked_transaction()?;
            tx.execute_batch(SCHEMA_V1)?;
            tx.execute(
                "INSERT OR IGNORE INTO schema_version (version, applied_at) VALUES (?1, ?2)",
                params![CURRENT_SCHEMA_VERSION, u64_to_i64(now_unix_secs(), "applied_at")?],
            )?;
            tx.commit()?;
        }

        Ok(())
    }

    /// Returns the currently applied schema version.
    pub fn schema_version(&self) -> Result<i64, StorageError> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_version",
            [],
            |row| row.get(0),
        )?)
    }

    // -------------------------------------------------------------------------
    // Identity
    // -------------------------------------------------------------------------

    /// Saves or replaces the single local device identity row.
    pub fn save_identity(&self, identity: &LocalIdentity) -> Result<(), StorageError> {
        self.conn.execute(
            r#"
            INSERT INTO identity (
                id, device_id, display_name, platform, cert_pem, key_pem,
                cert_sha256, default_save_dir, listen_port, created_at, updated_at
            ) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            ON CONFLICT(id) DO UPDATE SET
                device_id = excluded.device_id,
                display_name = excluded.display_name,
                platform = excluded.platform,
                cert_pem = excluded.cert_pem,
                key_pem = excluded.key_pem,
                cert_sha256 = excluded.cert_sha256,
                default_save_dir = excluded.default_save_dir,
                listen_port = excluded.listen_port,
                updated_at = excluded.updated_at
            "#,
            params![
                identity.device_id,
                identity.display_name,
                identity.platform.as_str(),
                identity.cert_pem,
                identity.key_pem,
                identity.cert_sha256,
                identity.default_save_dir,
                identity.listen_port,
                u64_to_i64(identity.created_at, "created_at")?,
                u64_to_i64(identity.updated_at, "updated_at")?,
            ],
        )?;
        Ok(())
    }

    /// Loads the local device identity if initialized.
    pub fn load_identity(&self) -> Result<Option<LocalIdentity>, StorageError> {
        self.conn
            .query_row(
                r#"
                SELECT device_id, display_name, platform, cert_pem, key_pem,
                       cert_sha256, default_save_dir, listen_port, created_at, updated_at
                FROM identity WHERE id = 1
                "#,
                [],
                |row| {
                    let platform_str: String = row.get(2)?;
                    let created_at: i64 = row.get(8)?;
                    let updated_at: i64 = row.get(9)?;
                    Ok(LocalIdentity {
                        device_id: row.get(0)?,
                        display_name: row.get(1)?,
                        platform: Platform::from_wire(&platform_str),
                        cert_pem: row.get(3)?,
                        key_pem: row.get(4)?,
                        cert_sha256: row.get(5)?,
                        default_save_dir: row.get(6)?,
                        listen_port: row.get(7)?,
                        created_at: created_at.max(0) as u64,
                        updated_at: updated_at.max(0) as u64,
                    })
                },
            )
            .optional()
            .map_err(StorageError::from)
    }

    // -------------------------------------------------------------------------
    // Trusted Peers
    // -------------------------------------------------------------------------

    /// Inserts or updates a paired trusted peer.
    pub fn upsert_peer(&self, peer: &TrustedPeer) -> Result<(), StorageError> {
        self.conn.execute(
            r#"
            INSERT INTO trusted_peers (
                device_id, display_name, platform, cert_sha256, auto_accept,
                save_dir, last_ip, last_port, last_seen_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            ON CONFLICT(device_id) DO UPDATE SET
                display_name = excluded.display_name,
                platform = excluded.platform,
                cert_sha256 = excluded.cert_sha256,
                auto_accept = excluded.auto_accept,
                save_dir = excluded.save_dir,
                last_ip = COALESCE(excluded.last_ip, trusted_peers.last_ip),
                last_port = COALESCE(excluded.last_port, trusted_peers.last_port),
                last_seen_at = excluded.last_seen_at
            "#,
            params![
                peer.device_id,
                peer.display_name,
                peer.platform.as_str(),
                peer.cert_sha256,
                if peer.auto_accept { 1 } else { 0 },
                peer.save_dir,
                peer.last_ip,
                peer.last_port,
                u64_to_i64(peer.last_seen_at, "last_seen_at")?,
            ],
        )?;
        Ok(())
    }

    fn map_peer(row: &Row<'_>) -> rusqlite::Result<TrustedPeer> {
        let platform_str: String = row.get(2)?;
        let auto_accept: i64 = row.get(4)?;
        let last_seen_at: i64 = row.get(8)?;
        Ok(TrustedPeer {
            device_id: row.get(0)?,
            display_name: row.get(1)?,
            platform: Platform::from_wire(&platform_str),
            cert_sha256: row.get(3)?,
            auto_accept: auto_accept != 0,
            save_dir: row.get(5)?,
            last_ip: row.get(6)?,
            last_port: row.get(7)?,
            last_seen_at: last_seen_at.max(0) as u64,
        })
    }

    /// Fetches a trusted peer by `device_id`.
    pub fn get_peer(&self, device_id: &str) -> Result<Option<TrustedPeer>, StorageError> {
        self.conn
            .query_row(
                r#"
                SELECT device_id, display_name, platform, cert_sha256, auto_accept,
                       save_dir, last_ip, last_port, last_seen_at
                FROM trusted_peers WHERE device_id = ?1
                "#,
                params![device_id],
                Self::map_peer,
            )
            .optional()
            .map_err(StorageError::from)
    }

    /// Fetches a trusted peer by pinned SHA-256 certificate fingerprint.
    pub fn get_peer_by_fingerprint(&self, cert_sha256: &str) -> Result<Option<TrustedPeer>, StorageError> {
        self.conn
            .query_row(
                r#"
                SELECT device_id, display_name, platform, cert_sha256, auto_accept,
                       save_dir, last_ip, last_port, last_seen_at
                FROM trusted_peers WHERE cert_sha256 = ?1
                "#,
                params![cert_sha256],
                Self::map_peer,
            )
            .optional()
            .map_err(StorageError::from)
    }

    /// Lists all trusted peers ordered by most recently seen.
    pub fn list_peers(&self) -> Result<Vec<TrustedPeer>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT device_id, display_name, platform, cert_sha256, auto_accept,
                   save_dir, last_ip, last_port, last_seen_at
            FROM trusted_peers ORDER BY last_seen_at DESC
            "#,
        )?;
        let rows = stmt.query_map([], Self::map_peer)?;
        let mut peers = Vec::new();
        for row in rows {
            peers.push(row?);
        }
        Ok(peers)
    }

    /// Removes (unpairs) a trusted peer. Returns `true` if a row was deleted.
    pub fn remove_peer(&self, device_id: &str) -> Result<bool, StorageError> {
        let deleted = self.conn.execute(
            "DELETE FROM trusted_peers WHERE device_id = ?1",
            params![device_id],
        )?;
        Ok(deleted > 0)
    }

    /// Updates the auto-accept setting for a trusted peer.
    pub fn set_peer_auto_accept(&self, device_id: &str, auto_accept: bool) -> Result<(), StorageError> {
        let changed = self.conn.execute(
            "UPDATE trusted_peers SET auto_accept = ?1 WHERE device_id = ?2",
            params![if auto_accept { 1 } else { 0 }, device_id],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound(format!("peer '{device_id}'")));
        }
        Ok(())
    }

    /// Updates the optional per-peer save directory override.
    pub fn set_peer_save_dir(&self, device_id: &str, save_dir: Option<&str>) -> Result<(), StorageError> {
        let changed = self.conn.execute(
            "UPDATE trusted_peers SET save_dir = ?1 WHERE device_id = ?2",
            params![save_dir, device_id],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound(format!("peer '{device_id}'")));
        }
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Transfer Jobs & Chunk Bitmaps
    // -------------------------------------------------------------------------

    /// Inserts a new transfer job row.
    pub fn create_job(&self, job: &TransferJob) -> Result<(), StorageError> {
        self.conn.execute(
            r#"
            INSERT INTO transfer_jobs (
                job_id, batch_id, resume_key, peer_id, peer_name, direction,
                rel_path, local_path, total_bytes, chunk_size, header_blake3,
                file_blake3, bytes_verified, conflict_policy, status,
                error_message, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
            "#,
            params![
                job.job_id,
                job.batch_id,
                job.resume_key,
                job.peer_id,
                job.peer_name,
                job.direction.as_str(),
                job.rel_path,
                job.local_path,
                u64_to_i64(job.total_bytes, "total_bytes")?,
                u64_to_i64(job.chunk_size, "chunk_size")?,
                job.header_blake3,
                job.file_blake3,
                u64_to_i64(job.bytes_verified, "bytes_verified")?,
                job.conflict_policy.as_str(),
                job.status.as_str(),
                job.error_message,
                u64_to_i64(job.created_at, "created_at")?,
                u64_to_i64(job.updated_at, "updated_at")?,
            ],
        )?;
        Ok(())
    }

    fn map_job(row: &Row<'_>) -> rusqlite::Result<TransferJob> {
        let direction_str: String = row.get(5)?;
        let total_bytes: i64 = row.get(8)?;
        let chunk_size: i64 = row.get(9)?;
        let bytes_verified: i64 = row.get(12)?;
        let conflict_str: String = row.get(13)?;
        let status_str: String = row.get(14)?;
        let created_at: i64 = row.get(16)?;
        let updated_at: i64 = row.get(17)?;
        Ok(TransferJob {
            job_id: row.get(0)?,
            batch_id: row.get(1)?,
            resume_key: row.get(2)?,
            peer_id: row.get(3)?,
            peer_name: row.get(4)?,
            direction: TransferDirection::from_wire(&direction_str),
            rel_path: row.get(6)?,
            local_path: row.get(7)?,
            total_bytes: total_bytes.max(0) as u64,
            chunk_size: chunk_size.max(0) as u64,
            header_blake3: row.get(10)?,
            file_blake3: row.get(11)?,
            bytes_verified: bytes_verified.max(0) as u64,
            conflict_policy: ConflictPolicy::from_wire(&conflict_str),
            status: JobStatus::from_wire(&status_str),
            error_message: row.get(15)?,
            created_at: created_at.max(0) as u64,
            updated_at: updated_at.max(0) as u64,
        })
    }

    /// Loads a transfer job by ID.
    pub fn get_job(&self, job_id: &str) -> Result<Option<TransferJob>, StorageError> {
        self.conn
            .query_row(
                r#"
                SELECT job_id, batch_id, resume_key, peer_id, peer_name, direction,
                       rel_path, local_path, total_bytes, chunk_size, header_blake3,
                       file_blake3, bytes_verified, conflict_policy, status,
                       error_message, created_at, updated_at
                FROM transfer_jobs WHERE job_id = ?1
                "#,
                params![job_id],
                Self::map_job,
            )
            .optional()
            .map_err(StorageError::from)
    }

    /// Finds the most recent resumable job matching `(resume_key, direction)`.
    pub fn find_resumable_job(
        &self,
        resume_key: &str,
        direction: TransferDirection,
    ) -> Result<Option<TransferJob>, StorageError> {
        self.conn
            .query_row(
                r#"
                SELECT job_id, batch_id, resume_key, peer_id, peer_name, direction,
                       rel_path, local_path, total_bytes, chunk_size, header_blake3,
                       file_blake3, bytes_verified, conflict_policy, status,
                       error_message, created_at, updated_at
                FROM transfer_jobs
                WHERE resume_key = ?1
                  AND direction = ?2
                  AND status IN ('queued', 'active', 'paused', 'waiting_network', 'failed')
                ORDER BY updated_at DESC
                LIMIT 1
                "#,
                params![resume_key, direction.as_str()],
                Self::map_job,
            )
            .optional()
            .map_err(StorageError::from)
    }

    /// Lists recent transfer jobs (newest first).
    pub fn list_jobs(&self, limit: usize) -> Result<Vec<TransferJob>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT job_id, batch_id, resume_key, peer_id, peer_name, direction,
                   rel_path, local_path, total_bytes, chunk_size, header_blake3,
                   file_blake3, bytes_verified, conflict_policy, status,
                   error_message, created_at, updated_at
            FROM transfer_jobs
            ORDER BY updated_at DESC
            LIMIT ?1
            "#,
        )?;
        let rows = stmt.query_map(params![limit as i64], Self::map_job)?;
        let mut jobs = Vec::new();
        for row in rows {
            jobs.push(row?);
        }
        Ok(jobs)
    }

    /// Updates a job's status and optional human-readable error message.
    pub fn update_job_status(
        &self,
        job_id: &str,
        status: JobStatus,
        error_message: Option<&str>,
    ) -> Result<(), StorageError> {
        let changed = self.conn.execute(
            "UPDATE transfer_jobs SET status = ?1, error_message = ?2, updated_at = ?3 WHERE job_id = ?4",
            params![
                status.as_str(),
                error_message,
                u64_to_i64(now_unix_secs(), "updated_at")?,
                job_id
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound(format!("job '{job_id}'")));
        }
        Ok(())
    }

    /// Marks a job complete, stores final digest/path, and removes chunk tracking rows.
    pub fn mark_job_done(
        &self,
        job_id: &str,
        final_rel_path: &str,
        local_path: &str,
        file_blake3: &str,
        total_bytes: u64,
    ) -> Result<(), StorageError> {
        let tx = self.conn.unchecked_transaction()?;
        let changed = tx.execute(
            r#"
            UPDATE transfer_jobs
            SET status = 'done',
                rel_path = ?1,
                local_path = ?2,
                file_blake3 = ?3,
                bytes_verified = ?4,
                error_message = NULL,
                updated_at = ?5
            WHERE job_id = ?6
            "#,
            params![
                final_rel_path,
                local_path,
                file_blake3,
                u64_to_i64(total_bytes, "bytes_verified")?,
                u64_to_i64(now_unix_secs(), "updated_at")?,
                job_id
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound(format!("job '{job_id}'")));
        }
        tx.execute(
            "DELETE FROM transfer_chunks WHERE job_id = ?1",
            params![job_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Records a verified chunk and updates `bytes_verified` atomically.
    pub fn record_verified_chunk(
        &self,
        job_id: &str,
        chunk_index: u64,
        verified_hash: &str,
        chunk_bytes: u64,
    ) -> Result<bool, StorageError> {
        let tx = self.conn.unchecked_transaction()?;
        let inserted = tx.execute(
            "INSERT OR IGNORE INTO transfer_chunks (job_id, chunk_index, verified_hash) VALUES (?1, ?2, ?3)",
            params![job_id, u64_to_i64(chunk_index, "chunk_index")?, verified_hash],
        )?;
        if inserted > 0 {
            tx.execute(
                "UPDATE transfer_jobs SET bytes_verified = bytes_verified + ?1, updated_at = ?2 WHERE job_id = ?3",
                params![
                    u64_to_i64(chunk_bytes, "chunk_bytes")?,
                    u64_to_i64(now_unix_secs(), "updated_at")?,
                    job_id
                ],
            )?;
        }
        tx.commit()?;
        Ok(inserted > 0)
    }

    /// Returns whether `(job_id, chunk_index)` is already verified.
    pub fn has_verified_chunk(&self, job_id: &str, chunk_index: u64) -> Result<bool, StorageError> {
        let exists: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM transfer_chunks WHERE job_id = ?1 AND chunk_index = ?2)",
            params![job_id, u64_to_i64(chunk_index, "chunk_index")?],
            |row| row.get(0),
        )?;
        Ok(exists)
    }

    /// Reconstructs the compact `ChunkBitmap` for a resumable job from SQLite.
    pub fn load_chunk_bitmap(
        &self,
        job_id: &str,
        total_bytes: u64,
        chunk_size: u64,
    ) -> Result<ChunkBitmap, StorageError> {
        let total = chunk_count(total_bytes, chunk_size);
        let mut bitmap = ChunkBitmap::new(total);
        let mut stmt = self
            .conn
            .prepare("SELECT chunk_index FROM transfer_chunks WHERE job_id = ?1")?;
        let rows = stmt.query_map(params![job_id], |row| row.get::<_, i64>(0))?;
        for row in rows {
            let idx = i64_to_u64(row?, "chunk_index")?;
            bitmap.set(idx);
        }
        Ok(bitmap)
    }

    /// Deletes a transfer job and cascades to its `transfer_chunks`.
    pub fn delete_job(&self, job_id: &str) -> Result<bool, StorageError> {
        let deleted = self.conn.execute(
            "DELETE FROM transfer_jobs WHERE job_id = ?1",
            params![job_id],
        )?;
        Ok(deleted > 0)
    }

    /// Returns the set of job IDs whose `.part` staging files must be preserved during cleanup.
    pub fn active_resumable_job_ids(&self) -> Result<HashSet<String>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT job_id FROM transfer_jobs WHERE status IN ('queued', 'active', 'paused', 'waiting_network', 'failed')",
        )?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut set = HashSet::new();
        for row in rows {
            set.insert(row?);
        }
        Ok(set)
    }

    /// Counts verified chunk rows for a job.
    pub fn verified_chunk_count(&self, job_id: &str) -> Result<u64, StorageError> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM transfer_chunks WHERE job_id = ?1",
            params![job_id],
            |row| row.get(0),
        )?;
        Ok(count.max(0) as u64)
    }

    // -------------------------------------------------------------------------
    // Clipboard History
    // -------------------------------------------------------------------------

    /// Inserts a clipboard event into history and returns its row ID.
    pub fn insert_clipboard_entry(
        &self,
        peer_id: &str,
        peer_name: &str,
        direction: TransferDirection,
        kind: ClipboardKind,
        text_body: Option<&str>,
        payload_path: Option<&str>,
    ) -> Result<i64, StorageError> {
        let preview = match text_body {
            Some(t) => t.chars().take(120).collect::<String>(),
            None => payload_path.unwrap_or("[image]").to_owned(),
        };
        self.conn.execute(
            r#"
            INSERT INTO clipboard_history (
                peer_id, peer_name, direction, kind, content_preview,
                text_body, payload_path, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            "#,
            params![
                peer_id,
                peer_name,
                direction.as_str(),
                kind.as_str(),
                preview,
                text_body,
                payload_path,
                u64_to_i64(now_unix_secs(), "created_at")?,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Lists recent clipboard entries (newest first).
    pub fn list_clipboard_history(&self, limit: usize) -> Result<Vec<ClipboardEntry>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, peer_id, peer_name, direction, kind, content_preview,
                   text_body, payload_path, created_at
            FROM clipboard_history
            ORDER BY created_at DESC, id DESC
            LIMIT ?1
            "#,
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            let dir_str: String = row.get(3)?;
            let kind_str: String = row.get(4)?;
            let created_at: i64 = row.get(8)?;
            Ok(ClipboardEntry {
                id: row.get(0)?,
                peer_id: row.get(1)?,
                peer_name: row.get(2)?,
                direction: TransferDirection::from_wire(&dir_str),
                kind: ClipboardKind::from_wire(&kind_str),
                content_preview: row.get(5)?,
                text_body: row.get(6)?,
                payload_path: row.get(7)?,
                created_at: created_at.max(0) as u64,
            })
        })?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    // -------------------------------------------------------------------------
    // Settings
    // -------------------------------------------------------------------------

    /// Persists a key-value setting.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Reads a key-value setting.
    pub fn get_setting(&self, key: &str) -> Result<Option<String>, StorageError> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(StorageError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use transfer_protocol::{adaptive_chunk_size, compute_resume_key};

    #[test]
    fn migrations_are_idempotent_and_identity_persists() {
        let storage = Storage::open_in_memory().unwrap();
        assert_eq!(storage.schema_version().unwrap(), 1);

        let id = LocalIdentity {
            device_id: "local-1".into(),
            display_name: "My PC".into(),
            platform: Platform::Windows,
            cert_pem: "CERT".into(),
            key_pem: "KEY".into(),
            cert_sha256: "abc123".into(),
            default_save_dir: "C:\\Downloads\\QuickTransfer".into(),
            listen_port: 53318,
            created_at: 100,
            updated_at: 100,
        };
        storage.save_identity(&id).unwrap();
        assert_eq!(storage.load_identity().unwrap(), Some(id));
    }

    #[test]
    fn peer_trust_crud_and_fingerprint_lookup() {
        let storage = Storage::open_in_memory().unwrap();
        let peer = TrustedPeer {
            device_id: "phone-1".into(),
            display_name: "Pixel".into(),
            platform: Platform::Android,
            cert_sha256: "fp-xyz".into(),
            auto_accept: true,
            save_dir: None,
            last_ip: Some("192.168.1.25".into()),
            last_port: Some(53318),
            last_seen_at: 200,
        };
        storage.upsert_peer(&peer).unwrap();
        assert_eq!(
            storage.get_peer_by_fingerprint("fp-xyz").unwrap().unwrap().device_id,
            "phone-1"
        );
        storage.set_peer_auto_accept("phone-1", false).unwrap();
        storage.set_peer_save_dir("phone-1", Some("D:\\PhoneDrop")).unwrap();
        let updated = storage.get_peer("phone-1").unwrap().unwrap();
        assert!(!updated.auto_accept);
        assert_eq!(updated.save_dir.as_deref(), Some("D:\\PhoneDrop"));
        assert!(storage.remove_peer("phone-1").unwrap());
        assert!(storage.list_peers().unwrap().is_empty());
    }

    #[test]
    fn resumable_job_chunk_bitmap_and_cascade_delete() {
        let storage = Storage::open_in_memory().unwrap();
        let total_bytes = 3 * 1024 * 1024;
        let chunk_size = adaptive_chunk_size(total_bytes);
        let resume_key = compute_resume_key("phone-1", "movie.mp4", total_bytes, "hdr123");

        let job = TransferJob {
            job_id: "job-1".into(),
            batch_id: "batch-1".into(),
            resume_key: resume_key.clone(),
            peer_id: "phone-1".into(),
            peer_name: "Pixel".into(),
            direction: TransferDirection::Recv,
            rel_path: "movie.mp4".into(),
            local_path: None,
            total_bytes,
            chunk_size,
            header_blake3: "hdr123".into(),
            file_blake3: None,
            bytes_verified: 0,
            conflict_policy: ConflictPolicy::AutoRename,
            status: JobStatus::Active,
            error_message: None,
            created_at: 100,
            updated_at: 100,
        };
        storage.create_job(&job).unwrap();

        // Record chunk 0 and chunk 2; duplicate insert is ignored idempotently.
        assert!(storage.record_verified_chunk("job-1", 0, "h0", chunk_size).unwrap());
        assert!(!storage.record_verified_chunk("job-1", 0, "h0", chunk_size).unwrap());
        assert!(storage.record_verified_chunk("job-1", 2, "h2", chunk_size).unwrap());

        let found = storage
            .find_resumable_job(&resume_key, TransferDirection::Recv)
            .unwrap()
            .unwrap();
        assert_eq!(found.bytes_verified, 2 * chunk_size);
        assert!(storage.active_resumable_job_ids().unwrap().contains("job-1"));

        let bm = storage
            .load_chunk_bitmap("job-1", total_bytes, chunk_size)
            .unwrap();
        assert_eq!(bm.missing_indices(), vec![1]);

        storage
            .mark_job_done("job-1", "movie.mp4", "C:\\Downloads\\movie.mp4", "fullhash", total_bytes)
            .unwrap();
        assert_eq!(storage.verified_chunk_count("job-1").unwrap(), 0);
        assert!(storage
            .find_resumable_job(&resume_key, TransferDirection::Recv)
            .unwrap()
            .is_none());

        assert!(storage.delete_job("job-1").unwrap());
    }

    #[test]
    fn clipboard_and_settings_persist() {
        let storage = Storage::open_in_memory().unwrap();
        storage
            .insert_clipboard_entry(
                "phone-1",
                "Pixel",
                TransferDirection::Recv,
                ClipboardKind::Url,
                Some("https://example.com"),
                None,
            )
            .unwrap();
        let history = storage.list_clipboard_history(10).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].kind, ClipboardKind::Url);

        storage.set_setting("theme", "dark").unwrap();
        assert_eq!(storage.get_setting("theme").unwrap().as_deref(), Some("dark"));
    }
}
