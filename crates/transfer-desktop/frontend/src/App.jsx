import React, { useEffect, useState, useCallback, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { AnimatePresence, motion } from 'motion/react';
import QRCode from 'qrcode';
import {
  ArrowLeft,
  ArrowUp,
  CheckCircle2,
  ClipboardPaste,
  Copy,
  File as FileIcon,
  Folder,
  FolderOpen,
  HardDrive,
  Laptop,
  Link2,
  Minus,
  Moon,
  Pin,
  Plus,
  RefreshCw,
  Search,
  Send,
  Settings,
  ShieldAlert,
  ShieldCheck,
  Smartphone,
  Sparkles,
  Square,
  Sun,
  Trash2,
  Upload,
  Wifi,
  X,
} from 'lucide-react';
import ParticleRays from './components/ParticleRays.jsx';
import ContextMeter from './components/ContextMeter.jsx';
import GhostComplete from './components/GhostComplete.jsx';
import AgentGate from './components/AgentGate.jsx';
import SwipeToast from './components/SwipeToast.jsx';
import {
  THEME_PALETTES,
  THEME_MATERIALS,
  PARTICLE_PRESETS,
  applyThemeVars,
  loadCachedThemePrefs,
  resolvePaletteTokens,
} from './themePresets.js';

const formatBytes = (bytes = 0) => {
  const b = Number(bytes) || 0;
  if (b >= 1024 ** 4) return `${(b / 1024 ** 4).toFixed(2)} TiB`;
  if (b >= 1024 ** 3) return `${(b / 1024 ** 3).toFixed(1)} GiB`;
  if (b >= 1024 ** 2) return `${(b / 1024 ** 2).toFixed(1)} MiB`;
  if (b >= 1024) return `${(b / 1024).toFixed(0)} KiB`;
  return `${b} B`;
};

const shortFp = (fp = '') =>
  fp.length <= 14 ? fp : `${fp.slice(0, 6)}…${fp.slice(-6)}`;

const formatTime = (unixSecs = 0) => {
  if (!unixSecs) return '';
  try {
    return new Date(unixSecs * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  } catch {
    return '';
  }
};

const formatSpeed = (bps = 0) => {
  const v = Number(bps) || 0;
  if (v <= 0) return '';
  if (v >= 1024 ** 2) return `${(v / 1024 ** 2).toFixed(1)} MB/s`;
  if (v >= 1024) return `${(v / 1024).toFixed(0)} KB/s`;
  return `${Math.round(v)} B/s`;
};

const formatEta = (secs = 0) => {
  const s = Math.max(0, Math.round(Number(secs) || 0));
  if (s <= 0) return '';
  if (s >= 60) return `${Math.floor(s / 60)}m ${s % 60}s left`;
  return `${s}s left`;
};

const VAULT_CATEGORIES = ['Images', 'Videos', 'Documents', 'Audio', 'Archives', 'Apps', 'Other'];

export default function App() {
  const initialTheme = useRef(loadCachedThemePrefs() || { mode: 'dark', material: 'solid', palette: 'midnight' }).current;
  const [theme, setTheme] = useState(initialTheme.mode);
  const [themeMaterial, setThemeMaterial] = useState(initialTheme.material);
  const [themePalette, setThemePalette] = useState(initialTheme.palette);
  const [particleCount, setParticleCount] = useState(6000);
  const [conflictPolicy, setConflictPolicy] = useState('auto_rename');
  const [imagePreviews, setImagePreviews] = useState({});
  const [customThemes, setCustomThemes] = useState([]);
  const [transferJobs, setTransferJobs] = useState([]);
  const [fmSortBy, setFmSortBy] = useState('name'); // 'name' | 'size' | 'modified' | 'type'
  const [fmSortAsc, setFmSortAsc] = useState(true);
  const [fmLayout, setFmLayout] = useState('list'); // 'list' | 'grid'
  const [deleteTarget, setDeleteTarget] = useState(null);
  const [newFolderOpen, setNewFolderOpen] = useState(false);
  const [newFolderName, setNewFolderName] = useState('');
  const [renameTarget, setRenameTarget] = useState(null);
  const [renameValue, setRenameValue] = useState('');
  const [view, setView] = useState('connect'); // 'chat' | 'connect' | 'files' | 'queue' | 'settings'
  const [activePeerId, setActivePeerId] = useState(null);
  const [onlinePeers, setOnlinePeers] = useState({});
  const [peerLatency, setPeerLatency] = useState({});
  const [transfers, setTransfers] = useState({});
  const [connectingPeer, setConnectingPeer] = useState(null);
  const [state, setState] = useState({
    ready: false,
    startup_error: null,
    onboarding_done: true,
    auto_accept: true,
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

  // All-Drives File Manager state
  const [drives, setDrives] = useState([]);
  const [quickPlaces, setQuickPlaces] = useState([]);
  const [currentDir, setCurrentDir] = useState('');
  const [dirHistory, setDirHistory] = useState([]);
  const [dirListing, setDirListing] = useState({ path: '', parent: null, entries: [], breakdown: { videos: 0, images: 0, documents: 0, other: 0, total_scanned: 0 } });
  const [dirError, setDirError] = useState('');
  const [vaultBreakdown, setVaultBreakdown] = useState({ videos: 0, images: 0, documents: 0, other: 0, total_scanned: 0 });
  const [fileSearch, setFileSearch] = useState('');
  const [showHidden, setShowHidden] = useState(false);
  const [selectedFiles, setSelectedFiles] = useState([]);

  const chatEndRef = useRef(null);
  const requestedPreviewsRef = useRef(new Set());
  const appWindow = useRef(null);
  if (!appWindow.current) {
    try { appWindow.current = getCurrentWindow(); } catch {}
  }

  const notify = useCallback((title, description = '') => {
    const id = `${Date.now()}-${Math.random()}`;
    setToasts(prev => [...prev.slice(-2), { id, title, description }]);
  }, []);

  const dismissToast = useCallback(id => {
    setToasts(prev => prev.filter(t => t.id !== id));
  }, []);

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
      if (!snap.ready && snap.startup_error) {
        setView('files');
      }
      return snap;
    } catch (e) {
      notify('Could not load app state', String(e));
      return null;
    }
  }, [notify]);

  useEffect(() => {
    applyThemeVars({
      mode: theme,
      material: themeMaterial,
      paletteId: themePalette,
      customThemes,
    });
  }, [theme, themeMaterial, themePalette, customThemes]);

  useEffect(() => {
    if (view !== 'chat' || !messages.length) return;
    for (const row of messages) {
      const m = row.msg;
      if (m.kind !== 'image' || !row.accessible_path || requestedPreviewsRef.current.has(m.msg_id)) continue;
      requestedPreviewsRef.current.add(m.msg_id);
      invoke('get_media_preview', { msgId: m.msg_id })
        .then(dataUrl => {
          if (dataUrl) {
            setImagePreviews(prev => ({ ...prev, [m.msg_id]: dataUrl }));
          }
        })
        .catch(() => {});
    }
  }, [view, messages]);

  const loadMessages = useCallback(async (peerId, q = '', f = 'all') => {
    if (!peerId) return;
    try {
      const rows = await invoke('list_messages', { peerId, query: q, filter: f });
      setMessages(rows);
    } catch (e) {
      notify('Could not load messages', String(e));
    }
  }, [notify]);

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
    try {
      const fw = await invoke('check_firewall');
      setFirewall(fw);
    } catch {}
  }, []);

  const loadTransferJobs = useCallback(async () => {
    try {
      const jobs = await invoke('list_transfer_jobs', { limit: 50 });
      setTransferJobs(Array.isArray(jobs) ? jobs : []);
    } catch {}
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

  useEffect(() => {
    let unlistenEngine;
    let unlistenProgress;
    let unlistenDrag;
    (async () => {
      const snap = await loadSnapshot();
      if (snap && !snap.onboarding_done) {
        setShowOnboarding(true);
      }
      await loadCustomThemes();
      await refreshQr();
      await refreshNearby();
      await refreshFirewall();
      await refreshFileManager();
      if (snap?.peers?.length > 0) {
        setActivePeerId(snap.peers[0].device_id);
        setView('chat');
      }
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
          if (event.payload.type === 'enter' || event.payload.type === 'over') {
            setDragHover(true);
          } else if (event.payload.type === 'leave') {
            setDragHover(false);
          } else if (event.payload.type === 'drop') {
            setDragHover(false);
            const paths = event.payload.paths || [];
            if (paths.length > 0) {
              setActivePeerId(curr => {
                if (!curr) {
                  notify('Connect a device first', 'Open a chat thread before dropping files.');
                } else {
                  notify('Sending…', `${paths.length} item(s)`);
                  invoke('send_paths', { peerId: curr, paths })
                    .then(msg => {
                      notify('Transfer complete', msg);
                      loadSnapshot();
                      loadMessages(curr, search, filter);
                    })
                    .catch(err => notify('Transfer failed', String(err)));
                }
                return curr;
              });
            }
          }
        });
      } catch {}
    })();
    return () => {
      unlistenEngine?.();
      unlistenProgress?.();
      unlistenDrag?.();
    };
  }, [loadSnapshot, loadCustomThemes, loadMessages, refreshQr, refreshNearby, refreshFirewall, refreshFileManager, notify]);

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
    const id = setInterval(refreshNearby, 2200);
    return () => clearInterval(id);
  }, [refreshNearby]);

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
          if (res.status === 'declined') {
            setOutgoingPair(null);
            notify('Request declined', `${outgoingPair.peerName} declined pairing.`);
            return;
          }
          if (res.status === 'expired') {
            setOutgoingPair(null);
            notify('Request expired', 'Tap the device again to retry.');
            return;
          }
        } catch {}
      }
    })();
    return () => { cancelled = true; };
  }, [outgoingPair, loadSnapshot, notify]);

  useEffect(() => {
    if (view === 'chat' && activePeerId) {
      loadMessages(activePeerId, search, filter);
    }
  }, [view, activePeerId, search, filter, loadMessages]);

  useEffect(() => {
    chatEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages.length]);

  const updateThemePrefs = async (next = {}) => {
    const mode = next.theme ?? theme;
    const mat = next.material ?? themeMaterial;
    const pal = next.palette ?? themePalette;
    const count = next.particleCount ?? particleCount;
    setTheme(mode);
    setThemeMaterial(mat);
    setThemePalette(pal);
    setParticleCount(count);
    await invoke('set_theme_prefs', {
      theme: mode,
      material: mat,
      palette: pal,
      particleCount: count,
    }).catch(() => {});
  };

  const handleOpenThemesFolder = async () => {
    try {
      const folder = await invoke('open_themes_folder');
      notify('Themes folder opened', folder);
    } catch (e) {
      notify('Could not open themes folder', String(e));
    }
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
    } catch (e) {
      notify('Firewall skipped', String(e));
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
    } finally {
      setConnectingPeer(null);
    }
  };

  const handleSendMessage = async text => {
    const trimmed = String(text || '').trim();
    if (!trimmed) throw new Error('Empty');
    if (!activePeerId) {
      notify('Select a device first', 'Pair your phone or another PC to chat.');
      throw new Error('No peer');
    }
    const result = await invoke('send_chat', { peerId: activePeerId, text: trimmed });
    await loadMessages(activePeerId, search, filter);
    await loadSnapshot();
    if (result === 'queued') {
      notify('Queued offline', 'Will deliver automatically when device reconnects.');
    }
  };

  const handlePickFiles = async () => {
    if (!activePeerId) return notify('Select a device first');
    try {
      const msg = await invoke('pick_and_send_files', { peerId: activePeerId });
      if (msg) {
        notify('Sent!', msg);
        await loadMessages(activePeerId, search, filter);
        await loadSnapshot();
      }
    } catch (e) { notify('Transfer failed', String(e)); }
  };

  const handlePickFolder = async () => {
    if (!activePeerId) return notify('Select a device first');
    try {
      const msg = await invoke('pick_and_send_folder', { peerId: activePeerId });
      if (msg) {
        notify('Folder sent!', msg);
        await loadMessages(activePeerId, search, filter);
        await loadSnapshot();
      }
    } catch (e) { notify('Folder transfer failed', String(e)); }
  };

  const handleSendSelected = async () => {
    if (!activePeerId) return notify('Connect a device first', 'Select a paired device in the sidebar.');
    if (!selectedFiles.length) return;
    notify('Beaming selected…', `${selectedFiles.length} item(s)`);
    try {
      const msg = await invoke('send_paths', { peerId: activePeerId, paths: selectedFiles });
      setSelectedFiles([]);
      notify('Transfer complete', msg);
      await loadSnapshot();
      await loadMessages(activePeerId, search, filter);
    } catch (e) {
      notify('Transfer failed', String(e));
    }
  };

  const handlePairManual = async () => {
    try {
      const peer = await invoke('pair_manual', { addr: pairAddr, pin: pairPin });
      setPairPin('');
      setOnlinePeers(prev => ({ ...prev, [peer.device_id]: true }));
      notify('Connected!', peer.display_name);
      await loadSnapshot();
      setActivePeerId(peer.device_id);
      setView('chat');
    } catch (e) { notify('Could not connect', String(e)); }
  };

  const handlePairUri = async () => {
    try {
      const peer = await invoke('pair_uri', { uri: pairUri });
      setPairUri('');
      setOnlinePeers(prev => ({ ...prev, [peer.device_id]: true }));
      notify('Connected!', peer.display_name);
      await loadSnapshot();
      setActivePeerId(peer.device_id);
      setView('chat');
    } catch (e) { notify('Invalid connect link', String(e)); }
  };

  const handleChangeVault = async () => {
    try {
      const msg = await invoke('pick_vault_folder');
      if (msg) {
        notify('Storage updated', msg);
        await loadSnapshot();
        await refreshQr();
        await refreshFileManager();
      }
    } catch (e) { notify('Could not switch folder', String(e)); }
  };

  const handleToggleDiag = async () => {
    const next = !showDiag;
    setShowDiag(next);
    if (next) {
      try { setDoctor(await invoke('run_doctor')); } catch (e) { notify('Check failed', String(e)); }
    }
  };

  const copyText = async (value, label = 'Copied!') => {
    try {
      await invoke('write_clipboard', { text: value });
      notify(label, value.length > 48 ? `${value.slice(0, 48)}…` : value);
    } catch {
      navigator.clipboard?.writeText(value);
      notify(label);
    }
  };

  const handleScanNetwork = async () => {
    setIsScanning(true);
    try {
      const found = await invoke('scan_network');
      setDiscovered(found || []);
      notify(
        found?.length ? 'Scan complete' : 'No devices found yet',
        found?.length ? `Found ${found.length} device(s).` : 'Open QuickTransfer on your phone on the same Wi-Fi/hotspot.',
      );
    } catch (e) { notify('Scan failed', String(e)); }
    finally { setIsScanning(false); }
  };

  const handleRequestPair = async d => {
    try {
      const res = await invoke('request_pair', { addr: `${d.ip}:${d.port}`, expectedFp: d.cert_sha256 || '' });
      setOutgoingPair({ ...res, peerName: d.display_name });
    } catch (e) { notify('Could not reach device', String(e)); }
  };

  const handleRespondPair = async (reqId, accept) => {
    try {
      const peer = await invoke('respond_pair', { requestId: reqId, accept });
      await refreshNearby();
      if (accept && peer) {
        setOnlinePeers(prev => ({ ...prev, [peer.device_id]: true }));
        notify('Connected!', peer.display_name);
        await loadSnapshot();
        setActivePeerId(peer.device_id);
        setView('chat');
      }
    } catch (e) { notify('Pair error', String(e)); }
  };

  const isLight = theme === 'light';
  const activeTokens = resolvePaletteTokens(themePalette, theme, customThemes);
  const activePeer = state.peers.find(p => p.device_id === activePeerId) || null;
  const activeTransfers = Object.values(transfers).filter(t => !activePeerId || t.peer_id === activePeerId);
  const handleForgetPeer = async peer => {
    if (!peer) return;
    try {
      await invoke('forget_peer', { peerId: peer.device_id });
      notify('Device removed', peer.display_name);
      setActivePeerId(null);
      setView('connect');
      await loadSnapshot();
    } catch (e) {
      notify('Could not remove device', String(e));
    }
  };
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
      notify(`No ${cat} yet`, 'Send a file in that format and this folder will populate automatically.');
    }
  };
  const threadMap = Object.fromEntries((state.threads || []).map(t => [t.peer_id, t]));
  const activeDrive = drives.find(d => currentDir && currentDir.startsWith(d.root)) || drives[0] || null;
  const filteredEntries = (dirListing.entries || [])
    .filter(e => !fileSearch.trim() || e.name.toLowerCase().includes(fileSearch.trim().toLowerCase()))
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

  const handleSortClick = key => {
    if (fmSortBy === key) setFmSortAsc(a => !a);
    else { setFmSortBy(key); setFmSortAsc(key === 'name' || key === 'type'); }
  };

  const handleCreateFolder = async () => {
    if (!newFolderName.trim() || !currentDir) return;
    try {
      await invoke('create_folder', { parent: currentDir, name: newFolderName.trim() });
      setNewFolderOpen(false);
      setNewFolderName('');
      notify('Folder created');
      await openDir(currentDir, showHidden, false);
    } catch (e) { notify('Create failed', String(e)); }
  };

  const handleRenameSubmit = async () => {
    if (!renameTarget || !renameValue.trim()) return;
    try {
      await invoke('rename_entry', { path: renameTarget.path, newName: renameValue.trim() });
      setRenameTarget(null);
      setRenameValue('');
      notify('Renamed');
      await openDir(currentDir, showHidden, false);
    } catch (e) { notify('Rename failed', String(e)); }
  };

  const handleConfirmDelete = async () => {
    if (!deleteTarget) return;
    try {
      await invoke('delete_entry', { path: deleteTarget.path });
      notify('Deleted', deleteTarget.name);
      setDeleteTarget(null);
      await openDir(currentDir, showHidden, false);
    } catch (e) { notify('Delete failed', String(e)); }
  };

  const handleCancelTransfer = async jobId => {
    const ok = await invoke('cancel_transfer', { jobId }).catch(() => false);
    notify(ok ? 'Transfer paused' : 'Transfer already finished', 'Verified chunks stay saved for instant resume.');
    loadTransferJobs();
  };

  const handleRetryJob = async jobId => {
    try {
      notify('Resuming transfer…');
      const msg = await invoke('retry_transfer_job', { jobId });
      notify('Transfer complete', msg);
      loadTransferJobs();
      if (activePeerId) loadMessages(activePeerId, search, filter);
    } catch (e) { notify('Retry failed', String(e)); }
  };

  // ContextMeter dataset for the currently viewed folder or Vault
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

  const smartSuggestions = [
    ...(activePeer ? [`Hey ${activePeer.display_name}, I just sent the files over.`] : []),
    ...messages.slice(-4).reverse().filter(r => r.msg.original_filename).map(r => `Received ${r.msg.original_filename}, looks great.`),
    'Got it, transferring the files right now.',
    'Sending the updated folder — keep QuickTransfer open for a moment.',
    'Thanks for sending this over. I received everything in original quality.',
  ];

  const showGateScreen = showOnboarding || pendingPairs.length > 0 || Boolean(outgoingPair);

  return (
    <div className="app-root">
      {/* Static zero-WebGL ambient mesh for Mica & Frosted Glass modes */}
      <div className="ambient-mesh" aria-hidden="true" />

      {/* Opt-in WebGL2 <ParticleRays /> (only mounted in Live Rays mode, capped at 30 FPS) */}
      {themeMaterial === 'rays' && (
        <div className="bg-layer">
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
        </div>
      )}

      {/* Custom Frosted Frameless Titlebar */}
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
          <button className="titlebar-btn" title="Minimize" onClick={() => appWindow.current?.minimize()}>
            <Minus size={14} />
          </button>
          <button className="titlebar-btn" title="Maximize" onClick={() => appWindow.current?.toggleMaximize()}>
            <Square size={11} />
          </button>
          <button className="titlebar-btn close" title="Close" onClick={() => appWindow.current?.close()}>
            <X size={14} />
          </button>
        </div>
      </header>

      {/* FULL-SCREEN <AgentGate /> STAGE (Onboarding / Incoming Pair / Outgoing Wait) */}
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
            onDecision={decision => {
              if (decision === 'allow') handleRespondPair(pendingPairs[0].request_id, true);
              else if (decision === 'deny') handleRespondPair(pendingPairs[0].request_id, false);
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
          {/* Floating Frosted Glass Sidebar */}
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
                <div className="empty-hint">
                  No devices connected yet. Click <strong>Connect Device</strong> below to pair your phone or PC once.
                </div>
              ) : (
                state.peers.map(peer => {
                  const isActive = view === 'chat' && activePeerId === peer.device_id;
                  const isOnline = Boolean(onlinePeers[peer.device_id]);
                  const info = threadMap[peer.device_id];
                  const Icon = peer.platform === 'android' ? Smartphone : Laptop;
                  return (
                    <div key={peer.device_id} className="peer-row-wrap">
                      <button
                        className={`peer-item${isActive ? ' active' : ''}`}
                        onClick={() => { setActivePeerId(peer.device_id); setView('chat'); }}
                      >
                        <div className="peer-avatar">
                          <Icon size={16} />
                          <span className={`peer-online-dot${isOnline ? '' : ' off'}`} />
                        </div>
                        <div className="peer-meta">
                          <div className="peer-name">{peer.display_name}</div>
                          <div className="peer-sub tabular">{peer.platform} · {formatBytes(info?.vault_bytes || 0)}</div>
                        </div>
                      </button>
                      <button
                        className="btn-ghost-sm"
                        style={{ padding: '5px 9px' }}
                        disabled={connectingPeer === peer.device_id}
                        onClick={() => handleReconnectPeer(peer.device_id)}
                      >
                        {connectingPeer === peer.device_id ? '…' : 'Connect'}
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
                {Object.values(transfers).filter(t => !t.done).length > 0 && (
                  <span className="pill pill-accent" style={{ marginLeft: 'auto', fontSize: 10 }}>
                    {Object.values(transfers).filter(t => !t.done).length}
                  </span>
                )}
              </button>
              <button className={`btn btn-nav${view === 'settings' ? ' active' : ''}`} onClick={() => setView('settings')}>
                <Settings size={16} /> Settings
              </button>
            </div>
          </aside>

          {/* Main Workspace */}
          <main className="main-pane">
            <AnimatePresence mode="wait">
              {view === 'chat' && activePeer && (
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
                          <span className={`pill ${onlinePeers[activePeer.device_id] ? 'pill-pass' : 'pill-warn'}`}>
                            {onlinePeers[activePeer.device_id]
                              ? `Online${peerLatency[activePeer.device_id] != null ? ` · ${peerLatency[activePeer.device_id]} ms` : ''}`
                              : 'Offline'}
                          </span>
                        </div>
                        <div className="card-desc">
                          {activePeer.platform} · {onlinePeers[activePeer.device_id] ? 'Encrypted TLS 1.3 link active' : 'Messages queue automatically until reachable'}
                        </div>
                      </div>
                      <div className="row-wrap">
                        <button className="btn" onClick={() => handleReconnectPeer(activePeer.device_id)}>
                          <Wifi size={14} /> Reconnect
                        </button>
                        <button className="btn" onClick={() =>
                          invoke('push_clipboard', { peerId: activePeer.device_id })
                            .then(() => notify('Clipboard sent!', activePeer.display_name))
                            .catch(e => notify('Clipboard error', String(e)))
                        }>
                          <ClipboardPaste size={14} /> Clipboard
                        </button>
                        <button className="btn" title="Unpair device" onClick={() => handleForgetPeer(activePeer)}>
                          <Trash2 size={14} />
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
                                    <button type="button" className="btn-ghost-sm" style={{ padding: '2px 7px' }} title="Pause / Cancel" onClick={() => handleCancelTransfer(t.job_id)}>
                                      <X size={11} />
                                    </button>
                                  )}
                                </div>
                                <div className="transfer-bar">
                                  <motion.div
                                    className="transfer-bar-fill"
                                    initial={false}
                                    animate={{ width: `${pct}%` }}
                                    transition={{ duration: 0.16, ease: 'easeOut' }}
                                  />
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
                        const dirLabel = isSelf ? 'Sent' : 'Received';
                        const ts = formatTime(m.created_at);
                        return (
                          <motion.div key={m.msg_id} className={`bubble-row${isSelf ? ' self' : ''}`} initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }}>
                            <div className={`bubble${isSelf ? ' self' : ''}${m.is_pinned ? ' pinned' : ''}`}>
                              <div className="bubble-status-row">
                                <span className="bubble-dir">{dirLabel}</span>
                                <span className="bubble-meta tabular">
                                  {ts}{ts ? ' · ' : ''}{m.delivery_status}
                                </span>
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
                                      title="Click to open image"
                                      onClick={() => invoke('open_path', { path: row.accessible_path }).catch(e => notify('Open failed', String(e)))}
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
                                        <button className="btn-ghost-sm" onClick={() => invoke('open_path', { path: row.accessible_path }).catch(e => notify('Open failed', String(e)))}><FolderOpen size={12} /> Open</button>
                                        <button className="btn-ghost-sm" onClick={() => {
                                          const sep = row.accessible_path.includes('\\') ? '\\' : '/';
                                          const idx = row.accessible_path.lastIndexOf(sep);
                                          const parent = idx > 0 ? row.accessible_path.slice(0, idx) : state.vault_root;
                                          setView('files');
                                          if (parent) openDir(parent, showHidden, true);
                                        }}>In Files</button>
                                        <button className="btn-ghost-sm" onClick={() => invoke('show_in_folder', { path: row.accessible_path }).catch(e => notify('Reveal failed', String(e)))}>Folder</button>
                                        <button className="btn-ghost-sm" onClick={() => invoke('save_as', { msgId: m.msg_id, filename: m.original_filename || m.body, moveOut: false }).then(res => res && (notify('Saved copy!', res), loadMessages(activePeerId, search, filter))).catch(e => notify('Save failed', String(e)))}>Save Copy</button>
                                        {row.has_vault_copy && (
                                          <button className="btn-ghost-sm" onClick={() => invoke('save_as', { msgId: m.msg_id, filename: m.original_filename || m.body, moveOut: true }).then(res => res && (notify('Moved!', res), loadMessages(activePeerId, search, filter), loadSnapshot())).catch(e => notify('Move failed', String(e)))}>Move…</button>
                                        )}
                                      </>
                                    )}
                                    <button className={`btn-ghost-sm${m.is_pinned ? ' active' : ''}`} onClick={() => invoke('toggle_pin', { msgId: m.msg_id, pinned: !m.is_pinned }).then(() => loadMessages(activePeerId, search, filter))}>
                                      <Pin size={11} /> {m.is_pinned ? 'Unpin' : 'Pin'}
                                    </button>
                                  </div>
                                </>
                              ) : (
                                <>
                                  <p className="bubble-text">{m.body}</p>
                                  <div className="bubble-actions">
                                    <button className="btn-ghost-sm" onClick={() => copyText(m.body, 'Message copied')}><Copy size={11} /> Copy</button>
                                    {row.otp_code && <button className="btn-ghost-sm btn-otp mono" onClick={() => copyText(row.otp_code, 'OTP copied!')}>OTP {row.otp_code}</button>}
                                    <button className={`btn-ghost-sm${m.is_pinned ? ' active' : ''}`} onClick={() => invoke('toggle_pin', { msgId: m.msg_id, pinned: !m.is_pinned }).then(() => loadMessages(activePeerId, search, filter))}>
                                      <Pin size={11} /> {m.is_pinned ? 'Unpin' : 'Pin'}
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

                  {/* EXACT <GhostComplete /> React Bits Composer */}
                  <GhostComplete
                    value={composer}
                    onChange={setComposer}
                    suggestions={smartSuggestions}
                    onSend={handleSendMessage}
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
                        <button type="button" className="btn-ghost-sm" onClick={handlePickFiles}><FileIcon size={12} /> File</button>
                        <button type="button" className="btn-ghost-sm" onClick={handlePickFolder}><Folder size={12} /> Folder</button>
                      </>
                    }
                  />
                </motion.section>
              )}

              {view === 'connect' && (
                <motion.section key="connect" className="page-scroll" initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }} transition={{ duration: 0.22 }}>
                  <div className="page-header">
                    <div>
                      <h1 className="page-title">Connect Device</h1>
                      <p className="page-subtitle">1-tap pairing on the same Wi-Fi or hotspot — TLS 1.3 + matching safety code.</p>
                    </div>
                    <div className="row-wrap">
                      <button className="btn" disabled={isScanning} onClick={handleScanNetwork}><Wifi size={15} /> {isScanning ? 'Scanning…' : 'Scan Network'}</button>
                      <button className="btn" onClick={refreshQr}><RefreshCw size={15} /> New Code</button>
                    </div>
                  </div>

                  <div className="glass-card connect-card">
                    <div className="action-tile-row">
                      <div>
                        <h2 className="card-title">Nearby on Wi-Fi / Hotspot</h2>
                        <p className="card-desc">Open QuickTransfer on your phone and tap Connect — zero typing required.</p>
                      </div>
                      <span className="pill pill-accent tabular">{discovered.length} found</span>
                    </div>
                    {discovered.length === 0 ? (
                      <div className="empty-hint" style={{ padding: '4px 0' }}>Listening on Wi-Fi &amp; hotspot… Click <strong>Scan Network</strong> if multicast is blocked.</div>
                    ) : (
                      discovered.map(d => {
                        const Icon = d.platform === 'android' ? Smartphone : Laptop;
                        return (
                          <div key={d.device_id} className="nearby-row">
                            <div className="peer-avatar"><Icon size={17} /></div>
                            <div className="peer-meta">
                              <div className="peer-name">{d.display_name}</div>
                              <div className="peer-sub mono">{d.platform} · {d.ip}:{d.port} ({d.source})</div>
                            </div>
                            <button className="btn btn-primary" onClick={() => handleRequestPair(d)}>Connect</button>
                          </div>
                        );
                      })
                    )}
                  </div>

                  <div className="connect-grid">
                    <div className="glass-card connect-card center">
                      <h2 className="card-title">Share This Device</h2>
                      <p className="card-desc">Scan with QuickTransfer Android or enter the 6-digit PIN.</p>
                      {qr.dataUrl ? <div className="qr-frame"><img src={qr.dataUrl} alt="Pairing QR" /></div> : <div className="empty-hint">Starting engine…</div>}
                      <div className="pin-display">{qr.pin}</div>
                      <div className="card-desc mono">{(state.lan_ips?.length ? state.lan_ips.join(' · ') : 'Connect Wi-Fi')} · :{state.port}</div>
                      <button className="btn btn-ink" onClick={() => copyText(qr.uri, 'Connect link copied!')}><Link2 size={15} /> Copy Connect Link</button>
                    </div>

                    <div className="glass-card connect-card">
                      <h2 className="card-title">Connect Manually</h2>
                      <p className="card-desc">Enter the IP address and 6-digit code shown on the other device.</p>
                      <input className="input mono" placeholder="192.168.1.42:53318" value={pairAddr} onChange={e => setPairAddr(e.target.value)} />
                      <input className="input mono" placeholder="6-digit PIN" value={pairPin} onChange={e => setPairPin(e.target.value)} onKeyDown={e => e.key === 'Enter' && handlePairManual()} />
                      <button className="btn btn-primary" style={{ alignSelf: 'flex-start' }} onClick={handlePairManual}>Connect with Code</button>
                      <div className="divider" />
                      <p className="card-desc">Or paste a <span className="mono">quicktransfer://</span> link:</p>
                      <input className="input mono" placeholder="quicktransfer://pair?data=…" value={pairUri} onChange={e => setPairUri(e.target.value)} onKeyDown={e => e.key === 'Enter' && handlePairUri()} />
                      <button className="btn" style={{ alignSelf: 'flex-start' }} onClick={handlePairUri}>Connect via Link</button>
                    </div>
                  </div>
                </motion.section>
              )}

              {view === 'files' && (
                <motion.section key="files" style={{ display: 'flex', flexDirection: 'column', gap: 12, flex: 1, minHeight: 0 }} initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }} transition={{ duration: 0.22 }}>
                  <div className="page-header">
                    <div>
                      <h1 className="page-title">File Manager</h1>
                      <p className="page-subtitle">Browse every drive &amp; folder — select files to beam directly to your device.</p>
                    </div>
                    <div className="row-wrap">
                      <button className={`btn-ghost-sm${showHidden ? ' active' : ''}`} onClick={() => { const next = !showHidden; setShowHidden(next); openDir(currentDir, next, false); }}>
                        {showHidden ? 'Hide dotfiles' : 'Show hidden'}
                      </button>
                      <button className="btn" onClick={() => { refreshFileManager(); if (currentDir) openDir(currentDir, showHidden, false); }}>
                        <RefreshCw size={14} /> Refresh
                      </button>
                    </div>
                  </div>

                  {state.startup_error && (
                    <div className="glass-card" style={{ padding: 14, display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
                      <span style={{ color: 'var(--danger)' }}>{state.startup_error}</span>
                      <button className="btn btn-primary" onClick={handleChangeVault}>Choose Vault…</button>
                    </div>
                  )}

                  <div className="fm-layout">
                    {/* Left Column: All Drives + Quick Places + EXACT <ContextMeter /> */}
                    <div className="fm-left">
                      <div className="glass-card fm-rail">
                        <div className="section-label">All Drives</div>
                        {drives.map(d => {
                          const pct = d.total_bytes > 0 ? Math.round(((d.total_bytes - d.free_bytes) / d.total_bytes) * 100) : 0;
                          const active = currentDir && currentDir.startsWith(d.root);
                          return (
                            <button key={d.root} className={`drive-btn${active ? ' active' : ''}`} onClick={() => openDir(d.root)}>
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
                          <button key={qp.path} className={`btn btn-nav${currentDir === qp.path ? ' active' : ''}`} style={{ padding: '7px 10px' }} onClick={() => openDir(qp.path)}>
                            <Folder size={14} /> {qp.label}
                          </button>
                        ))}
                      </div>

                      {/* EXACT <ContextMeter /> React Bits Component */}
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

                    {/* Right Panel: Folder Browser */}
                    <div className="glass-card fm-main">
                      <div className="fm-toolbar">
                        <button className="btn" style={{ padding: '7px 10px' }} disabled={!dirHistory.length} onClick={() => {
                          const prev = dirHistory[dirHistory.length - 1];
                          setDirHistory(h => h.slice(0, -1));
                          openDir(prev, showHidden, false);
                        }}><ArrowLeft size={14} /></button>
                        <button className="btn" style={{ padding: '7px 10px' }} disabled={!dirListing.parent} onClick={() => openDir(dirListing.parent)}><ArrowUp size={14} /></button>
                        <div className="breadcrumbs" title={currentDir}>
                          {breadcrumbs.length === 0 ? (
                            <span className="card-desc">Select a drive</span>
                          ) : (
                            breadcrumbs.map((c, idx) => (
                              <React.Fragment key={c.path}>
                                {idx > 0 && <span className="crumb-sep">›</span>}
                                <button type="button" className="crumb-btn" onClick={() => openDir(c.path)}>{c.label}</button>
                              </React.Fragment>
                            ))
                          )}
                        </div>
                        <button className="btn-ghost-sm" onClick={() => { setNewFolderOpen(true); setNewFolderName(''); }}>+ Folder</button>
                        <button className={`btn-ghost-sm${fmLayout === 'list' ? ' active' : ''}`} onClick={() => setFmLayout(fmLayout === 'list' ? 'grid' : 'list')}>
                          {fmLayout === 'list' ? 'Grid' : 'List'}
                        </button>
                        <input className="input" style={{ width: 136, padding: '7px 12px' }} placeholder="Filter…" value={fileSearch} onChange={e => setFileSearch(e.target.value)} />
                        {selectedFiles.length > 0 && (
                          <button className="btn btn-primary" onClick={handleSendSelected}><Send size={13} /> Send ({selectedFiles.length})</button>
                        )}
                      </div>

                      <div className="row-wrap" style={{ padding: '0 2px' }}>
                        <span className="section-label" style={{ padding: 0 }}>Sort:</span>
                        {['name', 'size', 'modified', 'type'].map(k => (
                          <button key={k} className={`btn-ghost-sm${fmSortBy === k ? ' active' : ''}`} onClick={() => handleSortClick(k)}>
                            {k[0].toUpperCase() + k.slice(1)}{fmSortBy === k ? (fmSortAsc ? ' ↑' : ' ↓') : ''}
                          </button>
                        ))}
                      </div>

                      <div className={fmLayout === 'grid' ? 'fm-grid' : 'fm-list'}>
                        {dirError ? (
                          <div className="empty-hint" style={{ color: 'var(--danger)' }}>{dirError}</div>
                        ) : filteredEntries.length === 0 ? (
                          <div className="empty-hint">No matching items in this folder.</div>
                        ) : (
                          filteredEntries.map(entry => {
                            const sel = selectedFiles.includes(entry.path);
                            const tagColor = entry.category === 'folder' ? '#ffbf4a' : entry.category === 'video' ? '#688dff' : entry.category === 'image' ? '#3ec8ab' : entry.category === 'document' ? '#ffb254' : '#c68fff';
                            if (fmLayout === 'grid') {
                              return (
                                <div key={entry.path} className={`fm-card${sel ? ' selected' : ''}`}>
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
                                  <button className="fm-card-name" onClick={() => entry.is_dir ? openDir(entry.path) : invoke('open_path', { path: entry.path }).catch(e => notify('Open failed', String(e)))}>
                                    {entry.name}
                                  </button>
                                  <div className="peer-sub tabular">{entry.is_dir ? 'Folder' : formatBytes(entry.size_bytes)}</div>
                                  <div className="row-wrap" style={{ gap: 4 }}>
                                    {activePeerId && (
                                      <button className="btn-ghost-sm" style={{ padding: '3px 7px' }} onClick={() => invoke('send_paths', { peerId: activePeerId, paths: [entry.path] }).then(msg => notify('Sent!', msg)).catch(e => notify('Send failed', String(e)))}>Send</button>
                                    )}
                                    <button className="btn-ghost-sm" style={{ padding: '3px 7px' }} onClick={() => { setRenameTarget(entry); setRenameValue(entry.name); }}>Rename</button>
                                    <button className="btn-ghost-sm" style={{ padding: '3px 7px' }} onClick={() => setDeleteTarget(entry)}><Trash2 size={11} /></button>
                                  </div>
                                </div>
                              );
                            }
                            return (
                              <div key={entry.path} className={`fm-row${sel ? ' selected' : ''}`}>
                                <input
                                  type="checkbox"
                                  checked={sel}
                                  onChange={() => setSelectedFiles(prev => sel ? prev.filter(p => p !== entry.path) : [...prev, entry.path])}
                                />
                                <button className="fm-row-btn" onClick={() => entry.is_dir ? openDir(entry.path) : invoke('open_path', { path: entry.path }).catch(e => notify('Open failed', String(e)))}>
                                  <span className="pill" style={{ background: `${tagColor}26`, color: tagColor, minWidth: 44, textAlign: 'center' }}>
                                    {entry.category === 'folder' ? 'DIR' : (entry.ext || entry.category).slice(0, 4)}
                                  </span>
                                  <span className="fm-name">{entry.name}</span>
                                  <span className="peer-sub tabular">{entry.is_dir ? 'Folder' : formatBytes(entry.size_bytes)}</span>
                                </button>
                                {activePeerId && (
                                  <button className="btn-ghost-sm" onClick={() => invoke('send_paths', { peerId: activePeerId, paths: [entry.path] }).then(msg => notify('Sent!', msg)).catch(e => notify('Send failed', String(e)))}><Send size={11} /></button>
                                )}
                                <button className="btn-ghost-sm" onClick={() => { setRenameTarget(entry); setRenameValue(entry.name); }}>Rename</button>
                                <button className="btn-ghost-sm" title="Delete" onClick={() => setDeleteTarget(entry)}><Trash2 size={11} /></button>
                              </div>
                            );
                          })
                        )}
                      </div>

                      <div className="fm-vault-strip">
                        <span className="card-desc tabular" style={{ flex: 1 }}>Vault sorted by format · {formatBytes(state.vault_free_bytes)} free</span>
                        <button className="btn-ghost-sm" onClick={() => openVaultCategory('')}>All Vault</button>
                        {VAULT_CATEGORIES.slice(0, 5).map(cat => (
                          <button key={cat} className="btn-ghost-sm" onClick={() => openVaultCategory(cat)}>{cat}</button>
                        ))}
                        <button className="btn-ghost-sm" onClick={handleChangeVault}>Change…</button>
                        <button className="btn-ghost-sm" onClick={() => invoke('reclaim_vault').then(msg => { notify('Space reclaimed', msg); loadSnapshot(); }).catch(e => notify('Error', String(e)))}>Reclaim</button>
                        <button className="btn-ghost-sm" onClick={() => invoke('cleanup_vault').then(msg => notify('Cleaned', msg)).catch(e => notify('Error', String(e)))}><Trash2 size={11} /> Clean</button>
                        {state.vault_root && <button className="btn-ghost-sm" onClick={() => invoke('open_path', { path: state.vault_root }).catch(e => notify('Open failed', String(e)))}><FolderOpen size={11} /> Open</button>}
                      </div>
                    </div>
                  </div>
                </motion.section>
              )}

              {view === 'queue' && (
                <motion.section key="queue" className="page-scroll" initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }} transition={{ duration: 0.22 }}>
                  <div className="page-header">
                    <div>
                      <h1 className="page-title">Transfers</h1>
                      <p className="page-subtitle">Active streams &amp; resumable history — paused or dropped transfers resume from the last verified chunk.</p>
                    </div>
                    <button className="btn" onClick={loadTransferJobs}><RefreshCw size={14} /> Refresh</button>
                  </div>

                  {Object.values(transfers).length > 0 && (
                    <div className="glass-card connect-card">
                      <h2 className="card-title">Live Now</h2>
                      {Object.values(transfers).map(t => {
                        const pct = t.total_bytes > 0 ? Math.min(100, Math.round((t.bytes_done / t.total_bytes) * 100)) : 100;
                        return (
                          <div key={t.job_id} className="transfer-strip">
                            <div className="transfer-top">
                              <span className={`pill ${t.done ? 'pill-pass' : 'pill-accent'}`}>{t.done ? (t.direction === 'send' ? 'Sent' : 'Received') : (t.direction === 'send' ? 'Sending' : 'Receiving')}</span>
                              <span className="transfer-name">{t.filename}</span>
                              <span className="bubble-meta tabular">{pct}% · {formatBytes(t.bytes_done)} / {formatBytes(t.total_bytes)} {formatSpeed(t.bytes_per_sec)}</span>
                              {!t.done && t.direction === 'send' && (
                                <button className="btn-ghost-sm" onClick={() => handleCancelTransfer(t.job_id)}>Pause</button>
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
                      <div className="empty-hint">No transfers recorded yet.</div>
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
                            <span className={`pill ${j.status === 'done' ? 'pill-pass' : j.status === 'failed' ? 'pill-fail' : 'pill-warn'}`}>{j.status}</span>
                            {canRetry && <button className="btn-ghost-sm" onClick={() => handleRetryJob(j.job_id)}>Resume</button>}
                            <button className="btn-ghost-sm" title="Remove entry" onClick={() => invoke('delete_transfer_job', { jobId: j.job_id }).then(loadTransferJobs)}>
                              <Trash2 size={11} />
                            </button>
                          </div>
                        );
                      })
                    )}
                  </div>
                </motion.section>
              )}

              {view === 'settings' && (
                <motion.section key="settings" className="page-scroll" initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }} transition={{ duration: 0.22 }}>
                  <div className="page-header">
                    <div>
                      <h1 className="page-title">Settings</h1>
                      <p className="page-subtitle">Theme, storage Vault, firewall onboarding, and diagnostics.</p>
                    </div>
                  </div>

                  <div className="glass-card appearance-card">
                    <div className="action-tile-row" style={{ flexWrap: 'wrap' }}>
                      <div>
                        <h3 className="card-title">Appearance &amp; Theme</h3>
                        <p className="card-desc">RustyFiles-style solid, mica, frosted glass, or opt-in live WebGL2 rays. Custom <span className="mono">theme.toml</span> folders supported.</p>
                      </div>
                      <div className="segmented" role="group" aria-label="Color mode">
                        <button type="button" className={`seg-btn${!isLight ? ' active' : ''}`} onClick={() => updateThemePrefs({ theme: 'dark' })}>
                          <Moon size={13} /> Dark
                        </button>
                        <button type="button" className={`seg-btn${isLight ? ' active' : ''}`} onClick={() => updateThemePrefs({ theme: 'light' })}>
                          <Sun size={13} /> Light
                        </button>
                      </div>
                    </div>

                    <div>
                      <div className="section-label" style={{ paddingLeft: 0, marginBottom: 6 }}>Background Material</div>
                      <div className="material-grid">
                        {THEME_MATERIALS.map(m => (
                          <button
                            key={m.id}
                            type="button"
                            className={`material-tile${themeMaterial === m.id ? ' active' : ''}`}
                            onClick={() => updateThemePrefs({ material: m.id })}
                          >
                            <div className="material-tile-top">
                              <span>{m.label}</span>
                              <span className="pill pill-accent" style={{ fontSize: 9.5, padding: '2px 7px' }}>{m.gpu}</span>
                            </div>
                            <span className="card-desc" style={{ fontSize: 11.5 }}>{m.desc}</span>
                          </button>
                        ))}
                      </div>
                    </div>

                    {themeMaterial === 'rays' && (
                      <div className="action-tile-row" style={{ flexWrap: 'wrap' }}>
                        <div>
                          <div style={{ fontSize: 13, fontWeight: 600 }}>Particle Density</div>
                          <div className="card-desc">Lower values reduce integrated GPU load while keeping volumetric rays.</div>
                        </div>
                        <div className="segmented">
                          {PARTICLE_PRESETS.map(p => (
                            <button
                              key={p.value}
                              type="button"
                              className={`seg-btn${particleCount === p.value ? ' active' : ''}`}
                              onClick={() => updateThemePrefs({ particleCount: p.value })}
                            >
                              {p.label}
                            </button>
                          ))}
                        </div>
                      </div>
                    )}

                    <div>
                      <div className="action-tile-row" style={{ marginBottom: 8, flexWrap: 'wrap' }}>
                        <div className="section-label" style={{ padding: 0 }}>Color Palette</div>
                        <div className="row-wrap">
                          <button type="button" className="btn-ghost-sm" onClick={() => loadCustomThemes().then(() => notify('Themes refreshed'))}>
                            <RefreshCw size={11} /> Refresh
                          </button>
                          <button type="button" className="btn-ghost-sm" onClick={handleOpenThemesFolder}>
                            <FolderOpen size={11} /> Open Themes Folder
                          </button>
                        </div>
                      </div>
                      <div className="palette-grid">
                        {THEME_PALETTES.map(p => {
                          const sw = isLight ? p.light : p.dark;
                          return (
                            <button
                              key={p.id}
                              type="button"
                              className={`palette-tile${themePalette === p.id ? ' active' : ''}`}
                              onClick={() => updateThemePrefs({ palette: p.id })}
                            >
                              <span className="palette-swatch">
                                <span style={{ background: sw.window_bg }} />
                                <span style={{ background: sw.content_bg }} />
                                <span style={{ background: sw.accent }} />
                              </span>
                              <span style={{ fontWeight: 600, fontSize: 13 }}>{p.name}</span>
                            </button>
                          );
                        })}
                        {customThemes.map(ct => {
                          const sw = resolvePaletteTokens(ct.id, theme, customThemes);
                          return (
                            <button
                              key={ct.id}
                              type="button"
                              className={`palette-tile${themePalette === ct.id ? ' active' : ''}`}
                              onClick={() => updateThemePrefs({ palette: ct.id })}
                            >
                              <span className="palette-swatch">
                                <span style={{ background: sw.window_bg }} />
                                <span style={{ background: sw.content_bg }} />
                                <span style={{ background: sw.accent }} />
                              </span>
                              <div style={{ minWidth: 0 }}>
                                <div style={{ fontWeight: 600, fontSize: 13, overflow: 'hidden', textOverflow: 'ellipsis' }}>{ct.name}</div>
                                <div className="card-desc" style={{ fontSize: 10.5 }}>Custom TOML</div>
                              </div>
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  </div>

                  <div className="glass-card setting-card">
                    <div style={{ minWidth: 0, flex: 1 }}>
                      <h3 className="card-title">Receive Folder (Vault)</h3>
                      <p className="card-desc mono" style={{ wordBreak: 'break-all' }}>{state.vault_root || 'Not configured'}</p>
                    </div>
                    <button className="btn" onClick={handleChangeVault}>Change…</button>
                  </div>

                  <div className="glass-card setting-card">
                    <div>
                      <h3 className="card-title">Duplicate File Handling</h3>
                      <p className="card-desc">Choose what happens when sending a file whose name already exists on the receiver.</p>
                    </div>
                    <div className="segmented">
                      {[
                        { id: 'auto_rename', label: 'Auto-rename' },
                        { id: 'skip', label: 'Skip' },
                        { id: 'overwrite', label: 'Overwrite' },
                      ].map(opt => (
                        <button
                          key={opt.id}
                          type="button"
                          className={`seg-btn${conflictPolicy === opt.id ? ' active' : ''}`}
                          onClick={async () => {
                            setConflictPolicy(opt.id);
                            await invoke('set_conflict_policy', { policy: opt.id }).catch(() => {});
                          }}
                        >
                          {opt.label}
                        </button>
                      ))}
                    </div>
                  </div>

                  <div className="glass-card setting-card">
                    <div>
                      <h3 className="card-title">Auto-accept from paired devices</h3>
                      <p className="card-desc">When off, incoming files from trusted devices ask for consent first.</p>
                    </div>
                    <button className={`btn${state.auto_accept ? ' btn-primary' : ''}`} onClick={async () => {
                      const next = !state.auto_accept;
                      await invoke('set_auto_accept', { enabled: next });
                      await loadSnapshot();
                    }}>{state.auto_accept ? 'On' : 'Off'}</button>
                  </div>

                  <div className="glass-card setting-card">
                    <div className="row-wrap" style={{ minWidth: 0, flex: 1 }}>
                      {firewall.allowed ? <ShieldCheck size={20} color="var(--success)" /> : <ShieldAlert size={20} color="var(--warning)" />}
                      <div style={{ minWidth: 0 }}>
                        <div className="row-wrap" style={{ gap: 8 }}>
                          <h3 className="card-title">Network &amp; Firewall</h3>
                          <span className={`pill ${firewall.allowed ? 'pill-pass' : 'pill-warn'}`}>
                            {!firewall.profile ? 'Checking' : firewall.allowed ? `Ready · ${firewall.profile}` : `Needs rule · ${firewall.profile}`}
                          </span>
                        </div>
                        <p className="card-desc">{firewall.detail}</p>
                      </div>
                    </div>
                    <div className="row-wrap">
                      <button className="btn" onClick={refreshFirewall}><RefreshCw size={14} /> Check</button>
                      <button className="btn" onClick={() => setShowOnboarding(true)}>Re-run Setup</button>
                      <button className="btn btn-ink" onClick={handleAllowFirewall}>Allow Firewall</button>
                    </div>
                  </div>

                  <div className="glass-card" style={{ padding: '18px 22px' }}>
                    <div className="action-tile-row">
                      <div>
                        <h3 className="card-title">Troubleshoot Connection</h3>
                        <p className="card-desc">Check ports, multicast, Vault write access, and certificate fingerprint.</p>
                      </div>
                      <button className="btn" onClick={handleToggleDiag}>{showDiag ? 'Hide Details' : 'Run Check'}</button>
                    </div>
                    <AnimatePresence>
                      {showDiag && doctor && (
                        <motion.div className="diag-panel" initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: 'auto' }} exit={{ opacity: 0, height: 0 }}>
                          {doctor.checks.map(c => (
                            <div key={c.name} className="diag-row">
                              <div className="row-wrap"><span className={`pill pill-${c.status}`}>{c.status}</span><span style={{ fontWeight: 500 }}>{c.name}</span></div>
                              <span className="card-desc mono">{c.detail}</span>
                            </div>
                          ))}
                          <div className="divider" />
                          <div className="diag-row">
                            <span className="path-chip" style={{ flex: 1 }}>{doctor.firewall_command}</span>
                            <button className="btn" onClick={() => copyText(doctor.firewall_command, 'Command copied!')}><Copy size={14} /> Copy Rule</button>
                          </div>
                          <div className="card-desc mono">Device: {state.device_name} · Cert: {shortFp(state.fingerprint)}</div>
                        </motion.div>
                      )}
                    </AnimatePresence>
                  </div>
                </motion.section>
              )}
            </AnimatePresence>
          </main>
        </div>
      )}

      {/* Safe CRUD Modals (New Folder, Rename, Delete via AgentGate) */}
      <AnimatePresence>
        {newFolderOpen && (
          <motion.div className="modal-scrim" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
            <div className="glass-card connect-card" style={{ width: 380 }}>
              <h3 className="card-title">Create New Folder</h3>
              <p className="card-desc mono" style={{ wordBreak: 'break-all' }}>{currentDir}</p>
              <input className="input" autoFocus placeholder="Folder name" value={newFolderName} onChange={e => setNewFolderName(e.target.value)} onKeyDown={e => e.key === 'Enter' && handleCreateFolder()} />
              <div className="row-wrap" style={{ justifyContent: 'flex-end' }}>
                <button className="btn" onClick={() => setNewFolderOpen(false)}>Cancel</button>
                <button className="btn btn-primary" onClick={handleCreateFolder}>Create</button>
              </div>
            </div>
          </motion.div>
        )}
        {renameTarget && (
          <motion.div className="modal-scrim" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
            <div className="glass-card connect-card" style={{ width: 380 }}>
              <h3 className="card-title">Rename Item</h3>
              <input className="input" autoFocus value={renameValue} onChange={e => setRenameValue(e.target.value)} onKeyDown={e => e.key === 'Enter' && handleRenameSubmit()} />
              <div className="row-wrap" style={{ justifyContent: 'flex-end' }}>
                <button className="btn" onClick={() => setRenameTarget(null)}>Cancel</button>
                <button className="btn btn-primary" onClick={handleRenameSubmit}>Rename</button>
              </div>
            </div>
          </motion.div>
        )}
        {deleteTarget && (
          <motion.div className="modal-scrim" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
            <AgentGate
              title={`Delete "${deleteTarget.name}"?`}
              description={deleteTarget.is_dir ? 'This permanently deletes the folder and everything inside it.' : 'This permanently removes the file from disk.'}
              showScope={false}
              reversible={false}
              allowLabel="Delete Permanently"
              denyLabel="Cancel"
              folderColor="#df554e"
              surfaceColor="var(--surface-gate)"
              color="var(--text-primary)"
              width={396}
              radius={24}
              onDecision={decision => {
                if (decision === 'allow') handleConfirmDelete();
                else setDeleteTarget(null);
              }}
            />
          </motion.div>
        )}
      </AnimatePresence>

      {/* Drag & Drop Frosted Overlay */}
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

      {/* Physics SwipeToasts */}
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
