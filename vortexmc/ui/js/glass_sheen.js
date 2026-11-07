// Cursor-aware sheen on glass: one soft light over the surface under the pointer. A single element, moved by transform
// in one animation frame at a time, so a resting window does no work. Off for solid looks, Lite, reduced motion
// and reduced transparency.
import { h } from './components/dom.js';

const SURFACES = '.card:not(.content-card), .dialog, .sidebar, .topbar, .glass';
const light = h('i');
const sheen = h('div', { class: 'glass-sheen', 'aria-hidden': 'true' }, light);
const root = document.documentElement;
let host = null;
let frame = 0;
let x = 0;
let y = 0;

const allowed = () => root.dataset.surface === 'glass' && root.dataset.transparency !== 'reduced' && root.dataset.lite !== 'on' && root.dataset.motion !== 'reduced' && root.dataset.fx !== 'off'
  && root.dataset.fx !== 'off';   // fx (js/alive) already folds in the system's wish, the player's override and pointer_effects

// Nested cards are solid (never glass on glass), so the light belongs to the outermost surface.
function surfaceAt(target) {
  let found = target instanceof Element ? target.closest(SURFACES) : null;
  for (let up = found?.parentElement?.closest(SURFACES); up; up = up.parentElement?.closest(SURFACES)) found = up;
  return found;
}

function draw() {
  frame = 0;
  if (!host) return;
  const box = host.getBoundingClientRect();
  light.style.transform = `translate(${x - box.left}px, ${y - box.top}px)`;
}

function moveTo(next) {
  if (next === host) return;
  sheen.classList.remove('is-on');
  host?.classList.remove('has-sheen');
  host = next;
  if (!host) { sheen.remove(); return; }
  if (getComputedStyle(host).position === 'static') host.classList.add('has-sheen');
  host.append(sheen);
  sheen.classList.add('is-on');
}

export function initGlassSheen() {
  window.addEventListener('pointermove', (e) => {
    if (!allowed()) { moveTo(null); return; }
    x = e.clientX; y = e.clientY;
    moveTo(surfaceAt(e.target));
    if (host && !frame) frame = requestAnimationFrame(draw);
  }, { passive: true });
  document.addEventListener('pointerleave', () => moveTo(null));
}
