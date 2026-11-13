// Prism's dialogs are windows: they can be moved by their title and resized from their edges, and they open at the size
// they had last time. VortexMC draws them inside one window, so here every dialog that opens while Prism Layout is on gets
// a draggable title bar, a resize grip and a remembered size. Drawers, sheets and the lightbox keep their own shape.
// Sizes live in this browser's storage: a convenience, not a setting, so losing them costs nothing.
import { h } from '../../components/dom.js';

const MARGIN = 8;          // a dialog never leaves the window by more than its title bar
const SAVE_MS = 300;
const store = {
  get(key) { try { return JSON.parse(localStorage.getItem(`pl-size:${key}`) ?? 'null'); } catch { return null; } },
  set(key, value) { try { localStorage.setItem(`pl-size:${key}`, JSON.stringify(value)); } catch { /* private window: sizes are not kept */ } },
};
const keyOf = (dlg) => dlg.dataset.plSize ?? dlg.getAttribute('aria-label') ?? 'dialog';
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

function place(dlg) {
  const saved = store.get(keyOf(dlg));
  const w = clamp(saved?.w ?? dlg.offsetWidth, 280, innerWidth - MARGIN * 2);
  const ht = clamp(saved?.h ?? dlg.offsetHeight, 160, innerHeight - MARGIN * 2);
  Object.assign(dlg.style, { margin: '0', inset: 'auto', width: `${w}px`, height: `${ht}px`,
    left: `${Math.round((innerWidth - w) / 2)}px`, top: `${Math.round((innerHeight - ht) / 2)}px` });
  dlg.classList.add('is-placed');
}

function movable(dlg) {
  const head = dlg.querySelector(':scope > .dialog-head');
  if (!head) return;
  head.classList.add('pl-dialog-grab');
  head.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || e.target.closest('button, input, select, a')) return;
    e.preventDefault();
    const start = { x: e.clientX, y: e.clientY, left: dlg.offsetLeft, top: dlg.offsetTop };
    head.setPointerCapture(e.pointerId);
    const move = (ev) => {
      dlg.style.left = `${clamp(start.left + ev.clientX - start.x, MARGIN - dlg.offsetWidth + 80, innerWidth - 80)}px`;
      dlg.style.top = `${clamp(start.top + ev.clientY - start.y, 0, innerHeight - head.offsetHeight)}px`;
    };
    const up = () => { head.removeEventListener('pointermove', move); head.removeEventListener('pointerup', up); head.removeEventListener('pointercancel', up); };
    head.addEventListener('pointermove', move);
    head.addEventListener('pointerup', up);
    head.addEventListener('pointercancel', up);
  });
}

function remembered(dlg) {
  let timer = 0, first = true;
  const seen = new ResizeObserver(() => {
    if (first) { first = false; return; }      // the size it opened at
    clearTimeout(timer);
    timer = setTimeout(() => store.set(keyOf(dlg), { w: dlg.offsetWidth, h: dlg.offsetHeight }), SAVE_MS);
  });
  seen.observe(dlg);
  dlg.addEventListener('close', () => seen.disconnect(), { once: true });
}

export function windowChrome(dlg) {
  if (dlg.dataset.plChrome || dlg.matches('.dialog-drawer, .dialog-sheet, .lightbox')) return;
  dlg.dataset.plChrome = '1';
  dlg.classList.add('pl-dialog');
  const ready = () => { if (!dlg.open) return; place(dlg); movable(dlg); remembered(dlg); };
  if (dlg.open) requestAnimationFrame(ready); else dlg.addEventListener('toggle', ready, { once: true });
}

// Every dialog added to the page from now on, until the returned function is called.
export function watchDialogs() {
  const seen = new MutationObserver((records) => {
    for (const r of records) for (const n of r.addedNodes) if (n instanceof HTMLDialogElement) windowChrome(n);
  });
  seen.observe(document.body, { childList: true });
  return () => seen.disconnect();
}

// Two panes with Prism's splitter between them: drag it, or focus it and use the arrow keys. The share is remembered.
export function splitter(a, b, { key, start = 0.5, min = 0.2 } = {}) {
  let share = clamp(store.get(`split:${key}`) ?? start, min, 1 - min);
  const handle = h('div', { class: 'pl-splitter', role: 'separator', tabindex: '0', 'aria-orientation': 'vertical', 'aria-valuemin': String(min * 100), 'aria-valuemax': String((1 - min) * 100) });
  const el = h('div', { class: 'pl-split' }, a, handle, b);
  const apply = () => { el.style.setProperty('--pl-split', `${(share * 100).toFixed(1)}%`); handle.setAttribute('aria-valuenow', String(Math.round(share * 100))); };
  const set = (v) => { share = clamp(v, min, 1 - min); apply(); store.set(`split:${key}`, share); };
  handle.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    handle.setPointerCapture(e.pointerId);
    const box = el.getBoundingClientRect();
    const move = (ev) => set((ev.clientX - box.left) / box.width);
    const up = () => { handle.removeEventListener('pointermove', move); handle.removeEventListener('pointerup', up); };
    handle.addEventListener('pointermove', move);
    handle.addEventListener('pointerup', up);
  });
  handle.addEventListener('keydown', (e) => {
    const step = { ArrowLeft: -0.05, ArrowRight: 0.05 }[e.key];   // i18n-ok: key names
    if (step) { e.preventDefault(); set(share + step); }
  });
  apply();
  return el;
}
