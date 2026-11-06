// What the ambient canvas paints: three slow lights (the accent and two deep-water tones), optional particles, and the
// cursor spotlight. Motion is pure math of time, so a paused canvas resumes where it stopped and node can test it.

// Each light drifts on a slow Lissajous path (periods of 70 to 130 s) and breathes a little. Fixed, not random:
// the room looks the same every time the launcher opens.
export const LIGHTS = [
  { color: '--ambient-a', x: 0.14, y: 0.1, ax: 0.1, ay: 0.08, px: 97, py: 131, r: 0.62, pr: 53, phase: 0 },
  { color: '--ambient-b', x: 0.88, y: 0.2, ax: 0.08, ay: 0.12, px: 113, py: 79, r: 0.58, pr: 61, phase: 1.7 },
  { color: '--ambient-c', x: 0.7, y: 1.02, ax: 0.14, ay: 0.06, px: 71, py: 103, r: 0.66, pr: 47, phase: 3.1 },
];
const TAU = Math.PI * 2;

// Where a light is at time t (seconds), in 0-1 of the canvas, shifted by the cursor (px, py in -1..1) and how big it is
// (radius as a share of the larger side).
export function lightAt(L, t, px = 0, py = 0) {
  return {
    x: L.x + L.ax * Math.sin((TAU * t) / L.px + L.phase) - px * 0.025,
    y: L.y + L.ay * Math.cos((TAU * t) / L.py + L.phase) - py * 0.02,
    r: L.r * (1 + 0.06 * Math.sin((TAU * t) / L.pr + L.phase)),
  };
}

// Particles. Sizes and speeds are in canvas pixels (the canvas is half the window's resolution).
export const KINDS = {
  embers: { density: 30, size: [1, 2.4], vy: [-26, -9], drift: 9, alpha: [0.35, 0.85], sway: 0.8, color: '--particle-ember' },
  dust: { density: 34, size: [1, 1.8], vy: [-4, 4], drift: 7, alpha: [0.12, 0.35], sway: 0.4, color: '--particle-dust' },
  snow: { density: 40, size: [1, 2.2], vy: [8, 20], drift: 8, alpha: [0.2, 0.6], sway: 0.6, color: '--particle-snow' },
};

// How many particles a window of w x h css pixels wants (the budget may grant fewer).
export const particleWant = (kind, w, h) => (KINDS[kind] ? Math.round(KINDS[kind].density * Math.max(0.6, Math.min(1.6, (w * h) / (1280 * 800)))) : 0);

export function createField(kind, random = Math.random) {
  const cfg = KINDS[kind];
  let w = 1, h = 1, items = [];
  const rnd = (a, b) => a + random() * (b - a);
  const spawn = (anywhere) => ({
    x: rnd(0, w), y: anywhere ? rnd(0, h) : (cfg.vy[0] < 0 ? h + 4 : cfg.vy[1] > 0 ? -4 : rnd(0, h)),
    s: rnd(...cfg.size), vy: rnd(...cfg.vy), ph: rnd(0, TAU), a: rnd(...cfg.alpha),
  });
  return {
    kind,
    get count() { return items.length; },
    resize(nw, nh, n) {
      const sx = nw / w, sy = nh / h;
      w = nw; h = nh;
      for (const p of items) { p.x *= sx; p.y *= sy; }
      while (items.length > n) items.pop();
      while (items.length < n) items.push(spawn(true));
    },
    step(dt) {
      for (const p of items) {
        p.y += p.vy * dt;
        p.ph += cfg.sway * dt;
        p.x += Math.sin(p.ph) * cfg.drift * dt;
        if (p.y < -6 || p.y > h + 6 || p.x < -6 || p.x > w + 6) Object.assign(p, spawn(false));
      }
    },
    // Clears only where particles were drawn (each square plus a pixel of edge), not the whole canvas.
    clear(g) {
      for (const p of items) g.clearRect(Math.floor(p.x) - 1, Math.floor(p.y) - 1, Math.ceil(p.s) + 3, Math.ceil(p.s) + 3);
    },
    draw(g, fill) {
      g.fillStyle = fill;
      for (const p of items) {
        g.globalAlpha = p.a;
        g.fillRect(p.x, p.y, p.s, p.s);
      }
      g.globalAlpha = 1;
    },
  };
}
