// Modal built on <dialog>, which brings focus trapping and Esc for free. Three shapes: a centered modal that grows
// out of the control that opened it, a drawer from the right edge, a sheet from the bottom. Closing plays the exit
// first and gives focus back to the opener.
import { h } from './dom.js';
import { iconButton } from './ui.js';
import { motionOff, settle } from '../motion.js';
import { t } from '../i18n.js';

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
const SHAPE = { modal: '', wide: ' dialog-wide', drawer: ' dialog-drawer', sheet: ' dialog-sheet' };

// showModal() already makes the page behind inert and closes on Esc; Tab is wrapped here so focus never leaves for the browser's own UI.
export function trapTab(el) {
  el.addEventListener('keydown', (e) => {
    if (e.key !== 'Tab') return;
    const items = [...el.querySelectorAll(FOCUSABLE)].filter((x) => x.offsetParent !== null);
    if (!items.length) { e.preventDefault(); return; }
    const first = items[0], last = items[items.length - 1];
    if (e.shiftKey && (document.activeElement === first || !el.contains(document.activeElement))) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  });
}

// The modal grows from the opener's center: the origin is that point in the dialog's own box.
export function originFrom(el, from) {
  const r = from?.getBoundingClientRect?.();
  if (!r || !r.width) return;
  const box = el.getBoundingClientRect();
  const x = Math.max(0, Math.min(box.width, r.left + r.width / 2 - box.left));
  const y = Math.max(0, Math.min(box.height, r.top + r.height / 2 - box.top));
  el.style.setProperty('--dlg-ox', `${Math.round(x)}px`);
  el.style.setProperty('--dlg-oy', `${Math.round(y)}px`);
}

// shape: modal | drawer | sheet (wide: true is the long-form modal). from: the opener (default: the focused control).
export function openDialog({ title, body, actions = [], wide = false, shape = wide ? 'wide' : 'modal', from = document.activeElement, label }) {
  const el = h('dialog', { class: `dialog${SHAPE[shape] ?? ''}`, 'aria-label': label ?? title });
  const opener = from instanceof HTMLElement && from !== document.body ? from : null;
  // Closing plays the exit first. Esc and the Close button both go through it; a second request is ignored.
  let closing = false;
  const close = async () => {
    if (closing || !el.open) return;
    closing = true;
    if (!motionOff()) { el.classList.add('is-closing'); await settle(el); }
    el.close();
  };
  el.addEventListener('cancel', (e) => { e.preventDefault(); close(); });
  el.addEventListener('close', () => { el.remove(); if (opener?.isConnected && !document.querySelector('dialog[open]')) opener.focus({ preventScroll: true }); });
  trapTab(el);
  el.append(
    h('div', { class: 'dialog-head' }, h('h2', { class: 'section-title' }, title), iconButton({ icon: 'x', label: t('common.close'), size: 'sm', onclick: close })),
    h('div', { class: 'dialog-body' }, body),
    ...(actions.length ? [h('div', { class: 'row dialog-actions' }, actions)] : []));
  document.body.append(el);
  el.showModal();
  if (shape === 'modal' || shape === 'wide') originFrom(el, opener);
  // Start in the body when it has a field. Otherwise on the main action, and on the safe one when the main action destroys.
  (el.querySelector('.dialog-body :is(input:not([type="hidden"]), select:not(.select-native), textarea, .select-face)')
    ?? el.querySelector('.dialog-actions .btn-primary:not(:disabled)')
    ?? el.querySelector('.dialog-actions .btn:not(.btn-danger, :disabled)'))?.focus();
  return { close, el };
}

export function confirmDialog({ title, body, confirm, danger = false }) {
  return new Promise((resolve) => {
    let answer = false;
    const dlg = openDialog({ title, body: h('p', { class: 'dim' }, body), actions: [
      h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')),
      h('button', { class: `btn ${danger ? 'btn-danger' : 'btn-primary'}`, type: 'button', onclick: () => { answer = true; dlg.close(); } }, confirm),
    ] });
    dlg.el.addEventListener('close', () => resolve(answer));
  });
}
