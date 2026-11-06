// The optional drawn title bar (Settings > Layout, ui.title_bar; the window opens frameless, so it applies on restart).
// Only .titlebar-drag moves the window, so the buttons stay buttons. A frameless window has no system edges on Windows
// and most Linux desktops, so grips on the right and bottom edges resize it through the bridge, one call per frame.
import { api } from '../api.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { iconButton } from './ui.js';
import { toast } from './toast.js';
import { t } from '../i18n.js';

const MIN_W = 900, MIN_H = 600;   // matches MIN_SIZE in main.py
const fail = (e) => toast.error(e.message);

function grip(side) {
  const el = h('div', { class: `window-grip grip-${side}`, 'aria-hidden': 'true' });
  let start = null, wanted = null, busy = false;
  const send = () => {
    if (busy || !wanted) return;
    const size = wanted; wanted = null; busy = true;
    api.window_resize(size.w, size.h).catch(() => {}).finally(() => { busy = false; requestAnimationFrame(send); });
  };
  el.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    start = { x: e.screenX, y: e.screenY, w: window.outerWidth, h: window.outerHeight };
    el.setPointerCapture(e.pointerId);
    e.preventDefault();
  });
  el.addEventListener('pointermove', (e) => {
    if (!start) return;
    wanted = {
      w: Math.max(MIN_W, side === 's' ? start.w : start.w + e.screenX - start.x),
      h: Math.max(MIN_H, side === 'e' ? start.h : start.h + e.screenY - start.y),
    };
    requestAnimationFrame(send);
  });
  const end = () => { start = null; };
  el.addEventListener('pointerup', end);
  el.addEventListener('pointercancel', end);
  return el;
}

export function initTitlebar(host) {
  const root = document.documentElement;
  if (root.dataset.titlebar !== 'on') return;
  const maxIcon = h('span', { class: 'titlebar-icon' }, icon('square', 16));
  const setMax = (on) => {
    root.dataset.maximized = on ? 'on' : 'off';
    maxBtn.setAttribute('aria-label', on ? t('shell.restore_window') : t('shell.maximize_window'));
    maxIcon.replaceChildren(icon(on ? 'copy' : 'square', 16));
  };
  const toggle = () => api.window_action('maximize').then((r) => setMax(r.maximized)).catch(fail);
  const maxBtn = h('button', { class: 'btn btn-ghost btn-icon window-btn', type: 'button', onclick: toggle }, maxIcon);
  const drag = h('div', { class: 'titlebar-drag pywebview-drag-region', ondblclick: toggle },
    h('span', { class: 'brand-mark', 'aria-hidden': 'true' }), h('span', { class: 'titlebar-name' }, t('shell.app_name')));
  const controls = h('div', { class: 'titlebar-controls', role: 'group', 'aria-label': t('shell.window_controls') },
    iconButton({ icon: 'minus', label: t('shell.minimize_window'), class: 'btn btn-ghost btn-icon window-btn', onclick: () => api.window_action('minimize').catch(fail) }),
    maxBtn,
    iconButton({ icon: 'x', label: t('shell.close_window'), class: 'btn btn-ghost btn-icon window-btn window-close', onclick: () => api.window_action('close').catch(fail) }));
  host.hidden = false;
  host.append(drag, controls);
  document.body.append(grip('e'), grip('s'), grip('se'));
  setMax(false);
}
