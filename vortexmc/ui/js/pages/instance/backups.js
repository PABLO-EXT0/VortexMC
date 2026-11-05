// The backups list inside the worlds card.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { badge, button, iconButton } from '../../components/ui.js';
import { confirmDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { formatBytes, formatWhen } from '../../components/format.js';
import { emptyNote } from '../../components/lightbox.js';
import { t } from '../../i18n.js';

// run(start, doneMessage, after) is the card's task runner (progress, then reload); reload() just re-reads the list.
export function backupList(instance, backups, { busy, locked, run, reload }) {
  const restore = (b) => run(() => api.restore_backup(instance.id, b.id), '', (res) => {
    if (res.kind === 'instance') toast.success(t('instance_backups.restored_as_a_new_instance_name', { name: res.name }), { label: t('common.open'), onclick: () => { location.hash = `#/instance?id=${encodeURIComponent(res.new_instance_id)}`; } });
    else toast.success(t('instance_backups.restored_as_name', { name: res.name }));
  });
  const remove = async (b) => {
    const yes = await confirmDialog({ title: t('instance_backups.delete_this_backup'), body: t('instance_backups.label_from_when_will_be_removed', { label: b.label || t('instance_backups.this_backup'), when: formatWhen(b.created, { lower: true }) }), confirm: t('common.delete'), danger: true });
    if (!yes) return;
    try { await api.delete_backup(instance.id, b.id); await reload(); } catch (e) { toast.error(e.message); }
  };
  const row = (b) => h('div', { class: 'list-row' },
    h('div', { class: 'list-main' }, h('span', {}, b.kind === 'world' ? b.world || b.label : t('instance_backups.label_whole_instance', { label: b.label })),
      h('span', { class: 'dim world-meta' }, [formatWhen(b.created), formatBytes(b.size), b.files ? `${b.files} files` : ''].filter(Boolean).join(' · '))),
    badge(b.kind === 'world' ? t('common.world') : t('common.instance'), b.kind === 'world' ? 'info' : 'accent'),
    button({ label: t('common.restore'), icon: 'rotate-ccw', size: 'sm', disabled: busy, onclick: () => restore(b) }),
    iconButton({ icon: 'trash-2', label: t('instance_backups.delete_backup'), size: 'sm', disabled: busy, onclick: () => remove(b) }));
  return h('div', { class: 'stack' },
    h('div', { class: 'row between' }, h('strong', {}, t('instance_backups.backups')), locked ? h('span', { class: 'dim world-meta' }, t('instance_backups.stop_the_game_to_back_up')) : null),
    backups.length ? h('div', { class: 'list' }, backups.map(row)) : emptyNote('hard-drive', t('instance_backups.no_backups_yet_back_up_a')));
}
