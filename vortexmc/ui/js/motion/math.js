// Pure helpers for the motion system. No DOM, so node can test them.

// "cubic-bezier(0.2, 0, 0, 1)" -> [0.2, 0, 0, 1], or null for anything else.
export function parseBezier(text) {
  const m = /cubic-bezier\(\s*([-\d.e]+)\s*,\s*([-\d.e]+)\s*,\s*([-\d.e]+)\s*,\s*([-\d.e]+)\s*\)/.exec(String(text));
  if (!m) return null;
  const v = m.slice(1, 5).map(Number);
  return v.every(Number.isFinite) ? v : null;
}

// Easing function for a cubic Bezier from (0,0) to (1,1): progress in, progress out.
export function bezier([x1, y1, x2, y2]) {
  const ax = 3 * x1 - 3 * x2 + 1, bx = 3 * x2 - 6 * x1, cx = 3 * x1;
  const ay = 3 * y1 - 3 * y2 + 1, by = 3 * y2 - 6 * y1, cy = 3 * y1;
  const x = (t) => ((ax * t + bx) * t + cx) * t;
  const y = (t) => ((ay * t + by) * t + cy) * t;
  const dx = (t) => (3 * ax * t + 2 * bx) * t + cx;
  return (p) => {
    if (p <= 0) return 0;
    if (p >= 1) return 1;
    let t = p;
    for (let i = 0; i < 8; i++) {          // Newton
      const err = x(t) - p;
      if (Math.abs(err) < 1e-5) return y(t);
      const d = dx(t);
      if (Math.abs(d) < 1e-6) break;
      t -= err / d;
    }
    let lo = 0, hi = 1;                    // bisection fallback
    t = p;
    for (let i = 0; i < 24; i++) {
      const err = x(t) - p;
      if (Math.abs(err) < 1e-5) break;
      if (err > 0) hi = t; else lo = t;
      t = (lo + hi) / 2;
    }
    return y(t);
  };
}

// "linear(0, 0.5 40%, 1)" (as written or as an engine serializes it) -> [[x, y], ...] with every x filled in, or null.
// Missing positions are spread evenly between their neighbours, as CSS does.
export function parseLinear(text) {
  const m = /^\s*linear\((.*)\)\s*$/.exec(String(text));
  if (!m) return null;
  const pts = [];
  for (const part of m[1].split(',')) {
    const bits = part.trim().split(/\s+/);
    const y = Number(bits[0]);
    if (!Number.isFinite(y)) return null;
    const xs = bits.slice(1).map((b) => (/%$/.test(b) ? Number(b.slice(0, -1)) / 100 : NaN));
    if (xs.some((x) => !Number.isFinite(x))) return null;
    if (!xs.length) pts.push([null, y]); else for (const x of xs) pts.push([x, y]);
  }
  if (pts.length < 2) return null;
  if (pts[0][0] === null) pts[0][0] = 0;
  if (pts.at(-1)[0] === null) pts.at(-1)[0] = 1;
  for (let i = 1; i < pts.length; i++) if (pts[i][0] !== null) pts[i][0] = Math.max(pts[i][0], pts[i - 1][0]);
  for (let i = 1; i < pts.length; i++) {
    if (pts[i][0] !== null) continue;
    let j = i;
    while (pts[j][0] === null) j++;
    const a = pts[i - 1][0], step = (pts[j][0] - a) / (j - i + 1);
    for (let k = i; k < j; k++) pts[k][0] = a + step * (k - i + 1);
  }
  return pts;
}

// Easing function from linear() points.
export function linearEase(pts) {
  return (p) => {
    if (p <= pts[0][0]) return pts[0][1];
    for (let i = 1; i < pts.length; i++) {
      const [x1, y1] = pts[i];
      if (p <= x1) {
        const [x0, y0] = pts[i - 1];
        return x1 === x0 ? y1 : y0 + ((y1 - y0) * (p - x0)) / (x1 - x0);
      }
    }
    return pts.at(-1)[1];
  };
}

// Easing function for any easing text we use: cubic-bezier(), linear(), or null.
export function easeFrom(text) {
  const b = parseBezier(text);
  if (b) return bezier(b);
  const l = parseLinear(text);
  return l ? linearEase(l) : null;
}

// "0.15s" or "150ms" -> milliseconds. Unknown text -> 0.
export function toMs(text) {
  const m = /^\s*(-?[\d.]+(?:e-?\d+)?)(ms|s)\s*$/.exec(String(text));
  if (!m) return 0;
  return Number(m[1]) * (m[2] === 's' ? 1000 : 1);
}

// Value of a tween at elapsed/duration, given an easing function. Always lands exactly on `to`.
export function tweenAt(from, to, elapsed, duration, ease) {
  if (duration <= 0 || elapsed >= duration) return to;
  return from + (to - from) * ease(elapsed / duration);
}

// How far each kept item moved: Map(key -> {left, top}) before and after. Moves under `min` px are ignored.
export function flipDeltas(before, after, min = 0.5) {
  const out = new Map();
  for (const [key, now] of after) {
    const was = before.get(key);
    if (!was) continue;
    const dx = was.left - now.left, dy = was.top - now.top;
    if (Math.abs(dx) >= min || Math.abs(dy) >= min) out.set(key, { dx, dy });
  }
  return out;
}

// Keys that exist after but not before.
export const addedKeys = (before, after) => [...after.keys()].filter((k) => !before.has(k));
