// A light that slides to the chosen item: the raised tile under a segmented control's option, the ink under a tab, the
// pill behind the current page in the nav.
// Only transform moves (the tile's width is set at once, the ink is scaled from a fixed 100px). The first placement
// and anything after a resize jump without motion, so a page never opens with something sliding into place.
const INK_BASE = 100;   // px, the ink's own width in forms.css

function measure(host, target) {
  const a = host.getBoundingClientRect(), b = target.getBoundingClientRect();
  // Rects come back in screen px, but the pill lives in the page's zoomed (--ui-scale) px: divide the zoom back out.
  const k = host.offsetWidth ? a.width / host.offsetWidth : 1;
  return { x: (b.left - a.left) / k + host.scrollLeft - host.clientLeft, y: (b.top - a.top) / k + host.scrollTop - host.clientTop, w: b.width / k, h: b.height / k };
}

// kind: 'tile' (segmented) | 'ink' (tabs) | 'pill' (nav, moves on both axes). current(): the chosen element or null.
export function glide(host, kind, current) {
  const el = document.createElement('span');
  el.className = { ink: 'tabs-ink', pill: 'nav-glide' }[kind] ?? 'seg-glide';
  el.classList.add('is-still');
  el.setAttribute('aria-hidden', 'true');
  host.classList.add('has-glide');
  host.prepend(el);
  let placed = false;
  const move = (still = false) => {
    const target = current();
    if (!target || !host.isConnected || !target.offsetWidth) { el.style.opacity = '0'; return; }
    el.style.opacity = '';
    const { x, y, w, h } = measure(host, target);
    el.classList.toggle('is-still', still || !placed);
    if (kind === 'ink') { el.style.setProperty('--x', `${x}px`); el.style.setProperty('--s', String(w / INK_BASE)); }
    else if (kind === 'pill') { el.style.width = `${w}px`; el.style.height = `${h}px`; el.style.setProperty('--x', `${x}px`); el.style.setProperty('--y', `${y}px`); }
    else { el.style.width = `${w}px`; el.style.setProperty('--x', `${x}px`); }
    placed = true;
    if (!still) requestAnimationFrame(() => el.classList.remove('is-still'));
  };
  // Placed after layout; the tab row or the control can change size with the window or a font load.
  requestAnimationFrame(() => move(true));
  if ('ResizeObserver' in window) new ResizeObserver(() => move(true)).observe(host);
  document.fonts?.ready.then(() => move(true));
  return { el, move: () => move(false), place: () => move(true) };
}
