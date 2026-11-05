// Settings > Trash: how long deleted items stay and how much space they may use.
import { api, on } from '../../api.js';
import { store } from '../../store.js';
import { adopt } from '../../theme.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { field, slider } from '../../components/controls.js';
import { formatBytes } from '../../components/format.js';
import { toast } from '../../components/toast.js';
import { t as tr } from '../../i18n.js';

const fail = (e) => toast.error(e.message || String(e));

export function trashSection() {
  const t = store.get().config.trash;
  const usage = h('p', { class: 'dim', role: 'status' }, ' ');
  const show = (s) => { usage.textContent = s.count ? tr('storage.usage', { count: s.count, size: formatBytes(s.size), max: formatBytes(s.max_bytes) }) : tr('settings_storage.the_trash_is_empty'); };
  const load = () => api.list_trash().then((r) => show(r.stats), () => {});
  const save = (patch) => api.set_config({ trash: patch }).then((c) => { adopt(c); return load(); }, fail);
  const section = h('section', { class: 'card', id: 'trash' }, h('h2', { class: 'section-title' }, tr('common.trash')),
    h('p', { class: 'dim' }, tr('settings_storage.deleted_mods_screenshots_worlds_and_instances')),
    h('div', { class: 'settings-body' },
      field(tr('settings_storage.keep_for'), slider({ name: 'keep_days', label: tr('settings_storage.keep_deleted_items_for'), min: 1, max: 90, value: t.keep_days, unit: ' days', onCommit: (v) => save({ keep_days: v }) })),
      field(tr('settings_storage.size_limit'), slider({ name: 'max_mb', label: tr('settings_storage.trash_size_limit'), min: 256, max: 20480, step: 256, value: Math.min(t.max_mb, 20480), unit: ' MB', onCommit: (v) => save({ max_mb: v }) }),
        tr('settings_storage.a_world_or_instance_bigger_than')),
      usage,
      h('div', { class: 'row' }, h('a', { class: 'btn', href: '#/trash' }, icon('trash-2'), tr('settings_storage.open_the_trash')))));
  const off = on('trash', (s) => { if (section.isConnected) show(s); else off(); });
  load();
  return section;
}
