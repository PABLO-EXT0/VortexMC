// Updates for Horizon mods: a changelog preview before anything changes, update-all, and one Undo for the whole run.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { banner } from '../../components/ui.js';
import { openDialog } from '../../components/dialog.js';
import { markdown } from '../../components/markdown.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { t } from '../../i18n.js';

async function run(instance, files, onChanged) {
  try {
    const task = await api.horizon_update_mods(instance.id, files);
    const end = await waitTask(task.id);
    if (end.state === 'done') {
      const { change_id: change, updated, ready } = end.result;
      toast.success(ready ? t('hmods.updated', { count: updated.length }) : t('hmods.updated_prepare', { count: updated.length }), { label: t('common.undo'), onclick: () => api.horizon_rollback_mods(instance.id, change).then(onChanged, (e) => toast.error(e.message)) });
    } else if (end.state === 'error') toast.error(end.error);
  } catch (e) { toast.error(e.message); }
  onChanged();
}

// Resolves after the player chose. `only` narrows the preview to one mod's file.
export async function previewUpdates(instance, onChanged, only = null) {
  let list;
  try { list = (await api.horizon_check_updates(instance.id)).updates; } catch (e) { toast.error(e.message); return; }
  if (only) list = list.filter((u) => u.file === only);
  const usable = list.filter((u) => !u.blocked);
  if (!list.length) { toast.info(t('hmods.no_updates')); onChanged(); return; }
  const go = h('button', { class: 'btn btn-primary', type: 'button', disabled: !usable.length || null, onclick: () => { dlg.close(); run(instance, only ? [only] : null, onChanged); } }, icon('download'), t('hmods.update_n', { count: usable.length }));
  const dlg = openDialog({ title: t('hmods.updates_title'), wide: true, body: h('div', { class: 'stack' },
    usable.some((u) => u.kind === 'native') ? banner({ kind: 'info', body: t('hmods.native_update_note') }) : null,
    ...list.map((u) => h('section', { class: 'stack hupdate' },
      h('h4', {}, t('hmods.from_to', { name: u.name, from: u.from, to: u.version })),
      u.blocked ? h('p', { class: 'native-error' }, u.blocked) : (u.changelog ? markdown(u.changelog) : h('p', { class: 'dim' }, t('hmods.no_changelog')))))),
  actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')), go] });
}

export function updatesBar(instance, onChanged) {
  const el = h('div', { class: 'stack' });
  return { el, draw(view) {
    const open = view.mods.filter((m) => m.update && !m.update.blocked).length;
    const last = view.history?.[0];
    const undo = last ? h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => api.horizon_rollback_mods(instance.id, last.id).then(() => { toast.info(t('hmods.rolled_back')); onChanged(); }, (e) => toast.error(e.message)) }, icon('rotate-ccw'), t('hmods.roll_back', { label: last.label })) : null;
    const ready = open ? [banner({ kind: 'info', title: t('hmods.updates_ready', { count: open }), actions: [h('button', { class: 'btn btn-sm btn-primary', type: 'button', onclick: () => previewUpdates(instance, onChanged) }, icon('download'), t('hmods.review_updates'))] })] : [];
    el.replaceChildren(...ready, h('div', { class: 'row' }, h('button', { class: 'btn btn-sm', type: 'button', onclick: () => previewUpdates(instance, onChanged) }, icon('refresh-cw'), t('hmods.check_updates')), undo));
  } };
}
