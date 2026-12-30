import React from 'react';
import { invoke } from '@tauri-apps/api/core';
import { AnimatePresence, motion } from 'motion/react';
import {
  Copy,
  FolderOpen,
  Moon,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Sun,
} from 'lucide-react';
import {
  PARTICLE_PRESETS,
  THEME_MATERIALS,
  THEME_PALETTES,
  resolvePaletteTokens,
} from '../themePresets.js';
import { formatBytes, shortFp } from '../utils/format.js';

export default function SettingsView({
  state,
  theme,
  themeMaterial,
  themePalette,
  particleCount,
  conflictPolicy,
  customThemes,
  firewall,
  showDiag,
  doctor,
  onUpdateThemePrefs,
  onRefreshCustomThemes,
  onOpenThemesFolder,
  onSetConflictPolicy,
  onChangeVault,
  onToggleAutoAccept,
  onToggleKeepAwake,
  onToggleCloseToTray,
  onOpenShortcuts,
  onRefreshFirewall,
  onAllowFirewall,
  onRemoveFirewall,
  desktopUpdate,
  isCheckingUpdate,
  isDownloadingUpdate,
  updateProgress,
  onCheckUpdate,
  onInstallUpdate,
  cachedPreviewCount,
  onTrimCache,
  onRerunOnboarding,
  onToggleDiag,
  onCopyText,
}) {
  const isLight = theme === 'light';

  return (
    <motion.section
      key="settings"
      className="page-scroll"
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -8 }}
      transition={{ duration: 0.22 }}
    >
      <div className="page-header">
        <div>
          <h1 className="page-title">Settings</h1>
          <p className="page-subtitle">
            QuickTransfer Desktop v{state.app_version || '0.1.0'} · Theme, storage Vault, conflict handling, firewall, and diagnostics.
          </p>
        </div>
      </div>

      <div className="glass-card appearance-card">
        <div className="action-tile-row" style={{ flexWrap: 'wrap' }}>
          <div>
            <h3 className="card-title">Appearance &amp; Theme</h3>
            <p className="card-desc">RustyFiles-style solid, mica, frosted glass, or opt-in live WebGL2 rays. Custom <span className="mono">theme.toml</span> folders supported.</p>
          </div>
          <div className="segmented" role="group" aria-label="Color mode">
            <button type="button" className={`seg-btn${!isLight ? ' active' : ''}`} onClick={() => onUpdateThemePrefs({ theme: 'dark' })}>
              <Moon size={13} /> Dark
            </button>
            <button type="button" className={`seg-btn${isLight ? ' active' : ''}`} onClick={() => onUpdateThemePrefs({ theme: 'light' })}>
              <Sun size={13} /> Light
            </button>
          </div>
        </div>

        <div>
          <div className="section-label" style={{ paddingLeft: 0, marginBottom: 6 }}>Background Material</div>
          <div className="material-grid">
            {THEME_MATERIALS.map(m => (
              <button key={m.id} type="button" className={`material-tile${themeMaterial === m.id ? ' active' : ''}`} onClick={() => onUpdateThemePrefs({ material: m.id })}>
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
                <button key={p.value} type="button" className={`seg-btn${particleCount === p.value ? ' active' : ''}`} onClick={() => onUpdateThemePrefs({ particleCount: p.value })}>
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
              <button type="button" className="btn-ghost-sm" onClick={onRefreshCustomThemes}><RefreshCw size={11} /> Refresh</button>
              <button type="button" className="btn-ghost-sm" onClick={onOpenThemesFolder}><FolderOpen size={11} /> Open Themes Folder</button>
            </div>
          </div>
          <div className="palette-grid">
            {THEME_PALETTES.map(p => {
              const sw = isLight ? p.light : p.dark;
              return (
                <button key={p.id} type="button" className={`palette-tile${themePalette === p.id ? ' active' : ''}`} onClick={() => onUpdateThemePrefs({ palette: p.id })}>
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
                <button key={ct.id} type="button" className={`palette-tile${themePalette === ct.id ? ' active' : ''}`} onClick={() => onUpdateThemePrefs({ palette: ct.id })}>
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
          <p className="card-desc tabular">{formatBytes(state.vault_free_bytes)} free · Sorted into Images / Videos / Documents / Audio / Archives / Apps / Other</p>
        </div>
        <div className="row-wrap">
          {state.vault_root && (
            <button className="btn" onClick={() => invoke('open_path', { path: state.vault_root }).catch(() => {})}>
              <FolderOpen size={14} /> Open
            </button>
          )}
          <button className="btn" onClick={onChangeVault}>Change…</button>
        </div>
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
            <button key={opt.id} type="button" className={`seg-btn${conflictPolicy === opt.id ? ' active' : ''}`} onClick={() => onSetConflictPolicy(opt.id)}>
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
        <button className={`btn${state.auto_accept ? ' btn-primary' : ''}`} onClick={onToggleAutoAccept}>
          {state.auto_accept ? 'On' : 'Off'}
        </button>
      </div>

      <div className="glass-card setting-card">
        <div>
          <h3 className="card-title">Keep PC awake during transfers</h3>
          <p className="card-desc">Prevents sleep while sending large files or folders. Uses zero background processes when idle.</p>
        </div>
        <button className={`btn${state.keep_awake ? ' btn-primary' : ''}`} onClick={onToggleKeepAwake}>
          {state.keep_awake ? 'On' : 'Off'}
        </button>
      </div>

      <div className="glass-card setting-card">
        <div>
          <h3 className="card-title">Minimize to system tray on close</h3>
          <p className="card-desc">Closing the window keeps QuickTransfer quietly ready in the taskbar tray. Use tray menu → Quit to exit.</p>
        </div>
        <button className={`btn${state.close_to_tray ? ' btn-primary' : ''}`} onClick={onToggleCloseToTray}>
          {state.close_to_tray ? 'On' : 'Off'}
        </button>
      </div>

      <div className="glass-card setting-card">
        <div>
          <h3 className="card-title">Keyboard Shortcuts</h3>
          <p className="card-desc">Press <span className="mono">Ctrl+/</span> anytime to inspect view and navigation shortcuts.</p>
        </div>
        <button className="btn" onClick={onOpenShortcuts}>View Shortcuts</button>
      </div>

      <div className="glass-card setting-card">
        <div style={{ minWidth: 0, flex: 1 }}>
          <h3 className="card-title">App Updates</h3>
          <p className="card-desc">
            {desktopUpdate?.message || `QuickTransfer Desktop v${state.app_version || '0.1.0'} · fetches installers from desktop-latest release.`}
          </p>
          {isDownloadingUpdate && (
            <div className="transfer-bar" style={{ marginTop: 8 }}>
              <div className="transfer-bar-fill" style={{ width: `${Math.round(updateProgress * 100)}%` }} />
            </div>
          )}
        </div>
        <div className="row-wrap">
          <button className="btn" disabled={isCheckingUpdate || isDownloadingUpdate} onClick={onCheckUpdate}>
            {isCheckingUpdate ? 'Checking…' : 'Check'}
          </button>
          {desktopUpdate?.update_available && (
            <button className="btn btn-primary" disabled={isDownloadingUpdate} onClick={onInstallUpdate}>
              {isDownloadingUpdate
                ? `Downloading ${Math.round(updateProgress * 100)}%`
                : desktopUpdate.ready_to_install
                  ? `Install v${desktopUpdate.manifest?.version_name || ''}`
                  : `Download v${desktopUpdate.manifest?.version_name || ''}`}
            </button>
          )}
        </div>
      </div>

      <div className="glass-card setting-card">
        <div>
          <h3 className="card-title">Memory &amp; Config</h3>
          <p className="card-desc">
            Lazy-loaded WebGL2 + low-RAM WebView2 flags active · {cachedPreviewCount || 0} photo preview(s) cached in memory.
          </p>
        </div>
        <div className="row-wrap">
          <button className="btn" onClick={onTrimCache}>Trim Cache</button>
          <button className="btn" onClick={() => invoke('open_config_folder').catch(() => {})}>
            <FolderOpen size={14} /> Config Folder
          </button>
        </div>
      </div>

      <div className="glass-card setting-card">
        <div className="row-wrap" style={{ minWidth: 0, flex: 1 }}>
          {firewall.allowed ? <ShieldCheck size={20} color="var(--success)" /> : <ShieldAlert size={20} color="var(--warning)" />}
          <div style={{ minWidth: 0 }}>
            <div className="row-wrap" style={{ gap: 8 }}>
              <h3 className="card-title">Network &amp; Firewall</h3>
              <span className={`pill ${firewall.allowed ? 'pill-pass' : 'pill-warn'}`}>
                {!firewall.profile ? 'Checking' : firewall.allowed ? `Connected · ${firewall.profile}` : `Needs rule · ${firewall.profile}`}
              </span>
            </div>
            <p className="card-desc">{firewall.detail}</p>
          </div>
        </div>
        <div className="row-wrap">
          <button className="btn" onClick={onRefreshFirewall}><RefreshCw size={14} /> Check</button>
          {firewall.allowed ? (
            <button className="btn" onClick={onRemoveFirewall}>Disconnect</button>
          ) : (
            <>
              <button className="btn" onClick={onRerunOnboarding}>Re-run Setup</button>
              <button className="btn btn-ink" onClick={onAllowFirewall}>Allow Firewall</button>
            </>
          )}
        </div>
      </div>

      <div className="glass-card" style={{ padding: '18px 22px' }}>
        <div className="action-tile-row">
          <div>
            <h3 className="card-title">Troubleshoot Connection</h3>
            <p className="card-desc">Check ports, multicast, Vault write access, and certificate fingerprint.</p>
          </div>
          <button className="btn" onClick={onToggleDiag}>{showDiag ? 'Hide Details' : 'Run Check'}</button>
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
                <button className="btn" onClick={() => onCopyText(doctor.firewall_command, 'Command copied!')}><Copy size={14} /> Copy Rule</button>
              </div>
              <div className="card-desc mono">Device: {state.device_name} · Cert: {shortFp(state.fingerprint)}</div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </motion.section>
  );
}
