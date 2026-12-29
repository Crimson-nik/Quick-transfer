// RustyFiles-inspired theme architecture for QuickTransfer Desktop.
// Separates Color Palette (built-in or custom `theme.toml`) from Background Material
// (`solid` default for ~0% iGPU usage, `mica`, `frosted`, and opt-in WebGL2 `rays`).

export const THEME_MATERIALS = [
  {
    id: 'solid',
    label: 'Solid',
    desc: 'Crisp opaque colors — recommended for low GPU usage',
    gpu: '~0% GPU',
  },
  {
    id: 'mica',
    label: 'Mica',
    desc: 'Soft tinted ambient gradient without heavy blur',
    gpu: '<1% GPU',
  },
  {
    id: 'frosted',
    label: 'Frosted Glass',
    desc: 'Translucent blurred glass over static nebula backdrop',
    gpu: '1–3% GPU',
  },
  {
    id: 'rays',
    label: 'Live Rays',
    desc: 'Interactive WebGL2 ParticleRays hero (capped at 30 FPS)',
    gpu: 'WebGL2',
  },
];

export const PARTICLE_PRESETS = [
  { value: 0, label: 'Rays only' },
  { value: 2500, label: '2.5k Light' },
  { value: 6000, label: '6k Balanced' },
  { value: 16500, label: '16.5k Ultra' },
];

export const THEME_PALETTES = [
  {
    id: 'midnight',
    name: 'Midnight',
    dark: {
      window_bg: '#0b1120',
      content_bg: '#131c31',
      sidebar_bg: '#0e1629',
      well_bg: '#090f1d',
      raised_bg: '#1c2944',
      accent: '#4cc3ff',
      accent_2: '#3b82f6',
      particle: '#8fd8ff',
      text: '#f1f5ff',
      muted: '#8ca1c7',
      border: '#283654',
      nebula_a: '#1e3a6e',
      nebula_b: '#0f2847',
      assist: '#93c5fd',
    },
    light: {
      window_bg: '#eef2f8',
      content_bg: '#ffffff',
      sidebar_bg: '#e5ebf4',
      well_bg: '#f4f7fc',
      raised_bg: '#ffffff',
      accent: '#0066cc',
      accent_2: '#2563eb',
      particle: '#38bdf8',
      text: '#0f172a',
      muted: '#536580',
      border: '#cbd5e1',
      nebula_a: '#bfd9ff',
      nebula_b: '#dbeafe',
      assist: '#4f46e5',
    },
  },
  {
    id: 'obsidian',
    name: 'Obsidian',
    dark: {
      window_bg: '#0a0a0d',
      content_bg: '#16161b',
      sidebar_bg: '#111115',
      well_bg: '#0d0d11',
      raised_bg: '#23232b',
      accent: '#ff4d3d',
      accent_2: '#ff8568',
      particle: '#ff9270',
      text: '#fafafa',
      muted: '#9a9aa6',
      border: '#2b2b34',
      nebula_a: '#521a16',
      nebula_b: '#2b1014',
      assist: '#c3aeff',
    },
    light: {
      window_bg: '#f4f4f6',
      content_bg: '#ffffff',
      sidebar_bg: '#ededf1',
      well_bg: '#f8f8fa',
      raised_bg: '#ffffff',
      accent: '#e03c2d',
      accent_2: '#ff6c52',
      particle: '#ff764d',
      text: '#18181b',
      muted: '#666672',
      border: '#d8d8e0',
      nebula_a: '#ffd4cf',
      nebula_b: '#ffe8e0',
      assist: '#6d4aff',
    },
  },
  {
    id: 'nord',
    name: 'Nord',
    dark: {
      window_bg: '#242933',
      content_bg: '#2e3440',
      sidebar_bg: '#272d38',
      well_bg: '#20252e',
      raised_bg: '#3b4252',
      accent: '#88c0d0',
      accent_2: '#5e81ac',
      particle: '#a3d5e6',
      text: '#eceff4',
      muted: '#98a6bd',
      border: '#434c5e',
      nebula_a: '#385270',
      nebula_b: '#2c4157',
      assist: '#b48ead',
    },
    light: {
      window_bg: '#eceff4',
      content_bg: '#f8f9fb',
      sidebar_bg: '#e5e9f0',
      well_bg: '#e8ecf2',
      raised_bg: '#ffffff',
      accent: '#4c709c',
      accent_2: '#5e81ac',
      particle: '#7aa7c7',
      text: '#2e3440',
      muted: '#5c667a',
      border: '#cbd2de',
      nebula_a: '#cbd8e8',
      nebula_b: '#dde6f0',
      assist: '#8e6b8a',
    },
  },
  {
    id: 'solarized',
    name: 'Solarized',
    dark: {
      window_bg: '#00212b',
      content_bg: '#073642',
      sidebar_bg: '#002833',
      well_bg: '#001c24',
      raised_bg: '#0c4352',
      accent: '#2aa198',
      accent_2: '#268bd2',
      particle: '#5ed6cc',
      text: '#eee8d5',
      muted: '#8da1a3',
      border: '#19505e',
      nebula_a: '#0c5261',
      nebula_b: '#063742',
      assist: '#b58900',
    },
    light: {
      window_bg: '#f5efdc',
      content_bg: '#fdf6e3',
      sidebar_bg: '#eee8d5',
      well_bg: '#efe9d6',
      raised_bg: '#fffaf0',
      accent: '#1a857e',
      accent_2: '#268bd2',
      particle: '#2aa198',
      text: '#073642',
      muted: '#586e75',
      border: '#d6cfb7',
      nebula_a: '#cce3df',
      nebula_b: '#e7e2cc',
      assist: '#859900',
    },
  },
  {
    id: 'catppuccin',
    name: 'Catppuccin',
    dark: {
      window_bg: '#14141f',
      content_bg: '#1e1e2e',
      sidebar_bg: '#181825',
      well_bg: '#11111b',
      raised_bg: '#313244',
      accent: '#cba6f7',
      accent_2: '#89b4fa',
      particle: '#f5c2e7',
      text: '#cdd6f4',
      muted: '#9399b2',
      border: '#45475a',
      nebula_a: '#3b2b59',
      nebula_b: '#1f2b4d',
      assist: '#f5c2e7',
    },
    light: {
      window_bg: '#e6e9ef',
      content_bg: '#eff1f5',
      sidebar_bg: '#dce0e8',
      well_bg: '#e6e9ef',
      raised_bg: '#ffffff',
      accent: '#8839ef',
      accent_2: '#1e66f5',
      particle: '#ea76cb',
      text: '#4c4f69',
      muted: '#6c6f85',
      border: '#ccd0da',
      nebula_a: '#dbcbf7',
      nebula_b: '#cadbfb',
      assist: '#7287fd',
    },
  },
  {
    id: 'emerald',
    name: 'Emerald',
    dark: {
      window_bg: '#081713',
      content_bg: '#0f241f',
      sidebar_bg: '#0b1c18',
      well_bg: '#06120f',
      raised_bg: '#17352d',
      accent: '#34d399',
      accent_2: '#10b981',
      particle: '#6ee7b7',
      text: '#ecfdf5',
      muted: '#8fb3a5',
      border: '#20453b',
      nebula_a: '#124a3a',
      nebula_b: '#0d3138',
      assist: '#67e8f9',
    },
    light: {
      window_bg: '#edf7f3',
      content_bg: '#ffffff',
      sidebar_bg: '#e3f1eb',
      well_bg: '#f2faf6',
      raised_bg: '#ffffff',
      accent: '#059669',
      accent_2: '#0d9488',
      particle: '#34d399',
      text: '#062c22',
      muted: '#4d6f64',
      border: '#c3ded4',
      nebula_a: '#b7ebd8',
      nebula_b: '#d1fae5',
      assist: '#0284c7',
    },
  },
];

function hexToRgbTuple(hex) {
  const raw = String(hex || '').trim().replace(/^#/, '');
  const full = raw.length === 8 ? raw.slice(0, 6) : raw;
  if (!/^[0-9a-fA-F]{6}$/.test(full)) return [19, 28, 49];
  const n = parseInt(full, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function rgba(hex, alpha) {
  const [r, g, b] = hexToRgbTuple(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

function luminance(hex) {
  const [r, g, b] = hexToRgbTuple(hex);
  return (0.299 * r + 0.587 * g + 0.114 * b) / 255;
}

export function resolvePaletteTokens(paletteId, mode = 'dark', customThemes = []) {
  const m = mode === 'light' ? 'light' : 'dark';
  const fallback = THEME_PALETTES[0][m];
  if (paletteId?.startsWith('custom:')) {
    const custom = customThemes.find(t => t.id === paletteId);
    const over = custom?.[m] || {};
    return {
      ...fallback,
      ...over,
      accent_2: over.accent_2 || over.accent || fallback.accent_2,
      particle: over.particle || over.accent || fallback.particle,
      well_bg: over.well_bg || over.window_bg || fallback.well_bg,
      raised_bg: over.raised_bg || over.content_bg || fallback.raised_bg,
      nebula_a: over.nebula_a || over.accent || fallback.nebula_a,
      nebula_b: over.nebula_b || over.sidebar_bg || fallback.nebula_b,
      assist: over.assist || over.accent || fallback.assist,
    };
  }
  const found = THEME_PALETTES.find(p => p.id === paletteId) || THEME_PALETTES[0];
  return found[m];
}

export function applyThemeVars({ mode = 'dark', material = 'solid', paletteId = 'midnight', customThemes = [] }) {
  const m = mode === 'light' ? 'light' : 'dark';
  const mat = ['solid', 'mica', 'frosted', 'rays'].includes(material) ? material : 'solid';
  const t = resolvePaletteTokens(paletteId, m, customThemes);
  const root = document.documentElement;
  root.dataset.theme = m;
  root.dataset.material = mat;

  const isLight = m === 'light';
  const accentInk = luminance(t.accent) > 0.62 ? '#0b1120' : '#ffffff';

  const cardAlpha = mat === 'solid' ? 1 : mat === 'mica' ? (isLight ? 0.92 : 0.88) : mat === 'frosted' ? (isLight ? 0.68 : 0.56) : (isLight ? 0.62 : 0.50);
  const sideAlpha = mat === 'solid' ? 1 : mat === 'mica' ? (isLight ? 0.90 : 0.84) : mat === 'frosted' ? (isLight ? 0.64 : 0.52) : (isLight ? 0.58 : 0.48);
  const titleAlpha = mat === 'solid' ? 1 : mat === 'mica' ? (isLight ? 0.92 : 0.88) : mat === 'frosted' ? (isLight ? 0.60 : 0.48) : (isLight ? 0.54 : 0.44);
  const raisedAlpha = mat === 'solid' ? 1 : mat === 'mica' ? 0.94 : isLight ? 0.80 : 0.66;
  const inputAlpha = mat === 'solid' ? 1 : mat === 'mica' ? 0.92 : isLight ? 0.72 : 0.54;
  const meterAlpha = mat === 'solid' ? 1 : mat === 'mica' ? 0.94 : isLight ? 0.72 : 0.62;

  const vars = {};
  const set = (k, v) => {
    vars[k] = v;
    root.style.setProperty(k, v);
  };
  set('--bg-base', t.window_bg);
  set('--glass-titlebar', rgba(t.sidebar_bg, titleAlpha));
  set('--glass-sidebar', rgba(t.sidebar_bg, sideAlpha));
  set('--glass-card', rgba(t.content_bg, cardAlpha));
  set('--glass-elevated', rgba(t.raised_bg, raisedAlpha));
  set('--glass-input', rgba(t.well_bg, inputAlpha));
  set('--hairline', mat === 'solid' ? t.border : isLight ? rgba('#0f172a', 0.12) : rgba('#ffffff', 0.12));
  set('--hairline-inner', mat === 'solid' ? rgba(t.border, 0.7) : isLight ? rgba('#0f172a', 0.07) : rgba('#ffffff', 0.08));
  set('--hairline-strong', rgba(t.accent, isLight ? 0.42 : 0.48));
  set('--text-primary', t.text);
  set('--text-secondary', rgba(t.text, 0.82));
  set('--text-muted', t.muted);
  set('--accent', t.accent);
  set('--accent-2', t.accent_2);
  set('--accent-soft', rgba(t.accent, isLight ? 0.13 : 0.18));
  set('--accent-glow', rgba(t.accent, isLight ? 0.35 : 0.52));
  set('--accent-ink', accentInk);
  set('--assist', t.assist);
  set('--nebula-a', rgba(t.nebula_a, isLight ? 0.65 : 0.78));
  set('--nebula-b', rgba(t.nebula_b, isLight ? 0.55 : 0.70));
  set('--nebula-accent', rgba(t.accent, isLight ? 0.20 : 0.22));
  set('--bubble-self', `linear-gradient(135deg, ${rgba(t.accent, 0.92)}, ${rgba(t.accent_2, 0.86)})`);
  set('--bubble-peer', rgba(t.content_bg, mat === 'solid' ? 1 : isLight ? 0.82 : 0.64));
  set('--toast-bg', rgba(t.raised_bg, mat === 'solid' ? 1 : 0.84));
  set('--toast-ink', t.text);
  set('--surface-meter', rgba(t.content_bg, meterAlpha));
  set('--surface-gate', rgba(t.content_bg, mat === 'solid' ? 1 : isLight ? 0.86 : 0.72));
  set('--surface-ghost', rgba(t.content_bg, mat === 'solid' ? 1 : isLight ? 0.82 : 0.64));
  set('--surface-editor', rgba(t.well_bg, mat === 'solid' ? 1 : isLight ? 0.82 : 0.66));
  set('--shadow', isLight
    ? (mat === 'solid' ? '0 2px 10px -4px rgba(15, 23, 42, 0.08)' : '0 16px 36px -18px rgba(15, 23, 42, 0.18), inset 0 1px 0 rgba(255, 255, 255, 0.7)')
    : (mat === 'solid' ? '0 4px 16px -8px rgba(0, 0, 0, 0.45)' : '0 20px 48px -20px rgba(0, 0, 0, 0.62), inset 0 1px 0 rgba(255, 255, 255, 0.09)'));

  try {
    localStorage.setItem('qt_theme_cache', JSON.stringify({
      mode: m,
      material: mat,
      palette: paletteId,
      vars,
    }));
  } catch {}

  return t;
}

export function loadCachedThemePrefs() {
  try {
    const raw = localStorage.getItem('qt_theme_cache');
    if (!raw) return null;
    const c = JSON.parse(raw);
    return {
      mode: c.mode === 'light' ? 'light' : 'dark',
      material: ['solid', 'mica', 'frosted', 'rays'].includes(c.material) ? c.material : 'solid',
      palette: typeof c.palette === 'string' && c.palette ? c.palette : 'midnight',
    };
  } catch {
    return null;
  }
}
