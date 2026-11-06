// The motion system's public surface. Pages and components import from here, never from motion/*.
// Rules: only transform and opacity move; durations and easings come from css/motion.css tokens;
// everything is interruptible; reduced motion (setting or OS) turns every effect into an instant change.
export { tokens, motionOff, settle } from './motion/tokens.js';
export { flip, removeItem, enterItem, stagger } from './motion/flip.js';
export { numberEl, setNumber, currentNumber } from './motion/tween.js';
export { loadingGate, LOADING_DELAY_MS, LOADING_MIN_MS } from './motion/loading.js';
export { animate, sharedTransition, reveal } from './motion/animate.js';
export { retire } from './motion/page.js';
export { SPRING, CRITICAL, springAt, springCurve, stepSpring, atRest } from './motion/spring.js';
export { initPointerEffects, addSheen } from './motion/pointer.js';
import { settle } from './motion/tokens.js';
import { h } from './components/dom.js';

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

// Opt-in markers, so pages say what they want and the motion system decides how (and whether, in Lite or reduced
// motion). tilt: the card leans to the pointer with a glare. magnetic: the control drifts toward the pointer (primary
// buttons get it without asking). reveal: rises in when scrolled into view (call reveal(container) once).
export const tilt = (el) => { el.dataset.tilt = ''; return el; };
export const magnetic = (el) => { el.dataset.magnetic = ''; return el; };
export const revealOnScroll = (el) => { el.dataset.reveal = ''; return el; };

// The breathing ring of a running instance. Put it inside a positioned card; remove it when the game stops.
export const liveGlow = () => h('span', { class: 'live-glow', 'aria-hidden': 'true' });
