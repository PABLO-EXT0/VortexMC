// The Crit kit: small pieces every Crit-family layout (docs/layouts/Crit/PROMPTS) imports. DOM only; behaviour stays in
// VortexMC's own modules. Class names are cr-* and are styled in css/layouts/critlayout.css.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { openDialog } from '../../components/dialog.js';
import { instanceGlyph } from '../../components/instance_icon.js';

export { h, icon };

/** The current route, as '/path' and its query. */
export const pathNow = () => (location.hash.replace(/^#/, '').split('?')[0].replace(/\/+$/, '') || '/');
export const queryNow = () => new URLSearchParams(location.hash.split('?')[1] ?? '');

// A hint to the side of its control (right, or left where there is no room), never below it: a native tooltip lands on the
// next card or row. One shared bubble, shown on pointer or keyboard focus and hidden on leave, press or blur.
let tip = null;
export function sideTip(el, text) {
  const hide = () => { if (tip) tip.hidden = true; };
  const show = () => {
    tip ??= h('div', { class: 'cr-tip', role: 'presentation', hidden: true });
    (el.closest('dialog[open]') ?? document.body).append(tip);      // inside an open modal, or it would sit behind it
    tip.textContent = text;
    tip.hidden = false;
    const r = el.getBoundingClientRect(), b = tip.getBoundingClientRect();
    const left = r.right + 8 + b.width <= innerWidth - 8 ? r.right + 8 : Math.max(8, r.left - 8 - b.width);
    tip.style.left = `${Math.round(left)}px`;
    tip.style.top = `${Math.round(Math.max(8, Math.min(r.top + r.height / 2 - b.height / 2, innerHeight - b.height - 8)))}px`;
  };
  el.addEventListener('pointerenter', (e) => { if (e.pointerType !== 'touch') show(); });
  el.addEventListener('focus', () => { if (el.matches(':focus-visible')) show(); });
  for (const ev of ['pointerleave', 'blur', 'pointerdown']) el.addEventListener(ev, hide);
  return el;
}

/** A button: kind '' | 'primary' | 'ghost'; `ic` a sprite icon name. */
export const button = ({ label, ic, kind = '', onclick, small = false, ...rest }) =>
  h('button', { class: `cr-btn${kind ? ` cr-${kind}` : ''}${small ? ' cr-small' : ''}`, type: 'button', onclick, ...rest }, ic ? icon(ic, 16) : null, label ? h('span', {}, label) : null);

/** An icon-only button with an accessible name. */
export const iconButton = ({ ic, label, onclick, ...rest }) =>
  sideTip(h('button', { class: 'cr-btn cr-ico', type: 'button', 'aria-label': label, onclick, ...rest }, icon(ic, 16)), label);

/** Crit's segmented control: `items` [[value, label, icon?]]; calls onChange(value). Radio semantics for the keyboard. */
export function segmented({ name, label, items, value, onChange }) {
  const el = h('div', { class: 'cr-seg', role: 'radiogroup', 'aria-label': label ?? null });
  const set = (v) => { for (const b of el.children) { const on = b.dataset.value === v; b.setAttribute('aria-checked', String(on)); b.tabIndex = on ? 0 : -1; } };
  for (const [v, text, ic] of items) {
    el.append(h('button', { class: 'cr-seg-item', type: 'button', role: 'radio', dataset: { value: v, name: name ?? '' },
      onclick: () => { set(v); onChange?.(v); } }, ic ? icon(ic, 16) : null, h('span', {}, text)));
  }
  el.addEventListener('keydown', (e) => {
    const i = [...el.children].findIndex((b) => b === document.activeElement);
    if (i < 0 || !['ArrowLeft', 'ArrowRight'].includes(e.key)) return;
    e.preventDefault();
    const next = el.children[(i + (e.key === 'ArrowRight' ? 1 : -1) + el.children.length) % el.children.length];
    next.focus(); next.click();
  });
  set(value);
  return { el, set };
}

/** An instance's picture: its upload, a block, a glyph or the cube (components/instance_icon.js, shared by every layout). */
export const instanceFace = (inst, size = 22) => instanceGlyph(inst, size);

/**
 * Crit's modal: an icon tile, a title with a line under it, actions, the close button. It is VortexMC's own dialog (focus
 * trap, Esc, the exit animation, focus back to the opener) with its head redrawn. size: 'md' (700 px), 'wide' (1240 px), 'settings' (880 x 640).
 */
export function critModal({ title, sub = '', face = null, size = 'md', actions = [], body, from, label }) {
  const dlg = openDialog({ title, body, shape: 'wide', from, label });
  dlg.el.classList.add('cr-modal', `cr-modal-${size}`);
  const head = dlg.el.querySelector('.dialog-head');
  const close = head.lastElementChild;
  const subEl = h('p', { class: 'cr-modal-sub' }, sub);
  const titleEl = head.querySelector('.section-title');
  head.replaceChildren(...[face ? h('span', { class: 'cr-modal-tile', 'aria-hidden': 'true' }, face) : null,
    h('div', { class: 'cr-modal-title' }, titleEl, subEl), h('div', { class: 'cr-modal-actions' }, actions), close].filter(Boolean));
  return { ...dlg, setSub: (text) => { subEl.textContent = text; subEl.hidden = !text; }, setTitle: (text) => { titleEl.textContent = text; } };
}
