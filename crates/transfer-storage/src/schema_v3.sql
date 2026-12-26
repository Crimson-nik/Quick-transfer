-- QuickTransfer SQLite Schema V3 Migration
-- 1. Public Wi-Fi anti-spoofing: per-pair 256-bit secret auth token.
-- 2. Chat power features: pin/star important messages + reply-to references.

ALTER TABLE trusted_peers ADD COLUMN auth_token TEXT NOT NULL DEFAULT '';
ALTER TABLE chat_messages ADD COLUMN is_pinned INTEGER NOT NULL DEFAULT 0;
ALTER TABLE chat_messages ADD COLUMN reply_to_msg_id TEXT;

CREATE INDEX IF NOT EXISTS idx_chat_messages_pinned
    ON chat_messages (peer_id, is_pinned, created_at DESC);
