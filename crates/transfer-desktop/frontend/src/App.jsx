import React, { Suspense, useEffect, useState, useCallback, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { AnimatePresence, motion } from 'motion/react';
import QRCode from 'qrcode';
import {
  CheckCircle2,
  HardDrive,
  Laptop,
  Minus,
  Plus,
  Settings,
  Smartphone,
  Square,
  Upload,
  Wifi,
  X,
} from 'lucide-react';
const ParticleRays = React.lazy(() => import('./components/ParticleRays.jsx'));
import AgentGate from './components/AgentGate.jsx';
import SwipeToast from './components/SwipeToast.jsx';
import CrudModals from './components/CrudModals.jsx';
import ConnectView from './views/ConnectView.jsx';
import ChatView from './views/ChatView.jsx';
import FilesView from './views/FilesView.jsx';
import TransfersView from './views/TransfersView.jsx';
import SettingsView from './views/SettingsView.jsx';
import {
  applyThemeVars,
  loadCachedThemePrefs,
  resolvePaletteTokens,
} from './themePresets.js';
import { formatBytes } from './utils/format.js';

const MAX_PREVIEW_CACHE = 14;

export default function App() {
  const initialTheme = useRef(loadCachedThemePrefs() || { mode: 'dark', material: 'solid', palette: 'midnight' }).current;
  const [theme, setTheme] = useState(initialTheme.mode);
  const [themeMaterial, setThemeMaterial] = useState(initialTheme.material);
  const [themePalette, setThemePalette] = useState(initialTheme.palette);
  const [particleCount, setParticleCount] = useState(6000);
  const [conflictPolicy, setConflictPolicy] = useState('auto_rename');
  const [customThemes, setCustomThemes] = useState([]);
  const [view, setView] = useState('connect');
  const [activePeerId, setActivePeerId] = useState(null);
  const [onlinePeers, setOnlinePeers] = useState({});
  const [peerLatency, setPeerLatency] = useState({});
  const [transfers, setTransfers] = useState({});
  const [transferJobs, setTransferJobs] = useState([]);
  const [connectingPeer, setConnectingPeer] = useState(null);
  const [state, setState] = useState({
    ready: false,
    app_version: '0.1.0',
    startup_error: null,
    onboarding_done: true,
    auto_accept: true,
    keep_awake: true,
    close_to_tray: true,
    device_name: 'QuickTransfer',
    device_id: '',
    fingerprint: '',
    port: 53318,
    lan_ips: [],
    vault_root: '',
    vault_free_bytes: 0,
    peers: [],
    threads: [],
  });
  const [showOnboarding, setShowOnboarding] = useState(false);
  const [messages, setMessages] = useState([]);
  const [imagePreviews, setImagePreviews] = useState({});
  const [search, setSearch] = useState('');
  const [filter, setFilter] = useState('all');
  const [composer, setComposer] = useState('');
  const [qr, setQr] = useState({ pin: '------', uri: '', dataUrl: '' });
  const [pairAddr, setPairAddr] = useState('');
  const [pairPin, setPairPin] = useState('');
  const [pairUri, setPairUri] = useState('');
  const [showDiag, setShowDiag] = useState(false);
  const [doctor, setDoctor] = useState(null);
  const [dragHover, setDragHover] = useState(false);
  const [toasts, setToasts] = useState([]);
  const [discovered, setDiscovered] = useState([]);
  const [isScanning, setIsScanning] = useState(false);
  const [pendingPairs, setPendingPairs] = useState([]);
  const [outgoingPair, setOutgoingPair] = useState(null);
  const [firewall, setFirewall] = useState({ allowed: true, profile: '', detail: 'Checking firewall…' });
  const [desktopUpdate, setDesktopUpdate] = useState(null);
  const [isCheckingUpdate, setIsCheckingUpdate] = useState(false);
  const [isDownloadingUpdate, setIsDownloadingUpdate] = useState(false);
  const [updateProgress, setUpdateProgress] = useState(0);

  // File Manager state
  const [drives, setDrives] = useState([]);
  const [quickPlaces, setQuickPlaces] = useState([]);
  const [currentDir, setCurrentDir] = useState('');
  const [dirHistory, setDirHistory] = useState([]);
  const [dirListing, setDirListing] = useState({
    path: '',
    parent: null,
    entries: [],
    breakdown: { videos: 0, images: 0, documents: 0, other: 0, total_scanned: 0 },
  });
  const [dirError, setDirError] = useState('');
  const [vaultBreakdown, setVaultBreakdown] = useState({ videos: 0, images: 0, documents: 0, other: 0, total_scanned: 0 });
  const [fileSearch, setFileSearch] = useState('');
  const [showHidden, setShowHidden] = useState(false);
  const [selectedFiles, setSelectedFiles] = useState([]);
  const [fmSortBy, setFmSortBy] = useState('name');
  const [fmSortAsc, setFmSortAsc] = useState(true);
  const [fmLayout, setFmLayout] = useState('list');

  // Modals state
  const [newFolderOpen, setNewFolderOpen] = useState(false);
  const [newFolderName, setNewFolderName] = useState('');
  const [renameTarget, setRenameTarget] = useState(null);
  const [renameValue, setRenameValue] = useState('');
  const [deleteTarget, setDeleteTarget] = useState(null);
  const [unpairTarget, setUnpairTarget] = useState(null);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [lightbox, setLightbox] = useState(null);

  const requestedPreviewsRef = useRef(new Set());
  const appWindow = useRef(null);
  if (!appWindow.current) {
    try { appWindow.current = getCurrentWindow(); } catch {}
  }

  const notify = useCallback((title, description = '') => {
    const id = `${Date.now()}-${Math.random()}`;
    setToasts(prev => [...prev.slice(-2), { id, title, description }]);
  }, []);

  const dismissToast = useCallback(id => setToasts(prev => prev.filter(t => t.id !== id)), []);

  const loadCustomThemes = useCallback(async () => {
    try {
      const list = await invoke('list_custom_themes');
      setCustomThemes(Array.isArray(list) ? list : []);
    } catch {}
  }, []);

  const loadSnapshot = useCallback(async () => {
    try {
      const snap = await invoke('get_snapshot');
      setState(snap);
      if (snap.theme === 'light' || snap.theme === 'dark') setTheme(snap.theme);
      if (['solid', 'mica', 'frosted', 'rays'].includes(snap.theme_material)) setThemeMaterial(snap.theme_material);
      if (snap.theme_palette) setThemePalette(snap.theme_palette);
      if (typeof snap.particle_count === 'number') setParticleCount(snap.particle_count);
      if (['auto_rename', 'skip', 'overwrite'].includes(snap.conflict_policy)) setConflictPolicy(snap.conflict_policy);
      if (!snap.ready && snap.startup_error) setView('files');
      return snap;
    } catch (e) {
      notify('Could not load app state', String(e));
      return null;
    }
  }, [notify]);

  const loadTransferJobs = useCallback(async () => {
    try {
      const jobs = await invoke('list_transfer_jobs', { limit: 50 });
      setTransferJobs(Array.isArray(jobs) ? jobs : []);
    } catch {}
  }, []);

  const loadMessages = useCallback(async (peerId, q = '', f = 'all') => {
    if (!peerId) return;
    try {
      const rows = await invoke('list_messages', { peerId, query: q, filter: f });
      setMessages(rows);
    } catch (e) {
      notify('Could not load messages', String(e));
    }
  }, [notify]);

  useEffect(() => {
    applyThemeVars({ mode: theme, material: themeMaterial, paletteId: themePalette, customThemes });
  }, [theme, themeMaterial, themePalette, customThemes]);

  // Bounded image preview cache (evicts oldest beyond MAX_PREVIEW_CACHE)
  useEffect(() => {
    if (view !== 'chat' || !messages.length) return;
    for (const row of messages) {
      const m = row.msg;
      if (m.kind !== 'image' || !row.accessible_path || requestedPreviewsRef.current.has(m.msg_id)) continue;
      requestedPreviewsRef.current.add(m.msg_id);
      invoke('get_media_preview', { msgId: m.msg_id })
        .then(dataUrl => {
          if (!dataUrl) return;
          setImagePreviews(prev => {
            const keys = Object.keys(prev);
            const next = keys.length >= MAX_PREVIEW_CACHE ? { ...prev } : { ...prev };
            if (keys.length >= MAX_PREVIEW_CACHE) {
              delete next[keys[0]];
              requestedPreviewsRef.current.delete(keys[0]);
            }
            next[m.msg_id] = dataUrl;
            return next;
          });
        })
        .catch(() => {});
    }
  }, [view, messages]);

  const refreshQr = useCallback(async () => {
    try {
      const res = await invoke('generate_qr');
      const dataUrl = await QRCode.toDataURL(res.uri, {
        width: 380,
        margin: 1,
        color: { dark: '#101012', light: '#ffffff' },
      });
      setQr({ pin: res.pin, uri: res.uri, dataUrl });
    } catch {}
  }, []);

  const refreshNearby = useCallback(async () => {
    try {
      const [found, pending] = await Promise.all([
        invoke('list_discovered').catch(() => []),
        invoke('list_pending_pairs').catch(() => []),
      ]);
      setDiscovered(found || []);
      setPendingPairs(pending || []);
      if (found?.length) {
        setOnlinePeers(prev => {
          const next = { ...prev };
          for (const d of found) next[d.device_id] = true;
          return next;
        });
      }
    } catch {}
  }, []);

  const refreshFirewall = useCallback(async () => {
    try { setFirewall(await invoke('check_firewall')); } catch {}
  }, []);

  const openDir = useCallback(async (targetPath, hidden = showHidden, pushHist = true) => {
    if (!targetPath) return;
    try {
      const listing = await invoke('list_directory', { path: targetPath, showHidden: hidden });
      if (pushHist && currentDir && currentDir !== targetPath) {
        setDirHistory(prev => [...prev.slice(-20), currentDir]);
      }
      setCurrentDir(listing.path);
      setDirListing(listing);
      setDirError('');
      setSelectedFiles([]);
    } catch (e) {
      setDirError(String(e));
    }
  }, [currentDir, showHidden]);

  const refreshFileManager = useCallback(async () => {
    try {
      const [drv, qp, vb] = await Promise.all([
        invoke('list_drives').catch(() => []),
        invoke('list_quick_places').catch(() => []),
        invoke('scan_vault_breakdown').catch(() => ({ videos: 0, images: 0, documents: 0, other: 0, total_scanned: 0 })),
      ]);
      setDrives(drv || []);
      setQuickPlaces(qp || []);
      setVaultBreakdown(vb);
      if (!currentDir) {
        const start = qp?.find(x => x.label === 'Home')?.path || qp?.[0]?.path || drv?.[0]?.root || '';
        if (start) await openDir(start, showHidden, false);
      }
    } catch {}
  }, [currentDir, showHidden, openDir]);

  // Boot & event listeners
  useEffect(() => {
    let unlistenEngine;
    let unlistenProgress;
    let unlistenUpdate;
    let unlistenDrag;
    (async () => {
      const snap = await loadSnapshot();
      if (snap && !snap.onboarding_done) setShowOnboarding(true);
      await Promise.all([loadCustomThemes(), refreshQr(), refreshNearby(), refreshFirewall(), refreshFileManager()]);
      try {
        const cachedUpd = await invoke('get_cached_desktop_update');
        if (cachedUpd) setDesktopUpdate(cachedUpd);
      } catch {}
      setTimeout(async () => {
        try {
          const freshUpd = await invoke('check_desktop_update');
          if (freshUpd?.update_available) setDesktopUpdate(freshUpd);
        } catch {}
      }, 2800);
      if (snap?.peers?.length > 0) {
        setActivePeerId(snap.peers[0].device_id);
        setView('chat');
      }
      try {
        unlistenUpdate = await listen('qt-update-progress', ev => {
          const u = ev.payload || {};
          if (typeof u.progress === 'number') setUpdateProgress(u.progress);
          if (u.done) setIsDownloadingUpdate(false);
        });
      } catch {}
      try {
        unlistenEngine = await listen('qt-event', ev => {
          const payload = ev.payload || {};
          if (payload.title) notify(payload.title, payload.description || '');
          loadSnapshot();
          refreshNearby();
          if (payload.peer_id) {
            setActivePeerId(curr => {
              if (curr === payload.peer_id) loadMessages(curr, '', 'all');
              return curr;
            });
          }
        });
      } catch {}
      try {
        unlistenProgress = await listen('qt-progress', ev => {
          const p = ev.payload;
          if (!p?.job_id) return;
          setTransfers(prev => ({ ...prev, [p.job_id]: { ...p, _ts: Date.now() } }));
          if (p.done) {
            loadTransferJobs();
            setTimeout(() => {
              setTransfers(prev => {
                const next = { ...prev };
                if (next[p.job_id]?.done) delete next[p.job_id];
                return next;
              });
            }, 3200);
          }
        });
      } catch {}
      try {
        unlistenDrag = await getCurrentWebview().onDragDropEvent(async event => {
          if (event.payload.type === 'enter' || event.payload.type === 'over') setDragHover(true);
          else if (event.payload.type === 'leave') setDragHover(false);
          else if (event.payload.type === 'drop') {
            setDragHover(false);
            const paths = event.payload.paths || [];
            if (!paths.length) return;
            setActivePeerId(curr => {
              if (!curr) {
                notify('Connect a device first', 'Open a chat thread before dropping files.');
              } else {
                notify('Sending…', `${paths.length} item(s)`);
                invoke('send_paths', { peerId: curr, paths })
                  .then(msg => { notify('Transfer complete', msg); loadSnapshot(); loadMessages(curr, search, filter); loadTransferJobs(); })
                  .catch(err => notify('Transfer failed', String(err)));
              }
              return curr;
            });
          }
        });
      } catch {}
    })();
    return () => { unlistenEngine?.(); unlistenProgress?.(); unlistenUpdate?.(); unlistenDrag?.(); };
  }, [loadSnapshot, loadCustomThemes, loadMessages, loadTransferJobs, refreshQr, refreshNearby, refreshFirewall, refreshFileManager, notify]);

  // Auto-trim cached base64 image previews when window is hidden/minimized to save WebView2 RAM
  useEffect(() => {
    let timer = null;
    const onVis = () => {
      if (document.hidden) {
        timer = setTimeout(() => {
          setImagePreviews({});
          requestedPreviewsRef.current.clear();
        }, 15000);
      } else if (timer) {
        clearTimeout(timer);
        timer = null;
      }
    };
    document.addEventListener('visibilitychange', onVis);
    return () => {
      document.removeEventListener('visibilitychange', onVis);
      if (timer) clearTimeout(timer);
    };
  }, []);

  // Global keyboard shortcuts (Ctrl+1..4, Esc, F5)
  useEffect(() => {
    const onKey = e => {
      if (e.key === 'Escape') {
        if (shortcutsOpen) { setShortcutsOpen(false); return; }
        if (lightbox) { setLightbox(null); return; }
        if (newFolderOpen) { setNewFolderOpen(false); return; }
        if (renameTarget) { setRenameTarget(null); return; }
        if (deleteTarget) { setDeleteTarget(null); return; }
        if (unpairTarget) { setUnpairTarget(null); return; }
      }
      if (e.ctrlKey || e.metaKey) {
        if (e.key === '1') { e.preventDefault(); setView(activePeerId ? 'chat' : 'connect'); }
        else if (e.key === '2') { e.preventDefault(); setView('files'); refreshFileManager(); }
        else if (e.key === '3') { e.preventDefault(); setView('queue'); loadTransferJobs(); }
        else if (e.key === '4') { e.preventDefault(); setView('settings'); }
        else if (e.key === '/') { e.preventDefault(); setShortcutsOpen(v => !v); }
      } else if (e.key === 'F5') {
        e.preventDefault();
        if (view === 'files' && currentDir) openDir(currentDir, showHidden, false);
        else if (view === 'queue') loadTransferJobs();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [activePeerId, view, currentDir, showHidden, shortcutsOpen, lightbox, newFolderOpen, renameTarget, deleteTarget, unpairTarget, refreshFileManager, loadTransferJobs, openDir]);

  useEffect(() => {
    const id = setInterval(refreshNearby, 2200);
    return () => clearInterval(id);
  }, [refreshNearby]);

  const probeAllPeers = useCallback(async () => {
    if (!state.peers?.length) return;
    try {
      const results = await invoke('probe_peers');
      if (Array.isArray(results)) {
        setOnlinePeers(prev => {
          const next = { ...prev };
          for (const r of results) next[r.device_id] = Boolean(r.online);
          return next;
        });
        setPeerLatency(prev => {
          const next = { ...prev };
          for (const r of results) next[r.device_id] = r.latency_ms ?? null;
          return next;
        });
      }
    } catch {}
  }, [state.peers?.length]);

  useEffect(() => {
    probeAllPeers();
    const id = setInterval(probeAllPeers, 5000);
    return () => clearInterval(id);
  }, [probeAllPeers]);

  useEffect(() => {
    if (!outgoingPair) return undefined;
    let cancelled = false;
    (async () => {
      while (!cancelled) {
        await new Promise(r => setTimeout(r, 1200));
        if (cancelled) break;
        try {
          const res = await invoke('poll_pair_status', {
            addr: outgoingPair.addr,
            pinnedFp: outgoingPair.pinned_fp,
            requestId: outgoingPair.request_id,
          });
          if (res.status === 'accepted' && res.peer) {
            setOutgoingPair(null);
            setOnlinePeers(prev => ({ ...prev, [res.peer.device_id]: true }));
            notify('Connected!', res.peer.display_name);
            await loadSnapshot();
            setActivePeerId(res.peer.device_id);
            setView('chat');
            return;
          }
          if (res.status === 'declined') { setOutgoingPair(null); notify('Request declined', `${outgoingPair.peerName} declined pairing.`); return; }
          if (res.status === 'expired') { setOutgoingPair(null); notify('Request expired', 'Tap the device again to retry.'); return; }
        } catch {}
      }
    })();
    return () => { cancelled = true; };
  }, [outgoingPair, loadSnapshot, notify]);

  useEffect(() => {
    if (view === 'chat' && activePeerId) loadMessages(activePeerId, search, filter);
  }, [view, activePeerId, search, filter, loadMessages]);

  const updateThemePrefs = async (next = {}) => {
    const mode = next.theme ?? theme;
    const mat = next.material ?? themeMaterial;
    const pal = next.palette ?? themePalette;
    const count = next.particleCount ?? particleCount;
    setTheme(mode); setThemeMaterial(mat); setThemePalette(pal); setParticleCount(count);
    await invoke('set_theme_prefs', { theme: mode, material: mat, palette: pal, particleCount: count }).catch(() => {});
  };

  const finishOnboarding = async () => {
    setShowOnboarding(false);
    await invoke('set_onboarding_done', { done: true }).catch(() => {});
  };

  const handleAllowFirewall = async () => {
    try {
      const msg = await invoke('allow_firewall');
      notify('Firewall ready!', msg);
      await refreshFirewall();
      await finishOnboarding();
    } catch (e) { notify('Firewall skipped', String(e)); }
  };

  const handleRemoveFirewall = async () => {
    try {
      const msg = await invoke('remove_firewall');
      notify('Firewall disconnected', msg);
      await refreshFirewall();
    } catch (e) { notify('Could not remove rules', String(e)); }
  };

  const handleCheckDesktopUpdate = async () => {
    setIsCheckingUpdate(true);
    try {
      const res = await invoke('check_desktop_update');
      setDesktopUpdate(res);
      if (res?.update_available) notify(res.ready_to_install ? 'Update ready!' : 'Update available', res.message);
      else notify('Up to date', res?.message || 'Latest version installed.');
    } catch (e) {
      notify('Update check failed', String(e));
    } finally {
      setIsCheckingUpdate(false);
    }
  };

  const handleInstallDesktopUpdate = async () => {
    if (!desktopUpdate?.manifest) return;
    if (desktopUpdate.ready_to_install) {
      try {
        const msg = await invoke('install_desktop_update');
        notify('Installer opened', msg);
      } catch (e) { notify('Install failed', String(e)); }
      return;
    }
    setIsDownloadingUpdate(true);
    setUpdateProgress(0);
    try {
      await invoke('download_desktop_update', { manifest: desktopUpdate.manifest });
      const cached = await invoke('get_cached_desktop_update');
      setDesktopUpdate(cached);
      const msg = await invoke('install_desktop_update');
      notify('Installer opened', msg);
    } catch (e) {
      notify('Download failed', String(e));
    } finally {
      setIsDownloadingUpdate(false);
    }
  };

  const handleReconnectPeer = async peerId => {
    setConnectingPeer(peerId);
    setActivePeerId(peerId);
    setView('chat');
    try {
      const addr = await invoke('reconnect_peer', { peerId });
      setOnlinePeers(prev => ({ ...prev, [peerId]: true }));
      notify('Connected!', `Live link ready at ${addr}`);
      await loadSnapshot();
      await loadMessages(peerId, search, filter);
    } catch (e) {
      setOnlinePeers(prev => ({ ...prev, [peerId]: false }));
      notify('Device unreachable', String(e));
    } finally { setConnectingPeer(null); }
  };

  const handleConfirmUnpair = async () => {
    if (!unpairTarget) return;
    try {
      await invoke('forget_peer', { peerId: unpairTarget.device_id });
      notify('Device unpaired', unpairTarget.display_name);
      if (activePeerId === unpairTarget.device_id) { setActivePeerId(null); setView('connect'); }
      setUnpairTarget(null);
      await loadSnapshot();
    } catch (e) { notify('Could not unpair device', String(e)); }
  };

  const copyText = async (value, label = 'Copied!') => {
    try { await invoke('write_clipboard', { text: value }); } catch { navigator.clipboard?.writeText(value); }
    notify(label, value.length > 48 ? `${value.slice(0, 48)}…` : value);
  };

  const isLight = theme === 'light';
  const activeTokens = resolvePaletteTokens(themePalette, theme, customThemes);
  const activePeer = state.peers.find(p => p.device_id === activePeerId) || null;
  const threadMap = Object.fromEntries((state.threads || []).map(t => [t.peer_id, t]));
  const activeTransfersForPeer = Object.values(transfers).filter(t => !activePeerId || t.peer_id === activePeerId);
  const liveCount = Object.values(transfers).filter(t => !t.done).length;
  const showGateScreen = showOnboarding || pendingPairs.length > 0 || Boolean(outgoingPair);

  const smartSuggestions = [
    ...(activePeer ? [`Hey ${activePeer.display_name}, I just sent the files over.`] : []),
    ...messages.slice(-4).reverse().filter(r => r.msg.original_filename).map(r => `Received ${r.msg.original_filename}, looks great.`),
    'Got it, transferring the files right now.',
    'Sending the updated folder — keep QuickTransfer open for a moment.',
    'Thanks for sending this over. I received everything in original quality.',
  ];

  const openVaultCategory = async cat => {
    if (!state.vault_root) return;
    const sep = state.vault_root.includes('\\') ? '\\' : '/';
    const base = state.vault_root.replace(/[\\/]+$/, '');
    const target = cat ? `${base}${sep}${cat}` : base;
    try {
      await invoke('list_directory', { path: target, showHidden });
      await openDir(target, showHidden, true);
    } catch {
      await openDir(base, showHidden, true);
      notify(`No ${cat} yet`, 'Receive a file in that format and this folder will populate automatically.');
    }
  };

  return (
    <div className="app-root">
      <div className="ambient-mesh" aria-hidden="true" />
      {themeMaterial === 'rays' && (
        <div className="bg-layer">
          <Suspense fallback={null}>
            <ParticleRays
              color={activeTokens.accent}
              particleColor={activeTokens.particle}
              angle={0}
              spread={1.08}
              length={1.04}
              originX={showGateScreen ? 0.5 : 0.56}
              particleCount={particleCount}
              sparkle={1}
              rippleStrength={1}
              intro={true}
              lightMode={isLight}
              maxFps={30}
            />
          </Suspense>
        </div>
      )}

      <header className="titlebar" data-tauri-drag-region>
        <div className="titlebar-left" data-tauri-drag-region>
          <img src="/logo.png" alt="QT" className="titlebar-logo" />
          <span>QuickTransfer</span>
          <span className={`status-dot${state.ready ? '' : ' error'}`} style={{ marginLeft: 4 }} />
          <span style={{ opacity: 0.72, fontWeight: 500 }}>
            {state.lan_ips?.[0] ? `${state.lan_ips[0]}:${state.port}` : `:${state.port}`}
          </span>
        </div>
        <div className="titlebar-controls">
          <button className="titlebar-btn" title="Minimize" onClick={() => appWindow.current?.minimize()}><Minus size={14} /></button>
          <button className="titlebar-btn" title="Maximize" onClick={() => appWindow.current?.toggleMaximize()}><Square size={11} /></button>
          <button className="titlebar-btn close" title="Close" onClick={() => appWindow.current?.close()}><X size={14} /></button>
        </div>
      </header>

      {showOnboarding ? (
        <div className="gate-stage">
          <div className="gate-brand">
            <img src="/logo.png" alt="QuickTransfer" className="brand-logo" />
            <span>QuickTransfer</span>
          </div>
          <AgentGate
            title="Allow LAN & Hotspot access?"
            description="Allow TCP 53318, UDP 53317, and mDNS 5353 in Windows Firewall so your phone can reach this PC on Wi-Fi or Hotspot. You can change this later in Settings."
            defaultScope="session"
            folderColor="#ffbf4a"
            showScope={false}
            reversible={true}
            allowLabel="Allow Firewall"
            denyLabel="Not now"
            surfaceColor="var(--surface-gate)"
            color="var(--text-primary)"
            width={392}
            radius={24}
            onDecision={decision => {
              if (decision === 'allow') handleAllowFirewall();
              else if (decision === 'deny') finishOnboarding();
            }}
          />
          <button className="btn-ghost-sm" onClick={finishOnboarding}>Skip setup</button>
        </div>
      ) : pendingPairs.length > 0 ? (
        <div className="gate-stage">
          <AgentGate
            title={`Connect with ${pendingPairs[0].display_name}?`}
            description={`${pendingPairs[0].platform} · ${pendingPairs[0].remote_ip || 'Same Wi-Fi'}. Verify this code matches:`}
            badge={<span className="sas-badge">{pendingPairs[0].sas_code}</span>}
            defaultScope="session"
            scopeLabels={{ once: 'Just once', session: 'Always trust' }}
            allowLabel="Allow & Pair"
            denyLabel="Decline"
            folderColor="#ffbf4a"
            showScope={true}
            reversible={false}
            surfaceColor="var(--surface-gate)"
            color="var(--text-primary)"
            width={396}
            radius={24}
            onDecision={async decision => {
              const reqId = pendingPairs[0].request_id;
              if (decision === 'allow' || decision === 'deny') {
                try {
                  const peer = await invoke('respond_pair', { requestId: reqId, accept: decision === 'allow' });
                  await refreshNearby();
                  if (decision === 'allow' && peer) {
                    setOnlinePeers(prev => ({ ...prev, [peer.device_id]: true }));
                    notify('Connected!', peer.display_name);
                    await loadSnapshot();
                    setActivePeerId(peer.device_id);
                    setView('chat');
                  }
                } catch (e) { notify('Pair error', String(e)); }
              }
            }}
          />
        </div>
      ) : outgoingPair ? (
        <div className="gate-stage">
          <div className="glass-card connect-card center" style={{ width: 396, borderRadius: 24 }}>
            <Wifi size={28} color="var(--accent)" />
            <h2 className="card-title" style={{ fontSize: 19 }}>Waiting for {outgoingPair.peerName}…</h2>
            <p className="card-desc">Tap Allow on the other device and verify this matching safety code:</p>
            <span className="sas-badge">{outgoingPair.sas_code}</span>
            <button className="btn" onClick={() => setOutgoingPair(null)}>Cancel</button>
          </div>
        </div>
      ) : (
        <div className="app-shell">
          <aside className="glass-sidebar">
            <div className="brand">
              <img src="/logo.png" alt="QuickTransfer" className="brand-logo" />
              <div style={{ minWidth: 0 }}>
                <div className="brand-title">QuickTransfer</div>
                <div className="brand-status">
                  <span className={`status-dot${state.ready ? '' : ' error'}`} />
                  <span>{state.ready ? `Ready · :${state.port}` : 'Choose folder'}</span>
                </div>
              </div>
            </div>

            <div className="section-label">Paired Devices</div>
            <div className="peer-list">
              {state.peers.length === 0 ? (
                <div className="empty-hint">No devices connected yet. Click <strong>Connect Device</strong> below to pair once.</div>
              ) : (
                state.peers.map(peer => {
                  const isActive = view === 'chat' && activePeerId === peer.device_id;
                  const isOnline = Boolean(onlinePeers[peer.device_id]);
                  const info = threadMap[peer.device_id];
                  const Icon = peer.platform === 'android' ? Smartphone : Laptop;
                  return (
                    <div
                      key={peer.device_id}
                      className="peer-row-wrap"
                      onDragOver={e => {
                        if (e.dataTransfer.types?.includes('application/x-qt-paths')) {
                          e.preventDefault();
                          e.currentTarget.style.outline = '1.5px solid var(--accent)';
                          e.currentTarget.style.borderRadius = '12px';
                        }
                      }}
                      onDragLeave={e => {
                        e.currentTarget.style.outline = '';
                      }}
                      onDrop={async e => {
                        e.currentTarget.style.outline = '';
                        const raw = e.dataTransfer.getData('application/x-qt-paths');
                        if (!raw) return;
                        e.preventDefault();
                        try {
                          const paths = JSON.parse(raw);
                          if (Array.isArray(paths) && paths.length > 0) {
                            const msg = await invoke('send_paths', { peerId: peer.device_id, paths });
                            notify(`Sent to ${peer.display_name}!`, msg);
                            setActivePeerId(peer.device_id);
                            setView('chat');
                            loadMessages(peer.device_id, search, filter);
                            loadSnapshot();
                            loadTransferJobs();
                          }
                        } catch (err) {
                          notify('Send failed', String(err));
                        }
                      }}
                    >
                      <button className={`peer-item${isActive ? ' active' : ''}`} title={peer.display_name} onClick={() => { setActivePeerId(peer.device_id); setView('chat'); }}>
                        <div className="peer-avatar">
                          <Icon size={16} />
                          <span className={`peer-online-dot${isOnline ? '' : ' off'}`} />
                        </div>
                        <div className="peer-meta">
                          <div className="peer-name">{peer.display_name}</div>
                          <div className="peer-sub tabular">{peer.platform} · {formatBytes(info?.vault_bytes || 0)}</div>
                        </div>
                      </button>
                      <button className="btn-ghost-sm" style={{ padding: '5px 8px' }} disabled={connectingPeer === peer.device_id} title="Reconnect" onClick={() => handleReconnectPeer(peer.device_id)}>
                        {connectingPeer === peer.device_id ? '…' : <Wifi size={12} />}
                      </button>
                    </div>
                  );
                })
              )}
            </div>

            <div className="sidebar-nav">
              <button className="btn btn-primary" style={{ width: '100%', borderRadius: 14 }} onClick={() => { setView('connect'); refreshQr(); }}>
                <Plus size={16} /> Connect Device
              </button>
              <button className={`btn btn-nav${view === 'files' ? ' active' : ''}`} onClick={() => { setView('files'); refreshFileManager(); loadSnapshot(); }}>
                <HardDrive size={16} /> File Manager
              </button>
              <button className={`btn btn-nav${view === 'queue' ? ' active' : ''}`} onClick={() => { setView('queue'); loadTransferJobs(); }}>
                <Upload size={16} /> Transfers
                {liveCount > 0 && <span className="pill pill-accent" style={{ marginLeft: 'auto', fontSize: 10 }}>{liveCount}</span>}
              </button>
              <button className={`btn btn-nav${view === 'settings' ? ' active' : ''}`} onClick={() => setView('settings')}>
                <Settings size={16} /> Settings
              </button>
            </div>
          </aside>

          <main className="main-pane">
            <AnimatePresence mode="wait">
              {view === 'chat' && activePeer && (
                <ChatView
                  activePeer={activePeer}
                  isOnline={Boolean(onlinePeers[activePeer.device_id])}
                  latencyMs={peerLatency[activePeer.device_id]}
                  messages={messages}
                  imagePreviews={imagePreviews}
                  activeTransfers={activeTransfersForPeer}
                  search={search}
                  setSearch={setSearch}
                  filter={filter}
                  setFilter={setFilter}
                  composer={composer}
                  setComposer={setComposer}
                  smartSuggestions={smartSuggestions}
                  onReconnect={handleReconnectPeer}
                  onRequestUnpair={setUnpairTarget}
                  onSendMessage={async text => {
                    const trimmed = String(text || '').trim();
                    if (!trimmed) throw new Error('Empty');
                    const result = await invoke('send_chat', { peerId: activePeer.device_id, text: trimmed });
                    await loadMessages(activePeer.device_id, search, filter);
                    await loadSnapshot();
                    if (result === 'queued') notify('Queued offline', 'Will deliver automatically when device reconnects.');
                  }}
                  onPickFiles={async () => {
                    try {
                      const msg = await invoke('pick_and_send_files', { peerId: activePeer.device_id });
                      if (msg) { notify('Sent!', msg); loadMessages(activePeer.device_id, search, filter); loadSnapshot(); loadTransferJobs(); }
                    } catch (e) { notify('Transfer failed', String(e)); }
                  }}
                  onPickFolder={async () => {
                    try {
                      const msg = await invoke('pick_and_send_folder', { peerId: activePeer.device_id });
                      if (msg) { notify('Folder sent!', msg); loadMessages(activePeer.device_id, search, filter); loadSnapshot(); loadTransferJobs(); }
                    } catch (e) { notify('Folder transfer failed', String(e)); }
                  }}
                  onCancelTransfer={async jobId => {
                    const ok = await invoke('cancel_transfer', { jobId }).catch(() => false);
                    notify(ok ? 'Transfer paused' : 'Transfer already finished', 'Verified chunks stay saved for resume.');
                    loadTransferJobs();
                  }}
                  onCopyText={copyText}
                  onOpenInFiles={fullPath => {
                    const sep = fullPath.includes('\\') ? '\\' : '/';
                    const idx = fullPath.lastIndexOf(sep);
                    const parent = idx > 0 ? fullPath.slice(0, idx) : state.vault_root;
                    setView('files');
                    if (parent) openDir(parent, showHidden, true);
                  }}
                  onOpenLightbox={setLightbox}
                  onReloadMessages={() => loadMessages(activePeer.device_id, search, filter)}
                  onReloadSnapshot={loadSnapshot}
                  notify={notify}
                />
              )}

              {view === 'connect' && (
                <ConnectView
                  state={state}
                  qr={qr}
                  discovered={discovered}
                  isScanning={isScanning}
                  pairAddr={pairAddr}
                  setPairAddr={setPairAddr}
                  pairPin={pairPin}
                  setPairPin={setPairPin}
                  pairUri={pairUri}
                  setPairUri={setPairUri}
                  onScanNetwork={async () => {
                    setIsScanning(true);
                    setDiscovered([]);
                    try {
                      const found = await invoke('scan_network');
                      const list = Array.isArray(found) ? found : [];
                      setDiscovered(list);
                      const pairedIds = new Set((state.peers || []).map(p => p.device_id));
                      const unpairedCount = list.filter(d => !pairedIds.has(d.device_id)).length;
                      notify(
                        unpairedCount ? 'Scan complete' : list.length ? 'All nearby devices paired' : 'No new devices found',
                        unpairedCount
                          ? `Found ${unpairedCount} new device(s).`
                          : list.length
                            ? `${list.length} live device(s) already in Paired Devices.`
                            : 'Open QuickTransfer on your phone on the same Wi-Fi/hotspot.'
                      );
                    } catch (e) { notify('Scan failed', String(e)); }
                    finally { setIsScanning(false); }
                  }}
                  onRefreshQr={refreshQr}
                  onRequestPair={async d => {
                    try {
                      const res = await invoke('request_pair', { addr: `${d.ip}:${d.port}`, expectedFp: d.cert_sha256 || '' });
                      setOutgoingPair({ ...res, peerName: d.display_name });
                    } catch (e) { notify('Could not reach device', String(e)); }
                  }}
                  onPairManual={async () => {
                    try {
                      const peer = await invoke('pair_manual', { addr: pairAddr, pin: pairPin });
                      setPairPin(''); setOnlinePeers(prev => ({ ...prev, [peer.device_id]: true }));
                      notify('Connected!', peer.display_name); await loadSnapshot(); setActivePeerId(peer.device_id); setView('chat');
                    } catch (e) { notify('Could not connect', String(e)); }
                  }}
                  onPairUri={async () => {
                    try {
                      const peer = await invoke('pair_uri', { uri: pairUri });
                      setPairUri(''); setOnlinePeers(prev => ({ ...prev, [peer.device_id]: true }));
                      notify('Connected!', peer.display_name); await loadSnapshot(); setActivePeerId(peer.device_id); setView('chat');
                    } catch (e) { notify('Invalid connect link', String(e)); }
                  }}
                  onCopyText={copyText}
                />
              )}

              {view === 'files' && (
                <FilesView
                  state={state}
                  activePeerId={activePeerId}
                  drives={drives}
                  quickPlaces={quickPlaces}
                  currentDir={currentDir}
                  dirHistory={dirHistory}
                  setDirHistory={setDirHistory}
                  dirListing={dirListing}
                  dirError={dirError}
                  vaultBreakdown={vaultBreakdown}
                  fileSearch={fileSearch}
                  setFileSearch={setFileSearch}
                  showHidden={showHidden}
                  setShowHidden={setShowHidden}
                  selectedFiles={selectedFiles}
                  setSelectedFiles={setSelectedFiles}
                  fmSortBy={fmSortBy}
                  fmSortAsc={fmSortAsc}
                  fmLayout={fmLayout}
                  setFmLayout={setFmLayout}
                  onSortClick={key => {
                    if (fmSortBy === key) setFmSortAsc(a => !a);
                    else { setFmSortBy(key); setFmSortAsc(key === 'name' || key === 'type'); }
                  }}
                  onOpenDir={openDir}
                  onOpenVaultCategory={openVaultCategory}
                  onRefresh={() => { refreshFileManager(); if (currentDir) openDir(currentDir, showHidden, false); }}
                  onChangeVault={async () => {
                    try {
                      const msg = await invoke('pick_vault_folder');
                      if (msg) { notify('Storage updated', msg); await loadSnapshot(); await refreshQr(); await refreshFileManager(); }
                    } catch (e) { notify('Could not switch folder', String(e)); }
                  }}
                  onSendSelected={async () => {
                    if (!activePeerId) return notify('Connect a device first', 'Select a paired device in the sidebar.');
                    notify('Beaming selected…', `${selectedFiles.length} item(s)`);
                    try {
                      const msg = await invoke('send_paths', { peerId: activePeerId, paths: selectedFiles });
                      setSelectedFiles([]); notify('Transfer complete', msg); loadSnapshot(); loadMessages(activePeerId, search, filter); loadTransferJobs();
                    } catch (e) { notify('Transfer failed', String(e)); }
                  }}
                  onOpenNewFolder={() => { setNewFolderOpen(true); setNewFolderName(''); }}
                  onOpenRename={entry => { setRenameTarget(entry); setRenameValue(entry.name); }}
                  onRequestDelete={setDeleteTarget}
                  notify={notify}
                  loadSnapshot={loadSnapshot}
                />
              )}

              {view === 'queue' && (
                <TransfersView
                  transfers={transfers}
                  transferJobs={transferJobs}
                  onRefresh={loadTransferJobs}
                  onCancelTransfer={async jobId => {
                    const ok = await invoke('cancel_transfer', { jobId }).catch(() => false);
                    notify(ok ? 'Transfer paused' : 'Transfer already finished', 'Verified chunks stay saved for instant resume.');
                    loadTransferJobs();
                  }}
                  onRetryJob={async jobId => {
                    try {
                      notify('Resuming transfer…');
                      const msg = await invoke('retry_transfer_job', { jobId });
                      notify('Transfer complete', msg); loadTransferJobs();
                      if (activePeerId) loadMessages(activePeerId, search, filter);
                    } catch (e) { notify('Could not resume', String(e)); }
                  }}
                />
              )}

              {view === 'settings' && (
                <SettingsView
                  state={state}
                  theme={theme}
                  themeMaterial={themeMaterial}
                  themePalette={themePalette}
                  particleCount={particleCount}
                  conflictPolicy={conflictPolicy}
                  customThemes={customThemes}
                  firewall={firewall}
                  showDiag={showDiag}
                  doctor={doctor}
                  onUpdateThemePrefs={updateThemePrefs}
                  onRefreshCustomThemes={() => loadCustomThemes().then(() => notify('Themes refreshed'))}
                  onOpenThemesFolder={async () => {
                    try { notify('Themes folder opened', await invoke('open_themes_folder')); }
                    catch (e) { notify('Could not open themes folder', String(e)); }
                  }}
                  onSetConflictPolicy={async p => {
                    setConflictPolicy(p);
                    await invoke('set_conflict_policy', { policy: p }).catch(() => {});
                  }}
                  onChangeVault={async () => {
                    try {
                      const msg = await invoke('pick_vault_folder');
                      if (msg) { notify('Storage updated', msg); await loadSnapshot(); await refreshQr(); await refreshFileManager(); }
                    } catch (e) { notify('Could not switch folder', String(e)); }
                  }}
                  onToggleAutoAccept={async () => {
                    await invoke('set_auto_accept', { enabled: !state.auto_accept });
                    await loadSnapshot();
                  }}
                  onToggleKeepAwake={async () => {
                    await invoke('set_keep_awake', { enabled: !state.keep_awake });
                    await loadSnapshot();
                  }}
                  onToggleCloseToTray={async () => {
                    await invoke('set_close_to_tray', { enabled: !state.close_to_tray });
                    await loadSnapshot();
                  }}
                  onOpenShortcuts={() => setShortcutsOpen(true)}
                  onRefreshFirewall={refreshFirewall}
                  onAllowFirewall={handleAllowFirewall}
                  onRemoveFirewall={handleRemoveFirewall}
                  desktopUpdate={desktopUpdate}
                  isCheckingUpdate={isCheckingUpdate}
                  isDownloadingUpdate={isDownloadingUpdate}
                  updateProgress={updateProgress}
                  onCheckUpdate={handleCheckDesktopUpdate}
                  onInstallUpdate={handleInstallDesktopUpdate}
                  cachedPreviewCount={Object.keys(imagePreviews).length}
                  onTrimCache={() => {
                    setImagePreviews({});
                    requestedPreviewsRef.current.clear();
                    notify('Preview cache trimmed', 'Released cached thumbnail memory.');
                  }}
                  onRerunOnboarding={() => setShowOnboarding(true)}
                  onToggleDiag={async () => {
                    const next = !showDiag; setShowDiag(next);
                    if (next) { try { setDoctor(await invoke('run_doctor')); } catch (e) { notify('Check failed', String(e)); } }
                  }}
                  onCopyText={copyText}
                />
              )}
            </AnimatePresence>
          </main>
        </div>
      )}

      <CrudModals
        newFolderOpen={newFolderOpen}
        newFolderName={newFolderName}
        setNewFolderName={setNewFolderName}
        onCloseNewFolder={() => setNewFolderOpen(false)}
        onCreateFolder={async () => {
          if (!newFolderName.trim() || !currentDir) return;
          try {
            await invoke('create_folder', { parent: currentDir, name: newFolderName.trim() });
            setNewFolderOpen(false); setNewFolderName(''); notify('Folder created');
            await openDir(currentDir, showHidden, false);
          } catch (e) { notify('Create failed', String(e)); }
        }}
        renameTarget={renameTarget}
        renameValue={renameValue}
        setRenameValue={setRenameValue}
        onCloseRename={() => setRenameTarget(null)}
        onRenameSubmit={async () => {
          if (!renameTarget || !renameValue.trim()) return;
          try {
            await invoke('rename_entry', { path: renameTarget.path, newName: renameValue.trim() });
            setRenameTarget(null); setRenameValue(''); notify('Renamed');
            await openDir(currentDir, showHidden, false);
          } catch (e) { notify('Rename failed', String(e)); }
        }}
        deleteTarget={deleteTarget}
        onCloseDelete={() => setDeleteTarget(null)}
        onConfirmDelete={async () => {
          if (!deleteTarget) return;
          try {
            await invoke('delete_entry', { path: deleteTarget.path });
            notify('Deleted', deleteTarget.name); setDeleteTarget(null);
            await openDir(currentDir, showHidden, false);
          } catch (e) { notify('Delete failed', String(e)); }
        }}
        unpairTarget={unpairTarget}
        onCloseUnpair={() => setUnpairTarget(null)}
        onConfirmUnpair={handleConfirmUnpair}
        shortcutsOpen={shortcutsOpen}
        onCloseShortcuts={() => setShortcutsOpen(false)}
        lightbox={lightbox}
        onCloseLightbox={() => setLightbox(null)}
        notify={notify}
      />

      <AnimatePresence>
        {dragHover && (
          <motion.div className="drop-overlay" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
            <motion.div className="drop-card" initial={{ scale: 0.94 }} animate={{ scale: 1 }} exit={{ scale: 0.94 }}>
              <Upload size={34} color="var(--accent)" />
              <h2 style={{ margin: '12px 0 4px', fontSize: 22 }}>Drop files or folders to beam</h2>
              <p className="card-desc">Direct encrypted Wi-Fi · Zero zipping · Resumes if interrupted</p>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>

      <div style={{ position: 'fixed', right: 22, bottom: 22, zIndex: 9999, display: 'flex', flexDirection: 'column', alignItems: 'flex-end', gap: 10 }}>
        {toasts.map(t => (
          <SwipeToast
            key={t.id}
            inline
            title={t.title}
            description={t.description}
            icon={<CheckCircle2 size={18} />}
            background="var(--toast-bg)"
            color="var(--toast-ink)"
            fuseColor={activeTokens.accent}
            duration={3600}
            closeButton
            onClose={() => dismissToast(t.id)}
          />
        ))}
      </div>
    </div>
  );
}
