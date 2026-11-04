// Where VortexMC keeps its files: shows the folder, lets the player pick another one, and explains that the change
// needs a restart. Used by the first-run setup and by Settings. `onRestart` runs before the app restarts (the setup saves its step).
import { api } from '../api.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { banner, skeletonLines } from './ui.js';
import { toast } from './toast.js';

const fail = (e) => toast.error(e.message || String(e));

export function dataFolderPanel({ onRestart, onState } = {}) {
  const host = h('div', { class: 'stack' }, skeletonLines(2));
  let view = null;
  let busy = false;

  const set = (next) => { view = next; onState?.(view); draw(); };
  const run = async (fn) => {
    busy = true; draw();
    try { const next = await fn(); if (next) set(next); } catch (e) { fail(e); }
    busy = false; draw();
  };
  const restart = async () => {
    busy = true; draw();
    try { await onRestart?.(); await api.restart_app(); } catch (e) { fail(e); busy = false; draw(); }
  };

  function draw() {
    if (!view) return;
    const btn = (label, name, onclick, extra = {}) => h('button', { class: 'btn btn-sm', type: 'button', disabled: busy || extra.disabled || null, onclick }, icon(name), label);
    host.replaceChildren(...[
      h('div', { class: 'folder-row' },
        h('span', { class: 'folder-icon', 'aria-hidden': 'true' }, icon('folder')),
        h('div', { class: 'folder-text' }, h('div', { class: 'dim t-caption' }, view.is_default ? 'Current folder (default)' : 'Current folder'), h('code', { class: 'folder-path' }, view.path))),
      view.locked
        ? banner({ kind: 'info', title: 'Set when VortexMC was started', body: 'This copy was started with its own data folder, so it cannot be changed here.' })
        : h('div', { class: 'row tight' },
          btn('Choose another folder', 'folder-open', () => run(() => api.choose_data_folder())),
          btn('Open', 'external-link', () => api.open_folder('data').catch(fail)),
          view.is_default && !view.pending ? null : btn('Use the default', 'rotate-ccw', () => run(() => api.reset_data_folder()))),
      view.pending ? banner({ kind: 'warning', title: 'Restart to use the new folder',
        body: h('span', {}, 'VortexMC will use ', h('code', {}, view.pending), ' after it restarts. Your settings are copied there; nothing else is moved.'),
        actions: [h('button', { class: 'btn btn-sm btn-primary', type: 'button', disabled: busy || null, onclick: restart }, icon('refresh-cw'), 'Restart now'),
          h('button', { class: 'btn btn-sm', type: 'button', disabled: busy || null, onclick: () => run(() => api.reset_data_folder()) }, 'Keep the current folder')] }) : null,
    ].filter(Boolean));
  }

  api.get_data_folder().then(set, (e) => {
    host.replaceChildren(banner({ kind: 'danger', title: 'Could not read the data folder setting', body: e.message,
      actions: [h('button', { class: 'btn btn-sm', type: 'button', onclick: () => location.reload() }, 'Try again')] }));
  });
  host.restart = restart;
  return host;
}
