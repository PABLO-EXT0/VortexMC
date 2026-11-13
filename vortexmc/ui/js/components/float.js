// Floating layers (menus, popovers, color picker): placement next to a trigger or a point, a growth origin at the
// trigger, and a stack so Esc and outside presses close the top layer only. Positions are set once per open
// (left/top never animate); entrance and exit are CSS (menus.css) and run on transform and opacity only.
const EDGE = 8;   // px kept free between a layer and the window edge
const GAP = 6;    // px between a trigger and its layer
const stack = [];

// Where a floating layer goes in the DOM. A modal <dialog> (showModal) lives in the browser's top layer and makes everything
// outside it inert, so a layer appended to <body> ends up behind it and cannot be clicked (WebView2 on Windows is strict about
// this). The layer is mounted inside the open dialog it was opened from, and promoted to the top layer itself with the
// Popover API so it paints above the dialog and is never clipped or offset by the dialog's overflow or transform.
// Call after the layer is built; place() it afterwards.
export function mountLayer(el, anchor = null) {
  const dialogs = document.querySelectorAll('dialog[open]');
  const host = anchor?.closest?.('dialog[open]') ?? dialogs[dialogs.length - 1] ?? document.body;
  if (typeof el.showPopover === 'function') el.setAttribute('popover', 'manual');
  host.append(el);
  if (el.hasAttribute('popover')) {
    try { el.showPopover(); } catch { el.removeAttribute('popover'); }   // no popover support: it stays a fixed layer inside the host
  }
}

// place(el, {anchor | at, side: 'bottom'|'top'|'right', align: 'start'|'end'|'center'}): fixed coordinates that stay on screen.
// Sets --menu-ox/--menu-oy so the layer grows out of the trigger. Returns the side it ended on.
export function place(el, { anchor = null, at = null, side = 'bottom', align = 'start' } = {}) {
  const vw = document.documentElement.clientWidth, vh = document.documentElement.clientHeight;
  el.style.left = '0px'; el.style.top = '0px'; el.style.bottom = '';
  const box = el.getBoundingClientRect();
  const r = at ? { left: at.x, right: at.x, top: at.y, bottom: at.y, width: 0, height: 0 } : anchor.getBoundingClientRect();
  let x, y, flipped = false, above = null;
  if (side === 'right') {
    x = r.right + 2; y = r.top - 4;
    if (x + box.width > vw - EDGE) { x = r.left - box.width - 2; flipped = true; }
  } else {
    x = align === 'end' ? r.right - box.width : align === 'center' ? r.left + (r.width - box.width) / 2 : r.left;
    y = r.bottom + (at ? 0 : GAP);
    if (side === 'top' && r.top - box.height - GAP > EDGE) { y = r.top - box.height - GAP; flipped = true; above = r.top - GAP; }      // above the trigger when it fits, pinned by its bottom edge so it can still grow upward
    else if (y + box.height > vh - EDGE && r.top - box.height - GAP > EDGE) { y = r.top - box.height - (at ? 0 : GAP); flipped = true; }
  }
  x = Math.max(EDGE, Math.min(x, vw - box.width - EDGE));
  y = Math.max(EDGE, Math.min(y, vh - box.height - EDGE));
  el.style.left = `${Math.round(x)}px`;
  el.style.top = `${Math.round(y)}px`;
  if (above !== null) { el.style.top = 'auto'; el.style.bottom = `${Math.round(vh - above)}px`; }
  // Origin: the point of the trigger nearest to the layer, in the layer's own box.
  const ox = Math.max(0, Math.min(box.width, (at ? at.x : r.left + r.width / 2) - x));
  const oy = side === 'right' ? Math.max(0, Math.min(box.height, r.top + r.height / 2 - y)) : flipped ? box.height : 0;
  el.style.setProperty('--menu-ox', `${Math.round(ox)}px`);
  el.style.setProperty('--menu-oy', `${Math.round(oy)}px`);
  return flipped;
}

// Registers an open layer. close(reason) is called for Esc ('escape') and presses outside every layer ('outside').
// owns(node) says whether a node belongs to the layer (its trigger counts, so pressing it again toggles cleanly).
export function pushLayer(layer) {
  stack.push(layer);
  return () => { const i = stack.indexOf(layer); if (i >= 0) stack.splice(i, 1); };
}

export const topLayer = () => stack[stack.length - 1] ?? null;
export const isLayerOpen = () => stack.length > 0;

document.addEventListener('pointerdown', (e) => {
  if (!stack.length) return;
  if (stack.some((l) => l.owns(e.target))) {
    // A press inside a lower layer closes the layers above it (a parent menu item under an open submenu).
    for (let i = stack.length - 1; i >= 0 && !stack[i].owns(e.target); i--) stack[i].close('outside');
    return;
  }
  [...stack].reverse().forEach((l) => l.close('outside'));
}, true);

document.addEventListener('keydown', (e) => {
  if (e.key !== 'Escape' || !stack.length) return;
  e.preventDefault();
  e.stopPropagation();
  topLayer().close('escape');
}, true);

// The page moving under a layer would leave it floating in the wrong place: close on resize and outside scroll.
window.addEventListener('resize', () => [...stack].reverse().forEach((l) => l.close('outside')));
document.addEventListener('scroll', (e) => {
  if (!stack.length || stack.some((l) => l.owns(e.target))) return;
  [...stack].reverse().forEach((l) => l.close('outside'));
}, true);
