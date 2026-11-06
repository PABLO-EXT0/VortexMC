// Tooltips: shown on hover and keyboard focus after a short wait (--tip-delay), one at a time, kept on screen and
// flipped below the control when there is no room above. Moving from one tooltip to the next shows the next at once
// (warm), so scanning a toolbar is not slow. The bubble is out of layout (position: fixed), so it never widens a page.
import { h } from './dom.js';

const EDGE = 8;        // px kept free between a tooltip and the window edge
const GAP = 8;         // px between the control and its tooltip
const WARM_MS = 600;   // after one hides, the next shows without waiting for this long
let tipId = 0;
let shown = null;      // { bubble, control, hide }
let warmUntil = 0;

function position(control, bubble) {
  bubble.style.left = '0px'; bubble.style.top = '0px';
  const r = control.getBoundingClientRect(), b = bubble.getBoundingClientRect();
  const vw = document.documentElement.clientWidth;
  let top = r.top - b.height - GAP;
  const below = top < EDGE;
  if (below) top = r.bottom + GAP;
  const left = Math.max(EDGE, Math.min(r.left + r.width / 2 - b.width / 2, vw - b.width - EDGE));
  bubble.style.left = `${Math.round(left)}px`;
  bubble.style.top = `${Math.round(top)}px`;
  bubble.classList.toggle('is-below', below);
}

// Wraps a control with a tooltip. The control keeps its own label; the tip is its description.
export function tooltip(control, text) {
  const id = `tip-${++tipId}`;
  control.setAttribute('aria-describedby', id);
  const bubble = h('span', { class: 'tip-text', id, role: 'tooltip' }, text);
  const wrap = h('span', { class: 'tip' }, control, bubble);
  const hide = () => {
    if (!bubble.classList.contains('is-shown')) return;
    bubble.classList.remove('is-shown', 'is-warm');
    if (shown?.bubble === bubble) { shown = null; warmUntil = performance.now() + WARM_MS; }
  };
  const show = () => {
    if (shown && shown.bubble !== bubble) { shown.hide(); warmUntil = performance.now() + WARM_MS; }
    bubble.classList.toggle('is-warm', performance.now() < warmUntil);
    bubble.classList.add('is-shown');
    shown = { bubble, control, hide };
    position(control, bubble);
  };
  wrap.addEventListener('pointerenter', (e) => { if (e.pointerType !== 'touch') show(); });
  wrap.addEventListener('pointerleave', () => { if (!wrap.contains(document.activeElement) || !control.matches(':focus-visible')) hide(); });
  wrap.addEventListener('focusin', () => { if (control.matches(':focus-visible')) show(); });
  wrap.addEventListener('focusout', hide);
  wrap.addEventListener('pointerdown', hide);
  wrap.addEventListener('keydown', (e) => { if (e.key === 'Escape' && bubble.classList.contains('is-shown')) { e.stopPropagation(); hide(); } });
  return wrap;
}

// Scrolling moves the control away from its tooltip: hide it.
document.addEventListener('scroll', (e) => { if (shown && e.target instanceof Node && e.target.contains(shown.control)) shown.hide(); }, true);
