// Small builders for the shared component classes (buttons.css, feedback.css, base.css).
// Pages use these instead of hand-writing class strings, so every state stays consistent.
import { h } from './dom.js';
import { icon } from './icons.js';
import { tooltip } from './tooltip.js';
import { menuButton } from './menu.js';
import { formatPercent } from './format.js';
import { t } from '../i18n.js';
export { tooltip };

const VARIANT = { primary: ' btn-primary', ghost: ' btn-ghost', danger: ' btn-danger', 'danger-quiet': ' btn-danger-quiet', secondary: '' };
const SIZE = { sm: ' btn-sm', md: '', lg: ' btn-lg' };
const SUCCESS_MS = 1400;   // the check stays this long before the label comes back

// busy shows the loading state and ignores clicks; disabled greys the button out.
export function button({ label, icon: name, variant = 'secondary', size = 'md', busy = false, disabled = false, onclick, href, ...rest }) {
  const cls = `btn${VARIANT[variant] ?? ''}${SIZE[size] ?? ''}`;
  // The sheen band is a child of the button (css/alive.css); hand-written primaries get theirs from motion/pointer.js on hover.
  const kids = [variant === 'primary' ? h('span', { class: 'btn-sheen', 'aria-hidden': 'true' }) : null, name ? icon(name) : null, label ? h('span', {}, label) : null];
  if (href) return h('a', { class: cls, href, ...rest }, ...kids);
  return h('button', { class: cls, type: 'button', disabled: disabled || null, 'aria-busy': busy ? 'true' : null, onclick, ...rest }, ...kids);
}

export function iconButton({ icon: name, label, variant = 'ghost', size = 'md', tip = false, onclick, disabled = false, ...rest }) {
  const cls = `btn btn-icon${VARIANT[variant] ?? ''}${SIZE[size] ?? ''}`;
  const el = h('button', { class: cls, type: 'button', 'aria-label': label, disabled: disabled || null, onclick, ...rest }, icon(name));
  return tip ? tooltip(el, label) : el;
}

// A button that stays on or off (aria-pressed). onChange gets the new state.
export function toggleButton({ label, icon: name, pressed = false, size = 'md', iconOnly = false, onChange, ...rest }) {
  const el = h('button', { class: `btn btn-toggle${iconOnly ? ' btn-icon' : ''}${SIZE[size] ?? ''}`, type: 'button', 'aria-pressed': String(pressed),
    'aria-label': iconOnly ? label : null, ...rest }, name ? icon(name) : null, iconOnly ? null : h('span', {}, label));
  el.addEventListener('click', () => { const on = el.getAttribute('aria-pressed') !== 'true'; el.setAttribute('aria-pressed', String(on)); onChange?.(on); });
  return el;
}

// Split button: the main action, and a chevron that opens a menu of related ones (menu.js items).
export function splitButton({ label, icon: name, variant = 'primary', size = 'md', onclick, items, moreLabel = t('ui.more_options'), disabled = false }) {
  const main = button({ label, icon: name, variant, size, onclick, disabled });
  const more = h('button', { class: `btn btn-icon btn-split-more${VARIANT[variant] ?? ''}${SIZE[size] ?? ''}`, type: 'button', 'aria-label': moreLabel, disabled: disabled || null }, icon('chevron-down'));
  menuButton(more, typeof items === 'function' ? items : () => items, { label: moreLabel, align: 'end' });
  return h('div', { class: 'btn-group btn-split' }, main, more);
}

// Drives a button through its states without changing its width:
// 'idle' | 'busy' (spinner) | { progress: 0..1 } (fill grows inside) | 'success' (a check springs in, then idle) | 'error' (a short nudge).
export function setButtonState(btn, state) {
  clearTimeout(btn._vxStateTimer);
  btn.querySelector(':scope > .btn-fill')?.remove();
  btn.removeAttribute('data-progress');
  btn.removeAttribute('data-state');
  btn.removeAttribute('aria-busy');
  if (state === 'busy') { btn.setAttribute('aria-busy', 'true'); return; }
  if (state && typeof state === 'object' && 'progress' in state) {
    const p = Math.max(0, Math.min(1, state.progress));
    btn.setAttribute('aria-busy', 'true');
    btn.dataset.progress = String(Math.round(p * 100));
    btn.prepend(h('i', { class: 'btn-fill', 'aria-hidden': 'true', style: { '--p': String(p) } }));
    return;
  }
  if (state === 'success') {
    if (!btn.querySelector(':scope > .btn-done')) btn.append(h('span', { class: 'btn-done', 'aria-hidden': 'true' }, icon('check')));
    btn.dataset.state = 'success';
    btn._vxStateTimer = setTimeout(() => btn.removeAttribute('data-state'), SUCCESS_MS);
    return;
  }
  if (state === 'error') {
    btn.dataset.state = 'error';
    btn.addEventListener('animationend', () => btn.removeAttribute('data-state'), { once: true });
  }
}

const BANNER_ICON = { info: 'info', success: 'circle-check', warning: 'triangle-alert', danger: 'circle-x', offline: 'wifi-off' };
// kind: info | success | warning | danger | offline. actions: array of buttons. onDismiss adds a close button.
export function banner({ kind = 'info', title, body, actions = [], onDismiss }) {
  const el = h('div', { class: `banner banner-${kind}`, role: kind === 'danger' ? 'alert' : 'status' },
    icon(BANNER_ICON[kind] ?? 'info'),
    h('div', { class: 'banner-body' },
      title ? h('div', { class: 'banner-title' }, title) : null,
      body ? h('div', { class: 'dim' }, body) : null,
      actions.length ? h('div', { class: 'banner-actions' }, actions) : null),
    onDismiss ? iconButton({ icon: 'x', label: t('toast.dismiss'), size: 'sm', onclick: () => { el.remove(); onDismiss(); } }) : null);
  return el;
}

// kind: '' | ok | warn | bad | info | accent. live: the dot breathes (running). count: a number badge.
export function badge(text, kind = '', { dot = false, live = false, count = false } = {}) {
  const cls = `badge${kind ? ` badge-${kind}` : ''}${dot || live ? ' badge-dot' : ''}${live ? ' badge-live' : ''}${count ? ' badge-count' : ''}`;
  return h('span', { class: cls }, text);
}

// A toggleable filter chip, or a removable token when onRemove is given.
export function chip({ label, pressed = false, onclick, onRemove }) {
  if (onRemove) {
    const el = h('span', { class: 'chip chip-removable' }, label,
      h('button', { type: 'button', 'aria-label': t('ui.remove_label', { label }), onclick: () => onRemove(el) }, icon('x', 16)));
    return el;
  }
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

const RING_R = 16;
const RING_C = 2 * Math.PI * RING_R;
// A ring for small places (a tile, a button row). size: sm | md | lg. showValue writes the percent inside.
export function progressRing(value = null, { label = t('ui.progress'), size = 'md', showValue = false } = {}) {
  const NS = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('viewBox', '0 0 40 40');
  svg.setAttribute('aria-hidden', 'true');
  for (const cls of ['ring-track', 'ring-arc']) {
    const c = document.createElementNS(NS, 'circle');
    c.setAttribute('class', cls); c.setAttribute('cx', '20'); c.setAttribute('cy', '20'); c.setAttribute('r', String(RING_R));
    if (cls === 'ring-arc') c.setAttribute('stroke-dasharray', String(RING_C));
    svg.append(c);
  }
  const el = h('div', { class: `ring${size === 'md' ? '' : ` ring-${size}`}`, role: 'progressbar', 'aria-label': label, 'aria-valuemin': '0', 'aria-valuemax': '100' },
    svg, showValue ? h('span', { class: 'ring-label' }) : null);
  setProgress(el, value);
  return el;
}

export function setProgress(el, value) {
  const indeterminate = value == null;
  const ring = el.classList.contains('ring');
  el.classList.toggle(ring ? 'is-indeterminate' : 'indeterminate', indeterminate);
  const p = indeterminate ? 0.25 : Math.max(0, Math.min(1, value));
  if (ring) {
    el.querySelector('.ring-arc').setAttribute('stroke-dashoffset', String(RING_C * (1 - p)));
    const text = el.querySelector('.ring-label');
    if (text) text.textContent = indeterminate ? '' : formatPercent(p);
  }
  if (indeterminate) { el.removeAttribute('aria-valuenow'); if (!ring) el.firstChild.style.removeProperty('--p'); return; }
  el.setAttribute('aria-valuenow', String(Math.round(p * 100)));
  if (!ring) el.firstChild.style.setProperty('--p', String(p));
}

export const skeletonLines = (n = 3) => h('div', { class: 'stack' },
  Array.from({ length: n }, (_, i) => h('div', { class: `skeleton sk-line${i === n - 1 ? ' short' : ''}` })));
