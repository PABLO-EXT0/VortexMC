// The ambient layer: one fixed layer behind the app (alive.css .ambient), one loop. It paints three slow lights, the
// cursor spotlight and optional particles, and feeds the frame-rate guard. Cost control, measured on software
// rendering (the worst case):
// - the lights are painted on a tiny canvas (160 px wide) that css stretches to the window, so the compositor does the
//   scaling and a repaint touches about 20,000 pixels; they move so slowly that 8 fps is enough;
// - particles get their own half-resolution canvas, created only when particles are on, and only the squares that
//   moved are cleared; 24 fps;
// - a moving spotlight raises the lights to 30 fps until it settles; still mode paints once and stops;
// - with nobody touching the app for IDLE_MS, the loop leaves requestAnimationFrame and wakes on a timer (8 times a
//   second for the lights, 24 with particles), so an idle window does not produce 60 frames a second. The frame-rate guard
//   measures only while the loop runs every frame (that is when the app is in use and jank would show);
// - nothing runs while the window is hidden, unfocused or on battery saver.
import { CRITICAL, atRest, stepSpring } from '../motion/spring.js';
import { LIGHTS, createField, lightAt, particleWant, KINDS } from './scene.js';
import { budget } from './budget.js';
import { createFpsGuard } from './fps.js';
import { readNumber, readTokens, rgba } from './color.js';

const LIGHT_W = 160;          // the light canvas's width in pixels; height follows the window's shape
const DOT_SCALE = 2;          // particle canvas: css pixels per canvas pixel
const MAX_DOT_W = 1200;
const LIGHT_MS = 1000 / 8;
const FAST_MS = 1000 / 30;
const DOTS_MS = 1000 / 24;   // particles drift a few pixels a second: 24 fps reads as smooth
const IDLE_MS = 6000;
const TOKENS = ['--ambient-a', '--ambient-b', '--ambient-c', '--ambient-spot', '--particle-ember', '--particle-dust', '--particle-snow'];

const layer = (cls) => { const c = document.createElement('canvas'); c.className = cls; return c; };

export function createAmbient({ onSlow } = {}) {
  const host = document.createElement('div');
  host.className = 'ambient';
  host.setAttribute('aria-hidden', 'true');
  const light = layer('ambient-light');
  const lg = light.getContext('2d');
  host.append(light);
  document.body.prepend(host);
  let dots = null, dg = null;
  const guard = createFpsGuard();
  let flags = { particles: 'off', parallax: false, spotlight: false, still: false, guard: false };
  let colors = {}, strength = 0;
  let dw = 0, dh = 0, cssW = 0, cssH = 0, field = null;
  let raf = 0, timer = 0, busyUntil = 0, active = false, last = 0, lastLight = 0, lastDots = 0, clock = 0, painted = false;
  const sx = { x: 0, v: 0 }, sy = { x: 0, v: 0 };   // cursor, -1..1, sprung
  let tx = 0, ty = 0, pointerSeen = false;

  function readColors() {
    colors = readTokens(TOKENS);
    strength = Math.max(0, Math.min(1, readNumber('--ambient-strength') ?? 0.5));
  }

  function size() {
    cssW = window.innerWidth; cssH = window.innerHeight;
    light.width = LIGHT_W;
    light.height = Math.max(16, Math.round((LIGHT_W * cssH) / Math.max(1, cssW)));
    dw = Math.max(32, Math.min(MAX_DOT_W, Math.round(cssW / DOT_SCALE)));
    dh = Math.max(32, Math.round((dw * cssH) / Math.max(1, cssW)));
    if (dots) { dots.width = dw; dots.height = dh; }
    claim();
  }

  function claim() {
    const kind = flags.particles;
    if (kind === 'off' || !KINDS[kind]) {
      budget.release('ambient');
      field = null;
      dots?.remove(); dots = dg = null;
      return;
    }
    if (!dots) { dots = layer('ambient-dots'); dots.width = dw; dots.height = dh; dg = dots.getContext('2d'); host.append(dots); }
    if (!field || field.kind !== kind) { field = createField(kind); dg.clearRect(0, 0, dw, dh); }
    const n = budget.claim('ambient', particleWant(kind, cssW, cssH), { priority: 0, onChange: (got) => field?.resize(dw, dh, got) });
    field.resize(dw, dh, n);
  }

  function paintLights() {
    const bw = light.width, bh = light.height, big = Math.max(bw, bh);
    lg.clearRect(0, 0, bw, bh);
    if (strength > 0) {
      for (const L of LIGHTS) {
        const c = colors[L.color];
        if (!c) continue;
        const p = lightAt(L, clock, flags.parallax ? sx.x : 0, flags.parallax ? sy.x : 0);
        const grad = lg.createRadialGradient(p.x * bw, p.y * bh, 0, p.x * bw, p.y * bh, p.r * big);
        grad.addColorStop(0, rgba(c, strength));
        grad.addColorStop(1, rgba(c, 0));
        lg.fillStyle = grad;
        lg.fillRect(0, 0, bw, bh);
      }
    }
    const spot = colors['--ambient-spot'];
    if (flags.spotlight && pointerSeen && spot && strength > 0) {   // a theme without ambient light (AMOLED) stays black
      const x = ((sx.x + 1) / 2) * bw, y = ((sy.x + 1) / 2) * bh, r = 0.28 * big;
      const grad = lg.createRadialGradient(x, y, 0, x, y, r);
      grad.addColorStop(0, rgba(spot, 1));
      grad.addColorStop(1, rgba(spot, 0));
      lg.fillStyle = grad;
      lg.fillRect(0, 0, bw, bh);
    }
    if (!painted) {
      painted = true;
      host.classList.add('is-on');
      document.documentElement.dataset.ambient = 'on';
    }
  }

  function paintDots(dt) {
    if (!field || !dg) return;
    const c = colors[KINDS[field.kind].color];
    field.clear(dg);
    field.step(dt);
    if (c && c[3] > 0) field.draw(dg, rgba(c, 1));
  }

  const schedule = () => { if (!raf) raf = requestAnimationFrame(frame); };   // never two loops
  const stopLoop = () => { cancelAnimationFrame(raf); clearTimeout(timer); raf = 0; timer = 0; };

  function frame(now) {
    raf = 0;
    if (!active || flags.still) return;
    const moving = !atRest(sx, tx, 0.001) || !atRest(sy, ty, 0.001);
    const everyFrame = moving || now < busyUntil;
    // Stepping down reconfigures this engine, so it happens after the frame, not inside it.
    if (everyFrame && flags.guard && guard.tick(now)) setTimeout(() => onSlow?.(), 0);
    const dt = Math.min(0.1, (now - last) / 1000 || 1 / 60);
    last = now;
    if (moving) { stepSpring(sx, tx, dt, CRITICAL); stepSpring(sy, ty, dt, CRITICAL); }
    clock += dt;
    if (now - lastLight >= (moving ? FAST_MS : LIGHT_MS) - 1) { lastLight = now; paintLights(); }
    if (field && now - lastDots >= DOTS_MS - 1) { paintDots(Math.min(0.1, (now - lastDots) / 1000)); lastDots = now; }
    if (everyFrame) schedule();
    else timer = setTimeout(() => { timer = 0; schedule(); }, field ? DOTS_MS : LIGHT_MS);
  }

  // Someone is using the app: run every frame (and measure) for a while.
  const wake = () => {
    const now = performance.now();
    const asleep = now >= busyUntil;
    busyUntil = now + IDLE_MS;
    if (asleep && active && !flags.still) { guard.reset(now); if (timer) { clearTimeout(timer); timer = 0; schedule(); } }
  };

  function run() {
    stopLoop();
    if (!active) return;
    if (flags.still) { paintLights(); dg?.clearRect(0, 0, dw, dh); return; }
    last = performance.now(); lastLight = 0; lastDots = last; busyUntil = last + IDLE_MS;
    guard.reset(last);
    schedule();
  }

  const onMove = (e) => {
    wake();
    if (!flags.parallax) return;
    pointerSeen = true;
    tx = (e.clientX / Math.max(1, cssW)) * 2 - 1;
    ty = (e.clientY / Math.max(1, cssH)) * 2 - 1;
  };
  let resizeRaf = 0;
  const onResize = () => { cancelAnimationFrame(resizeRaf); resizeRaf = requestAnimationFrame(() => { size(); if (active) paintLights(); }); };
  window.addEventListener('pointermove', onMove, { passive: true });
  window.addEventListener('resize', onResize);
  for (const type of ['keydown', 'wheel', 'pointerdown']) window.addEventListener(type, wake, { passive: true, capture: true });
  window.addEventListener('hashchange', wake);
  readColors();
  size();

  return {
    el: host,
    configure(next, on) {
      const kindChanged = next.particles !== flags.particles;
      flags = { ...next };
      if (!flags.parallax) { tx = ty = 0; }
      if (kindChanged) claim();
      active = on;
      run();
    },
    setActive(on) { if (on !== active) { active = on; run(); } },
    // Theme, accent, tint or preset changed: read the colors again and repaint the lights.
    refresh() { readColors(); if (active) paintLights(); },
    status: () => ({ fps: guard.fps, running: Boolean(raf || timer), active, still: flags.still, particles: field?.count ?? 0, kind: flags.particles, budget: budget.used }),
    dispose() {
      stopLoop(); cancelAnimationFrame(resizeRaf); active = false;
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('resize', onResize);
      for (const type of ['keydown', 'wheel', 'pointerdown']) window.removeEventListener(type, wake, { capture: true });
      window.removeEventListener('hashchange', wake);
      budget.release('ambient');
      host.remove();
      delete document.documentElement.dataset.ambient;
    },
  };
}
