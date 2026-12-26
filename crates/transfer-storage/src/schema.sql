-- QuickTransfer SQLite Schema (Version 1)

CREATE TABLE IF NOT EXISTS schema_version (
    version INTEGER PRIMARY KEY,
    applied_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS identity (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    device_id TEXT NOT NULL,
    display_name TEXT NOT NULL,
    platform TEXT NOT NULL,
    cert_pem TEXT NOT NULL,
    key_pem TEXT NOT NULL,
    cert_sha256 TEXT NOT NULL,
    default_save_dir TEXT NOT NULL,
    listen_port INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS trusted_peers (
    device_id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    platform TEXT NOT NULL,
    cert_sha256 TEXT NOT NULL UNIQUE,
    auto_accept INTEGER NOT NULL DEFAULT 1,
    save_dir TEXT,
    last_ip TEXT,
    last_port INTEGER,
    last_seen_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS transfer_jobs (
    job_id TEXT PRIMARY KEY,
    batch_id TEXT NOT NULL,
    resume_key TEXT NOT NULL,
    peer_id TEXT NOT NULL,
    peer_name TEXT NOT NULL,
    direction TEXT NOT NULL, -- 'send' | 'recv'
    rel_path TEXT NOT NULL,
    local_path TEXT,
    total_bytes INTEGER NOT NULL,
    chunk_size INTEGER NOT NULL,
    header_blake3 TEXT NOT NULL,
    file_blake3 TEXT,
    bytes_verified INTEGER NOT NULL DEFAULT 0,
    conflict_policy TEXT NOT NULL DEFAULT 'auto_rename',
    status TEXT NOT NULL, -- 'queued' | 'active' | 'paused' | 'waiting_network' | 'done' | 'skipped' | 'failed' | 'cancelled'
    error_message TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_transfer_jobs_resume_key
    ON transfer_jobs (resume_key, direction, status);

CREATE INDEX IF NOT EXISTS idx_transfer_jobs_updated_at
    ON transfer_jobs (updated_at DESC);

CREATE TABLE IF NOT EXISTS transfer_chunks (
    job_id TEXT NOT NULL,
    chunk_index INTEGER NOT NULL,
    verified_hash TEXT NOT NULL,
    PRIMARY KEY (job_id, chunk_index),
    FOREIGN KEY (job_id) REFERENCES transfer_jobs(job_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS clipboard_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    peer_id TEXT NOT NULL,
    peer_name TEXT NOT NULL,
    direction TEXT NOT NULL, -- 'send' | 'recv'
    kind TEXT NOT NULL,      -- 'text' | 'url' | 'image'
    content_preview TEXT NOT NULL,
    text_body TEXT,
    payload_path TEXT,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
