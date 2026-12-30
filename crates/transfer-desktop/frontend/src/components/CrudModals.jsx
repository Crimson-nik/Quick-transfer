import React from 'react';
import { invoke } from '@tauri-apps/api/core';
import { AnimatePresence, motion } from 'motion/react';
import { FolderOpen, X } from 'lucide-react';
import AgentGate from './AgentGate.jsx';

export default function CrudModals({
  newFolderOpen,
  newFolderName,
  setNewFolderName,
  onCloseNewFolder,
  onCreateFolder,
  renameTarget,
  renameValue,
  setRenameValue,
  onCloseRename,
  onRenameSubmit,
  deleteTarget,
  onCloseDelete,
  onConfirmDelete,
  unpairTarget,
  onCloseUnpair,
  onConfirmUnpair,
  shortcutsOpen,
  onCloseShortcuts,
  lightbox,
  onCloseLightbox,
  notify,
}) {
  return (
    <AnimatePresence>
      {newFolderOpen && (
        <motion.div key="modal-mkdir" className="modal-scrim" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
          <div className="glass-card connect-card" style={{ width: 380 }}>
            <h3 className="card-title">Create New Folder</h3>
            <input className="input" autoFocus placeholder="Folder name" value={newFolderName} onChange={e => setNewFolderName(e.target.value)} onKeyDown={e => e.key === 'Enter' && onCreateFolder()} />
            <div className="row-wrap" style={{ justifyContent: 'flex-end' }}>
              <button className="btn" onClick={onCloseNewFolder}>Cancel</button>
              <button className="btn btn-primary" onClick={onCreateFolder}>Create</button>
            </div>
          </div>
        </motion.div>
      )}

      {renameTarget && (
        <motion.div key="modal-rename" className="modal-scrim" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
          <div className="glass-card connect-card" style={{ width: 380 }}>
            <h3 className="card-title">Rename Item</h3>
            <input className="input" autoFocus value={renameValue} onChange={e => setRenameValue(e.target.value)} onKeyDown={e => e.key === 'Enter' && onRenameSubmit()} />
            <div className="row-wrap" style={{ justifyContent: 'flex-end' }}>
              <button className="btn" onClick={onCloseRename}>Cancel</button>
              <button className="btn btn-primary" onClick={onRenameSubmit}>Rename</button>
            </div>
          </div>
        </motion.div>
      )}

      {deleteTarget && (
        <motion.div key="modal-delete" className="modal-scrim" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
          <AgentGate
            title={`Delete "${deleteTarget.name}"?`}
            description={deleteTarget.is_dir ? 'Permanent delete (bypasses Recycle Bin): removes folder and everything inside.' : 'Permanent delete (bypasses Recycle Bin): removes this file from disk.'}
            showScope={false}
            reversible={false}
            allowLabel="Delete Permanently"
            denyLabel="Cancel"
            folderColor="#df554e"
            surfaceColor="var(--surface-gate)"
            color="var(--text-primary)"
            width={404}
            radius={24}
            onDecision={decision => {
              if (decision === 'allow') onConfirmDelete();
              else onCloseDelete();
            }}
          />
        </motion.div>
      )}

      {unpairTarget && (
        <motion.div key="modal-unpair" className="modal-scrim" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
          <AgentGate
            title={`Unpair "${unpairTarget.display_name}"?`}
            description="Removes the pinned TLS certificate and trust token. You can pair again anytime with a 1-tap request or QR code."
            showScope={false}
            reversible={false}
            allowLabel="Unpair Device"
            denyLabel="Keep Paired"
            folderColor="#ffbf4a"
            surfaceColor="var(--surface-gate)"
            color="var(--text-primary)"
            width={404}
            radius={24}
            onDecision={decision => {
              if (decision === 'allow') onConfirmUnpair();
              else onCloseUnpair();
            }}
          />
        </motion.div>
      )}

      {shortcutsOpen && (
        <motion.div key="modal-shortcuts" className="modal-scrim" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} onClick={onCloseShortcuts}>
          <div className="glass-card connect-card" style={{ width: 420 }} onClick={e => e.stopPropagation()}>
            <div className="action-tile-row" style={{ width: '100%' }}>
              <h3 className="card-title">Keyboard Shortcuts</h3>
              <button className="btn-ghost-sm" onClick={onCloseShortcuts}><X size={13} /></button>
            </div>
            {[
              ['Ctrl + 1', 'Chat / Connect Device'],
              ['Ctrl + 2', 'File Manager (All Drives)'],
              ['Ctrl + 3', 'Transfers Queue'],
              ['Ctrl + 4', 'Settings'],
              ['Ctrl + /', 'Toggle Keyboard Shortcuts'],
              ['F5', 'Refresh active Files / Transfers'],
              ['Esc', 'Close active modal or preview'],
            ].map(([keys, desc]) => (
              <div key={keys} className="diag-row" style={{ padding: '4px 0' }}>
                <span className="pill pill-accent mono" style={{ fontSize: 11 }}>{keys}</span>
                <span className="card-desc">{desc}</span>
              </div>
            ))}
          </div>
        </motion.div>
      )}

      {lightbox && (
        <motion.div key="modal-lightbox" className="lightbox-scrim" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} onClick={onCloseLightbox}>
          <div className="glass-card lightbox-card" onClick={e => e.stopPropagation()}>
            <div className="action-tile-row" style={{ width: '100%' }}>
              <span className="card-title" style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{lightbox.title}</span>
              <div className="row-wrap">
                {lightbox.path && (
                  <button className="btn-ghost-sm" onClick={() => invoke('open_path', { path: lightbox.path }).catch(e => notify('Open failed', String(e)))}>
                    <FolderOpen size={12} /> Open External
                  </button>
                )}
                {lightbox.msgId && (
                  <button className="btn-ghost-sm" onClick={() => invoke('save_as', { msgId: lightbox.msgId, filename: lightbox.title, moveOut: false }).then(res => res && notify('Saved copy!', res)).catch(e => notify('Save failed', String(e)))}>
                    Save Copy
                  </button>
                )}
                <button className="btn-ghost-sm" onClick={onCloseLightbox}><X size={13} /></button>
              </div>
            </div>
            <img src={lightbox.src} alt={lightbox.title} className="lightbox-img" />
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
