import React from 'react';
import { motion } from 'motion/react';
import { Laptop, Link2, RefreshCw, Smartphone, Wifi } from 'lucide-react';

export default function ConnectView({
  state,
  qr,
  discovered,
  isScanning,
  pairAddr,
  setPairAddr,
  pairPin,
  setPairPin,
  pairUri,
  setPairUri,
  onScanNetwork,
  onRefreshQr,
  onRequestPair,
  onPairManual,
  onPairUri,
  onCopyText,
}) {
  const pairedIds = new Set((state.peers || []).map(p => p.device_id));
  const newDiscovered = (discovered || []).filter(d => !pairedIds.has(d.device_id));

  return (
    <motion.section
      key="connect"
      className="page-scroll"
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -8 }}
      transition={{ duration: 0.22 }}
    >
      <div className="page-header">
        <div>
          <h1 className="page-title">Connect Device</h1>
          <p className="page-subtitle">Pair once on the same Wi-Fi or hotspot — private and encrypted.</p>
        </div>
        <div className="row-wrap">
          <button className="btn" disabled={isScanning} onClick={onScanNetwork}>
            <Wifi size={15} /> {isScanning ? 'Scanning…' : 'Scan Network'}
          </button>
          <button className="btn" onClick={onRefreshQr}>
            <RefreshCw size={15} /> New Code
          </button>
        </div>
      </div>

      <div className="glass-card connect-card">
        <div className="action-tile-row">
          <div>
            <h2 className="card-title">Nearby on Wi-Fi / Hotspot</h2>
            <p className="card-desc">Open QuickTransfer on your phone and tap Connect — zero typing required.</p>
          </div>
          <span className="pill pill-accent tabular">{newDiscovered.length} found</span>
        </div>
        {newDiscovered.length === 0 ? (
          <div className="empty-hint" style={{ padding: '4px 0' }}>
            {isScanning
              ? 'Refreshing nearby devices on Wi-Fi & hotspot…'
              : (discovered || []).length > 0
                ? 'All nearby devices are already in your Paired Devices list.'
                : <>Looking for nearby devices… Click <strong>Scan Network</strong> to refresh.</>}
          </div>
        ) : (
          newDiscovered.map(d => {
            const Icon = d.platform === 'android' ? Smartphone : Laptop;
            const platformLabel = d.platform ? d.platform[0].toUpperCase() + d.platform.slice(1) : 'Device';
            return (
              <div key={d.device_id} className="nearby-row">
                <div className="peer-avatar"><Icon size={17} /></div>
                <div className="peer-meta">
                  <div className="peer-name">{d.display_name}</div>
                  <div className="peer-sub">{platformLabel}</div>
                </div>
                <button className="btn btn-primary" onClick={() => onRequestPair(d)}>Connect</button>
              </div>
            );
          })
        )}
      </div>

      <div className="connect-grid">
        <div className="glass-card connect-card center">
          <h2 className="card-title">Share This Device</h2>
          <p className="card-desc">Scan with QuickTransfer Android or enter the 6-digit PIN.</p>
          {qr.dataUrl ? (
            <div className="qr-frame"><img src={qr.dataUrl} alt="Pairing QR" /></div>
          ) : (
            <div className="empty-hint">Starting engine…</div>
          )}
          <div className="pin-display">{qr.pin}</div>
          <div className="card-desc">
            {state.lan_ips?.length ? 'Ready to pair on your local Wi-Fi or hotspot' : 'Connect both devices to the same Wi-Fi'}
          </div>
          <button className="btn btn-ink" onClick={() => onCopyText(qr.uri, 'Connect link copied!')}>
            <Link2 size={15} /> Copy Connect Link
          </button>
        </div>

        <div className="glass-card connect-card">
          <h2 className="card-title">Connect Manually</h2>
          <p className="card-desc">Enter the IP address and 6-digit code shown on the other device.</p>
          <input className="input mono" placeholder="192.168.1.42:53318" value={pairAddr} onChange={e => setPairAddr(e.target.value)} />
          <input className="input mono" placeholder="6-digit PIN" value={pairPin} onChange={e => setPairPin(e.target.value)} onKeyDown={e => e.key === 'Enter' && onPairManual()} />
          <button className="btn btn-primary" style={{ alignSelf: 'flex-start' }} onClick={onPairManual}>Connect with Code</button>
          <div className="divider" />
          <p className="card-desc">Or paste a <span className="mono">quicktransfer://</span> link:</p>
          <input className="input mono" placeholder="quicktransfer://pair?data=…" value={pairUri} onChange={e => setPairUri(e.target.value)} onKeyDown={e => e.key === 'Enter' && onPairUri()} />
          <button className="btn" style={{ alignSelf: 'flex-start' }} onClick={onPairUri}>Connect via Link</button>
        </div>
      </div>
    </motion.section>
  );
}
