// The start-up splash: status text tied to real steps, a leave that never comes sooner than 700 ms or later than 2 s.
import { createGate } from './timing.js';

const noop = { step() {}, ready() {}, finished: Promise.resolve({ reason: 'off', elapsed: 0 }), shown: false };

export function startSplash({ enabled, reducedMotion = false }) {
  const root = document.documentElement;
  const el = document.getElementById('splash');
  const app = document.getElementById('app');
  if (!enabled || !el || root.dataset.splash !== 'on') {
    root.dataset.splash = 'off';
    el?.remove();
    if (app) app.dataset.reveal = 'in';
    return noop;
  }
  const status = document.getElementById('splash-status');
  let finish;
  const finished = new Promise((r) => { finish = r; });
  const gate = createGate({
    now: () => performance.now(),
    setTimer: (fn, ms) => setTimeout(fn, ms),
    clearTimer: (t) => clearTimeout(t),
    onReveal: (info) => {
      if (app) app.dataset.reveal = 'in';
      const remove = () => { el.classList.add('is-gone'); el.remove(); root.dataset.splash = 'off'; };
      if (reducedMotion) remove();
      else {
        el.classList.add('is-leaving');
        el.addEventListener('transitionend', remove, { once: true });
        setTimeout(remove, 600);   // safety: a missed transitionend must never leave the splash up
      }
      finish(info);
    },
  });
  return {
    shown: true,
    step(label) { if (status && !gate.done) status.textContent = label; },
    ready() { gate.ready(); },
    finished,
  };
}
