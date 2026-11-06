// Toasts: they spring in, the stack slides when one leaves (flip.js), a thin line shows the time left, the timer stops
// while the pointer or focus is on a toast, a sideways swipe dismisses, and an Undo action is reachable with Ctrl+Z.
// The same message again counts up on the toast already showing. The stack sits in the top layer, above open dialogs.
import { h } from './dom.js';
import { icon } from './icons.js';
import { iconButton } from './ui.js';
import { enterItem, flip, motionOff, pulse, removeItem, settle } from '../motion.js';
import { announce } from './live.js';
import { t } from '../i18n.js';

const ICON = { info: 'info', success: 'circle-check', error: 'circle-x', warning: 'triangle-alert' };
const MAX = 4;
const UNDO_MS = 10000;
const SWIPE_PX = 72;   // a drag this far sideways dismisses
let seq = 0;
const undos = [];   // Undo toasts still on screen, newest last: Ctrl+Z runs the newest
const showing = new Map();   // toast element -> { dismiss, repeat, key }

// Raised again whenever a dialog is open: the top layer stacks in the order things entered it.
function raise(host) {
  if (!host.showPopover) return;
  if (!host.hasAttribute('popover')) host.setAttribute('popover', 'manual');
  if (host.matches(':popover-open')) { if (!document.querySelector('dialog[open]')) return; host.hidePopover(); }
  host.showPopover();
}

// Drag sideways to throw the toast away; a short drag springs back.
function swipeable(el, dismiss) {
  let start = null;
  el.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || e.target.closest('button')) return;
    start = { x: e.clientX, id: e.pointerId };
    el.setPointerCapture(e.pointerId);
  });
  el.addEventListener('pointermove', (e) => {
    if (!start || e.pointerId !== start.id) return;
    const dx = e.clientX - start.x;
    if (Math.abs(dx) > 3) el.classList.add('is-dragging');
    el.style.transform = `translateX(${dx}px)`;
    el.style.opacity = String(Math.max(0.2, 1 - Math.abs(dx) / (SWIPE_PX * 3)));
  });
  const end = async (e) => {
    if (!start || e.pointerId !== start.id) return;
    const dx = e.clientX - start.x;
    start = null;
    el.classList.remove('is-dragging');
    if (Math.abs(dx) < SWIPE_PX) { el.style.transform = ''; el.style.opacity = ''; return; }
    el.style.transform = `translateX(${Math.sign(dx) * (el.offsetWidth + 40)}px)`;
    el.style.opacity = '0';
    if (!motionOff()) await settle(el);
    dismiss(true);
  };
  el.addEventListener('pointerup', end);
  el.addEventListener('pointercancel', end);
}

// action: { label, onclick } adds a button (Undo). Any click on it dismisses the toast.
function show(message, kind, ms, action = null) {
  const host = document.getElementById('toasts');
  if (!host) return;
  const key = `${kind}|${message}`;
  if (!action) for (const t of showing.values()) if (t.key === key) { t.repeat(); return; }
  let gone = false;
  const entry = action ? { run: () => { dismiss(); action.onclick(); } } : null;
  const dismiss = (thrown = false) => {
    if (gone) return;
    gone = true;
    clearTimeout(timer);
    showing.delete(el);
    const at = undos.indexOf(entry);
    if (at >= 0) undos.splice(at, 1);
    if (thrown) flip(host, () => el.remove()); else removeItem(host, el);   // fades out, the others slide down
  };
  const count = h('span', { class: 'toast-count', hidden: true });
  const el = h('div', { class: `toast ${kind}`, dataset: { flip: `t${++seq}` }, style: { '--toast-ms': `${ms}ms` } },
    h('span', { class: 'toast-icon' }, icon(ICON[kind] ?? 'info')),
    h('div', { class: 'toast-body' }, message), count,
    action ? h('button', { class: 'btn btn-sm', type: 'button', onclick: entry.run }, action.label) : null,
    iconButton({ icon: 'x', label: t('toast.dismiss'), size: 'sm', onclick: () => dismiss() }),
    h('span', { class: 'toast-life', 'aria-hidden': 'true' }));
  raise(host);
  flip(host, () => host.append(el), { enter: false });
  const live = [...host.children].filter((n) => showing.has(n));
  while (live.length >= MAX) showing.get(live.shift()).dismiss();   // the oldest leaves properly, and takes its Undo with it
  if (entry) undos.push(entry);
  enterItem(el);
  swipeable(el, dismiss);
  document.dispatchEvent(new CustomEvent('vx:toast', { detail: { kind } }));   // sound.js listens
  announce(action ? t('toast.message_label_control_z', { message, label: action.label }) : message, { urgent: kind === 'error' });
  // The clock stops while the pointer or the keyboard is on the toast, so it can be read and reached.
  let left = ms, startedAt = performance.now(), held = 0;
  let timer = setTimeout(dismiss, ms);
  const hold = () => { if (held++) return; clearTimeout(timer); left = Math.max(800, left - (performance.now() - startedAt)); };
  const resume = () => { held = Math.max(0, held - 1); if (held || gone) return; startedAt = performance.now(); timer = setTimeout(dismiss, left); };
  el.addEventListener('pointerenter', hold);
  el.addEventListener('pointerleave', resume);
  el.addEventListener('focusin', hold);
  el.addEventListener('focusout', resume);
  let times = 1;
  showing.set(el, { key, dismiss, repeat: () => {
    count.hidden = false;
    count.textContent = t('toast.repeated', { count: ++times });
    pulse(count, 'is-swapped-self');
    clearTimeout(timer); left = ms; startedAt = performance.now();
    if (!held) timer = setTimeout(dismiss, ms);
    const life = el.querySelector('.toast-life');
    life.getAnimations().forEach((a) => { a.currentTime = 0; });
  } });
}

export const toast = {
  info: (m, action) => show(m, 'info', action ? UNDO_MS : 3500, action),
  success: (m, action) => show(m, 'success', action ? UNDO_MS : 3000, action),
  warning: (m, action) => show(m, 'warning', action ? UNDO_MS : 5000, action),
  error: (m) => show(m, 'error', 7000),
};

// Ctrl+Z: run the newest Undo that is still showing. Returns false when there is none.
export function undoLast() {
  const last = undos[undos.length - 1];
  if (!last) return false;
  last.run();
  return true;
}
