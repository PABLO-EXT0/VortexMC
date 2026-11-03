import { h } from './dom.js';

function show(message, kind, ms) {
  const host = document.getElementById('toasts');
  if (!host) return;
  const el = h('div', { class: `toast ${kind}`, role: kind === 'error' ? 'alert' : 'status', title: 'Click to dismiss' }, message);
  const close = () => el.remove();
  el.addEventListener('click', close);
  host.append(el);
  while (host.children.length > 4) host.firstChild.remove();
  setTimeout(close, ms);
}

export const toast = {
  info: (m) => show(m, 'info', 3500),
  success: (m) => show(m, 'success', 3000),
  error: (m) => show(m, 'error', 7000),
};
