import React, { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { motion } from 'motion/react';
import {
  ArrowLeft,
  ArrowUp,
  Folder,
  FolderOpen,
  HardDrive,
  RefreshCw,
  Send,
  Trash2,
} from 'lucide-react';
import ContextMeter from '../components/ContextMeter.jsx';
import { VAULT_CATEGORIES, formatBytes } from '../utils/format.js';

export default function FilesView({
  state,
  activePeerId,
  drives,
  quickPlaces,
  currentDir,
  dirHistory,
  setDirHistory,
  dirListing,
  dirError,
  vaultBreakdown,
  fileSearch,
  setFileSearch,
  showHidden,
  setShowHidden,
  selectedFiles,
  setSelectedFiles,
  fmSortBy,
  fmSortAsc,
  fmLayout,
  setFmLayout,
  onSortClick,
  onOpenDir,
  onOpenVaultCategory,
  onRefresh,
  onChangeVault,
  onSendSelected,
  onOpenNewFolder,
  onOpenRename,
  onRequestDelete,
  notify,
  loadSnapshot,
}) {
  const [deepSearch, setDeepSearch] = useState(false);
  const [deepResults, setDeepResults] = useState([]);
  const [deepMeta, setDeepMeta] = useState(null);
  const [deepBusy, setDeepBusy] = useState(false);

  useEffect(() => {
    const q = fileSearch.trim();
    if (!deepSearch || !currentDir || q.length < 2) {
      setDeepResults([]);
      setDeepMeta(null);
      setDeepBusy(false);
      return undefined;
    }
    let cancelled = false;
    setDeepBusy(true);
    const timer = setTimeout(async () => {
      try {
        const res = await invoke('search_files', { root: currentDir, query: q, maxResults: 120, category: '' });
        if (!cancelled) {
          setDeepMeta({ elapsedMs: res.elapsed_ms, truncated: res.truncated, count: (res.entries || []).length });
          setDeepResults((res.entries || []).map(e => ({
            path: e.path,
            name: e.name,
            is_dir: e.is_dir,
            size_bytes: e.size,
            modified_secs: e.modified_secs,
            category: e.is_dir ? 'folder' : e.category.toLowerCase(),
            ext: e.name.includes('.') ? e.name.split('.').pop().toLowerCase() : '',
            parent_path: e.parent_path,
          })));
        }
      } catch {
        if (!cancelled) setDeepResults([]);
      } finally {
        if (!cancelled) setDeepBusy(false);
      }
    }, 180);
    return () => { cancelled = true; clearTimeout(timer); };
  }, [deepSearch, currentDir, fileSearch]);

  const activeDrive = drives.find(d => currentDir && currentDir.startsWith(d.root)) || drives[0] || null;
  const usingDeep = deepSearch && fileSearch.trim().length >= 2;
  const sourceRows = usingDeep ? deepResults : (dirListing.entries || []);
  const filteredEntries = sourceRows
    .filter(e => usingDeep || !fileSearch.trim() || e.name.toLowerCase().includes(fileSearch.trim().toLowerCase()))
    .slice()
    .sort((a, b) => {
      if (a.is_dir !== b.is_dir) return a.is_dir ? -1 : 1;
      let cmp = 0;
      if (fmSortBy === 'size') cmp = (a.size_bytes || 0) - (b.size_bytes || 0);
      else if (fmSortBy === 'modified') cmp = (a.modified_secs || 0) - (b.modified_secs || 0);
      else if (fmSortBy === 'type') cmp = String(a.ext || a.category).localeCompare(String(b.ext || b.category));
      else cmp = a.name.toLowerCase().localeCompare(b.name.toLowerCase());
      return fmSortAsc ? cmp : -cmp;
    });

  const breadcrumbs = (() => {
    if (!currentDir) return [];
    const isWin = currentDir.includes('\\');
    const sep = isWin ? '\\' : '/';
    const parts = currentDir.split(/[\\/]+/).filter(Boolean);
    const out = [];
    let acc = isWin ? '' : '/';
    for (let i = 0; i < parts.length; i++) {
      acc = i === 0 && isWin ? `${parts[i]}\\` : `${acc}${acc.endsWith(sep) ? '' : sep}${parts[i]}`;
      out.push({ label: parts[i], path: acc });
    }
    return out;
  })();

  const usingFolder = (dirListing.breakdown?.total_scanned || 0) > 0;
  const srcBreakdown = usingFolder ? dirListing.breakdown : vaultBreakdown;
  const meterLimit = usingFolder
    ? Math.max(srcBreakdown.total_scanned * 1.4, (activeDrive?.free_bytes || 0) > 0 ? Math.min(srcBreakdown.total_scanned + 1024 ** 3, activeDrive.total_bytes) : srcBreakdown.total_scanned + 1024)
    : Math.max(activeDrive?.total_bytes || state.vault_free_bytes || 1, 1);
  const meterItems = [
    { label: 'Videos', tokens: srcBreakdown.videos || 0, color: '#688dff' },
    { label: 'Photos', tokens: srcBreakdown.images || 0, color: '#3ec8ab' },
    { label: 'Documents', tokens: srcBreakdown.documents || 0, color: '#ffb254' },
    { label: 'Other', tokens: srcBreakdown.other || 0, color: '#c68fff' },
  ];

  return (
    <motion.section
      key="files"
      style={{ display: 'flex', flexDirection: 'column', gap: 12, flex: 1, minHeight: 0 }}
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -8 }}
      transition={{ duration: 0.22 }}
    >
      <div className="page-header">
        <div>
          <h1 className="page-title">File Manager</h1>
          <p className="page-subtitle">Browse every drive &amp; sorted Vault folder — organize or beam files directly.</p>
        </div>
        <button className="btn" onClick={onRefresh}>
          <RefreshCw size={14} /> Refresh
        </button>
      </div>

      {state.startup_error && (
        <div className="glass-card" style={{ padding: 14, display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
          <span style={{ color: 'var(--danger)' }}>{state.startup_error}</span>
          <button className="btn btn-primary" onClick={onChangeVault}>Choose Vault…</button>
        </div>
      )}

      <div className="fm-layout">
        <div className="fm-left">
          <div className="glass-card fm-rail">
            <div className="section-label">All Drives</div>
            {drives.map(d => {
              const pct = d.total_bytes > 0 ? Math.round(((d.total_bytes - d.free_bytes) / d.total_bytes) * 100) : 0;
              const active = currentDir && currentDir.startsWith(d.root);
              return (
                <button key={d.root} className={`drive-btn${active ? ' active' : ''}`} onClick={() => onOpenDir(d.root)}>
                  <div className="drive-top">
                    <span>{d.name} {d.label}</span>
                    <span style={{ color: 'var(--text-muted)', fontSize: 11 }}>{pct}%</span>
                  </div>
                  <div className="drive-bar"><div className="drive-bar-fill" style={{ width: `${pct}%` }} /></div>
                  <span className="peer-sub tabular">{d.kind} · {formatBytes(d.free_bytes)} free / {formatBytes(d.total_bytes)}</span>
                </button>
              );
            })}
            <div className="divider" />
            <div className="section-label">Quick Places</div>
            {quickPlaces.map(qp => (
              <button key={qp.path} className={`btn btn-nav${currentDir === qp.path ? ' active' : ''}`} style={{ padding: '7px 10px' }} onClick={() => onOpenDir(qp.path)}>
                <Folder size={14} /> {qp.label}
              </button>
            ))}
          </div>

          <ContextMeter
            title={usingFolder ? 'Folder contents' : (activeDrive ? `${activeDrive.name} Drive` : 'Vault Storage')}
            limit={meterLimit}
            segments={48}
            defaultOpen={true}
            showRemaining={true}
            surfaceColor="var(--surface-meter)"
            color="var(--text-primary)"
            width="100%"
            radius={22}
            formatValue={formatBytes}
            unit=""
            items={meterItems}
          />
        </div>

        <div className="glass-card fm-main">
          {/* Standardized Row 1: Navigation + Breadcrumbs + Filter + Send */}
          <div className="fm-toolbar">
            <button
              className="btn"
              style={{ padding: '7px 10px' }}
              disabled={!dirHistory.length}
              title="Back"
              onClick={() => {
                const prev = dirHistory[dirHistory.length - 1];
                setDirHistory(h => h.slice(0, -1));
                onOpenDir(prev, showHidden, false);
              }}
            >
              <ArrowLeft size={14} />
            </button>
            <button className="btn" style={{ padding: '7px 10px' }} disabled={!dirListing.parent} title="Up" onClick={() => onOpenDir(dirListing.parent)}>
              <ArrowUp size={14} />
            </button>
            <div className="breadcrumbs" title={currentDir}>
              {breadcrumbs.length === 0 ? (
                <span className="card-desc">Select a drive</span>
              ) : (
                breadcrumbs.map((c, idx) => (
                  <React.Fragment key={c.path}>
                    {idx > 0 && <span className="crumb-sep">›</span>}
                    <button type="button" className="crumb-btn" onClick={() => onOpenDir(c.path)}>{c.label}</button>
                  </React.Fragment>
                ))
              )}
            </div>
            <input className="input" style={{ width: 150, padding: '7px 12px' }} placeholder={deepSearch ? 'Deep search (Rust)…' : 'Filter…'} value={fileSearch} onChange={e => setFileSearch(e.target.value)} />
            <button
              type="button"
              className={`btn-ghost-sm${deepSearch ? ' active' : ''}`}
              title="Toggle recursive Rust search across subfolders"
              onClick={() => setDeepSearch(v => !v)}
            >
              {deepSearch ? (deepBusy ? 'Searching…' : 'Deep') : 'Here'}
            </button>
            {selectedFiles.length > 0 && (
              <button className="btn btn-primary" onClick={onSendSelected}>
                <Send size={13} /> Send ({selectedFiles.length})
              </button>
            )}
          </div>

          {/* Standardized Row 2: Actions + View Mode + Sort + Hidden */}
          <div className="row-wrap" style={{ justifyContent: 'space-between', padding: '0 2px' }}>
            <div className="row-wrap">
              <button className="btn-ghost-sm" onClick={onOpenNewFolder}>+ New Folder</button>
              <button className={`btn-ghost-sm${fmLayout === 'grid' ? ' active' : ''}`} onClick={() => setFmLayout(fmLayout === 'list' ? 'grid' : 'list')}>
                {fmLayout === 'list' ? 'Grid view' : 'List view'}
              </button>
              <button
                className={`btn-ghost-sm${showHidden ? ' active' : ''}`}
                onClick={() => {
                  const next = !showHidden;
                  setShowHidden(next);
                  onOpenDir(currentDir, next, false);
                }}
              >
                {showHidden ? 'Hide dotfiles' : 'Show hidden'}
              </button>
            </div>
            <div className="row-wrap">
              <span className="section-label" style={{ padding: 0 }}>Sort:</span>
              {['name', 'size', 'modified', 'type'].map(k => (
                <button key={k} className={`btn-ghost-sm${fmSortBy === k ? ' active' : ''}`} onClick={() => onSortClick(k)}>
                  {k[0].toUpperCase() + k.slice(1)}{fmSortBy === k ? (fmSortAsc ? ' ↑' : ' ↓') : ''}
                </button>
              ))}
            </div>
          </div>

          {usingDeep && deepMeta && (
            <div className="card-desc" style={{ padding: '0 4px', fontSize: 11.5 }}>
              {deepMeta.count}{deepMeta.truncated ? '+' : ''} match(es) across subfolders · {deepMeta.elapsedMs} ms (Rust)
            </div>
          )}

          <div className={fmLayout === 'grid' ? 'fm-grid' : 'fm-list'}>
            {dirError ? (
              <div className="empty-state">
                <div className="empty-card-compact">
                  <HardDrive size={22} color="var(--danger)" />
                  <div style={{ color: 'var(--danger)', fontSize: 13 }}>{dirError}</div>
                </div>
              </div>
            ) : filteredEntries.length === 0 ? (
              <div className="empty-state">
                <div className="empty-card-compact">
                  <Folder size={24} color="var(--text-muted)" />
                  <div className="card-desc">No matching items in this folder.</div>
                </div>
              </div>
            ) : (
              filteredEntries.map(entry => {
                const sel = selectedFiles.includes(entry.path);
                const tagColor = entry.category === 'folder' ? '#ffbf4a' : entry.category === 'video' ? '#688dff' : entry.category === 'image' ? '#3ec8ab' : entry.category === 'document' ? '#ffb254' : '#c68fff';
                const handleDragStart = e => {
                  const payload = sel ? selectedFiles : [entry.path];
                  e.dataTransfer.setData('application/x-qt-paths', JSON.stringify(payload));
                  e.dataTransfer.effectAllowed = 'copy';
                };
                if (fmLayout === 'grid') {
                  return (
                    <div key={entry.path} draggable onDragStart={handleDragStart} className={`fm-card${sel ? ' selected' : ''}`}>
                      <div className="row-wrap" style={{ justifyContent: 'space-between', width: '100%' }}>
                        <input
                          type="checkbox"
                          checked={sel}
                          onChange={() => setSelectedFiles(prev => sel ? prev.filter(p => p !== entry.path) : [...prev, entry.path])}
                        />
                        <span className="pill" style={{ background: `${tagColor}26`, color: tagColor, fontSize: 9.5 }}>
                          {entry.category === 'folder' ? 'DIR' : (entry.ext || entry.category).slice(0, 4)}
                        </span>
                      </div>
                      <button className="fm-card-name" onClick={() => entry.is_dir ? onOpenDir(entry.path) : invoke('open_path', { path: entry.path }).catch(e => notify('Open failed', String(e)))}>
                        {entry.name}
                      </button>
                      <div className="peer-sub tabular">{entry.is_dir ? 'Folder' : formatBytes(entry.size_bytes)}</div>
                      <div className="row-wrap" style={{ gap: 4 }}>
                        {activePeerId && (
                          <button className="btn-ghost-sm" style={{ padding: '3px 7px' }} onClick={() => invoke('send_paths', { peerId: activePeerId, paths: [entry.path] }).then(msg => notify('Sent!', msg)).catch(e => notify('Send failed', String(e)))}>Send</button>
                        )}
                        <button className="btn-ghost-sm" style={{ padding: '3px 7px' }} onClick={() => onOpenRename(entry)}>Rename</button>
                        <button className="btn-ghost-sm" style={{ padding: '3px 7px' }} title="Delete" onClick={() => onRequestDelete(entry)}><Trash2 size={11} /></button>
                      </div>
                    </div>
                  );
                }
                return (
                  <div key={entry.path} draggable onDragStart={handleDragStart} className={`fm-row${sel ? ' selected' : ''}`}>
                    <input
                      type="checkbox"
                      checked={sel}
                      onChange={() => setSelectedFiles(prev => sel ? prev.filter(p => p !== entry.path) : [...prev, entry.path])}
                    />
                    <button className="fm-row-btn" onClick={() => entry.is_dir ? onOpenDir(entry.path) : invoke('open_path', { path: entry.path }).catch(e => notify('Open failed', String(e)))}>
                      <span className="pill" style={{ background: `${tagColor}26`, color: tagColor, minWidth: 44, textAlign: 'center' }}>
                        {entry.category === 'folder' ? 'DIR' : (entry.ext || entry.category).slice(0, 4)}
                      </span>
                      <span className="fm-name">{entry.name}</span>
                      <span className="peer-sub tabular">{entry.is_dir ? 'Folder' : formatBytes(entry.size_bytes)}</span>
                    </button>
                    {activePeerId && (
                      <button className="btn-ghost-sm" title="Send to active device" onClick={() => invoke('send_paths', { peerId: activePeerId, paths: [entry.path] }).then(msg => notify('Sent!', msg)).catch(e => notify('Send failed', String(e)))}>
                        <Send size={11} />
                      </button>
                    )}
                    <button className="btn-ghost-sm" onClick={() => onOpenRename(entry)}>Rename</button>
                    <button className="btn-ghost-sm" title="Delete" onClick={() => onRequestDelete(entry)}><Trash2 size={11} /></button>
                  </div>
                );
              })
            )}
          </div>

          <div className="fm-vault-strip">
            <span className="card-desc tabular" style={{ marginRight: 6 }}>Vault · {formatBytes(state.vault_free_bytes)} free:</span>
            <button className="btn-ghost-sm" onClick={() => onOpenVaultCategory('')}>All Vault</button>
            {VAULT_CATEGORIES.map(cat => (
              <button key={cat} className="btn-ghost-sm" onClick={() => onOpenVaultCategory(cat)}>{cat}</button>
            ))}
            <div style={{ flex: 1 }} />
            <button className="btn-ghost-sm" onClick={onChangeVault}>Change…</button>
            <button className="btn-ghost-sm" onClick={() => invoke('reclaim_vault').then(msg => { notify('Space reclaimed', msg); loadSnapshot(); }).catch(e => notify('Error', String(e)))}>Reclaim</button>
            <button className="btn-ghost-sm" onClick={() => invoke('cleanup_vault').then(msg => notify('Cleaned', msg)).catch(e => notify('Error', String(e)))}><Trash2 size={11} /> Clean</button>
            {state.vault_root && (
              <button className="btn-ghost-sm" onClick={() => invoke('open_path', { path: state.vault_root }).catch(e => notify('Open failed', String(e)))}>
                <FolderOpen size={11} /> Open
              </button>
            )}
          </div>
        </div>
      </div>
    </motion.section>
  );
}
