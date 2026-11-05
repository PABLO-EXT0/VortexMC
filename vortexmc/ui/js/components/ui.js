// Small builders for the shared component classes (buttons.css, feedback.css, base.css).
// Pages use these instead of hand-writing class strings, so every state stays consistent.
import { h } from './dom.js';
import { icon } from './icons.js';
import { t } from '../i18n.js';

const VARIANT = { primary: ' btn-primary', ghost: ' btn-ghost', danger: ' btn-danger', secondary: '' };
const SIZE = { sm: ' btn-sm', md: '', lg: ' btn-lg' };

// busy shows the loading state and ignores clicks; disabled greys the button out.
export function button({ label, icon: name, variant = 'secondary', size = 'md', busy = false, disabled = false, onclick, href, ...rest }) {
  const cls = `btn${VARIANT[variant] ?? ''}${SIZE[size] ?? ''}`;
  const kids = [name ? icon(name) : null, label ? h('span', {}, label) : null];
  if (href) return h('a', { class: cls, href, ...rest }, ...kids);
  return h('button', { class: cls, type: 'button', disabled: disabled || null, 'aria-busy': busy ? 'true' : null, onclick, ...rest }, ...kids);
}

export function iconButton({ icon: name, label, variant = 'ghost', size = 'md', tip = false, onclick, disabled = false, ...rest }) {
  const cls = `btn btn-icon${VARIANT[variant] ?? ''}${SIZE[size] ?? ''}`;
  const el = h('button', { class: cls, type: 'button', 'aria-label': label, disabled: disabled || null, onclick, ...rest }, icon(name));
  return tip ? tooltip(el, label) : el;
}

let tipId = 0;
const TIP_EDGE = 8;   // px kept free between a tooltip and the window edge
// Wraps a control with a tooltip shown on hover and keyboard focus. The control keeps its own label.
export function tooltip(control, text) {
  const id = `tip-${++tipId}`;
  control.setAttribute('aria-describedby', id);
  const bubble = h('span', { class: 'tip-text', id, role: 'tooltip' }, text);
  const place = () => requestAnimationFrame(() => {
    bubble.style.removeProperty('--tip-shift');
    const box = bubble.getBoundingClientRect();
    if (!box.width) return;
    const edge = document.documentElement.clientWidth;
    const shift = box.right > edge - TIP_EDGE ? edge - TIP_EDGE - box.right : box.left < TIP_EDGE ? TIP_EDGE - box.left : 0;
    if (shift) bubble.style.setProperty('--tip-shift', `${shift}px`);
  });
  return h('span', { class: 'tip', onpointerenter: place, onfocusin: place }, control, bubble);
}

const BANNER_ICON = { info: 'info', success: 'circle-check', warning: 'triangle-alert', danger: 'circle-x' };
// kind: info | success | warning | danger. actions: array of buttons.
export function banner({ kind = 'info', title, body, actions = [] }) {
  return h('div', { class: `banner banner-${kind}`, role: kind === 'danger' ? 'alert' : 'status' },
    icon(BANNER_ICON[kind] ?? 'info'),
    h('div', { class: 'banner-body' },
      title ? h('div', { class: 'banner-title' }, title) : null,
      body ? h('div', { class: 'dim' }, body) : null,
      actions.length ? h('div', { class: 'banner-actions' }, actions) : null));
}

// kind: '' | ok | warn | bad | info | accent
export function badge(text, kind = '', { dot = false } = {}) {
  return h('span', { class: `badge${kind ? ` badge-${kind}` : ''}${dot ? ' badge-dot' : ''}` }, text);
}

// A toggleable filter chip.
export function chip({ label, pressed = false, onclick }) {
  return h('button', { class: 'chip', type: 'button', 'aria-pressed': String(pressed), onclick }, label);
}

// Page title row: text on the left, actions on the right.
export function pageHeader({ title, subtitle, actions = [] }) {
  return h('header', { class: 'page-head' },
    h('div', { class: 'page-head-text' }, h('h2', { class: 't-heading' }, title), subtitle ? h('p', { class: 'dim' }, subtitle) : null),
    actions.length ? h('div', { class: 'page-head-actions' }, actions) : null);
}

// value 0..1, or null for indeterminate.
export function progressBar(value = null, label = t('ui.progress')) {
  const bar = h('i', {});
  const el = h('div', { class: 'progress', role: 'progressbar', 'aria-label': label, 'aria-valuemin': '0', 'aria-valuemax': '100' }, bar);
  setProgress(el, value);
  return el;
}

export function setProgress(el, value) {
  const indeterminate = value == null;
  el.classList.toggle('indeterminate', indeterminate);
  if (indeterminate) { el.removeAttribute('aria-valuenow'); el.firstChild.style.removeProperty('--p'); return; }
  const p = Math.max(0, Math.min(1, value));
  el.setAttribute('aria-valuenow', String(Math.round(p * 100)));
  el.firstChild.style.setProperty('--p', String(p));
}

export const skeletonLines = (n = 3) => h('div', { class: 'stack' },
  Array.from({ length: n }, (_, i) => h('div', { class: `skeleton sk-line${i === n - 1 ? ' short' : ''}` })));
