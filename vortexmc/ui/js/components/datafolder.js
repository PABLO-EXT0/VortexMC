// Where VortexMC keeps its files: shows the folder, lets the player pick another one, and explains that the change
// needs a restart. Used by the first-run setup and by Settings. `onRestart` runs before the app restarts (the setup saves its step).
import { api } from '../api.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { banner, skeletonLines } from './ui.js';
import { toast } from './toast.js';
import { t } from '../i18n.js';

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
        h('div', { class: 'folder-text' }, h('div', { class: 'dim t-caption' }, view.is_default ? t('datafolder.current_folder_default') : t('datafolder.current_folder')), h('code', { class: 'folder-path' }, view.path))),
      view.locked
        ? banner({ kind: 'info', title: t('datafolder.set_when_vortexmc_was_started'), body: t('datafolder.this_copy_was_started_with_its') })
        : h('div', { class: 'row tight' },
          btn(t('datafolder.choose_another_folder'), 'folder-open', () => run(() => api.choose_data_folder())),
          btn(t('common.open'), 'external-link', () => api.open_folder('data').catch(fail)),
          view.is_default && !view.pending ? null : btn(t('datafolder.use_the_default'), 'rotate-ccw', () => run(() => api.reset_data_folder()))),
      view.pending ? banner({ kind: 'warning', title: t('datafolder.restart_to_use_the_new_folder'),
        body: h('span', {}, t('datafolder.vortexmc_will_use'), h('code', {}, view.pending), ' after it restarts. Your settings are copied there; nothing else is moved.'),
        actions: [h('button', { class: 'btn btn-sm btn-primary', type: 'button', disabled: busy || null, onclick: restart }, icon('refresh-cw'), t('datafolder.restart_now')),
          h('button', { class: 'btn btn-sm', type: 'button', disabled: busy || null, onclick: () => run(() => api.reset_data_folder()) }, t('datafolder.keep_the_current_folder'))] }) : null,
    ].filter(Boolean));
  }

  api.get_data_folder().then(set, (e) => {
    host.replaceChildren(banner({ kind: 'danger', title: t('datafolder.could_not_read_the_data_folder'), body: e.message,
      actions: [h('button', { class: 'btn btn-sm', type: 'button', onclick: () => location.reload() }, t('common.try_again'))] }));
  });
  host.restart = restart;
  return host;
}
