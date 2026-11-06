// The backups list inside the worlds card.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { badge, button, iconButton } from '../../components/ui.js';
import { confirmDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { formatBytes, formatDate, formatTime, formatWhen } from '../../components/format.js';
import { emptyState } from '../../components/states.js';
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
  const row = (b) => h('div', { class: 'list-row backup-row', dataset: { flip: b.id } },
    h('div', { class: 'list-main' }, h('span', {}, b.kind === 'world' ? b.world || b.label : t('instance_backups.label_whole_instance', { label: b.label })),
      h('span', { class: 'dim world-meta' }, [formatTime(new Date(b.created * 1000)), formatBytes(b.size), b.files ? t('instance_backups.files', { count: b.files }) : ''].filter(Boolean).join(' · '))),
    badge(b.kind === 'world' ? t('common.world') : t('common.instance'), b.kind === 'world' ? 'info' : 'accent'),
    h('div', { class: 'row-acts' },
      button({ label: t('common.restore'), icon: 'rotate-ccw', size: 'sm', disabled: busy, onclick: () => restore(b) }),
      iconButton({ icon: 'trash-2', label: t('instance_backups.delete_backup'), size: 'sm', disabled: busy, onclick: () => remove(b) })));
  // Newest day first: a timeline answers "what did I have before it broke?" faster than a flat list.
  const days = new Map();
  for (const b of [...backups].sort((x, y) => y.created - x.created)) {
    const day = formatDate(new Date(b.created * 1000));
    days.set(day, [...(days.get(day) ?? []), b]);
  }
  const total = backups.reduce((n, b) => n + (b.size || 0), 0);
  return h('div', { class: 'stack backups' },
    h('div', { class: 'row between' }, h('strong', {}, t('instance_backups.backups')),
      h('span', { class: 'dim world-meta' }, locked ? t('instance_backups.stop_the_game_to_back_up') : backups.length ? t('instance_backups.total', { count: backups.length, size: formatBytes(total) }) : '')),
    backups.length ? h('div', { class: 'backup-days' }, [...days].map(([day, list]) => h('section', { class: 'backup-day' }, h('h4', { class: 'backup-date' }, day), h('div', { class: 'list' }, list.map(row)))))
      : emptyState({ flat: true, iconName: 'hard-drive', title: t('instance_backups.no_backups_title'), body: instance.type === 'horizon' ? t('instance_backups.no_backups_yet_horizon') : t('instance_backups.no_backups_yet_back_up_a') }));
}
