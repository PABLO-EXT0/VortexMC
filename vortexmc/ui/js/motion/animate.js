// Scripted animation with the motion tokens: Web Animations for one-off moves, View Transitions for a shared element,
// IntersectionObserver for scroll reveal. Nothing here takes a raw duration or easing: callers name a token.
// Only transform and opacity may be animated (a test checks every keyframe in the UI).
import { tokens } from './tokens.js';

const DUR = ['d1', 'd2', 'd3', 'd4'];
const EASE = ['standard', 'out', 'in', 'spring'];
const MOVING = ['transform', 'opacity'];

// Animate `el` to `to` (one keyframe: it starts from wherever the element is now, so a newer call interrupts an older
// one smoothly) or through `frames` (an array). Options name tokens: dur d1..d4, ease standard|out|in|spring.
// Resolves when done or cancelled. With reduced motion it resolves at once and nothing moves.
export function animate(el, frames, { dur = 'd3', ease = 'standard', delay = 0, id = 'vx-anim', fill = 'none' } = {}) {
  const t = tokens();
  if (!DUR.includes(dur) || !EASE.includes(ease)) throw new Error(`animate: unknown token ${dur}/${ease}`);
  const list = Array.isArray(frames) ? frames : [null, frames];
  for (const f of list) if (f && Object.keys(f).some((k) => !MOVING.includes(k) && k !== 'offset')) throw new Error('animate: only transform and opacity move');
  if (t.off || !el?.isConnected) return Promise.resolve();
  let from = null;
  for (const a of el.getAnimations()) {
    if (a.id !== id) continue;
    if (list[0] === null) { const cs = getComputedStyle(el); from = { transform: cs.transform === 'none' ? 'none' : cs.transform, opacity: cs.opacity }; }
    a.cancel();
  }
  if (list[0] === null) {
    const target = list[1];
    const now = from ?? (() => { const cs = getComputedStyle(el); return { transform: cs.transform, opacity: cs.opacity }; })();
    list[0] = Object.fromEntries(Object.keys(target).map((k) => [k, now[k]]));
  }
  const anim = el.animate(list, { duration: t[dur], delay: delay * t.stagger, easing: t.ease[ease], id, fill });
  return anim.finished.then(() => {}, () => {});
}

// Shared element: `from` glides to where its counterpart ends up after `change()` (the counterpart carries
// data-shared). View Transitions only; without them (or with reduced motion) the change happens at once.
export async function sharedTransition(from, change) {
  if (tokens().off || !document.startViewTransition || !from?.isConnected) { await change(); return; }
  from.style.viewTransitionName = 'vx-shared';
  const vt = document.startViewTransition(async () => {
    from.style.viewTransitionName = '';
    await change();
    const to = document.querySelector('[data-shared]');
    if (to) to.style.viewTransitionName = 'vx-shared';
  });
  try { await vt.finished; } catch { /* skipped: the change still happened */ }
  for (const el of document.querySelectorAll('[data-shared]')) el.style.viewTransitionName = '';
}

// Scroll reveal: children of `scope` marked data-reveal rise in once as they reach the viewport (css in alive.css).
// Returns a stop function. Reduced motion shows everything at once.
export function reveal(scope, { margin = '0px 0px -8% 0px' } = {}) {
  const items = [...scope.querySelectorAll('[data-reveal]')];
  if (tokens().off || typeof IntersectionObserver !== 'function') { for (const el of items) el.classList.add('is-revealed'); return () => {}; }
  scope.classList.add('reveal-armed');
  let batch = 0;
  const io = new IntersectionObserver((entries) => {
    batch = 0;
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      e.target.style.setProperty('--i', String(Math.min(batch++, 8)));
      e.target.classList.add('is-revealed');
      io.unobserve(e.target);
    }
  }, { rootMargin: margin });
  for (const el of items) io.observe(el);
  return () => io.disconnect();
}
