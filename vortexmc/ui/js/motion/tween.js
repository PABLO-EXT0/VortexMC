// Number tweens. The text changes, nothing else does. A screen reader hears only the final value: the
// moving digits are aria-hidden and a visually hidden copy is updated once the tween lands.
import { h } from '../components/dom.js';
import { tweenAt } from './math.js';
import { tokens } from './tokens.js';

const state = new WeakMap();   // vis element -> { cur, raf }
const plain = (n) => String(Math.round(n));

// A number that tweens. Returns the wrapper; call setNumber(wrapper, value) to change it.
export function numberEl(value, { format = plain, className = 'num' } = {}) {
  const vis = h('span', { class: 'num-vis', 'aria-hidden': 'true' }, format(value));
  const sr = h('span', { class: 'sr-only' }, format(value));
  const el = h('span', { class: className }, vis, sr);
  state.set(el, { cur: value, raf: 0, format, vis, sr });
  return el;
}

export function setNumber(el, to, { immediate = false } = {}) {
  const s = state.get(el);
  if (!s) return;
  cancelAnimationFrame(s.raf);
  const from = s.cur;
  const land = () => { s.cur = to; s.raf = 0; s.vis.textContent = s.format(to); s.sr.textContent = s.format(to); };
  const t = tokens();
  if (immediate || t.off || from === to || !el.isConnected) { land(); return; }
  const start = performance.now();
  const step = (now) => {
    const v = tweenAt(from, to, now - start, t.d4, t.fn.standard);
    if (v === to) { land(); return; }
    s.cur = v;
    s.vis.textContent = s.format(v);
    s.raf = requestAnimationFrame(step);
  };
  s.raf = requestAnimationFrame(step);
}

export const currentNumber = (el) => state.get(el)?.cur;
