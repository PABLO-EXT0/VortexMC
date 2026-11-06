// The built-in scene: blocky hills painted once onto canvases that tile sideways. Original art, drawn from a seed.
// Heights come from a sum of whole-period sines, so the right edge meets the left and the strip loops without a seam.
// Colours are read from css tokens (--pano-*), so a time of day is only a set of tokens.
import { hash } from '../scene.js';

export const TILE = { w: 2048, h: 720 };
export const LAYERS = [
  { id: 'far', block: 14, base: 0.46, rise: 0.15, waves: [2, 3, 7], mix: 0.34, speed: 0.34, trees: 0 },
  { id: 'mid', block: 20, base: 0.6, rise: 0.11, waves: [3, 5, 9], mix: 0.62, speed: 0.6, trees: 0.05 },
  { id: 'near', block: 28, base: 0.74, rise: 0.08, waves: [2, 5, 11], mix: 1, speed: 1, trees: 0.09 },
];

const rand = (seed) => { let x = seed >>> 0; return () => { x = (Math.imul(x, 1664525) + 1013904223) >>> 0; return x / 4294967296; }; };

export function heightAt(u, layer, phases) {
  let v = 0; let total = 0;
  layer.waves.forEach((n, i) => { const w = 1 / (i + 1); v += w * Math.sin(u * n * Math.PI * 2 + phases[i]); total += w; });
  return layer.base - (v / total) * layer.rise;
}

const toRgb = (hex) => [1, 3, 5].map((i) => parseInt(String(hex).trim().slice(i, i + 2), 16) || 0);
const mix = (a, b, t) => `rgb(${a.map((v, i) => Math.round(v + (b[i] - v) * t)).join(' ')})`;

// Read off a throwaway element: the hero may not be in the document yet when it first paints.
export function readColors(time) {
  const probe = document.createElement('div');
  probe.className = 'scene'; probe.dataset.time = time; probe.hidden = true;
  document.body.append(probe);
  const css = getComputedStyle(probe);
  const read = (n) => toRgb(css.getPropertyValue(`--pano-${n}`));
  const out = { top: read('sky-top'), low: read('sky-low'), land: read('land'), lit: read('lit'), star: read('star'), sun: read('sun'), stars: Number(css.getPropertyValue('--pano-stars')) || 0 };
  probe.remove();
  return out;
}

const newCanvas = () => { const c = document.createElement('canvas'); c.width = TILE.w; c.height = TILE.h; return c; };

export function paintSky(colors, seed) {
  const c = newCanvas(); const g = c.getContext('2d');
  const grad = g.createLinearGradient(0, 0, 0, TILE.h * 0.8);
  grad.addColorStop(0, mix(colors.top, colors.top, 0)); grad.addColorStop(1, mix(colors.low, colors.low, 0));
  g.fillStyle = grad; g.fillRect(0, 0, TILE.w, TILE.h);
  const r = rand(seed ^ 0x51);
  g.fillStyle = mix(colors.star, colors.star, 0);
  for (let i = 0; i < 180 * colors.stars; i++) { g.globalAlpha = 0.25 + r() * 0.7; const s = r() < 0.2 ? 3 : 2; g.fillRect(Math.floor(r() * TILE.w), Math.floor(r() * TILE.h * 0.55), s, s); }
  g.globalAlpha = 1;
  const size = 56; const sx = TILE.w * 0.62; const sy = TILE.h * 0.13;
  g.fillStyle = mix(colors.sun, colors.sun, 0); g.globalAlpha = 0.14; g.fillRect(sx - 24, sy - 24, size + 48, size + 48);
  g.globalAlpha = 0.9; g.fillRect(sx, sy, size, size); g.globalAlpha = 1;
  return c;
}

function tree(g, x, ground, b, r, leaf, trunk) {
  const tall = 2 + Math.floor(r() * 2);
  g.fillStyle = trunk; g.fillRect(x, ground - tall * b, b, tall * b);
  g.fillStyle = leaf;
  g.fillRect(x - b * 2, ground - (tall + 2) * b, b * 5, b * 2);
  g.fillRect(x - b, ground - (tall + 3) * b, b * 3, b);
}

export function paintLayer(layer, colors, seed) {
  const c = newCanvas(); const g = c.getContext('2d');
  const r = rand(seed ^ hash(layer.id));
  const phases = layer.waves.map(() => r() * Math.PI * 2);
  const body = mix(colors.low, colors.land, layer.mix);
  const top = mix(colors.low, colors.lit, layer.mix);
  const trunk = mix(colors.land, colors.low, 0.2);
  const b = layer.block;
  const cols = Math.ceil(TILE.w / b);
  for (let i = 0; i < cols; i++) {
    const y = Math.round((heightAt(i / cols, layer, phases) * TILE.h) / b) * b;
    g.fillStyle = body; g.fillRect(i * b, y, b, TILE.h - y);
    g.fillStyle = top; g.fillRect(i * b, y, b, Math.max(4, b / 3));
  }
  for (let i = 2; i < cols - 2; i++) {
    if (r() < layer.trees) tree(g, i * b, Math.round((heightAt(i / cols, layer, phases) * TILE.h) / b) * b, Math.round(b / 2), r, top, trunk);
  }
  return c;
}

export const canvasUrl = (canvas) => new Promise((resolve) => {
  try { canvas.toBlob((b) => resolve(b ? URL.createObjectURL(b) : ''), 'image/png'); } catch { resolve(''); }
});
