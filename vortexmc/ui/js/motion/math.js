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
