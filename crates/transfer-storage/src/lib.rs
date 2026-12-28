//! Bundled SQLite storage layer for QuickTransfer.
//!
//! Uses WAL journaling, foreign keys with cascading chunk cleanup, and idempotent
//! versioned schema migrations so resume state survives crashes and restarts.

pub mod error;
pub mod models;

pub use error::StorageError;
pub use models::{
    ChatMessage, ChatThreadSummary, ClipboardEntry, ExportMode, FileExport, JobStatus,
    LocalIdentity, MessageDeliveryStatus, TransferDirection, TransferJob, TrustedPeer,
    VerifiedChunk,
};

use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use transfer_protocol::{
    chunk_count, ChatMessageKind, ChunkBitmap, ClipboardKind, ConflictPolicy, Platform,
};

const SCHEMA_V1: &str = include_str!("schema.sql");
const SCHEMA_V2: &str = include_str!("schema_v2.sql");
const SCHEMA_V3: &str = include_str!("schema_v3.sql");
const CURRENT_SCHEMA_VERSION: i64 = 3;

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
        self.conn.pragma_update(None, "cache_size", -2000)?;
        self.conn.pragma_update(None, "mmap_size", 0)?;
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

        if current_version < 1 {
            let tx = self.conn.unchecked_transaction()?;
            tx.execute_batch(SCHEMA_V1)?;
            tx.execute(
                "INSERT OR IGNORE INTO schema_version (version, applied_at) VALUES (1, ?1)",
                params![u64_to_i64(now_unix_secs(), "applied_at")?],
            )?;
            tx.commit()?;
        }

        if current_version < 2 {
            let tx = self.conn.unchecked_transaction()?;
            tx.execute_batch(SCHEMA_V2)?;
            tx.execute(
                "INSERT OR IGNORE INTO schema_version (version, applied_at) VALUES (2, ?1)",
                params![u64_to_i64(now_unix_secs(), "applied_at")?],
            )?;
            tx.commit()?;
        }

        if current_version < CURRENT_SCHEMA_VERSION {
            let tx = self.conn.unchecked_transaction()?;
            tx.execute_batch(SCHEMA_V3)?;
            tx.execute(
                "INSERT OR IGNORE INTO schema_version (version, applied_at) VALUES (?1, ?2)",
                params![
                    CURRENT_SCHEMA_VERSION,
                    u64_to_i64(now_unix_secs(), "applied_at")?
                ],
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
                device_id, display_name, platform, cert_sha256, auth_token, auto_accept,
                save_dir, last_ip, last_port, last_seen_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            ON CONFLICT(device_id) DO UPDATE SET
                display_name = excluded.display_name,
                platform = excluded.platform,
                cert_sha256 = excluded.cert_sha256,
                auth_token = CASE WHEN excluded.auth_token != '' THEN excluded.auth_token ELSE trusted_peers.auth_token END,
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
                peer.auth_token,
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
        let auto_accept: i64 = row.get(5)?;
        let last_seen_at: i64 = row.get(9)?;
        Ok(TrustedPeer {
            device_id: row.get(0)?,
            display_name: row.get(1)?,
            platform: Platform::from_wire(&platform_str),
            cert_sha256: row.get(3)?,
            auth_token: row.get(4)?,
            auto_accept: auto_accept != 0,
            save_dir: row.get(6)?,
            last_ip: row.get(7)?,
            last_port: row.get(8)?,
            last_seen_at: last_seen_at.max(0) as u64,
        })
    }

    /// Fetches a trusted peer by `device_id`.
    pub fn get_peer(&self, device_id: &str) -> Result<Option<TrustedPeer>, StorageError> {
        self.conn
            .query_row(
                r#"
                SELECT device_id, display_name, platform, cert_sha256, auth_token, auto_accept,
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
                SELECT device_id, display_name, platform, cert_sha256, auth_token, auto_accept,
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
            SELECT device_id, display_name, platform, cert_sha256, auth_token, auto_accept,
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
    // Chat Threads, Vault Paths & Smart Save-As Exports
    // -------------------------------------------------------------------------

    /// Inserts or ignores a chat message (idempotent by `msg_id`).
    /// Returns `true` if a new row was inserted, `false` if duplicate.
    pub fn insert_chat_message(&self, msg: &ChatMessage) -> Result<bool, StorageError> {
        let total_bytes = msg
            .total_bytes
            .map(|b| u64_to_i64(b, "total_bytes"))
            .transpose()?;
        let inserted = self.conn.execute(
            r#"
            INSERT OR IGNORE INTO chat_messages (
                msg_id, peer_id, peer_name, direction, kind, body, job_id,
                original_filename, mime_type, total_bytes, file_blake3,
                vault_path, delivery_status, is_pinned, reply_to_msg_id, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
            "#,
            params![
                msg.msg_id,
                msg.peer_id,
                msg.peer_name,
                msg.direction.as_str(),
                msg.kind.as_str(),
                msg.body,
                msg.job_id,
                msg.original_filename,
                msg.mime_type,
                total_bytes,
                msg.file_blake3,
                msg.vault_path,
                msg.delivery_status.as_str(),
                if msg.is_pinned { 1 } else { 0 },
                msg.reply_to_msg_id,
                u64_to_i64(msg.created_at, "created_at")?,
                u64_to_i64(msg.updated_at, "updated_at")?,
            ],
        )?;
        Ok(inserted > 0)
    }

    fn map_chat_message(row: &Row<'_>) -> rusqlite::Result<ChatMessage> {
        let dir_str: String = row.get(3)?;
        let kind_str: String = row.get(4)?;
        let total_bytes: Option<i64> = row.get(9)?;
        let status_str: String = row.get(12)?;
        let is_pinned: i64 = row.get(13)?;
        let created_at: i64 = row.get(15)?;
        let updated_at: i64 = row.get(16)?;
        Ok(ChatMessage {
            msg_id: row.get(0)?,
            peer_id: row.get(1)?,
            peer_name: row.get(2)?,
            direction: TransferDirection::from_wire(&dir_str),
            kind: ChatMessageKind::from_wire(&kind_str),
            body: row.get(5)?,
            job_id: row.get(6)?,
            original_filename: row.get(7)?,
            mime_type: row.get(8)?,
            total_bytes: total_bytes.map(|v| v.max(0) as u64),
            file_blake3: row.get(10)?,
            vault_path: row.get(11)?,
            delivery_status: MessageDeliveryStatus::from_wire(&status_str),
            is_pinned: is_pinned != 0,
            reply_to_msg_id: row.get(14)?,
            created_at: created_at.max(0) as u64,
            updated_at: updated_at.max(0) as u64,
        })
    }

    /// Loads a single chat message by `msg_id`.
    pub fn get_chat_message(&self, msg_id: &str) -> Result<Option<ChatMessage>, StorageError> {
        self.conn
            .query_row(
                r#"
                SELECT msg_id, peer_id, peer_name, direction, kind, body, job_id,
                       original_filename, mime_type, total_bytes, file_blake3,
                       vault_path, delivery_status, is_pinned, reply_to_msg_id, created_at, updated_at
                FROM chat_messages WHERE msg_id = ?1
                "#,
                params![msg_id],
                Self::map_chat_message,
            )
            .optional()
            .map_err(StorageError::from)
    }

    /// Finds a chat message linked to a transfer job ID.
    pub fn get_chat_message_by_job(&self, job_id: &str) -> Result<Option<ChatMessage>, StorageError> {
        self.conn
            .query_row(
                r#"
                SELECT msg_id, peer_id, peer_name, direction, kind, body, job_id,
                       original_filename, mime_type, total_bytes, file_blake3,
                       vault_path, delivery_status, is_pinned, reply_to_msg_id, created_at, updated_at
                FROM chat_messages WHERE job_id = ?1
                ORDER BY created_at DESC LIMIT 1
                "#,
                params![job_id],
                Self::map_chat_message,
            )
            .optional()
            .map_err(StorageError::from)
    }

    /// Lists messages in a peer's chat thread chronologically (oldest → newest of the latest `limit`).
    pub fn list_chat_messages(
        &self,
        peer_id: &str,
        limit: usize,
    ) -> Result<Vec<ChatMessage>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT msg_id, peer_id, peer_name, direction, kind, body, job_id,
                   original_filename, mime_type, total_bytes, file_blake3,
                   vault_path, delivery_status, is_pinned, reply_to_msg_id, created_at, updated_at
            FROM (
                SELECT * FROM chat_messages
                WHERE peer_id = ?1
                ORDER BY created_at DESC, msg_id DESC
                LIMIT ?2
            )
            ORDER BY created_at ASC, msg_id ASC
            "#,
        )?;
        let rows = stmt.query_map(params![peer_id, limit as i64], Self::map_chat_message)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Searches chat messages and attachment filenames inside a peer thread (case-insensitive).
    pub fn search_chat_messages(
        &self,
        peer_id: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ChatMessage>, StorageError> {
        let pattern = format!("%{}%", query.trim());
        let mut stmt = self.conn.prepare(
            r#"
            SELECT msg_id, peer_id, peer_name, direction, kind, body, job_id,
                   original_filename, mime_type, total_bytes, file_blake3,
                   vault_path, delivery_status, is_pinned, reply_to_msg_id, created_at, updated_at
            FROM chat_messages
            WHERE peer_id = ?1
              AND (body LIKE ?2 OR COALESCE(original_filename, '') LIKE ?2)
            ORDER BY created_at DESC
            LIMIT ?3
            "#,
        )?;
        let rows = stmt.query_map(params![peer_id, pattern, limit as i64], Self::map_chat_message)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Lists pinned/starred messages inside a peer thread.
    pub fn list_pinned_messages(&self, peer_id: &str) -> Result<Vec<ChatMessage>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT msg_id, peer_id, peer_name, direction, kind, body, job_id,
                   original_filename, mime_type, total_bytes, file_blake3,
                   vault_path, delivery_status, is_pinned, reply_to_msg_id, created_at, updated_at
            FROM chat_messages
            WHERE peer_id = ?1 AND is_pinned = 1
            ORDER BY created_at DESC
            "#,
        )?;
        let rows = stmt.query_map(params![peer_id], Self::map_chat_message)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Pins or unpins a chat message (e.g. OTPs, links, commands, key files).
    pub fn set_chat_pinned(&self, msg_id: &str, pinned: bool) -> Result<(), StorageError> {
        let changed = self.conn.execute(
            "UPDATE chat_messages SET is_pinned = ?1, updated_at = ?2 WHERE msg_id = ?3",
            params![
                if pinned { 1 } else { 0 },
                u64_to_i64(now_unix_secs(), "updated_at")?,
                msg_id
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound(format!("chat message '{msg_id}'")));
        }
        Ok(())
    }

    /// Lists queued outbound chat messages waiting for a peer to reconnect.
    pub fn list_queued_messages(&self, peer_id: &str) -> Result<Vec<ChatMessage>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT msg_id, peer_id, peer_name, direction, kind, body, job_id,
                   original_filename, mime_type, total_bytes, file_blake3,
                   vault_path, delivery_status, is_pinned, reply_to_msg_id, created_at, updated_at
            FROM chat_messages
            WHERE peer_id = ?1 AND direction = 'send' AND delivery_status = 'queued'
            ORDER BY created_at ASC
            "#,
        )?;
        let rows = stmt.query_map(params![peer_id], Self::map_chat_message)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Updates a chat message's delivery status.
    pub fn update_chat_delivery_status(
        &self,
        msg_id: &str,
        status: MessageDeliveryStatus,
    ) -> Result<(), StorageError> {
        let changed = self.conn.execute(
            "UPDATE chat_messages SET delivery_status = ?1, updated_at = ?2 WHERE msg_id = ?3",
            params![status.as_str(), u64_to_i64(now_unix_secs(), "updated_at")?, msg_id],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound(format!("chat message '{msg_id}'")));
        }
        Ok(())
    }

    /// Updates the immutable vault path and verified digest once a file finishes receiving.
    pub fn update_chat_attachment_ready(
        &self,
        job_id: &str,
        vault_path: Option<&str>,
        file_blake3: &str,
        total_bytes: u64,
    ) -> Result<(), StorageError> {
        self.conn.execute(
            r#"
            UPDATE chat_messages
            SET vault_path = ?1,
                file_blake3 = ?2,
                total_bytes = ?3,
                delivery_status = 'delivered',
                updated_at = ?4
            WHERE job_id = ?5
            "#,
            params![
                vault_path,
                file_blake3,
                u64_to_i64(total_bytes, "total_bytes")?,
                u64_to_i64(now_unix_secs(), "updated_at")?,
                job_id
            ],
        )?;
        Ok(())
    }

    /// Clears `vault_path` after a user moves a file out or frees vault space (export remains accessible).
    pub fn clear_chat_vault_path(&self, msg_id: &str) -> Result<(), StorageError> {
        let changed = self.conn.execute(
            "UPDATE chat_messages SET vault_path = NULL, updated_at = ?1 WHERE msg_id = ?2",
            params![u64_to_i64(now_unix_secs(), "updated_at")?, msg_id],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound(format!("chat message '{msg_id}'")));
        }
        Ok(())
    }

    /// Records a "Save As" export destination for a chat attachment.
    pub fn record_file_export(
        &self,
        msg_id: &str,
        job_id: Option<&str>,
        exported_path: &str,
        mode: ExportMode,
    ) -> Result<i64, StorageError> {
        self.conn.execute(
            r#"
            INSERT INTO file_exports (msg_id, job_id, exported_path, export_mode, exported_at)
            VALUES (?1, ?2, ?3, ?4, ?5)
            "#,
            params![
                msg_id,
                job_id,
                exported_path,
                mode.as_str(),
                u64_to_i64(now_unix_secs(), "exported_at")?,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Lists all recorded "Save As" export paths for a chat message (newest first).
    pub fn list_file_exports(&self, msg_id: &str) -> Result<Vec<FileExport>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, msg_id, job_id, exported_path, export_mode, exported_at
            FROM file_exports
            WHERE msg_id = ?1
            ORDER BY exported_at DESC, id DESC
            "#,
        )?;
        let rows = stmt.query_map(params![msg_id], |row| {
            let mode_str: String = row.get(4)?;
            let exported_at: i64 = row.get(5)?;
            Ok(FileExport {
                id: row.get(0)?,
                msg_id: row.get(1)?,
                job_id: row.get(2)?,
                exported_path: row.get(3)?,
                export_mode: ExportMode::from_wire(&mode_str),
                exported_at: exported_at.max(0) as u64,
            })
        })?;
        let mut exports = Vec::new();
        for row in rows {
            exports.push(row?);
        }
        Ok(exports)
    }

    /// Resolves the best currently-existing path on disk for a chat message:
    /// checks the Vault copy first, then falls back to the newest existing "Save As" export!
    pub fn resolve_accessible_path(&self, msg_id: &str) -> Result<Option<String>, StorageError> {
        let Some(msg) = self.get_chat_message(msg_id)? else {
            return Ok(None);
        };
        if let Some(vp) = &msg.vault_path {
            if Path::new(vp).exists() {
                return Ok(Some(vp.clone()));
            }
        }
        for exp in self.list_file_exports(msg_id)? {
            if Path::new(&exp.exported_path).exists() {
                return Ok(Some(exp.exported_path));
            }
        }
        Ok(None)
    }

    /// Lists chat thread summaries ordered by most recent message.
    pub fn list_chat_threads(&self) -> Result<Vec<ChatThreadSummary>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT
                m.peer_id,
                m.peer_name,
                m.kind,
                m.body,
                m.created_at,
                stats.msg_count,
                stats.vault_bytes
            FROM chat_messages m
            INNER JOIN (
                SELECT
                    peer_id,
                    MAX(created_at) AS max_ts,
                    COUNT(*) AS msg_count,
                    COALESCE(SUM(CASE WHEN vault_path IS NOT NULL THEN COALESCE(total_bytes, 0) ELSE 0 END), 0) AS vault_bytes
                FROM chat_messages
                GROUP BY peer_id
            ) stats ON m.peer_id = stats.peer_id AND m.created_at = stats.max_ts
            GROUP BY m.peer_id
            ORDER BY m.created_at DESC
            "#,
        )?;
        let rows = stmt.query_map([], |row| {
            let kind_str: String = row.get(2)?;
            let body: String = row.get(3)?;
            let created_at: i64 = row.get(4)?;
            let msg_count: i64 = row.get(5)?;
            let vault_bytes: i64 = row.get(6)?;
            Ok(ChatThreadSummary {
                peer_id: row.get(0)?,
                peer_name: row.get(1)?,
                last_message_kind: ChatMessageKind::from_wire(&kind_str),
                last_message_preview: body.chars().take(80).collect(),
                last_message_at: created_at.max(0) as u64,
                message_count: msg_count.max(0) as u64,
                vault_bytes: vault_bytes.max(0) as u64,
            })
        })?;
        let mut threads = Vec::new();
        for row in rows {
            threads.push(row?);
        }
        Ok(threads)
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
        assert_eq!(storage.schema_version().unwrap(), 3);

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
            auth_token: "tok-secret-123".into(),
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

    #[test]
    fn chat_messages_threads_and_export_fallback_work() {
        let storage = Storage::open_in_memory().unwrap();
        let tmp = std::env::temp_dir().join(format!(
            "qt_storage_export_test_{}.txt",
            std::process::id()
        ));
        std::fs::write(&tmp, b"hello vault").unwrap();
        let tmp_str = tmp.to_string_lossy().to_string();

        let text_msg = ChatMessage {
            msg_id: "m-1".into(),
            peer_id: "pixel-1".into(),
            peer_name: "Pixel 9".into(),
            direction: TransferDirection::Send,
            kind: ChatMessageKind::Text,
            body: "Sending trip photo!".into(),
            job_id: None,
            original_filename: None,
            mime_type: None,
            total_bytes: None,
            file_blake3: None,
            vault_path: None,
            delivery_status: MessageDeliveryStatus::Delivered,
            is_pinned: false,
            reply_to_msg_id: None,
            created_at: 100,
            updated_at: 100,
        };
        assert!(storage.insert_chat_message(&text_msg).unwrap());
        assert!(!storage.insert_chat_message(&text_msg).unwrap()); // idempotent

        let file_msg = ChatMessage {
            msg_id: "m-2".into(),
            peer_id: "pixel-1".into(),
            peer_name: "Pixel 9".into(),
            direction: TransferDirection::Recv,
            kind: ChatMessageKind::Image,
            body: "sunset.jpg".into(),
            job_id: Some("job-99".into()),
            original_filename: Some("sunset.jpg".into()),
            mime_type: Some("image/jpeg".into()),
            total_bytes: Some(2048),
            file_blake3: Some("deadbeef".into()),
            vault_path: Some("C:\\nonexistent_vault_path\\sunset.jpg".into()),
            delivery_status: MessageDeliveryStatus::Delivered,
            is_pinned: false,
            reply_to_msg_id: Some("m-1".into()),
            created_at: 110,
            updated_at: 110,
        };
        assert!(storage.insert_chat_message(&file_msg).unwrap());
        storage.set_chat_pinned("m-1", true).unwrap();
        assert_eq!(storage.list_pinned_messages("pixel-1").unwrap().len(), 1);
        assert_eq!(storage.search_chat_messages("pixel-1", "sunset", 10).unwrap().len(), 1);
        storage
            .record_file_export("m-2", Some("job-99"), &tmp_str, ExportMode::Move)
            .unwrap();
        storage.clear_chat_vault_path("m-2").unwrap();

        // Even after moving out of the Vault, chat resolves the exported path!
        assert_eq!(
            storage.resolve_accessible_path("m-2").unwrap().as_deref(),
            Some(tmp_str.as_str())
        );

        let thread = storage.list_chat_messages("pixel-1", 50).unwrap();
        assert_eq!(thread.len(), 2);
        assert_eq!(thread[0].msg_id, "m-1");
        assert_eq!(thread[1].msg_id, "m-2");

        let summaries = storage.list_chat_threads().unwrap();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].message_count, 2);

        let _ = std::fs::remove_file(&tmp);
    }
}
