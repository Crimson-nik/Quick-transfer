'use client';

import { useEffect, useRef } from 'react';
import './Topography.css';

/**
 * Ultra-lean Canvas 2D animated topographic contour terrain.
 * Replaces the heavy multi-pass WebGL2 RGBA16F + 4-level Bloom pipeline
 * (which allocated ~196 MB inside WebView2's GPU process) while keeping
 * flowing cobalt contour ridges, cursor lift, click pulse ripples, and
 * crisp Dark / Light ink modes at minimal RAM and CPU cost.
 */
const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));

const hexToRgb = hex => {
  const clean = String(hex || '#4f7cff').replace('#', '').trim();
  const full = clean.length === 3 ? clean.split('').map(c => c + c).join('') : clean;
  const num = parseInt(full.slice(0, 6), 16);
  if (Number.isNaN(num)) return [79, 124, 255];
  return [(num >> 16) & 255, (num >> 8) & 255, num & 255];
};

const Topography = ({
  color = '#4f7cff',
  lineCount = 18,
  lineWidth = 1.15,
  majorLines = true,
  elevation = 1,
  speed = 0.22,
  morph = 0.18,
  opacity = 0.85,
  mouseInteraction = true,
  clickEffect = 'pulse',
  lightMode = false,
  className = '',
  style,
}) => {
  const containerRef = useRef(null);
  const canvasRef = useRef(null);
  const propsRef = useRef({});
  propsRef.current = {
    color,
    lineCount: clamp(Math.round(lineCount), 8, 28),
    lineWidth: Math.max(0.6, lineWidth),
    majorLines,
    elevation: clamp(elevation, 0, 2.5),
    speed,
    morph,
    opacity: clamp(opacity, 0, 1),
    mouseInteraction,
    clickEffect,
    lightMode,
  };

  useEffect(() => {
    const container = containerRef.current;
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext('2d', { alpha: true });
    if (!container || !canvas || !ctx) return undefined;

    const reduce = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
    const pointer = { x: 0, y: 0, active: false };
    const pulses = [];
    let width = 1;
    let height = 1;
    let raf = 0;
    let lastDraw = 0;
    let phase = 0;
    let lastTime = performance.now();

    const resize = () => {
      const rect = container.getBoundingClientRect();
      width = Math.max(1, Math.round(rect.width));
      height = Math.max(1, Math.round(rect.height));
      // Keep backing buffer capped at 1x CSS pixels for ultra-low GPU memory
      canvas.width = width;
      canvas.height = height;
    };

    const sampleY = (x, rowNorm, t, p) => {
      const base = height * (0.14 + rowNorm * 0.88);
      const nx = x / Math.max(width, 1);
      const ridge1 = Math.sin(nx * 5.2 + t * 0.55 + rowNorm * 3.1) * 28;
      const ridge2 = Math.cos(nx * 9.1 - t * 0.38 + rowNorm * 5.4) * 14;
      const ridge3 = Math.sin(nx * 14.5 + rowNorm * 8.2 + t * (0.2 + p.morph * 0.9)) * 6;
      let y = base + (ridge1 + ridge2 + ridge3) * p.elevation * (0.45 + rowNorm * 0.65);

      if (p.mouseInteraction && pointer.active) {
        const dx = x - pointer.x;
        const dy = y - pointer.y;
        const d2 = dx * dx + dy * dy;
        if (d2 < 48000) {
          y -= Math.exp(-d2 / 14000) * 34 * p.elevation;
        }
      }

      for (let i = 0; i < pulses.length; i++) {
        const pulse = pulses[i];
        const dist = Math.hypot(x - pulse.x, y - pulse.y);
        const wave = (dist - pulse.r) / 36;
        y -= Math.exp(-wave * wave) * pulse.amp * Math.sin(wave * 2.2);
      }

      return y;
    };

    const draw = now => {
      raf = requestAnimationFrame(draw);
      if (document.hidden) return;
      // 30 FPS pacing keeps animation smooth while slashing CPU/GPU memory churn
      if (!reduce && now - lastDraw < 32) return;
      const dt = Math.min(0.08, (now - lastTime) / 1000);
      lastTime = now;
      lastDraw = now;

      const p = propsRef.current;
      if (!reduce) {
        phase += dt * (0.45 + p.speed * 1.4);
      }
      for (let i = pulses.length - 1; i >= 0; i--) {
        pulses[i].r += dt * 320;
        pulses[i].amp *= Math.pow(0.28, dt);
        if (pulses[i].amp < 0.8 || pulses[i].r > Math.hypot(width, height)) {
          pulses.splice(i, 1);
        }
      }

      const [r, g, b] = hexToRgb(p.color);
      ctx.clearRect(0, 0, width, height);

      // Subtle atmospheric wash at top-right / bottom-left matching cobalt identity
      const grad = ctx.createRadialGradient(
        width * 0.78,
        height * 0.16,
        20,
        width * 0.78,
        height * 0.16,
        Math.max(width, height) * 0.75,
      );
      if (p.lightMode) {
        grad.addColorStop(0, `rgba(${r}, ${g}, ${b}, 0.10)`);
        grad.addColorStop(1, 'rgba(242, 245, 251, 0)');
      } else {
        grad.addColorStop(0, `rgba(${r}, ${g}, ${b}, 0.16)`);
        grad.addColorStop(1, 'rgba(6, 9, 19, 0)');
      }
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, width, height);

      const stepX = Math.max(18, Math.round(width / 64));
      const lines = p.lineCount;

      for (let i = 0; i < lines; i++) {
        const norm = i / Math.max(1, lines - 1);
        const isMajor = p.majorLines && i % 5 === 0;
        const depthFade = 0.22 + norm * 0.78;
        const alpha = (isMajor ? 0.52 : 0.26) * depthFade * p.opacity;

        ctx.beginPath();
        for (let x = -stepX; x <= width + stepX; x += stepX) {
          const y = sampleY(x, norm, phase, p);
          if (x === -stepX) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
        ctx.strokeStyle = `rgba(${r}, ${g}, ${b}, ${alpha.toFixed(3)})`;
        ctx.lineWidth = isMajor ? p.lineWidth * 1.45 : p.lineWidth * 0.9;
        ctx.stroke();
      }

      if (reduce) {
        cancelAnimationFrame(raf);
        raf = 0;
      }
    };

    const onMove = e => {
      const rect = container.getBoundingClientRect();
      pointer.x = e.clientX - rect.left;
      pointer.y = e.clientY - rect.top;
      pointer.active = pointer.x >= 0 && pointer.y >= 0 && pointer.x <= width && pointer.y <= height;
    };

    const onDown = e => {
      const p = propsRef.current;
      if (!p.mouseInteraction || p.clickEffect !== 'pulse' || reduce) return;
      const rect = container.getBoundingClientRect();
      const x = e.clientX - rect.left;
      const y = e.clientY - rect.top;
      if (x < 0 || y < 0 || x > width || y > height) return;
      if (pulses.length >= 4) pulses.shift();
      pulses.push({ x, y, r: 8, amp: 26 });
    };

    const onLeave = () => {
      pointer.active = false;
    };

    resize();
    const ro = new ResizeObserver(resize);
    ro.observe(container);
    window.addEventListener('pointermove', onMove, { passive: true });
    window.addEventListener('pointerdown', onDown, { passive: true });
    document.documentElement.addEventListener('pointerleave', onLeave);
    raf = requestAnimationFrame(draw);

    return () => {
      if (raf) cancelAnimationFrame(raf);
      ro.disconnect();
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerdown', onDown);
      document.documentElement.removeEventListener('pointerleave', onLeave);
    };
  }, []);

  return (
    <div ref={containerRef} className={`topography-container ${className}`.trim()} style={style}>
      <canvas ref={canvasRef} className="topography-canvas" aria-hidden="true" />
    </div>
  );
};

export default Topography;
