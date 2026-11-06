// Springs. Pure: no DOM, so node can test them. One spring gives the whole UI its personality ("buoyant", P0):
// stiffness 576, damping 35, mass 1. It is used twice: sampled into the CSS `linear()` easing --ease-spring
// (css/motion.css holds the printed curve, a test keeps it equal to springCurve()), and stepped frame by frame for
// things that follow the pointer (magnetic pull, tilt, the ambient spotlight), so a pointer move is interruptible.
export const SPRING = Object.freeze({ k: 576, c: 35, m: 1 });

// Position of a spring released at 0 with target 1, t seconds later. Closed form, under-damped or critical.
export function springAt(t, { k, c, m } = SPRING) {
  const w0 = Math.sqrt(k / m);
  const z = c / (2 * Math.sqrt(k * m));
  if (t <= 0) return 0;
  if (z >= 1) return 1 - Math.exp(-w0 * t) * (1 + w0 * t);   // critically damped (or slower): no overshoot
  const wd = w0 * Math.sqrt(1 - z * z);
  return 1 - Math.exp(-z * w0 * t) * (Math.cos(wd * t) + (z * w0 / wd) * Math.sin(wd * t));
}

// Seconds until the spring stays within `eps` of its target.
export function settleTime(spring = SPRING, eps = 0.001) {
  let last = 0;
  for (let t = 0; t < 4; t += 0.001) if (Math.abs(1 - springAt(t, spring)) > eps) last = t;
  return Math.ceil(last * 1000) / 1000;
}

export function overshoot(spring = SPRING) {
  const end = settleTime(spring);
  let peak = 0;
  for (let t = 0; t <= end; t += 0.0005) peak = Math.max(peak, springAt(t, spring));
  return Math.max(0, peak - 1);
}

// The spring as a CSS easing: `linear(0, 0.0461, ..., 1)`, evenly spaced samples over the settle time. Engines without
// linear() keep the cubic-bezier fallback in motion.css.
export function springCurve(spring = SPRING, points = 32) {
  const end = settleTime(spring);
  const out = [];
  for (let i = 0; i <= points; i++) {
    const v = i === points ? 1 : springAt((end * i) / points, spring);
    out.push(String(Math.round(v * 10000) / 10000));
  }
  return `linear(${out.join(', ')})`;
}

// One step of a moving spring toward `target` (semi-implicit Euler, stable at the frame rates we see). `s` is {x, v}
// and is changed in place. A long frame (a tab that slept) is cut into small steps instead of exploding.
export function stepSpring(s, target, dt, { k, c, m } = SPRING) {
  let left = Math.min(dt, 0.25);
  while (left > 0) {
    const h = Math.min(left, 1 / 120);
    const a = (-k * (s.x - target) - c * s.v) / m;
    s.v += a * h;
    s.x += s.v * h;
    left -= h;
  }
  return s;
}

export const atRest = (s, target, eps = 0.01) => Math.abs(s.x - target) < eps && Math.abs(s.v) < eps * 10;

// A pointer-follower should not wobble: same stiffness, damping raised to critical. Used for tilt and the spotlight.
export const CRITICAL = Object.freeze({ k: SPRING.k, c: 2 * Math.sqrt(SPRING.k * SPRING.m), m: SPRING.m });
