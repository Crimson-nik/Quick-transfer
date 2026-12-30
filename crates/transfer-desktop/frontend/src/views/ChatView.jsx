import React, { useEffect, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { AnimatePresence, motion } from 'motion/react';
import {
  ClipboardPaste,
  Copy,
  File as FileIcon,
  Folder,
  FolderOpen,
  Pin,
  Search,
  Sparkles,
  Trash2,
  Wifi,
  X,
} from 'lucide-react';
import GhostComplete from '../components/GhostComplete.jsx';
import { formatBytes, formatEta, formatSpeed, formatTime } from '../utils/format.js';

export default function ChatView({
  activePeer,
  isOnline,
  latencyMs,
  messages,
  imagePreviews,
  activeTransfers,
  search,
  setSearch,
  filter,
  setFilter,
  composer,
  setComposer,
  smartSuggestions,
  onReconnect,
  onRequestUnpair,
  onSendMessage,
  onPickFiles,
  onPickFolder,
  onCancelTransfer,
  onCopyText,
  onOpenInFiles,
  onOpenLightbox,
  onReloadMessages,
  onReloadSnapshot,
  notify,
}) {
  const chatEndRef = useRef(null);

  useEffect(() => {
    chatEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages.length]);

  return (
    <motion.section
      key={`chat-${activePeer.device_id}`}
      className="chat-layout"
      initial={{ opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -6 }}
      transition={{ duration: 0.22 }}
    >
      <div className="glass-card chat-header">
        <div className="chat-header-top">
          <div>
            <div className="row-wrap" style={{ gap: 8 }}>
              <div style={{ fontSize: 18, fontWeight: 700 }}>{activePeer.display_name}</div>
              <span className={`pill ${isOnline ? 'pill-pass' : 'pill-warn'}`}>
                {isOnline ? `Online${latencyMs != null ? ` · ${latencyMs} ms` : ''}` : 'Offline'}
              </span>
            </div>
            <div className="card-desc">
              {activePeer.platform} · {isOnline ? 'Encrypted TLS 1.3 link active' : 'Messages queue automatically until reachable'}
            </div>
          </div>
          <div className="row-wrap">
            <button className="btn" onClick={() => onReconnect(activePeer.device_id)}>
              <Wifi size={14} /> Reconnect
            </button>
            <button
              className="btn"
              onClick={() =>
                invoke('push_clipboard', { peerId: activePeer.device_id })
                  .then(msg => notify('Clipboard sent!', msg || activePeer.display_name))
                  .catch(e => notify('Clipboard error', String(e)))
              }
            >
              <ClipboardPaste size={14} /> Clipboard
            </button>
            <button className="btn" title="Unpair device" onClick={() => onRequestUnpair(activePeer)}>
              <Trash2 size={14} /> Unpair
            </button>
          </div>
        </div>

        <div className="chat-filters">
          <div className="row-wrap">
            {['all', 'files', 'media', 'links', 'pinned'].map(f => (
              <button key={f} className={`btn-ghost-sm${filter === f ? ' active' : ''}`} onClick={() => setFilter(f)}>
                {f[0].toUpperCase() + f.slice(1)}
              </button>
            ))}
          </div>
          <div className="search-box">
            <Search size={14} className="search-icon" />
            <input className="input" placeholder="Search chat…" value={search} onChange={e => setSearch(e.target.value)} />
          </div>
        </div>

        <AnimatePresence>
          {activeTransfers.length > 0 && (
            <motion.div className="transfer-list" initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: 'auto' }} exit={{ opacity: 0, height: 0 }}>
              {activeTransfers.map(t => {
                const pct = t.total_bytes > 0 ? Math.min(100, Math.round((t.bytes_done / t.total_bytes) * 100)) : 100;
                const speed = formatSpeed(t.bytes_per_sec);
                const eta = formatEta(t.eta_secs);
                return (
                  <div key={t.job_id} className="transfer-strip">
                    <div className="transfer-top">
                      <span className={`pill ${t.done ? 'pill-pass' : 'pill-accent'}`}>
                        {t.done ? (t.direction === 'send' ? 'Sent' : 'Received') : (t.direction === 'send' ? 'Sending' : 'Receiving')}
                      </span>
                      <span className="transfer-name">{t.filename}</span>
                      <span className="bubble-meta tabular">
                        {pct}% · {formatBytes(t.bytes_done)} / {formatBytes(t.total_bytes)}
                        {speed && !t.done ? ` · ${speed}` : ''}
                        {eta && !t.done ? ` · ${eta}` : ''}
                      </span>
                      {!t.done && t.direction === 'send' && (
                        <button type="button" className="btn-ghost-sm" style={{ padding: '2px 7px' }} title="Pause / Cancel" onClick={() => onCancelTransfer(t.job_id)}>
                          <X size={11} />
                        </button>
                      )}
                    </div>
                    <div className="transfer-bar">
                      <motion.div className="transfer-bar-fill" initial={false} animate={{ width: `${pct}%` }} transition={{ duration: 0.16, ease: 'easeOut' }} />
                    </div>
                  </div>
                );
              })}
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      <div className="chat-messages">
        {messages.length === 0 ? (
          <div className="empty-state">
            <div className="glass-card empty-card">
              <Sparkles size={26} color="var(--accent)" />
              <h3 className="card-title">Ready to beam</h3>
              <p className="card-desc">Type below with smart Assist, or drag &amp; drop files and whole folders anywhere on this window.</p>
            </div>
          </div>
        ) : (
          messages.map(row => {
            const m = row.msg;
            const isSelf = m.direction === 'send';
            const isAttachment = ['file', 'image', 'video'].includes(m.kind);
            const ts = formatTime(m.created_at);
            return (
              <motion.div key={m.msg_id} className={`bubble-row${isSelf ? ' self' : ''}`} initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }}>
                <div className={`bubble${isSelf ? ' self' : ''}${m.is_pinned ? ' pinned' : ''}`}>
                  <div className="bubble-status-row">
                    <span className="bubble-dir">{isSelf ? 'Sent' : 'Received'}</span>
                    <span className="bubble-meta tabular">{ts}{ts ? ' · ' : ''}{m.delivery_status}</span>
                  </div>
                  {isAttachment ? (
                    <>
                      <div className="row-wrap">
                        <span className="pill pill-accent" style={isSelf ? { background: 'rgba(255,255,255,0.2)', color: '#fff' } : undefined}>{m.kind}</span>
                        <span className="bubble-meta tabular">{formatBytes(m.total_bytes)}</span>
                        {m.is_pinned && <span className="bubble-meta">· Pinned</span>}
                      </div>
                      <div className="bubble-file-title">{m.original_filename || m.body}</div>
                      {m.kind === 'image' && imagePreviews[m.msg_id] && (
                        <button
                          type="button"
                          className="bubble-preview-btn"
                          title="Preview image"
                          onClick={() => onOpenLightbox({
                            src: imagePreviews[m.msg_id],
                            title: m.original_filename || 'Image',
                            path: row.accessible_path,
                            msgId: m.msg_id,
                          })}
                        >
                          <img src={imagePreviews[m.msg_id]} alt={m.original_filename || 'Image'} className="bubble-preview-img" />
                        </button>
                      )}
                      <div className="bubble-meta">
                        {row.has_vault_copy ? 'Sorted in Vault' : row.accessible_path ? 'Moved (linked)' : 'Missing on disk'}
                      </div>
                      <div className="bubble-actions">
                        {row.accessible_path && (
                          <>
                            <button className="btn-ghost-sm" onClick={() => invoke('open_path', { path: row.accessible_path }).catch(e => notify('Open failed', String(e)))}>
                              <FolderOpen size={12} /> Open
                            </button>
                            <button className="btn-ghost-sm" onClick={() => onOpenInFiles(row.accessible_path)}>In Files</button>
                            <button className="btn-ghost-sm" onClick={() => invoke('save_as', { msgId: m.msg_id, filename: m.original_filename || m.body, moveOut: false }).then(res => res && (notify('Saved copy!', res), onReloadMessages())).catch(e => notify('Save failed', String(e)))}>
                              Save Copy
                            </button>
                            {row.has_vault_copy && (
                              <button className="btn-ghost-sm" title="Move out of Vault" onClick={() => invoke('save_as', { msgId: m.msg_id, filename: m.original_filename || m.body, moveOut: true }).then(res => res && (notify('Moved!', res), onReloadMessages(), onReloadSnapshot())).catch(e => notify('Move failed', String(e)))}>
                                Move…
                              </button>
                            )}
                            <button className="btn-ghost-sm" title="Open containing folder" onClick={() => invoke('show_in_folder', { path: row.accessible_path }).catch(e => notify('Reveal failed', String(e)))}>
                              <Folder size={11} />
                            </button>
                          </>
                        )}
                        <button className={`btn-ghost-sm${m.is_pinned ? ' active' : ''}`} title={m.is_pinned ? 'Unpin' : 'Pin'} onClick={() => invoke('toggle_pin', { msgId: m.msg_id, pinned: !m.is_pinned }).then(onReloadMessages)}>
                          <Pin size={11} />
                        </button>
                      </div>
                    </>
                  ) : (
                    <>
                      <p className="bubble-text">{m.body}</p>
                      <div className="bubble-actions">
                        <button className="btn-ghost-sm" onClick={() => onCopyText(m.body, 'Message copied')}><Copy size={11} /> Copy</button>
                        {row.otp_code && <button className="btn-ghost-sm btn-otp mono" onClick={() => onCopyText(row.otp_code, 'OTP copied!')}>OTP {row.otp_code}</button>}
                        <button className={`btn-ghost-sm${m.is_pinned ? ' active' : ''}`} title={m.is_pinned ? 'Unpin' : 'Pin'} onClick={() => invoke('toggle_pin', { msgId: m.msg_id, pinned: !m.is_pinned }).then(onReloadMessages)}>
                          <Pin size={11} />
                        </button>
                      </div>
                    </>
                  )}
                </div>
              </motion.div>
            );
          })
        )}
        <div ref={chatEndRef} />
      </div>

      <GhostComplete
        value={composer}
        onChange={setComposer}
        suggestions={smartSuggestions}
        onSend={onSendMessage}
        onError={err => notify('Send failed', String(err))}
        recipient={activePeer.display_name}
        recipientLabel="Send to"
        placeholder="Write a message or paste a link…"
        background="var(--surface-ghost)"
        editorColor="var(--surface-editor)"
        color="var(--text-primary)"
        accent="var(--assist)"
        width="100%"
        radius={22}
        maxRows={4}
        leadingActions={
          <>
            <button type="button" className="btn-ghost-sm" onClick={onPickFiles}><FileIcon size={12} /> File</button>
            <button type="button" className="btn-ghost-sm" onClick={onPickFolder}><Folder size={12} /> Folder</button>
          </>
        }
      />
    </motion.section>
  );
}
