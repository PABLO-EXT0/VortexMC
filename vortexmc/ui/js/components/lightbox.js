// Full-size image viewer on a <dialog>: arrows move between images, wheel and + - 0 zoom, drag pans, Esc closes.
// items: [{ url, name, taken, size, width, height }]. Each on* action is optional; onDelete resolves true when the item went.
import { h } from './dom.js';
import { icon } from './icons.js';
import { iconButton } from './ui.js';
import { trapTab } from './dialog.js';
import { formatBytes, formatWhen } from './format.js';
import { motionOff, settle } from '../motion.js';
import { t } from '../i18n.js';

const ZOOM_MAX = 8;
const ZOOM_STEP = 1.25;

// Pure, for tests: a zoom kept in range; at 1 the picture sits centered.
export const clampZoom = (scale) => Math.min(ZOOM_MAX, Math.max(1, scale));

export function openLightbox({ items, index = 0, onDelete, onCopy, onFolder, onSaveAs, onWallpaper }) {
  const list = [...items];
  let i = Math.min(Math.max(index, 0), list.length - 1);
  const view = { scale: 1, x: 0, y: 0 };
  const img = h('img', { class: 'lightbox-img', alt: '', decoding: 'async', draggable: 'false' });
  const name = h('strong', { class: 'lightbox-name' });
  const meta = h('span', { class: 'dim' });
  const count = h('span', { class: 'dim lightbox-count' });
  const prev = iconButton({ icon: 'chevron-left', label: t('lightbox.previous_screenshot'), onclick: () => go(-1) });
  const next = iconButton({ icon: 'chevron-right', label: t('lightbox.next_screenshot'), onclick: () => go(1) });
  const el = h('dialog', { class: 'lightbox', 'aria-label': t('lightbox.screenshot_viewer') });
  const frame = h('div', { class: 'lightbox-frame' }, img);
  let closing = false;
  const close = async () => {
    if (closing || !el.open) return;
    closing = true;
    if (!motionOff()) { el.classList.add('is-closing'); await settle(el); }
    el.close();
  };

  function place() {
    img.style.transform = view.scale === 1 ? '' : `translate(${view.x}px, ${view.y}px) scale(${view.scale})`;
    frame.classList.toggle('is-zoomed', view.scale > 1);
  }
  function zoom(scale) {
    view.scale = clampZoom(scale);
    if (view.scale === 1) { view.x = 0; view.y = 0; }
    place();
  }
  function draw(animate) {
    const s = list[i];
    img.src = s.url;
    img.alt = s.name;
    name.textContent = s.name;
    meta.textContent = [formatWhen(s.taken), s.width ? `${s.width} x ${s.height}` : '', formatBytes(s.size), s.hdr ? t('lightbox.has_hdr_copy') : ''].filter(Boolean).join(' · ');
    count.textContent = t('lightbox.position', { at: i + 1, total: list.length });
    prev.disabled = i === 0;
    next.disabled = i === list.length - 1;
    zoom(1);
    if (animate && !motionOff()) { img.classList.remove('lb-swap'); requestAnimationFrame(() => img.classList.add('lb-swap')); }
    for (const n of [list[i - 1], list[i + 1]]) if (n) new Image().src = n.url;   // the next press is instant
  }
  function go(step) {
    const to = i + step;
    if (to < 0 || to >= list.length) return;
    i = to;
    draw(true);
  }
  async function remove() {
    if (!onDelete) return;
    const gone = list[i];
    if (!(await onDelete(gone))) return;
    list.splice(i, 1);
    if (!list.length) { close(); return; }
    i = Math.min(i, list.length - 1);
    draw(true);
  }

  const keys = { ArrowLeft: () => go(-1), ArrowRight: () => go(1), Home: () => go(-i), End: () => go(list.length - 1 - i), '+': () => zoom(view.scale * ZOOM_STEP), '=': () => zoom(view.scale * ZOOM_STEP), '-': () => zoom(view.scale / ZOOM_STEP), 0: () => zoom(1), Delete: remove };
  el.addEventListener('cancel', (e) => { e.preventDefault(); close(); });
  el.addEventListener('close', () => el.remove());
  el.addEventListener('keydown', (e) => { const act = keys[e.key]; if (act) { e.preventDefault(); act(); } });
  el.addEventListener('click', (e) => { if (e.target === el) close(); });   // the backdrop
  frame.addEventListener('wheel', (e) => { e.preventDefault(); zoom(view.scale * (e.deltaY < 0 ? ZOOM_STEP : 1 / ZOOM_STEP)); }, { passive: false });
  frame.addEventListener('dblclick', () => zoom(view.scale > 1 ? 1 : 2));
  let drag = null;
  frame.addEventListener('pointerdown', (e) => { if (view.scale > 1) { drag = { x: e.clientX - view.x, y: e.clientY - view.y }; frame.setPointerCapture(e.pointerId); } });
  frame.addEventListener('pointermove', (e) => { if (drag) { view.x = e.clientX - drag.x; view.y = e.clientY - drag.y; place(); } });
  frame.addEventListener('pointerup', () => { drag = null; });
  frame.addEventListener('pointercancel', () => { drag = null; });
  trapTab(el);
  const act = (fn, iconName, label) => (fn ? [iconButton({ icon: iconName, label, onclick: () => fn(list[i]) })] : []);
  el.append(
    h('div', { class: 'lightbox-bar' }, h('div', { class: 'lightbox-title' }, name, meta),
      h('div', { class: 'row tight' }, count,
        ...act(onCopy, 'copy', t('lightbox.copy_image')), ...act(onSaveAs, 'download', t('lightbox.save_as')), ...act(onFolder, 'folder', t('lightbox.open_folder')), ...act(onWallpaper, 'image', t('lightbox.set_wallpaper')),
        ...(onDelete ? [iconButton({ icon: 'trash-2', label: t('lightbox.delete_screenshot'), onclick: remove })] : []),
        iconButton({ icon: 'x', label: t('common.close'), onclick: close }))),
    h('div', { class: 'lightbox-stage' }, prev, frame, next));
  document.body.append(el);
  el.showModal();
  draw(false);
  next.focus();
  return { close };
}

export const emptyNote = (iconName, text) => h('div', { class: 'mini-empty' }, icon(iconName), h('span', { class: 'dim' }, text));
