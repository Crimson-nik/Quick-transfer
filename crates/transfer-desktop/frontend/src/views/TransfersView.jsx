import React from 'react';
import { invoke } from '@tauri-apps/api/core';
import { motion } from 'motion/react';
import { RefreshCw, Trash2, Upload } from 'lucide-react';
import { formatBytes, formatSpeed } from '../utils/format.js';

export default function TransfersView({
  transfers,
  transferJobs,
  onRefresh,
  onCancelTransfer,
  onRetryJob,
}) {
  const liveItems = Object.values(transfers);

  return (
    <motion.section
      key="queue"
      className="page-scroll"
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -8 }}
      transition={{ duration: 0.22 }}
    >
      <div className="page-header">
        <div>
          <h1 className="page-title">Transfers</h1>
          <p className="page-subtitle">Active streams &amp; resumable history — paused or dropped transfers resume from the last verified chunk.</p>
        </div>
        <div className="row-wrap">
          {transferJobs.some(j => j.status === 'done' || j.status === 'skipped' || j.status === 'cancelled') && (
            <button
              className="btn"
              onClick={async () => {
                const finished = transferJobs.filter(j => j.status === 'done' || j.status === 'skipped' || j.status === 'cancelled');
                await Promise.all(finished.map(j => invoke('delete_transfer_job', { jobId: j.job_id }).catch(() => {})));
                onRefresh();
              }}
            >
              Clear Finished
            </button>
          )}
          <button className="btn" onClick={onRefresh}>
            <RefreshCw size={14} /> Refresh
          </button>
        </div>
      </div>

      {liveItems.length > 0 && (
        <div className="glass-card connect-card">
          <h2 className="card-title">Live Now</h2>
          {liveItems.map(t => {
            const pct = t.total_bytes > 0 ? Math.min(100, Math.round((t.bytes_done / t.total_bytes) * 100)) : 100;
            return (
              <div key={t.job_id} className="transfer-strip">
                <div className="transfer-top">
                  <span className={`pill ${t.done ? 'pill-pass' : 'pill-accent'}`}>
                    {t.done ? (t.direction === 'send' ? 'Sent' : 'Received') : (t.direction === 'send' ? 'Sending' : 'Receiving')}
                  </span>
                  <span className="transfer-name">{t.filename}</span>
                  <span className="bubble-meta tabular">
                    {pct}% · {formatBytes(t.bytes_done)} / {formatBytes(t.total_bytes)} {formatSpeed(t.bytes_per_sec)}
                  </span>
                  {!t.done && t.direction === 'send' && (
                    <button className="btn-ghost-sm" onClick={() => onCancelTransfer(t.job_id)}>Pause</button>
                  )}
                </div>
                <div className="transfer-bar"><div className="transfer-bar-fill" style={{ width: `${pct}%` }} /></div>
              </div>
            );
          })}
        </div>
      )}

      <div className="glass-card connect-card">
        <h2 className="card-title">Transfer History &amp; Resumable Queue</h2>
        {transferJobs.length === 0 ? (
          <div className="empty-card-compact" style={{ padding: '26px 12px' }}>
            <Upload size={26} color="var(--text-muted)" />
            <div className="card-title" style={{ fontSize: 15 }}>No transfers yet</div>
            <div className="card-desc">Send a file from Chat or File Manager to see live progress and resume history here.</div>
          </div>
        ) : (
          transferJobs.map(j => {
            const pct = j.total_bytes > 0 ? Math.min(100, Math.round((j.bytes_verified / j.total_bytes) * 100)) : 100;
            const canRetry = j.direction === 'send' && j.status !== 'done' && j.local_path;
            return (
              <div key={j.job_id} className="queue-row">
                <div className="peer-meta">
                  <div className="peer-name">{j.rel_path}</div>
                  <div className="peer-sub tabular">
                    {j.direction.toUpperCase()} · {j.peer_name} · {formatBytes(j.bytes_verified)} / {formatBytes(j.total_bytes)} ({pct}%)
                  </div>
                </div>
                <span className={`pill ${j.status === 'done' ? 'pill-pass' : j.status === 'failed' ? 'pill-fail' : 'pill-warn'}`}>
                  {j.status}
                </span>
                {canRetry && <button className="btn-ghost-sm" onClick={() => onRetryJob(j.job_id)}>Resume</button>}
                <button className="btn-ghost-sm" title="Remove entry" onClick={() => invoke('delete_transfer_job', { jobId: j.job_id }).then(onRefresh)}>
                  <Trash2 size={11} />
                </button>
              </div>
            );
          })
        )}
      </div>
    </motion.section>
  );
}
