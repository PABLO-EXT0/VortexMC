// The 3D player, drawn on the CPU into a 2D canvas (soft_raster.js), the way the old launcher did it: no WebGL, so
// it never comes out blank, black or frozen on a machine whose GPU or webview does not cooperate. It is always alive:
// it walks in place, the head turns toward the cursor anywhere in the window (the body follows late), drag turns it
// with inertia, click waves, double click holds a pose. 30 fps idle, 60 while you interact, nothing while hidden.
// Slow frames step the resolution down (tiers); anything that throws calls onLost and the caller shows the flat figure.
import { lookSettled, newLook, stepLook } from './look.js';
import { newActs, waveEnvelope, WAVE_MS } from './gestures.js';
import { buildFaces, drawFrame, matrix, newBuffer, readTexture } from './soft_raster.js';

const { rx, ry, rz, mul } = matrix;
const FAST_MS = 1000 / 60;
const IDLE_MS = 1000 / 30;
const BUSY_FOR_MS = 3000;
const WALK_SPEED = 0.0032;          // radians of stride per ms: one full step about every two seconds
const SWING = 0.5;
const PITCH = -0.14;                // camera a little above the eyes, so the top of the head shows
const SLOW_MS = 14;                 // average frame cost above this: one tier down
const FAST_ENOUGH_MS = 5;           // well below it on a good machine: one tier up
const SAMPLE = 20;

// Rendered pixels per CSS pixel by tier. Every pixel is drawn in JavaScript, so this is the cost knob.
export const TIERS = ['high', 'normal', 'low'];
export const renderScale = (dpr = 1, tier = 'normal') => {
  const d = dpr || 1;
  if (tier === 'low') return Math.min(1, d);
  if (tier === 'normal') return Math.min(1.5, d);
  return Math.min(2, Math.max(1.25, d));
};

const rimOf = (accent) => {
  const m = /^#([0-9a-f]{6})$/i.exec(String(accent ?? '').trim());
  if (!m) return [1, 1, 1];
  const n = parseInt(m[1], 16);
  return [(n >> 16 & 255) / 255, (n >> 8 & 255) / 255, (n & 255) / 255];
};
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const clamp = (n, lo, hi) => Math.max(lo, Math.min(hi, n));

export async function createModel({ width, height, skin, variant, accent, cape = null, startYaw = 0, zoom = 0.9, lift = 0, onLost, onQuality, onPainted }) {
  const cb = { onLost, onQuality, onPainted };   // swapped by configure() when the shared model moves to another page
  const canvas = document.createElement('canvas');
  canvas.className = 'soft-figure';
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('The player model could not get a canvas');
  const buf = newBuffer(ctx);
  let slim = variant === 'slim';
  let skinTex = readTexture(skin);
  let capeTex = cape ? readTexture(cape) : null;
  let faces = buildFaces(skinTex, slim, capeTex);

  let cssW = width; let cssH = height;
  let tier = 'normal';
  let fit = clamp(zoom * 1.06, 0.5, 0.95);
  let liftPx = -lift;
  let rim = rimOf(accent);
  const size = () => {
    const r = renderScale(window.devicePixelRatio, tier);
    const w = Math.max(2, Math.round(cssW * r)); const h = Math.max(2, Math.round(cssH * r));
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
    buf.size(w, h);
  };
  size();

  // Pose state.
  let yaw = startYaw; let spin = 0;            // drag yaw and its inertia (radians per ms)
  let tilt = PITCH;
  let phase = 0;
  let want = { yaw: 0, pitch: 0 };
  const look = newLook();
  const acts = newActs();

  const pose = () => {
    const now = performance.now();
    const sw = Math.sin(phase) * SWING;
    const p = acts.poseAmount;
    const bones = {
      head: mul(ry(clamp(look.yaw.x - look.body.x, -1.2, 1.2)), rx(-look.pitch.x)),
      armR: mul(rz(0.04 + 0.18 * p), rx(sw)),
      armL: mul(rz(-0.04 - 0.5 * p), rx(-sw * (1 - p) + 0.2 * p)),
      legR: rx(-sw), legL: rx(sw),
      cape: rx(-(0.12 + Math.abs(sw) * 0.12)),
    };
    if (acts.wave) {
      const t = (now - acts.wave) / WAVE_MS;
      if (t >= 1) acts.wave = 0;
      else {
        const e = waveEnvelope(t);
        bones.armR = mul(rz((0.04 + 0.18 * p) * (1 - e) + (Math.PI * 0.86 + Math.sin(t * 22) * 0.2) * e), rx(sw * (1 - e)));
      }
    }
    return { yaw: yaw + look.body.x, pitch: tilt, bones, fit, lift: liftPx, rim };
  };

  let active = true; let lost = false; let disposed = false; let painted = false;
  let raf = 0; let last = 0; let busyUntil = 0; let stepped = performance.now();
  let costSum = 0; let costN = 0;
  const measure = (ms) => {
    costSum += ms; costN += 1;
    if (costN < SAMPLE) return;
    const avg = costSum / costN; costSum = 0; costN = 0;
    const i = TIERS.indexOf(tier);
    const next = avg > SLOW_MS && i < TIERS.length - 1 ? TIERS[i + 1] : avg < FAST_ENOUGH_MS && i > 0 && tier !== 'low' ? TIERS[i - 1] : tier;
    if (next !== tier) { tier = next; size(); cb.onQuality?.(tier); }
  };
  const render = () => {
    const t0 = performance.now();
    drawFrame(buf, faces, slim, pose());
    ctx.putImageData(buf.img, 0, 0);
    if (!painted) { painted = true; cb.onPainted?.(); }
    return performance.now() - t0;
  };
  const frame = (now) => {
    raf = 0;
    if (!active || lost || disposed) return;
    if (document.hidden || !canvas.isConnected) { raf = requestAnimationFrame(frame); return; }   // keep the clock, skip the cost
    if (now - last < (now < busyUntil ? FAST_MS : IDLE_MS) - 1) { raf = requestAnimationFrame(frame); return; }
    const dt = Math.min(50, now - (last || now)); last = now;
    phase += dt * WALK_SPEED;
    if (!drag && Math.abs(spin) > 1e-5) { yaw += spin * dt; spin *= Math.pow(0.994, dt); }
    look.tyaw = clamp(wrap(want.yaw - yaw), -1.4, 1.4);
    look.tpitch = want.pitch;
    stepLook(look, Math.min(0.1, (now - stepped) / 1000)); stepped = now;
    acts.poseAmount += ((acts.pose ? 1 : 0) - acts.poseAmount) * Math.min(1, dt * 0.01);
    try { measure(render()); } catch (e) { lost = true; cb.onLost?.(e); return; }
    raf = requestAnimationFrame(frame);
  };
  const run = () => { if (!raf && active && !lost && !disposed) { stepped = performance.now(); raf = requestAnimationFrame(frame); } };
  const wake = (ms = BUSY_FOR_MS) => { busyUntil = Math.max(busyUntil, performance.now() + ms); run(); };

  // Drag to turn (and tilt a little); the turn keeps going and slows down after you let go.
  let drag = null;
  const down = (e) => {
    if (e.button !== undefined && e.button !== 0) return;
    drag = { x: e.clientX, y: e.clientY, t: performance.now() }; spin = 0;
    try { canvas.setPointerCapture(e.pointerId); } catch { /* not capturable: plain moves still work */ }
    wake();
  };
  const move = (e) => {
    if (!drag) return;
    const now = performance.now(); const dx = e.clientX - drag.x;
    yaw += dx * 0.012;
    tilt = clamp(tilt - (e.clientY - drag.y) * 0.004, -0.45, 0.2);
    spin = (dx * 0.012) / Math.max(8, now - drag.t);
    drag = { x: e.clientX, y: e.clientY, t: now };
    wake();
  };
  const up = () => { if (!drag) return; if (performance.now() - drag.t > 80) spin = 0; drag = null; wake(); };
  canvas.addEventListener('pointerdown', down);
  canvas.addEventListener('pointermove', move);
  for (const ev of ['pointerup', 'pointercancel', 'lostpointercapture']) canvas.addEventListener(ev, up);

  try { render(); } catch (e) { throw e instanceof Error ? e : new Error(String(e)); }
  cb.onQuality?.(tier);
  run();

  return {
    canvas,
    el: canvas,
    get tier() { return tier; },
    get lost() { return lost; },
    /** Point the shared model at a new host page: new callbacks, rim colour, framing and pose. */
    configure(next) {
      Object.assign(cb, { onLost: next.onLost, onQuality: next.onQuality, onPainted: next.onPainted });
      if (next.accent) rim = rimOf(next.accent);
      if (next.zoom) fit = clamp(next.zoom * 1.06, 0.5, 0.95);
      if (typeof next.startYaw === 'number') { yaw = next.startYaw; spin = 0; tilt = PITCH; }
      if (typeof next.lift === 'number') liftPx = -next.lift;
      painted = false;
      cb.onQuality?.(tier);
    },
    /** yaw, pitch in radians: the direction of the cursor seen from the figure's eyes. */
    lookAt(y, p) { want = { yaw: y, pitch: p }; if (!lookSettled(look) || y || p) wake(); },
    poke() { wake(); },
    wave() { acts.wave = performance.now(); wake(2400); },
    togglePose() { acts.pose = !acts.pose; wake(1600); },
    async setCape(image) {
      if (lost || disposed) return;
      capeTex = image ? readTexture(image) : null;
      faces = buildFaces(skinTex, slim, capeTex);
      wake(600);
    },
    turn(radians) { yaw += radians; spin = 0; wake(); },
    async setSkin(image, kind) {
      if (lost || disposed) return;
      skinTex = readTexture(image); slim = kind === 'slim';
      faces = buildFaces(skinTex, slim, capeTex);
      wake();
    },
    resize(w, h) {
      if (lost || disposed || w < 2 || h < 2) return;
      cssW = w; cssH = h; size();
      try { render(); } catch (e) { lost = true; cb.onLost?.(e); return; }
      wake(600);
    },
    /** Paused while hidden; on return it draws at once and walks on. */
    setActive(on) {
      if (disposed || lost) return;
      active = on;
      if (!on) { cancelAnimationFrame(raf); raf = 0; drag = null; return; }
      try { render(); } catch (e) { lost = true; cb.onLost?.(e); return; }
      last = 0; wake();
    },
    dispose() {
      disposed = true; cancelAnimationFrame(raf); raf = 0;
      canvas.removeEventListener('pointerdown', down);
      canvas.removeEventListener('pointermove', move);
      for (const ev of ['pointerup', 'pointercancel', 'lostpointercapture']) canvas.removeEventListener(ev, up);
    },
  };
}
