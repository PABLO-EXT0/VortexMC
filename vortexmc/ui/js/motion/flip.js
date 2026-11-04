// FLIP list animation: measure (First), change the DOM (Last), then slide each kept item from where it was
// (Invert, Play). Only transform animates. Items opt in with `data-flip` (a unique key); the key follows the item even if
// its element is rebuilt, so a page can redraw a whole list and still get the move.
import { addedKeys, flipDeltas } from './math.js';
import { settle, tokens } from './tokens.js';

const TAG = 'vx-flip';

function snapshot(scope) {
  const out = new Map();
  for (const el of scope.querySelectorAll('[data-flip]')) {
    const r = el.getBoundingClientRect();   // includes any transform in flight, so an interrupted move continues smoothly
    out.set(el.dataset.flip, { left: r.left, top: r.top, el });
  }
  return out;
}

const stopMoves = (scope) => { for (const el of scope.querySelectorAll('[data-flip]')) for (const a of el.getAnimations()) if (a.id === TAG) a.cancel(); };

// New items fade and rise in (css `.is-entering`).
export function enterItem(el) {
  el.classList.add('is-entering');
  el.addEventListener('animationend', () => el.classList.remove('is-entering'), { once: true });
}

// Runs mutate() and animates the result. Returns mutate()'s value. With reduced motion it only mutates.
export function flip(scope, mutate, { enter = true } = {}) {
  const t = tokens();
  if (t.off || !scope.isConnected) return mutate();
  const before = snapshot(scope);
  stopMoves(scope);
  const result = mutate();
  const after = snapshot(scope);
  const moves = flipDeltas(before, after);
  for (const [key, { dx, dy }] of moves) {
    after.get(key).el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }], { duration: t.d3, easing: t.ease.standard, id: TAG });
  }
  if (enter && before.size) for (const key of addedKeys(before, after)) enterItem(after.get(key).el);
  return result;
}

// Fade an item out, then remove it and let its neighbours slide into the gap.
export async function removeItem(scope, el) {
  if (tokens().off || !el.isConnected) { el.remove(); return; }
  el.classList.add('is-leaving');
  await settle(el);
  flip(scope, () => el.remove());
}

// Gives children a position in the entrance sequence (css reads --i). Long lists stop staggering at `max`.
export function stagger(children, max = 8) {
  [...children].forEach((el, i) => el.style.setProperty('--i', String(Math.min(i, max))));
}
