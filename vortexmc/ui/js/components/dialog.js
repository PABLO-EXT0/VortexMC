// Modal built on <dialog>, which brings focus trapping and Esc for free.
import { h } from './dom.js';
import { iconButton } from './ui.js';
import { motionOff, settle } from '../motion.js';
import { t } from '../i18n.js';

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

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

export function openDialog({ title, body, actions = [], wide = false }) {
  const el = h('dialog', { class: `dialog${wide ? ' dialog-wide' : ''}`, 'aria-label': title });
  // Closing plays the exit first. Esc and the Close button both go through it; a second request is ignored.
  let closing = false;
  const close = async () => {
    if (closing || !el.open) return;
    closing = true;
    if (!motionOff()) { el.classList.add('is-closing'); await settle(el); }
    el.close();
  };
  el.addEventListener('cancel', (e) => { e.preventDefault(); close(); });
  el.addEventListener('close', () => el.remove());
  trapTab(el);
  el.append(
    h('div', { class: 'dialog-head' }, h('h2', { class: 'section-title' }, title), iconButton({ icon: 'x', label: t('common.close'), size: 'sm', onclick: close })),
    h('div', { class: 'dialog-body' }, body),
    h('div', { class: 'row dialog-actions' }, actions));
  document.body.append(el);
  el.showModal();
  // Start in the body when it has a field; otherwise the first button (usually Close) keeps focus.
  el.querySelector('.dialog-body :is(input, select, textarea)')?.focus();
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
