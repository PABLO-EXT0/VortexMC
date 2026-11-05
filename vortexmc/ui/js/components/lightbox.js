// Full-size image viewer on a <dialog>: arrows and keys move between images, Esc closes, delete is optional.
import { h } from './dom.js';
import { icon } from './icons.js';
import { iconButton } from './ui.js';
import { trapTab } from './dialog.js';
import { formatBytes, formatWhen } from './format.js';
import { motionOff, settle } from '../motion.js';
import { t } from '../i18n.js';

// items: [{ url, name, taken, size, width, height }]. onDelete(item) resolves true when it was removed.
export function openLightbox({ items, index = 0, onDelete }) {
  const list = [...items];
  let i = Math.min(Math.max(index, 0), list.length - 1);
  const img = h('img', { class: 'lightbox-img', alt: '', decoding: 'async' });
  const name = h('strong', { class: 'lightbox-name' });
  const meta = h('span', { class: 'dim' });
  const count = h('span', { class: 'dim lightbox-count' });
  const prev = iconButton({ icon: 'chevron-left', label: t('lightbox.previous_screenshot'), onclick: () => go(-1) });
  const next = iconButton({ icon: 'chevron-right', label: t('lightbox.next_screenshot'), onclick: () => go(1) });
  const el = h('dialog', { class: 'lightbox', 'aria-label': t('lightbox.screenshot_viewer') });
  let closing = false;
  const close = async () => {
    if (closing || !el.open) return;
    closing = true;
    if (!motionOff()) { el.classList.add('is-closing'); await settle(el); }
    el.close();
  };

  function draw(animate) {
    const s = list[i];
    img.src = s.url;
    img.alt = s.name;
    name.textContent = s.name;
    meta.textContent = [formatWhen(s.taken), s.width ? `${s.width} x ${s.height}` : '', formatBytes(s.size)].filter(Boolean).join(' · ');
    count.textContent = `${i + 1} of ${list.length}`;
    prev.disabled = i === 0;
    next.disabled = i === list.length - 1;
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

  el.addEventListener('cancel', (e) => { e.preventDefault(); close(); });
  el.addEventListener('close', () => el.remove());
  el.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowLeft') { e.preventDefault(); go(-1); }
    else if (e.key === 'ArrowRight') { e.preventDefault(); go(1); }
  });
  el.addEventListener('click', (e) => { if (e.target === el) close(); });   // the backdrop
  trapTab(el);
  el.append(
    h('div', { class: 'lightbox-bar' }, h('div', { class: 'lightbox-title' }, name, meta),
      h('div', { class: 'row tight' }, count,
        ...(onDelete ? [iconButton({ icon: 'trash-2', label: t('lightbox.delete_screenshot'), onclick: remove })] : []),
        iconButton({ icon: 'x', label: t('common.close'), onclick: close }))),
    h('div', { class: 'lightbox-stage' }, prev, h('div', { class: 'lightbox-frame' }, img), next));
  document.body.append(el);
  el.showModal();
  draw(false);
  next.focus();
  return { close };
}

export const emptyNote = (iconName, text) => h('div', { class: 'mini-empty' }, icon(iconName), h('span', { class: 'dim' }, text));
