import React, { useEffect, useState, useCallback, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { AnimatePresence, motion } from 'motion/react';
import QRCode from 'qrcode';
import {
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
import Topography from './components/Topography.jsx';
import FoldSend from './components/FoldSend.jsx';
import SwipeToast from './components/SwipeToast.jsx';

const formatBytes = (bytes = 0) => {
  const b = Number(bytes) || 0;
  if (b >= 1024 ** 3) return `${(b / 1024 ** 3).toFixed(2)} GiB`;
  if (b >= 1024 ** 2) return `${(b / 1024 ** 2).toFixed(1)} MiB`;
  if (b >= 1024) return `${(b / 1024).toFixed(0)} KiB`;
  return `${b} B`;
};

const shortFp = (fp = '') =>
  fp.length <= 14 ? fp : `${fp.slice(0, 6)}…${fp.slice(-6)}`;

export default function App() {
  const [theme, setTheme] = useState('dark');
  const [view, setView] = useState('connect'); // 'chat' | 'connect' | 'files' | 'settings'
  const [activePeerId, setActivePeerId] = useState(null);
  const [state, setState] = useState({
    ready: false,
    startup_error: null,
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
  const [firewall, setFirewall] = useState({ allowed: true, profile: '', detail: '' });
  const chatEndRef = useRef(null);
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

  const loadSnapshot = useCallback(async () => {
    try {
      const snap = await invoke('get_snapshot');
      setState(snap);
      if (snap.theme === 'light' || snap.theme === 'dark') {
        setTheme(snap.theme);
        document.documentElement.dataset.theme = snap.theme;
      }
      if (!snap.ready && snap.startup_error) {
        setView('files');
      }
      return snap;
    } catch (e) {
      notify('Could not load app state', String(e));
      return null;
    }
  }, [notify]);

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
        width: 392,
        margin: 1,
        color: { dark: '#0f172a', light: '#ffffff' },
      });
      setQr({ pin: res.pin, uri: res.uri, dataUrl });
    } catch {
      // engine not ready yet
    }
  }, []);

  const refreshNearby = useCallback(async () => {
    try {
      const [found, pending] = await Promise.all([
        invoke('list_discovered').catch(() => []),
        invoke('list_pending_pairs').catch(() => []),
      ]);
      setDiscovered(found || []);
      setPendingPairs(pending || []);
    } catch {}
  }, []);

  const refreshFirewall = useCallback(async () => {
    try {
      const fw = await invoke('check_firewall');
      setFirewall(fw);
    } catch {}
  }, []);

  useEffect(() => {
    let unlistenEngine;
    let unlistenDrag;
    (async () => {
      const snap = await loadSnapshot();
      await refreshQr();
      await refreshNearby();
      await refreshFirewall();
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
      unlistenDrag?.();
    };
  }, [loadSnapshot, loadMessages, refreshQr, refreshNearby, refreshFirewall, notify]);

  useEffect(() => {
    const id = setInterval(() => {
      refreshNearby();
    }, 2000);
    return () => clearInterval(id);
  }, [refreshNearby]);

  useEffect(() => {
    if (!outgoingPair) return undefined;
    let cancelled = false;
    const poll = async () => {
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
    };
    poll();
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

  const toggleTheme = async () => {
    const next = theme === 'dark' ? 'light' : 'dark';
    setTheme(next);
    document.documentElement.dataset.theme = next;
    await invoke('set_theme', { theme: next }).catch(() => {});
  };

  const activePeer = state.peers.find(p => p.device_id === activePeerId) || null;
  const threadMap = Object.fromEntries((state.threads || []).map(t => [t.peer_id, t]));

  const handleSendMessage = async () => {
    const text = composer.trim();
    if (!text) return Promise.reject('Empty');
    if (!activePeerId) {
      notify('Select a device first', 'Connect your phone or another PC to chat.');
      return Promise.reject('No peer');
    }
    setComposer('');
    const result = await invoke('send_chat', { peerId: activePeerId, text });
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
    } catch (e) {
      notify('Transfer failed', String(e));
    }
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
    } catch (e) {
      notify('Folder transfer failed', String(e));
    }
  };

  const handlePairManual = async () => {
    try {
      const peer = await invoke('pair_manual', { addr: pairAddr, pin: pairPin });
      setPairPin('');
      notify('Connected!', peer.display_name);
      await loadSnapshot();
      setActivePeerId(peer.device_id);
      setView('chat');
    } catch (e) {
      notify('Could not connect', String(e));
    }
  };

  const handlePairUri = async () => {
    try {
      const peer = await invoke('pair_uri', { uri: pairUri });
      setPairUri('');
      notify('Connected!', peer.display_name);
      await loadSnapshot();
      setActivePeerId(peer.device_id);
      setView('chat');
    } catch (e) {
      notify('Invalid connect link', String(e));
    }
  };

  const handleChangeVault = async () => {
    try {
      const msg = await invoke('pick_vault_folder');
      if (msg) {
        notify('Storage updated', msg);
        await loadSnapshot();
        await refreshQr();
      }
    } catch (e) {
      notify('Could not switch folder', String(e));
    }
  };

  const handleToggleDiag = async () => {
    const next = !showDiag;
    setShowDiag(next);
    if (next) {
      try {
        const rep = await invoke('run_doctor');
        setDoctor(rep);
      } catch (e) {
        notify('Check failed', String(e));
      }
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
        found?.length
          ? `Found ${found.length} device(s) on Wi-Fi / hotspot.`
          : 'Make sure QuickTransfer is open on your phone on the same Wi-Fi/hotspot.',
      );
    } catch (e) {
      notify('Scan failed', String(e));
    } finally {
      setIsScanning(false);
    }
  };

  const handleRequestPair = async d => {
    try {
      const res = await invoke('request_pair', {
        addr: `${d.ip}:${d.port}`,
        expectedFp: d.cert_sha256 || '',
      });
      setOutgoingPair({ ...res, peerName: d.display_name });
    } catch (e) {
      notify('Could not reach device', String(e));
    }
  };

  const handleRespondPair = async (reqId, accept) => {
    try {
      const peer = await invoke('respond_pair', { requestId: reqId, accept });
      await refreshNearby();
      if (accept && peer) {
        notify('Connected!', peer.display_name);
        await loadSnapshot();
        setActivePeerId(peer.device_id);
        setView('chat');
      }
    } catch (e) {
      notify('Pair error', String(e));
    }
  };

  const handleAllowFirewall = async () => {
    try {
      const msg = await invoke('allow_firewall');
      notify('Firewall updated!', msg);
      await refreshFirewall();
    } catch (e) {
      notify('Firewall update cancelled', String(e));
    }
  };

  const isLight = theme === 'light';

  return (
    <div className="app-root">
      {/* Live ultra-lean animated cobalt Topography background */}
      <div className="bg-layer">
        <Topography
          color={isLight ? '#3358d4' : '#4f7cff'}
          lineCount={18}
          lineWidth={1.15}
          elevation={1}
          speed={0.2}
          morph={0.18}
          opacity={isLight ? 0.45 : 0.85}
          mouseInteraction
          clickEffect="pulse"
          lightMode={isLight}
        />
      </div>

      {/* Integrated Custom Frameless Titlebar */}
      <header className="titlebar" data-tauri-drag-region>
        <div className="titlebar-left" data-tauri-drag-region>
          <span className="titlebar-mark">QT</span>
          <span>QuickTransfer</span>
          <span className={`status-dot${state.ready ? '' : ' error'}`} style={{ marginLeft: 4 }} />
          <span style={{ opacity: 0.7, fontWeight: 500 }}>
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

      <div className="app-shell">
        {/* Sidebar */}
        <aside className="glass-sidebar">
          <div className="brand">
            <div className="brand-mark">QT</div>
            <div style={{ minWidth: 0 }}>
              <div className="brand-title">QuickTransfer</div>
              <div className="brand-status">
                <span className={`status-dot${state.ready ? '' : ' error'}`} />
                <span>{state.ready ? `Ready · :${state.port}` : 'Choose folder'}</span>
              </div>
            </div>
          </div>

          <div className="section-label">Devices</div>
          <div className="peer-list">
            {state.peers.length === 0 ? (
              <div className="empty-hint">
                No devices connected yet. Click <strong>Connect Device</strong> below to pair your phone or PC.
              </div>
            ) : (
              state.peers.map(peer => {
                const isActive = view === 'chat' && activePeerId === peer.device_id;
                const info = threadMap[peer.device_id];
                const Icon = peer.platform === 'android' ? Smartphone : Laptop;
                return (
                  <button
                    key={peer.device_id}
                    className={`peer-item${isActive ? ' active' : ''}`}
                    onClick={() => {
                      setActivePeerId(peer.device_id);
                      setView('chat');
                    }}
                  >
                    <div className="peer-avatar"><Icon size={17} /></div>
                    <div className="peer-meta">
                      <div className="peer-name">{peer.display_name}</div>
                      <div className="peer-sub tabular">
                        {peer.platform} · {formatBytes(info?.vault_bytes || 0)}
                      </div>
                    </div>
                  </button>
                );
              })
            )}
          </div>

          <div className="sidebar-nav">
            <button
              className="btn btn-primary"
              style={{ width: '100%' }}
              onClick={() => { setView('connect'); refreshQr(); }}
            >
              <Plus size={16} /> Connect Device
            </button>
            <button
              className={`btn btn-nav${view === 'files' ? ' active' : ''}`}
              onClick={() => { setView('files'); loadSnapshot(); }}
            >
              <HardDrive size={16} /> My Files
            </button>
            <button
              className={`btn btn-nav${view === 'settings' ? ' active' : ''}`}
              onClick={() => setView('settings')}
            >
              <Settings size={16} /> Settings
            </button>
          </div>
        </aside>

        {/* Main View */}
        <main className="main-pane">
          <AnimatePresence mode="wait">
            {view === 'chat' && activePeer && (
              <motion.section
                key={`chat-${activePeer.device_id}`}
                className="chat-layout"
                initial={{ opacity: 0, y: 10 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -6 }}
                transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
              >
                <div className="glass-card chat-header">
                  <div className="chat-header-top">
                    <div style={{ minWidth: 0 }}>
                      <div style={{ fontSize: 18, fontWeight: 700, letterSpacing: '-0.02em' }}>
                        {activePeer.display_name}
                      </div>
                      <div className="card-desc">
                        {activePeer.platform} · TLS 1.3 + 256-bit Auth Token · Original Quality
                      </div>
                    </div>
                    <button
                      className="btn"
                      onClick={() =>
                        invoke('push_clipboard', { peerId: activePeer.device_id })
                          .then(() => notify('Clipboard sent!', activePeer.display_name))
                          .catch(e => notify('Clipboard error', String(e)))
                      }
                    >
                      <ClipboardPaste size={15} /> Send Clipboard
                    </button>
                  </div>

                  <div className="chat-filters">
                    <div className="row-wrap">
                      {['all', 'files', 'media', 'links', 'pinned'].map(f => (
                        <button
                          key={f}
                          className={`btn-ghost-sm${filter === f ? ' active' : ''}`}
                          onClick={() => setFilter(f)}
                        >
                          {f[0].toUpperCase() + f.slice(1)}
                        </button>
                      ))}
                    </div>
                    <div className="search-box">
                      <Search size={14} className="search-icon" />
                      <input
                        className="input"
                        placeholder="Search chat…"
                        value={search}
                        onChange={e => setSearch(e.target.value)}
                      />
                    </div>
                  </div>
                </div>

                <div className="chat-messages">
                  {messages.length === 0 ? (
                    <div className="empty-state">
                      <div className="glass-card empty-card">
                        <Sparkles size={26} color="var(--accent)" />
                        <h3 className="card-title">Ready to beam</h3>
                        <p className="card-desc">
                          Send a message, link, OTP, or drag &amp; drop files and whole folders right into this window.
                        </p>
                      </div>
                    </div>
                  ) : (
                    messages.map(row => {
                      const m = row.msg;
                      const isSelf = m.direction === 'send';
                      const isAttachment = ['file', 'image', 'video'].includes(m.kind);
                      return (
                        <motion.div
                          key={m.msg_id}
                          className={`bubble-row${isSelf ? ' self' : ''}`}
                          initial={{ opacity: 0, y: 8, scale: 0.98 }}
                          animate={{ opacity: 1, y: 0, scale: 1 }}
                          transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
                        >
                          <div className={`bubble${isSelf ? ' self' : ''}${m.is_pinned ? ' pinned' : ''}`}>
                            {isAttachment ? (
                              <>
                                <div className="row-wrap">
                                  <span className="pill pill-accent" style={isSelf ? { background: 'rgba(255,255,255,0.2)', color: '#fff' } : undefined}>
                                    {m.kind}
                                  </span>
                                  <span className="bubble-meta tabular">{formatBytes(m.total_bytes)}</span>
                                  {m.is_pinned && <span className="bubble-meta">· Pinned</span>}
                                </div>
                                <div className="bubble-file-title">{m.original_filename || m.body}</div>
                                <div className="bubble-meta">
                                  {row.has_vault_copy
                                    ? 'Saved in My Files'
                                    : row.accessible_path
                                      ? 'Moved (still linked in chat)'
                                      : 'File not found on disk'}
                                </div>
                                <div className="bubble-actions">
                                  {row.accessible_path && (
                                    <>
                                      <button
                                        className="btn-ghost-sm"
                                        onClick={() => invoke('open_path', { path: row.accessible_path }).catch(e => notify('Open failed', String(e)))}
                                      >
                                        <FolderOpen size={12} /> Open
                                      </button>
                                      <button
                                        className="btn-ghost-sm"
                                        onClick={() => invoke('show_in_folder', { path: row.accessible_path }).catch(e => notify('Reveal failed', String(e)))}
                                      >
                                        Show
                                      </button>
                                      <button
                                        className="btn-ghost-sm"
                                        onClick={() =>
                                          invoke('save_as', {
                                            msgId: m.msg_id,
                                            filename: m.original_filename || m.body,
                                            moveOut: false,
                                          })
                                            .then(res => res && (notify('Saved copy!', res), loadMessages(activePeerId, search, filter)))
                                            .catch(e => notify('Save failed', String(e)))
                                        }
                                      >
                                        Save Copy
                                      </button>
                                      {row.has_vault_copy && (
                                        <button
                                          className="btn-ghost-sm"
                                          onClick={() =>
                                            invoke('save_as', {
                                              msgId: m.msg_id,
                                              filename: m.original_filename || m.body,
                                              moveOut: true,
                                            })
                                              .then(res => res && (notify('Moved!', res), loadMessages(activePeerId, search, filter), loadSnapshot()))
                                              .catch(e => notify('Move failed', String(e)))
                                          }
                                        >
                                          Move…
                                        </button>
                                      )}
                                    </>
                                  )}
                                  <button
                                    className={`btn-ghost-sm${m.is_pinned ? ' active' : ''}`}
                                    onClick={() =>
                                      invoke('toggle_pin', { msgId: m.msg_id, pinned: !m.is_pinned })
                                        .then(() => loadMessages(activePeerId, search, filter))
                                    }
                                  >
                                    <Pin size={11} /> {m.is_pinned ? 'Unpin' : 'Pin'}
                                  </button>
                                </div>
                              </>
                            ) : (
                              <>
                                <p className="bubble-text">{m.body}</p>
                                <div className="bubble-actions">
                                  <button className="btn-ghost-sm" onClick={() => copyText(m.body, 'Message copied')}>
                                    <Copy size={11} /> Copy
                                  </button>
                                  {row.otp_code && (
                                    <button
                                      className="btn-ghost-sm btn-otp mono"
                                      onClick={() => copyText(row.otp_code, 'OTP copied!')}
                                    >
                                      Copy OTP {row.otp_code}
                                    </button>
                                  )}
                                  <button
                                    className={`btn-ghost-sm${m.is_pinned ? ' active' : ''}`}
                                    onClick={() =>
                                      invoke('toggle_pin', { msgId: m.msg_id, pinned: !m.is_pinned })
                                        .then(() => loadMessages(activePeerId, search, filter))
                                    }
                                  >
                                    <Pin size={11} /> {m.is_pinned ? 'Unpin' : 'Pin'}
                                  </button>
                                  <span className="bubble-meta" style={{ marginLeft: 'auto' }}>
                                    {m.delivery_status}
                                  </span>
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

                <div className="glass-card composer">
                  <button className="btn" title="Send Files" onClick={handlePickFiles}>
                    <FileIcon size={15} /> File
                  </button>
                  <button className="btn" title="Send Folder (no zip!)" onClick={handlePickFolder}>
                    <Folder size={15} /> Folder
                  </button>
                  <input
                    className="input"
                    placeholder="Type a message or paste a link…"
                    value={composer}
                    onChange={e => setComposer(e.target.value)}
                    onKeyDown={e => {
                      if (e.key === 'Enter' && !e.shiftKey) {
                        e.preventDefault();
                        handleSendMessage().catch(() => {});
                      }
                    }}
                  />
                  <FoldSend
                    onSend={handleSendMessage}
                    label="Send"
                    pendingLabel="Sending"
                    successLabel="Sent"
                    background={isLight ? '#3358d4' : '#4f7cff'}
                    color="#ffffff"
                    successColor="#8cd8b6"
                    errorColor="#f29b91"
                    width={118}
                    height={40}
                    radius={10}
                    disabled={!composer.trim()}
                  />
                </div>
              </motion.section>
            )}

            {view === 'connect' && (
              <motion.section
                key="connect"
                className="page-scroll"
                initial={{ opacity: 0, y: 12 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -8 }}
                transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
              >
                <div className="page-header">
                  <div>
                    <h1 className="page-title">Connect Device</h1>
                    <p className="page-subtitle">
                      1-tap pairing on the same Wi-Fi or mobile hotspot — TLS 1.3 + matching safety code.
                    </p>
                  </div>
                  <div className="row-wrap">
                    <button className="btn" disabled={isScanning} onClick={handleScanNetwork}>
                      <Wifi size={15} /> {isScanning ? 'Scanning…' : 'Scan Network'}
                    </button>
                    <button className="btn" onClick={refreshQr}>
                      <RefreshCw size={15} /> New Code
                    </button>
                  </div>
                </div>

                {/* Windows Firewall helper (critical for Mobile Hotspot / Public Wi-Fi!) */}
                <div className={`glass-card firewall-banner${firewall.allowed ? '' : ' warn'}`}>
                  <div className="row-wrap" style={{ minWidth: 0 }}>
                    {firewall.allowed ? (
                      <ShieldCheck size={18} color="var(--success)" />
                    ) : (
                      <ShieldAlert size={18} color="var(--warning)" />
                    )}
                    <div>
                      <div style={{ fontWeight: 600, fontSize: 13.5 }}>
                        {firewall.allowed ? 'Hotspot & Wi-Fi Firewall Ready' : 'Allow QuickTransfer in Windows Firewall'}
                      </div>
                      <div className="card-desc">{firewall.detail}</div>
                    </div>
                  </div>
                  {!firewall.allowed && (
                    <button className="btn btn-primary" onClick={handleAllowFirewall}>
                      Allow Firewall Access
                    </button>
                  )}
                </div>

                {/* Textbook Layer 1: Live Nearby Devices with 1-Tap Connect */}
                <div className="glass-card connect-card">
                  <div className="action-tile-row">
                    <div>
                      <h2 className="card-title">Nearby on Wi-Fi / Hotspot</h2>
                      <p className="card-desc">Open QuickTransfer on your phone and tap Connect — no IPs or typing needed.</p>
                    </div>
                    <span className="pill pill-accent tabular">{discovered.length} found</span>
                  </div>
                  {discovered.length === 0 ? (
                    <div className="empty-hint" style={{ padding: '6px 0' }}>
                      Listening for phones &amp; PCs on the same Wi-Fi/hotspot… Click <strong>Scan Network</strong> above if multicast is blocked.
                    </div>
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
                          <button className="btn btn-primary" onClick={() => handleRequestPair(d)}>
                            Connect
                          </button>
                        </div>
                      );
                    })
                  )}
                </div>

                <div className="connect-grid">
                  <div className="glass-card connect-card center">
                    <h2 className="card-title">Share This Device</h2>
                    <p className="card-desc">Scan with QuickTransfer or enter the code on the other screen.</p>
                    {qr.dataUrl ? (
                      <div className="qr-frame"><img src={qr.dataUrl} alt="Pairing QR" /></div>
                    ) : (
                      <div className="empty-hint">Starting engine…</div>
                    )}
                    <div className="pin-display">{qr.pin}</div>
                    <div className="card-desc mono">
                      {(state.lan_ips?.length ? state.lan_ips.join(' · ') : 'Connect to Wi-Fi')} · :{state.port}
                    </div>
                    <div className="row-wrap">
                      <button className="btn btn-primary" onClick={() => copyText(qr.uri, 'Connect link copied!')}>
                        <Link2 size={15} /> Copy Connect Link
                      </button>
                    </div>
                  </div>

                  <div className="glass-card connect-card">
                    <h2 className="card-title">Connect to Another Device</h2>
                    <p className="card-desc">Enter the IP address and 6-digit code shown on your phone or PC.</p>
                    <input
                      className="input mono"
                      placeholder="192.168.1.42:53318"
                      value={pairAddr}
                      onChange={e => setPairAddr(e.target.value)}
                    />
                    <input
                      className="input mono"
                      placeholder="6-digit code"
                      value={pairPin}
                      onChange={e => setPairPin(e.target.value)}
                      onKeyDown={e => e.key === 'Enter' && handlePairManual()}
                    />
                    <button className="btn btn-primary" style={{ alignSelf: 'flex-start' }} onClick={handlePairManual}>
                      Connect with Code
                    </button>

                    <div className="divider" />

                    <p className="card-desc">Or paste a <span className="mono">quicktransfer://</span> connect link:</p>
                    <input
                      className="input mono"
                      placeholder="quicktransfer://pair?data=…"
                      value={pairUri}
                      onChange={e => setPairUri(e.target.value)}
                      onKeyDown={e => e.key === 'Enter' && handlePairUri()}
                    />
                    <button className="btn" style={{ alignSelf: 'flex-start' }} onClick={handlePairUri}>
                      Connect via Link
                    </button>
                  </div>
                </div>
              </motion.section>
            )}

            {view === 'files' && (
              <motion.section
                key="files"
                className="page-scroll"
                initial={{ opacity: 0, y: 12 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -8 }}
                transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
              >
                <div className="page-header">
                  <div>
                    <h1 className="page-title">My Files</h1>
                    <p className="page-subtitle">
                      Dedicated QuickTransfer Vault — Save Copy or Move anywhere while keeping chat links alive.
                    </p>
                  </div>
                </div>

                {state.startup_error && (
                  <div className="glass-card bento-tile">
                    <div className="card-title" style={{ color: 'var(--danger)' }}>Storage folder needs permission</div>
                    <p className="card-desc">{state.startup_error}</p>
                    <button className="btn btn-primary" style={{ alignSelf: 'flex-start' }} onClick={handleChangeVault}>
                      Choose Storage Folder…
                    </button>
                  </div>
                )}

                <div className="bento-grid">
                  <div className="glass-card bento-tile bento-span-4">
                    <span className="metric-label">Available Space</span>
                    <div className="metric-value tabular">{formatBytes(state.vault_free_bytes)}</div>
                    <span className="card-desc">Ready for instant Wi-Fi transfers</span>
                  </div>

                  <div className="glass-card bento-tile bento-span-8">
                    <span className="metric-label">Active Storage Folder</span>
                    <div className="path-chip">{state.vault_root || 'Not configured'}</div>
                    <div className="row-wrap">
                      <button className="btn btn-primary" onClick={() => invoke('open_path', { path: state.vault_root })}>
                        <FolderOpen size={15} /> Open Folder
                      </button>
                      <button className="btn" onClick={handleChangeVault}>
                        Change Folder…
                      </button>
                    </div>
                  </div>

                  <div className="glass-card bento-tile bento-span-6">
                    <div className="action-tile-row">
                      <div>
                        <h3 className="card-title">Free Up Space</h3>
                        <p className="card-desc">Remove Vault copies that already exist in your saved folders.</p>
                      </div>
                      <button
                        className="btn"
                        onClick={() =>
                          invoke('reclaim_vault')
                            .then(msg => { notify('Space freed', msg); loadSnapshot(); })
                            .catch(e => notify('Error', String(e)))
                        }
                      >
                        Reclaim
                      </button>
                    </div>
                  </div>

                  <div className="glass-card bento-tile bento-span-6">
                    <div className="action-tile-row">
                      <div>
                        <h3 className="card-title">Clean Temp Files</h3>
                        <p className="card-desc">Remove orphaned partial files older than 7 days.</p>
                      </div>
                      <button
                        className="btn"
                        onClick={() =>
                          invoke('cleanup_vault')
                            .then(msg => notify('Cleaned up', msg))
                            .catch(e => notify('Error', String(e)))
                        }
                      >
                        <Trash2 size={14} /> Clean
                      </button>
                    </div>
                  </div>

                  {state.threads.length > 0 && (
                    <div className="bento-span-12" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                      <div className="section-label" style={{ paddingLeft: 2 }}>Space by Device</div>
                      {state.threads.map(t => (
                        <div key={t.peer_id} className="glass-card device-usage-row">
                          <span style={{ fontWeight: 600 }}>{t.peer_name}</span>
                          <span className="mono" style={{ color: 'var(--accent)', fontSize: 13 }}>
                            {t.message_count} items · {formatBytes(t.vault_bytes)}
                          </span>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              </motion.section>
            )}

            {view === 'settings' && (
              <motion.section
                key="settings"
                className="page-scroll"
                initial={{ opacity: 0, y: 12 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -8 }}
                transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
              >
                <div className="page-header">
                  <div>
                    <h1 className="page-title">Settings</h1>
                    <p className="page-subtitle">Personalize theme, storage, and connection diagnostics.</p>
                  </div>
                </div>

                <div className="glass-card setting-card">
                  <div className="setting-info">
                    <h3 className="card-title">Appearance</h3>
                    <p className="card-desc">{isLight ? 'Light Glass (crisp daylight contrast)' : 'Dark Glass (interactive 3D topography)'}</p>
                  </div>
                  <button className="btn" onClick={toggleTheme}>
                    {isLight ? <Moon size={15} /> : <Sun size={15} />}
                    {isLight ? 'Switch to Dark' : 'Switch to Light'}
                  </button>
                </div>

                <div className="glass-card setting-card">
                  <div className="setting-info">
                    <h3 className="card-title">Storage Folder</h3>
                    <p className="card-desc mono" style={{ wordBreak: 'break-all' }}>{state.vault_root || 'Not configured'}</p>
                  </div>
                  <button className="btn" onClick={handleChangeVault}>Change…</button>
                </div>

                <div className="glass-card" style={{ padding: '18px 22px' }}>
                  <div className="action-tile-row">
                    <div>
                      <h3 className="card-title">Troubleshoot Connection</h3>
                      <p className="card-desc">Only needed if devices can’t see each other on Wi-Fi.</p>
                    </div>
                    <button className="btn" onClick={handleToggleDiag}>
                      {showDiag ? 'Hide Details' : 'Run Check'}
                    </button>
                  </div>

                  <AnimatePresence>
                    {showDiag && doctor && (
                      <motion.div
                        className="diag-panel"
                        initial={{ opacity: 0, height: 0 }}
                        animate={{ opacity: 1, height: 'auto' }}
                        exit={{ opacity: 0, height: 0 }}
                        transition={{ duration: 0.22 }}
                      >
                        {doctor.checks.map(c => (
                          <div key={c.name} className="diag-row">
                            <div className="row-wrap">
                              <span className={`pill pill-${c.status}`}>{c.status}</span>
                              <span style={{ fontWeight: 500 }}>{c.name}</span>
                            </div>
                            <span className="card-desc mono">{c.detail}</span>
                          </div>
                        ))}
                        <div className="divider" />
                        <div className="diag-row">
                          <span className="path-chip" style={{ flex: 1 }}>{doctor.firewall_command}</span>
                          <button className="btn" onClick={() => copyText(doctor.firewall_command, 'Command copied!')}>
                            <Copy size={14} /> Copy Rule
                          </button>
                        </div>
                        <div className="card-desc mono">
                          Device: {state.device_name} · Cert: {shortFp(state.fingerprint)}
                        </div>
                      </motion.div>
                    )}
                  </AnimatePresence>
                </div>
              </motion.section>
            )}
          </AnimatePresence>
        </main>
      </div>

      {/* Global Incoming 1-Tap Pair Request Modal */}
      <AnimatePresence>
        {pendingPairs.length > 0 && (
          <motion.div
            className="modal-backdrop"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
          >
            <motion.div
              className="modal-card"
              initial={{ scale: 0.94, opacity: 0 }}
              animate={{ scale: 1, opacity: 1 }}
              exit={{ scale: 0.94, opacity: 0 }}
            >
              <Smartphone size={28} color="var(--accent)" />
              <h2 className="card-title" style={{ fontSize: 20 }}>
                Connect with {pendingPairs[0].display_name}?
              </h2>
              <p className="card-desc">
                {pendingPairs[0].platform} · {pendingPairs[0].remote_ip || 'Same Wi-Fi'}. Verify this code matches on your phone:
              </p>
              <div className="pin-display">{pendingPairs[0].sas_code}</div>
              <div className="row-wrap" style={{ justifyContent: 'center', width: '100%' }}>
                <button className="btn" onClick={() => handleRespondPair(pendingPairs[0].request_id, false)}>
                  Decline
                </button>
                <button className="btn btn-primary" onClick={() => handleRespondPair(pendingPairs[0].request_id, true)}>
                  Accept &amp; Connect
                </button>
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>

      {/* Outgoing 1-Tap Pair Waiting Modal */}
      <AnimatePresence>
        {outgoingPair && (
          <motion.div
            className="modal-backdrop"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
          >
            <motion.div
              className="modal-card"
              initial={{ scale: 0.94, opacity: 0 }}
              animate={{ scale: 1, opacity: 1 }}
              exit={{ scale: 0.94, opacity: 0 }}
            >
              <Wifi size={28} color="var(--accent)" />
              <h2 className="card-title" style={{ fontSize: 20 }}>
                Waiting for {outgoingPair.peerName}…
              </h2>
              <p className="card-desc">
                Tap Accept on {outgoingPair.peerName} and confirm this matching code:
              </p>
              <div className="pin-display">{outgoingPair.sas_code}</div>
              <button className="btn" onClick={() => setOutgoingPair(null)}>
                Cancel
              </button>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>

      {/* Drag & Drop Scrim Overlay */}
      <AnimatePresence>
        {dragHover && (
          <motion.div
            className="drop-overlay"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.16 }}
          >
            <motion.div
              className="drop-card"
              initial={{ scale: 0.94 }}
              animate={{ scale: 1 }}
              exit={{ scale: 0.94 }}
            >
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
            fuseColor={isLight ? '#3358d4' : '#4f7cff'}
            duration={3600}
            closeButton
            onClose={() => dismissToast(t.id)}
          />
        ))}
      </div>
    </div>
  );
}
