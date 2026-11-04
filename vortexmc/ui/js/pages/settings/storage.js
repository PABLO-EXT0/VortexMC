// Settings > Trash: how long deleted items stay and how much space they may use.
import { api, on } from '../../api.js';
import { store } from '../../store.js';
import { adopt } from '../../theme.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { field, slider } from '../../components/controls.js';
import { formatBytes } from '../../components/format.js';
import { toast } from '../../components/toast.js';

const fail = (e) => toast.error(e.message || String(e));

export function trashSection() {
  const t = store.get().config.trash;
  const usage = h('p', { class: 'dim', role: 'status' }, ' ');
  const show = (s) => { usage.textContent = s.count ? `${s.count} item${s.count === 1 ? '' : 's'}, ${formatBytes(s.size)} of ${formatBytes(s.max_bytes)} used.` : 'The trash is empty.'; };
  const load = () => api.list_trash().then((r) => show(r.stats), () => {});
  const save = (patch) => api.set_config({ trash: patch }).then((c) => { adopt(c); return load(); }, fail);
  const section = h('section', { class: 'card', id: 'trash' }, h('h2', { class: 'section-title' }, 'Trash'),
    h('p', { class: 'dim' }, 'Deleted mods, screenshots, worlds and instances are moved here instead of being erased. The oldest go first when the limit is reached.'),
    h('div', { class: 'settings-body' },
      field('Keep for', slider({ name: 'keep_days', label: 'Keep deleted items for', min: 1, max: 90, value: t.keep_days, unit: ' days', onCommit: (v) => save({ keep_days: v }) })),
      field('Size limit', slider({ name: 'max_mb', label: 'Trash size limit', min: 256, max: 20480, step: 256, value: Math.min(t.max_mb, 20480), unit: ' MB', onCommit: (v) => save({ max_mb: v }) }),
        'A world or instance bigger than this cannot be moved to the trash, only deleted for good.'),
      usage,
      h('div', { class: 'row' }, h('a', { class: 'btn', href: '#/trash' }, icon('trash-2'), 'Open the trash'))));
  const off = on('trash', (s) => { if (section.isConnected) show(s); else off(); });
  load();
  return section;
}
