// The Crit kit: small pieces every Crit-family layout (docs/layouts/Crit/PROMPTS) imports. DOM only; behaviour stays in
// VortexMC's own modules. Class names are cr-* and are styled in css/layouts/critlayout.css.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { openDialog } from '../../components/dialog.js';
import { instanceGlyph } from '../../components/instance_icon.js';

export { h, icon };

// Crit's crosshair mark, drawn as the source's own 9x9 pixel grid (its artwork, MIT).
const SVG = 'http://www.w3.org/2000/svg';
export function brandMark() {
  const svg = document.createElementNS(SVG, 'svg');
  svg.setAttribute('viewBox', '0 0 9 9');
  svg.setAttribute('shape-rendering', 'crispEdges');
  svg.setAttribute('aria-hidden', 'true');
  for (const [cls, d] of [['cr-mark-a', 'M4 0h1v9H4zM0 4h9v1H0zM3 3h3v3H3z'], ['cr-mark-b', 'M3 3h1v1H3zM5 3h1v1H5zM3 5h1v1H3zM5 5h1v1H5zM4 4h1v1H4z']]) {
    const p = document.createElementNS(SVG, 'path');
    p.setAttribute('class', cls);
    p.setAttribute('d', d);
    svg.append(p);
  }
  return svg;
}

/** The current route, as '/path' and its query. */
export const pathNow = () => (location.hash.replace(/^#/, '').split('?')[0].replace(/\/+$/, '') || '/');
export const queryNow = () => new URLSearchParams(location.hash.split('?')[1] ?? '');

/** A button: kind '' | 'primary' | 'ghost'; `ic` a sprite icon name. */
export const button = ({ label, ic, kind = '', onclick, title, small = false, ...rest }) =>
  h('button', { class: `cr-btn${kind ? ` cr-${kind}` : ''}${small ? ' cr-small' : ''}`, type: 'button', title: title ?? null, onclick, ...rest }, ic ? icon(ic, 16) : null, label ? h('span', {}, label) : null);

/** An icon-only button with an accessible name. */
export const iconButton = ({ ic, label, onclick, ...rest }) =>
  h('button', { class: 'cr-btn cr-ico', type: 'button', 'aria-label': label, title: label, onclick, ...rest }, icon(ic, 16));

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
