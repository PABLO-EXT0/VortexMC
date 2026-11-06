// Ambient particles on a small 2D canvas: embers (forge, neoforge, Horizon), dust (fabric, quilt), snow (vanilla), fireflies
// (the painted scene after dark).
// Blocky squares to match the world. Capped at 30 fps, stops while nobody looks, colours read from css tokens.
import { h } from '../components/dom.js';
import { budget } from '../alive/budget.js';

export const KINDS = {
  embers: { base: 26, size: [1, 3], speed: [-46, -18], drift: 14, color: '--status-warning', alpha: [0.45, 0.95], sway: 0.9 },
  dust: { base: 22, size: [1, 2], speed: [-6, 6], drift: 10, color: '--scene-ink', alpha: [0.15, 0.4], sway: 0.5 },
  fireflies: { base: 16, size: [2, 3], speed: [-5, 5], drift: 18, color: '--pano-firefly', alpha: [0.4, 0.95], sway: 1.3 },
  snow: { base: 34, size: [1, 3], speed: [14, 34], drift: 12, color: '--scene-ink', alpha: [0.3, 0.8], sway: 0.7 },
};
const FRAME_MS = 1000 / 30;
const SCALE = 2;      // the canvas is drawn at half size and stretched: soft, and a quarter of the pixels

export const particleCount = (kind, width, height) => Math.max(8, Math.round(KINDS[kind].base * Math.min(2, (width * height) / (900 * 380))));

export function createParticles({ scene, kind }) {
  const cfg = KINDS[kind] ?? KINDS.dust;
  const canvas = h('canvas', { class: 'scene-particles', 'aria-hidden': 'true' });
  const g = canvas.getContext('2d');
  let w = 0; let hh = 0; let items = [];
  let raf = 0; let active = false; let last = 0; let color = '#fff';
  const owner = {};   // this scene's claim on the shared particle budget (alive/budget.js); the hero is served first
  const rnd = (a, b) => a + Math.random() * (b - a);

  const spawn = (initial) => ({
    x: rnd(0, w), y: initial ? rnd(0, hh) : (cfg.speed[1] > 0 ? -4 : hh + 4),
    s: Math.round(rnd(...cfg.size)), vy: rnd(...cfg.speed) / SCALE, ph: rnd(0, 6.28), a: rnd(...cfg.alpha),
  });
  function resize() {
    const r = scene.getBoundingClientRect();
    w = Math.max(40, Math.round(r.width / SCALE)); hh = Math.max(40, Math.round(r.height / SCALE));
    canvas.width = w; canvas.height = hh;
    const n = budget.claim(owner, particleCount(kind in KINDS ? kind : 'dust', r.width, r.height), { priority: 1 });
    items = Array.from({ length: n }, () => spawn(true));
    color = getComputedStyle(scene).getPropertyValue(cfg.color).trim() || color;
  }
  function frame(t) {
    raf = 0;
    if (!active) return;
    raf = requestAnimationFrame(frame);
    if (t - last < FRAME_MS - 1) return;
    const dt = Math.min(0.1, (t - last) / 1000 || 0.033);
    last = t;
    g.clearRect(0, 0, w, hh);
    g.fillStyle = color;
    for (const p of items) {
      p.y += p.vy * dt; p.ph += cfg.sway * dt;
      p.x += Math.sin(p.ph) * cfg.drift * dt / SCALE;
      if (p.y < -6 || p.y > hh + 6 || p.x < -6 || p.x > w + 6) Object.assign(p, spawn(false), { x: rnd(0, w) });
      g.globalAlpha = p.a;
      g.fillRect(Math.round(p.x), Math.round(p.y), p.s, p.s);
    }
    g.globalAlpha = 1;
  }
  const ro = typeof ResizeObserver === 'function' ? new ResizeObserver(() => resize()) : null;
  ro?.observe(scene);
  resize();
  return {
    el: canvas,
    setActive(on) {
      if (on === active) return;
      active = on;
      if (on && !raf) { last = performance.now(); raf = requestAnimationFrame(frame); }
      if (!on && raf) { cancelAnimationFrame(raf); raf = 0; }
    },
    dispose() { active = false; cancelAnimationFrame(raf); ro?.disconnect(); budget.release(owner); },
  };
}
