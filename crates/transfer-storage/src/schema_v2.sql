-- QuickTransfer SQLite Schema V2 Migration (Chat Threads + Dedicated Vault + Smart Save-As Exports)

CREATE TABLE IF NOT EXISTS chat_messages (
    msg_id TEXT PRIMARY KEY,
    peer_id TEXT NOT NULL,
    peer_name TEXT NOT NULL,
    direction TEXT NOT NULL, -- 'send' | 'recv'
    kind TEXT NOT NULL,      -- 'text' | 'url' | 'image' | 'video' | 'file' | 'system'
    body TEXT NOT NULL,
    job_id TEXT,             -- optional link to transfer_jobs.job_id for attachments
    original_filename TEXT,
    mime_type TEXT,
    total_bytes INTEGER,
    file_blake3 TEXT,
    vault_path TEXT,         -- immutable path inside QuickTransfer Vault (NULL if moved out or text-only)
    delivery_status TEXT NOT NULL DEFAULT 'delivered', -- 'queued' | 'sending' | 'delivered' | 'failed'
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_chat_messages_peer_time
    ON chat_messages (peer_id, created_at ASC, msg_id ASC);

CREATE INDEX IF NOT EXISTS idx_chat_messages_job_id
    ON chat_messages (job_id);

CREATE TABLE IF NOT EXISTS file_exports (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    msg_id TEXT NOT NULL,
    job_id TEXT,
    exported_path TEXT NOT NULL,
    export_mode TEXT NOT NULL, -- 'copy' | 'move'
    exported_at INTEGER NOT NULL,
    FOREIGN KEY (msg_id) REFERENCES chat_messages(msg_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_file_exports_msg_id
    ON file_exports (msg_id, exported_at DESC);
