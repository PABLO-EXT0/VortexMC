// The look each instance gets: an accent hue from its loader (a little different per instance), the kind of
// particles it would suit, the time-of-day tint. Pure functions, no DOM.
const HUES = { vanilla: 138, fabric: 32, quilt: 285, forge: 14, neoforge: 24, horizon: 204 };
const clamp = (n, lo, hi) => Math.min(hi, Math.max(lo, n));

export function hash(text) {
  let x = 0x811c9dc5;
  for (const ch of String(text)) { x ^= ch.codePointAt(0); x = Math.imul(x, 0x01000193) >>> 0; }
  return x >>> 0;
}

export function rgbToHsl([r, g, b]) {
  const [R, G, B] = [r, g, b].map((v) => v / 255);
  const max = Math.max(R, G, B); const min = Math.min(R, G, B);
  const l = (max + min) / 2; const d = max - min;
  if (d === 0) return [0, 0, l];
  const s = d / (1 - Math.abs(2 * l - 1));
  const hue = max === R ? ((G - B) / d) % 6 : max === G ? (B - R) / d + 2 : (R - G) / d + 4;
  return [(hue * 60 + 360) % 360, s, l];
}

export function hslToRgb(hue, s, l) {
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((hue / 60) % 2) - 1));
  const m = l - c / 2;
  const [r, g, b] = hue < 60 ? [c, x, 0] : hue < 120 ? [x, c, 0] : hue < 180 ? [0, c, x] : hue < 240 ? [0, x, c] : hue < 300 ? [x, 0, c] : [c, 0, x];
  return [r, g, b].map((v) => Math.round((v + m) * 255));
}

export const toHex = (rgb) => `#${rgb.map((v) => v.toString(16).padStart(2, '0')).join('')}`;

// Whatever colour comes in (a screenshot's average, a hue) becomes an accent that reads on the dark scene:
// clearly coloured, never muddy, never so light that the button text fails.
export function normalizeAccent(rgb) {
  const [hue, s, l] = rgbToHsl(rgb);
  return toHex(hslToRgb(hue, clamp(s, 0.5, 0.9), clamp(l, 0.58, 0.68)));
}

export function particleKind(instance) {
  if (instance.type === 'horizon') return 'embers';
  if (instance.loader === 'forge' || instance.loader === 'neoforge') return 'embers';
  if (instance.loader === 'fabric' || instance.loader === 'quilt') return 'dust';
  return 'snow';
}

export function sceneFor(instance) {
  const key = instance.type === 'horizon' ? 'horizon' : (HUES[instance.loader] ? instance.loader : 'vanilla');
  const seed = hash(instance.id ?? instance.name ?? '');
  const hue = (HUES[key] + (seed % 25) - 12 + 360) % 360;
  return { key, hue, seed, accent: normalizeAccent(hslToRgb(hue, 0.7, 0.62)), particles: particleKind(instance) };
}

export function tintFor(hour) {
  if (hour >= 5 && hour < 8) return 'dawn';
  if (hour >= 8 && hour < 17) return 'day';
  if (hour >= 17 && hour < 20) return 'dusk';
  return 'night';
}
