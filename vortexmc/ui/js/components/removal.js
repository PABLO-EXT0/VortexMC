// Deleting a whole instance (and, since P10, a world). An instance can be large, so it is not a plain Undo toast:
// with a backup (and room in the trash) it moves to the trash at once; without one the person picks
// "Move to trash" or "Delete permanently" in a dialog that shows the size. Worlds go to the world trash with Undo.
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

// P10: a world always goes to the world trash (no size limit per world, its own number of days). The only question is
// when the world trash would go over its size limit: nothing is purged early without asking, so the person picks.
async function makeRoom(info, title) {
  if (!info.over_cap) return true;
  const answer = await new Promise((resolve) => {
    let pick = null;
    const done = (v) => { pick = v; dlg.close(); };
    const names = (info.make_room_names ?? []).join(', ');
    const dlg = openDialog({ title, body: h('div', { class: 'stack' },
      h('p', { class: 'dim' }, t('removal.world_trash_full', { size: formatBytes(info.size) })),
      names ? h('p', { class: 'dim' }, t('removal.oldest_worlds', { names })) : null), actions: [
      h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')),
      info.make_room?.length ? h('button', { class: 'btn btn-danger', type: 'button', onclick: () => done('room') }, t('removal.delete_oldest', { count: info.make_room.length })) : null,
      h('button', { class: 'btn btn-primary', type: 'button', onclick: () => done('keep') }, t('removal.keep_all_over_the_limit')),
    ].filter(Boolean) });
    dlg.el.addEventListener('close', () => resolve(pick));
  });
  if (!answer) return false;
  if (answer === 'room') { try { await api.purge_world_trash(info.make_room); } catch (e) { toast.error(e.message); return false; } }
  return true;
}

const restoreWorld = async (id, title, onChanged) => {
  try { const r = await api.restore_world_trash(id, '', 'rename'); toast.info(t('removal.restored_title', { title: r.name || title })); } catch (e) { toast.error(e.message); }
  onChanged?.();
};

export async function removeWorld(instance, world, onChanged) {
  let info;
  try { info = await api.world_delete_info(instance.id, world.folder); } catch (e) { toast.error(e.message); return null; }
  if (!(await makeRoom(info, t('removal.delete_title', { title: world.title })))) return null;
  let res;
  try { res = await api.delete_world(instance.id, world.folder, 'trash'); } catch (e) { toast.error(e.message); return null; }
  toast.info(t('removal.moved_title_to_the_world_trash', { title: world.title, count: info.keep_days }), { label: t('common.undo'), onclick: () => restoreWorld(res.trash_id, world.title, onChanged) });
  onChanged?.();
  return res;
}

// Several at once (the Worlds toolbar): one size question for all of them, one Undo that brings them all back.
export async function removeWorlds(instance, worlds, onChanged) {
  if (!worlds.length) return null;
  if (worlds.length === 1) return removeWorld(instance, worlds[0], onChanged);
  const ids = [];
  try {
    const infos = await Promise.all(worlds.map((w) => api.world_delete_info(instance.id, w.folder)));
    const total = infos.reduce((n, i) => n + i.size, 0);
    const worst = infos.find((i) => i.over_cap);
    if (worst && !(await makeRoom({ ...worst, size: total }, t('removal.delete_n_worlds', { count: worlds.length })))) return null;
    for (const w of worlds) ids.push((await api.delete_world(instance.id, w.folder, 'trash')).trash_id);
  } catch (e) { toast.error(e.message); }
  if (ids.length) {
    toast.info(t('removal.moved_n_to_the_world_trash', { count: ids.length }), { label: t('common.undo'), onclick: async () => {
      for (const id of ids) { try { await api.restore_world_trash(id, '', 'rename'); } catch (e) { toast.error(e.message); } }
      onChanged?.();
    } });
  }
  onChanged?.();
  return ids;
}
