export const VAULT_CATEGORIES = [
  'Images',
  'Videos',
  'Documents',
  'Audio',
  'Archives',
  'Apps',
  'Other',
];

export const formatBytes = (bytes = 0) => {
  const b = Number(bytes) || 0;
  if (b >= 1024 ** 4) return `${(b / 1024 ** 4).toFixed(2)} TiB`;
  if (b >= 1024 ** 3) return `${(b / 1024 ** 3).toFixed(1)} GiB`;
  if (b >= 1024 ** 2) return `${(b / 1024 ** 2).toFixed(1)} MiB`;
  if (b >= 1024) return `${(b / 1024).toFixed(0)} KiB`;
  return `${b} B`;
};

export const shortFp = (fp = '') =>
  fp.length <= 14 ? fp : `${fp.slice(0, 6)}…${fp.slice(-6)}`;

export const formatTime = (unixSecs = 0) => {
  if (!unixSecs) return '';
  try {
    return new Date(unixSecs * 1000).toLocaleTimeString([], {
      hour: '2-digit',
      minute: '2-digit',
    });
  } catch {
    return '';
  }
};

export const formatSpeed = (bps = 0) => {
  const v = Number(bps) || 0;
  if (v <= 0) return '';
  if (v >= 1024 ** 2) return `${(v / 1024 ** 2).toFixed(1)} MB/s`;
  if (v >= 1024) return `${(v / 1024).toFixed(0)} KB/s`;
  return `${Math.round(v)} B/s`;
};

export const formatEta = (secs = 0) => {
  const s = Math.max(0, Math.round(Number(secs) || 0));
  if (s <= 0) return '';
  if (s >= 60) return `${Math.floor(s / 60)}m ${s % 60}s left`;
  return `${s}s left`;
};
