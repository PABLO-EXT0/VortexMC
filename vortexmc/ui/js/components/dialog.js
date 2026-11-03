// Modal built on <dialog>, which brings focus trapping and Esc for free.
import { h } from './dom.js';

export function openDialog({ title, body, actions = [] }) {
  const el = h('dialog', { class: 'dialog', 'aria-label': title });
  const close = () => { el.close(); };
  el.addEventListener('close', () => el.remove());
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
