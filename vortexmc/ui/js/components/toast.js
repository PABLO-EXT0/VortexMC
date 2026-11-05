import { h } from './dom.js';
import { icon } from './icons.js';
import { iconButton } from './ui.js';
import { enterItem, flip, removeItem } from '../motion.js';
import { announce } from './live.js';
import { t } from '../i18n.js';

const ICON = { info: 'info', success: 'circle-check', error: 'circle-x' };
const MAX = 4;
const UNDO_MS = 10000;
let seq = 0;
const undos = [];   // Undo toasts still on screen, newest last: Ctrl+Z runs the newest

// action: { label, onclick } adds a button (Undo). Any click on it dismisses the toast.
function show(message, kind, ms, action = null) {
  const host = document.getElementById('toasts');
  if (!host) return;
  let gone = false;
  const entry = action ? { run: () => { dismiss(); action.onclick(); } } : null;
  const dismiss = () => {
    if (gone) return;
    gone = true;
    const at = undos.indexOf(entry);
    if (at >= 0) undos.splice(at, 1);
    removeItem(host, el);
  };   // fades out, the others slide down
  const el = h('div', { class: `toast ${kind}`, dataset: { flip: `t${++seq}` } },
    h('span', { class: 'toast-icon' }, icon(ICON[kind] ?? 'info')),
    h('div', { class: 'toast-body' }, message),
    action ? h('button', { class: 'btn btn-sm', type: 'button', onclick: entry.run }, action.label) : null,
    iconButton({ icon: 'x', label: t('toast.dismiss'), size: 'sm', onclick: dismiss }));
  flip(host, () => {
    host.append(el);
    while (host.children.length > MAX) host.firstChild.remove();
  }, { enter: false });
  if (entry) undos.push(entry);
  enterItem(el);
  announce(action ? t('toast.message_label_control_z', { message, label: action.label }) : message, { urgent: kind === 'error' });
  // The clock stops while the pointer or the keyboard is on the toast, so it can be read and reached.
  let timer = setTimeout(dismiss, ms);
  const hold = () => clearTimeout(timer);
  const resume = () => { clearTimeout(timer); timer = setTimeout(dismiss, ms); };
  el.addEventListener('pointerenter', hold);
  el.addEventListener('pointerleave', resume);
  el.addEventListener('focusin', hold);
  el.addEventListener('focusout', resume);
}

export const toast = {
  info: (m, action) => show(m, 'info', action ? UNDO_MS : 3500, action),
  success: (m, action) => show(m, 'success', action ? UNDO_MS : 3000, action),
  error: (m) => show(m, 'error', 7000),
};

// Ctrl+Z: run the newest Undo that is still showing. Returns false when there is none.
export function undoLast() {
  const last = undos[undos.length - 1];
  if (!last) return false;
  last.run();
  return true;
}
