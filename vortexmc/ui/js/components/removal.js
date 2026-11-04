// Deleting a world or a whole instance. Both can be large, so they are not a plain Undo toast:
// with a backup (and room in the trash) they move to the trash at once; without one the person picks
// "Move to trash" or "Delete permanently" in a dialog that shows the size.
import { api } from '../api.js';
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { formatBytes } from './format.js';
import { toast } from './toast.js';

function choose({ title, name, info, what }) {
  return new Promise((resolve) => {
    let answer = null;
    const done = (v) => { answer = v; dlg.close(); };
    const lines = [
      h('p', { class: 'dim' }, `${name} is ${formatBytes(info.size)}.`),
      info.backups ? h('p', { class: 'dim' }, `A backup of this ${what} exists.`) : h('p', { class: 'badge-warn' }, `There is no backup of this ${what}.`),
      info.fits ? h('p', { class: 'dim' }, `Move to trash keeps it for ${info.keep_days} days, and you can restore it from the Trash page.`)
        : h('p', { class: 'badge-warn' }, 'It is bigger than the trash allows, so it can only be deleted permanently. Raise the trash limit in Settings to keep it.'),
    ];
    const dlg = openDialog({ title, body: h('div', { class: 'stack' }, lines), actions: [
      h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, 'Cancel'),
      h('button', { class: 'btn btn-danger', type: 'button', onclick: () => done('permanent') }, 'Delete permanently'),
      info.fits ? h('button', { class: 'btn btn-primary', type: 'button', onclick: () => done('trash') }, 'Move to trash') : null,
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
  return remove({ what: 'instance', name: instance.name, title: `Delete ${instance.name}?`,
    info: () => api.instance_delete_info(instance.id), run: async (mode) => {
      const res = await api.delete_instance(instance.id, mode);
      if (res.trash_id) {
        toast.info(`Moved ${instance.name} to the trash`, { label: 'Undo', onclick: async () => {
          try { await api.restore_trash(res.trash_id, 'copy'); toast.info(`${instance.name} restored`); onUndone?.(); } catch (e) { toast.error(e.message); }
        } });
      } else toast.info(`Deleted ${instance.name}`);
      return res;
    } });
}

export function removeWorld(instance, world, onChanged) {
  return remove({ what: 'world', name: world.title, title: `Delete ${world.title}?`,
    info: () => api.world_delete_info(instance.id, world.folder), run: async (mode) => {
      const res = await api.delete_world(instance.id, world.folder, mode);
      if (res.trash_id) {
        toast.info(`Moved ${world.title} to the trash`, { label: 'Undo', onclick: async () => {
          try { await api.restore_trash(res.trash_id, 'copy'); toast.info(`${world.title} restored`); } catch (e) { toast.error(e.message); }
          onChanged?.();
        } });
      } else toast.info(`Deleted ${world.title}`);
      onChanged?.();
      return res;
    } });
}
