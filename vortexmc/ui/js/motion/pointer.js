// Pointer effects, app-wide through one listener: magnetic pull on primary buttons (max --magnet-max), 3D tilt with a
// glare on [data-tilt] cards (max --tilt-max), and the sheen band on primary buttons. Each moving thing is a spring
// (motion/spring.js), stepped in one rAF loop that runs only while something is still moving.
// html[data-fx="off"] (set by js/alive) turns all of it off: Lite, reduced motion, a touch screen, auto-degrade step 2.
import { CRITICAL, SPRING, atRest, stepSpring } from './spring.js';

const MAGNET = '.btn-primary:not(:disabled, [aria-busy="true"]), [data-magnetic]:not(:disabled)';
const TILT = '[data-tilt]';
const root = document.documentElement;
const active = new Map();          // element -> state
let raf = 0, last = 0, size = null;

const fxOn = () => root.dataset.fx !== 'off';

// Pixel and degree limits come from css tokens, read once (and again if the theme changes zoom or density).
function limits() {
  if (size) return size;
  const cs = getComputedStyle(root);
  const px = (name, dflt) => parseFloat(cs.getPropertyValue(name)) || dflt;
  size = { magnet: px('--magnet-max', 4), tilt: px('--tilt-max', 4), depth: px('--tilt-depth', 900), lift: px('--space-1', 4) / 2 };
  return size;
}

function stateFor(el, kind) {
  let s = active.get(el);
  if (s) return s;
  s = { kind, x: { x: 0, v: 0 }, y: { x: 0, v: 0 }, lift: { x: 0, v: 0 }, gx: { x: 0.5, v: 0 }, gy: { x: 0.5, v: 0 }, tx: 0, ty: 0, tl: 0, tgx: 0.5, tgy: 0.5, glare: null };
  if (kind === 'tilt') {
    s.glare = el.querySelector(':scope > .tilt-glare') ?? el.appendChild(Object.assign(document.createElement('span'), { className: 'tilt-glare' }));
    s.glare.setAttribute('aria-hidden', 'true');
    if (!s.glare.firstChild) s.glare.append(document.createElement('i'));
    el.classList.add('is-tilting');
  }
  el.style.willChange = 'transform';
  active.set(el, s);
  return s;
}

function paint(el, s) {
  const L = limits();
  if (s.kind === 'magnet') {
    el.style.translate = `${s.x.x.toFixed(2)}px ${s.y.x.toFixed(2)}px`;
    return;
  }
  const rx = (-s.y.x * L.tilt).toFixed(2), ry = (s.x.x * L.tilt).toFixed(2);
  el.style.transform = `perspective(${L.depth}px) rotateX(${rx}deg) rotateY(${ry}deg) translateY(${(-s.lift.x * L.lift).toFixed(2)}px)`;
  const r = el.getBoundingClientRect();
  s.glare.firstChild.style.transform = `translate(${(s.gx.x * r.width).toFixed(1)}px, ${(s.gy.x * r.height).toFixed(1)}px)`;
}

function release(el, s) {
  active.delete(el);
  el.style.willChange = '';
  if (s.kind === 'magnet') el.style.translate = '';
  else { el.style.transform = ''; el.classList.remove('is-tilting'); }
}

function frame(now) {
  raf = 0;
  const dt = Math.min(0.05, (now - last) / 1000 || 1 / 60);
  last = now;
  for (const [el, s] of active) {
    if (!el.isConnected) { release(el, s); continue; }
    // Following the pointer is critically damped (never past the limit); letting go springs back with the house bounce.
    const feel = s.kind === 'magnet' && s.tx === 0 && s.ty === 0 ? SPRING : CRITICAL;
    stepSpring(s.x, s.tx, dt, feel); stepSpring(s.y, s.ty, dt, feel); stepSpring(s.lift, s.tl, dt, CRITICAL);
    stepSpring(s.gx, s.tgx, dt, CRITICAL); stepSpring(s.gy, s.tgy, dt, CRITICAL);
    const still = atRest(s.x, s.tx, 0.002) && atRest(s.y, s.ty, 0.002) && atRest(s.lift, s.tl, 0.002);
    if (still && s.tx === 0 && s.ty === 0 && s.tl === 0) { release(el, s); continue; }
    paint(el, s);
  }
  if (active.size) raf = requestAnimationFrame(frame);
}
const kick = () => { if (!raf) { last = performance.now(); raf = requestAnimationFrame(frame); } };

function aim(el, kind, e) {
  const r = el.getBoundingClientRect();
  if (!r.width || !r.height) return;
  const nx = Math.max(-1, Math.min(1, ((e.clientX - r.left) / r.width) * 2 - 1));
  const ny = Math.max(-1, Math.min(1, ((e.clientY - r.top) / r.height) * 2 - 1));
  const s = stateFor(el, kind);
  if (kind === 'magnet') {
    const m = limits().magnet, len = Math.hypot(nx, ny), k = len > 1 ? m / len : m;   // never further than --magnet-max
    s.tx = nx * k; s.ty = ny * k;
  }
  else { s.tx = nx; s.ty = ny; s.tl = 1; s.tgx = (nx + 1) / 2; s.tgy = (ny + 1) / 2; }
  kick();
}

function letGo(el) {
  const s = active.get(el);
  if (!s) return;
  s.tx = 0; s.ty = 0; s.tl = 0;
  kick();
}

let hotMagnet = null, hotTilt = null;
function onMove(e) {
  if (e.pointerType !== 'mouse' && e.pointerType !== 'pen') return;
  const on = fxOn();
  const magnet = on ? e.target.closest?.(MAGNET) : null;
  const tilt = on ? e.target.closest?.(TILT) : null;
  if (hotMagnet && hotMagnet !== magnet) letGo(hotMagnet);
  if (hotTilt && hotTilt !== tilt) letGo(hotTilt);
  hotMagnet = magnet; hotTilt = tilt;
  if (magnet) { addSheen(magnet); aim(magnet, 'magnet', e); }
  if (tilt) aim(tilt, 'tilt', e);
}
function onLeave() {
  if (hotMagnet) letGo(hotMagnet);
  if (hotTilt) letGo(hotTilt);
  hotMagnet = hotTilt = null;
}

// The sheen band is a child of the button (its ::before and ::after are taken). Added on first hover, never twice.
export function addSheen(btn) {
  if (!btn.classList.contains('btn') || btn.querySelector(':scope > .btn-sheen')) return;
  const band = document.createElement('span');
  band.className = 'btn-sheen';
  band.setAttribute('aria-hidden', 'true');
  btn.prepend(band);
}

let started = false;
export function initPointerEffects() {
  if (started) return;
  started = true;
  document.addEventListener('pointermove', onMove, { passive: true });
  document.addEventListener('pointerover', (e) => { if (fxOn() && e.pointerType === 'mouse') { const b = e.target.closest?.('.btn-primary'); if (b) addSheen(b); } }, { passive: true });
  document.documentElement.addEventListener('pointerleave', onLeave);
  window.addEventListener('blur', onLeave);
  new MutationObserver(() => {
    size = null;
    if (!fxOn()) { for (const [el, s] of active) release(el, s); hotMagnet = hotTilt = null; }
  }).observe(root, { attributes: true, attributeFilter: ['data-fx', 'data-density', 'style'] });
}

export const pointerEffectsActive = () => active.size;
