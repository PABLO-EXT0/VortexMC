// The accent a picture suggests: the most colourful hue family in it, averaged, then made readable.
import { normalizeAccent, rgbToHsl } from './scene.js';

const BUCKETS = 12;

// data = RGBA bytes (canvas getImageData). Returns '#rrggbb', or null when the picture has no real colour.
export function accentFromPixels(data) {
  const sum = Array.from({ length: BUCKETS }, () => [0, 0, 0, 0]);
  let seen = 0;
  for (let i = 0; i < data.length; i += 4) {
    if (data[i + 3] < 128) continue;
    seen += 1;
    const rgb = [data[i], data[i + 1], data[i + 2]];
    const [hue, , l] = rgbToHsl(rgb);
    const max = Math.max(...rgb) / 255; const min = Math.min(...rgb) / 255;
    const sat = max === 0 ? 0 : (max - min) / max;      // HSV saturation: dull and dark pixels count for little
    if (sat < 0.25 || max < 0.2 || l > 0.92) continue;
    const w = sat * max;
    const b = sum[Math.floor(hue / (360 / BUCKETS)) % BUCKETS];
    b[0] += w; b[1] += rgb[0] * w; b[2] += rgb[1] * w; b[3] += rgb[2] * w;
  }
  if (!seen) return null;
  const best = sum.reduce((a, b) => (b[0] > a[0] ? b : a));
  if (best[0] < seen * 0.02) return null;
  return normalizeAccent([best[1] / best[0], best[2] / best[0], best[3] / best[0]].map(Math.round));
}

const cache = new Map();

// Browser only. Same-origin pictures (screenshots, the chosen background) so the canvas is never tainted.
export function extractAccent(url) {
  if (cache.has(url)) return cache.get(url);
  const job = new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const c = document.createElement('canvas');
        c.width = 32; c.height = 18;
        const g = c.getContext('2d', { willReadFrequently: true });
        g.drawImage(img, 0, 0, 32, 18);
        resolve(accentFromPixels(g.getImageData(0, 0, 32, 18).data));
      } catch { resolve(null); }
    };
    img.onerror = () => resolve(null);
    img.src = url;
  });
  cache.set(url, job);
  return job;
}
