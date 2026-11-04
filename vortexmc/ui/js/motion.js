// The motion system's public surface. Pages and components import from here, never from motion/*.
// Rules: only transform and opacity move; durations and easings come from css/motion.css tokens;
// everything is interruptible; reduced motion (setting or OS) turns every effect into an instant change.
export { tokens, motionOff, settle } from './motion/tokens.js';
export { flip, removeItem, enterItem, stagger } from './motion/flip.js';
export { numberEl, setNumber, currentNumber } from './motion/tween.js';
export { loadingGate, LOADING_DELAY_MS, LOADING_MIN_MS } from './motion/loading.js';
import { settle } from './motion/tokens.js';

// Cross-fade a small region (a button label, a badge): the new content rises in, nothing else moves.
export function swapContent(el, ...nodes) {
  el.replaceChildren(...nodes);
  el.classList.remove('is-swapped');
  void el.offsetWidth;   // restart the animation if it is already running
  el.classList.add('is-swapped');
}

// Plays a one-shot css animation class (see motion.css) and cleans up. Resolves when it ends.
export async function pulse(el, cls) {
  el.classList.remove(cls);
  void el.offsetWidth;
  el.classList.add(cls);
  await settle(el);
  el.classList.remove(cls);
}
