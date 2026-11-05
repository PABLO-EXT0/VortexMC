// Deleting a world or a whole instance. Both can be large, so they are not a plain Undo toast:
// with a backup (and room in the trash) they move to the trash at once; without one the person picks
// "Move to trash" or "Delete permanently" in a dialog that shows the size.
import { api } from '../api.js';
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { formatBytes } from './format.js';
import { toast } from './toast.js';
import { t } from '../i18n.js';

function choose({ title, name, info, what }) {
  return new Promise((resolve) => {
    let answer = null;
    const done = (v) => { answer = v; dlg.close(); };
    const lines = [
      h('p', { class: 'dim' }, t('removal.name_is_bytes', { name, bytes: formatBytes(info.size) })),
      info.backups ? h('p', { class: 'dim' }, t('removal.a_backup_of_this_what_exists', { what })) : h('p', { class: 'badge-warn' }, t('removal.there_is_no_backup_of_this', { what })),
      info.fits ? h('p', { class: 'dim' }, t('removal.move_to_trash_keeps_it_for', { keep_days: info.keep_days }))
        : h('p', { class: 'badge-warn' }, t('removal.it_is_bigger_than_the_trash')),
    ];
    const dlg = openDialog({ title, body: h('div', { class: 'stack' }, lines), actions: [
      h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')),
      h('button', { class: 'btn btn-danger', type: 'button', onclick: () => done('permanent') }, t('removal.delete_permanently')),
      info.fits ? h('button', { class: 'btn btn-primary', type: 'button', onclick: () => done('trash') }, t('removal.move_to_trash')) : null,
    ].filter(Boolean) });
    dlg.el.addEventListener('close', () => resolve(answer));
  });
}

// Returns {mode, trash_id} when something was removed, or null when the person backed out or it failed.
async function remove({ what, name, title, info, run }) {
  let details;
  try { details = await info(); } catch (e) { toast.error(e.message); return null; }
  let mode = 'trash';
  if (details.needs_confirm || !details.fits) {
    mode = await choose({ title, name, info: details, what });
    if (!mode) return null;
  }
  try { return await run(mode); } catch (e) { toast.error(e.message); return null; }
}

export function removeInstance(instance, onUndone) {
  return remove({ what: 'instance', name: instance.name, title: t('removal.delete_name', { name: instance.name }),
    info: () => api.instance_delete_info(instance.id), run: async (mode) => {
      const res = await api.delete_instance(instance.id, mode);
      if (res.trash_id) {
        toast.info(t('removal.moved_name_to_the_trash', { name: instance.name }), { label: t('common.undo'), onclick: async () => {
          try { await api.restore_trash(res.trash_id, 'copy'); toast.info(`${instance.name} restored`); onUndone?.(); } catch (e) { toast.error(e.message); }
        } });
      } else toast.info(t('removal.deleted_name', { name: instance.name }));
      return res;
    } });
}

export function removeWorld(instance, world, onChanged) {
  return remove({ what: 'world', name: world.title, title: t('removal.delete_title', { title: world.title }),
    info: () => api.world_delete_info(instance.id, world.folder), run: async (mode) => {
      const res = await api.delete_world(instance.id, world.folder, mode);
      if (res.trash_id) {
        toast.info(t('removal.moved_title_to_the_trash', { title: world.title }), { label: t('common.undo'), onclick: async () => {
          try { await api.restore_trash(res.trash_id, 'copy'); toast.info(`${world.title} restored`); } catch (e) { toast.error(e.message); }
          onChanged?.();
        } });
      } else toast.info(t('removal.deleted_title', { title: world.title }));
      onChanged?.();
      return res;
    } });
}
