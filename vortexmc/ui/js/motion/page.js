// The page on its way out. It stays where it was, out of the flow, and leaves along the same axis the new one arrives
// on, so a switch reads as one movement. Nothing waits for it: the new page is already in place underneath.
import { tokens, settle } from './tokens.js';

// Takes everything out of `outlet` before the next page goes in. A skeleton is simply swapped; so is anything with
// reduced motion. Only an old page that the player was looking at leaves with motion.
export function retire(outlet) {
  const old = [...outlet.children];
  const page = old.find((el) => el.matches('.page-leave:not(.page-sk, .page-ghost)')) ?? null;
  for (const el of old) if (el !== page) el.remove();
  if (!page) return;
  if (tokens().off || !outlet.dataset.axis) { page.remove(); return; }
  const top = outlet.scrollTop;
  const y = page.offsetTop - top;
  Object.assign(page.style, { top: `${y}px`, left: `${page.offsetLeft}px`, width: `${page.offsetWidth}px`, height: `${outlet.clientHeight - y}px` });
  page.classList.remove('page-enter', 'is-forward', 'is-back');
  page.classList.add('page-ghost');
  page.setAttribute('aria-hidden', 'true');
  settle(page).then(() => page.remove());
}
