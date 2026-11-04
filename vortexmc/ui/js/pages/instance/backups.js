// The backups list inside the worlds card.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { badge, button, iconButton } from '../../components/ui.js';
import { confirmDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { formatBytes, formatWhen } from '../../components/format.js';
import { emptyNote } from '../../components/lightbox.js';

// run(start, doneMessage, after) is the card's task runner (progress, then reload); reload() just re-reads the list.
export function backupList(instance, backups, { busy, locked, run, reload }) {
  const restore = (b) => run(() => api.restore_backup(instance.id, b.id), '', (res) => {
    if (res.kind === 'instance') toast.success(`Restored as a new instance: ${res.name}`, { label: 'Open', onclick: () => { location.hash = `#/instance?id=${encodeURIComponent(res.new_instance_id)}`; } });
    else toast.success(`Restored as ${res.name}`);
  });
  const remove = async (b) => {
    const yes = await confirmDialog({ title: 'Delete this backup?', body: `${b.label || 'This backup'} from ${formatWhen(b.created, { lower: true })} will be removed from this computer. It cannot be undone.`, confirm: 'Delete', danger: true });
    if (!yes) return;
    try { await api.delete_backup(instance.id, b.id); await reload(); } catch (e) { toast.error(e.message); }
  };
  const row = (b) => h('div', { class: 'list-row' },
    h('div', { class: 'list-main' }, h('span', {}, b.kind === 'world' ? b.world || b.label : `${b.label} (whole instance)`),
      h('span', { class: 'dim world-meta' }, [formatWhen(b.created), formatBytes(b.size), b.files ? `${b.files} files` : ''].filter(Boolean).join(' · '))),
    badge(b.kind === 'world' ? 'World' : 'Instance', b.kind === 'world' ? 'info' : 'accent'),
    button({ label: 'Restore', icon: 'rotate-ccw', size: 'sm', disabled: busy, onclick: () => restore(b) }),
    iconButton({ icon: 'trash-2', label: 'Delete backup', size: 'sm', disabled: busy, onclick: () => remove(b) }));
  return h('div', { class: 'stack' },
    h('div', { class: 'row between' }, h('strong', {}, 'Backups'), locked ? h('span', { class: 'dim world-meta' }, 'Stop the game to back up.') : null),
    backups.length ? h('div', { class: 'list' }, backups.map(row)) : emptyNote('hard-drive', 'No backups yet. Back up a world above, or the whole instance.'));
}
