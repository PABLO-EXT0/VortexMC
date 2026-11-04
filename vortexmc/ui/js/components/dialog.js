// Modal built on <dialog>, which brings focus trapping and Esc for free.
import { h } from './dom.js';

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

// showModal() already makes the page behind inert and closes on Esc; Tab is wrapped here so focus never leaves for the browser's own UI.
function trapTab(el) {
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
  const close = () => { el.close(); };
  el.addEventListener('close', () => el.remove());
  trapTab(el);
  el.append(h('h2', { class: 'section-title' }, title), h('div', { class: 'dialog-body' }, body),
    h('div', { class: 'row dialog-actions' }, actions));
  document.body.append(el);
  el.showModal();
  return { close, el };
}

export function confirmDialog({ title, body, confirm, danger = false }) {
  return new Promise((resolve) => {
    let answer = false;
    const dlg = openDialog({ title, body: h('p', { class: 'dim' }, body), actions: [
      h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, 'Cancel'),
      h('button', { class: `btn ${danger ? 'btn-danger' : 'btn-primary'}`, type: 'button', onclick: () => { answer = true; dlg.close(); } }, confirm),
    ] });
    dlg.el.addEventListener('close', () => resolve(answer));
  });
}
