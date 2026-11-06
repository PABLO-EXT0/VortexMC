// Trash > All items: everything deleted from instances waits here for a few days. Restore never overwrites. The meter
// shows how much room is left and each row how long it has, because those are the two things that make something leave
// for good. (Worlds have their own tab and trash since P10: pages/trash/worlds.js.)
import { api, on } from '../../api.js';
import { h } from '../../components/dom.js';
import { badge, button, chip, iconButton, progressBar } from '../../components/ui.js';
import { textInput } from '../../components/controls.js';
import { confirmDialog } from '../../components/dialog.js';
import { emptyState, errorState } from '../../components/states.js';
import { formatBytes, timeAgo } from '../../components/format.js';
import { toast } from '../../components/toast.js';
import { flip } from '../../motion.js';
import { t as tr } from '../../i18n.js';

const KIND = { mod: tr('trash.mod'), pack: tr('trash.pack'), screenshot: tr('trash.screenshot'), world: tr('common.world'), instance: tr('common.instance'), file: tr('trash.file') };
const daysLeft = (t) => Math.max(0, Math.ceil((t - Date.now() / 1000) / 86400));
const SOON_DAYS = 2;

export async function itemsPanel(host, setActions) {
  let data = null;
  let kind = '';
  let query = '';
  const list = h('div', { class: 'list' });
  const empty = button({ label: tr('trash.empty_trash'), icon: 'trash-2', variant: 'danger-quiet', onclick: () => emptyAll() });
  const body = h('div', { class: 'stack' });
  host.append(body);
  setActions([empty]);

  async function restore(item) {
    try {
      const r = await api.restore_trash(item.id, 'ask');
      toast.success(tr('trash.restored_name', { name: r.name }));
    } catch (e) {
      if (e.code !== 'trash_conflict') { toast.error(e.message); return; }
      // The name is taken: restoring never overwrites, so ask for a copy instead.
      if (!(await confirmDialog({ title: tr('trash.already_exists'), body: tr('trash.message_it_will_be_restored_as', { message: e.message, label: item.label }), confirm: tr('trash.restore_as_copy') }))) return;
      try { const r = await api.restore_trash(item.id, 'copy'); toast.success(tr('trash.restored_as_name', { name: r.name })); } catch (err) { toast.error(err.message); }
    }
    await load();
  }
  async function purge(item) {
    if (!(await confirmDialog({ title: tr('trash.delete_label_for_good', { label: item.label }), body: tr('trash.bytes_will_be_removed_from_this', { bytes: formatBytes(item.size) }), confirm: tr('trash.delete_for_good'), danger: true }))) return;
    try { await api.purge_trash(item.id); } catch (e) { toast.error(e.message); }
    await load();
  }
  async function emptyAll() {
    if (!(await confirmDialog({ title: tr('trash.empty_the_trash'), body: tr('trash.confirm_empty', { count: data.items.length, size: formatBytes(data.stats.size) }), confirm: tr('trash.empty_trash'), danger: true }))) return;
    try { const n = await api.empty_trash(); toast.info(tr('trash.removed', { count: n })); } catch (e) { toast.error(e.message); }
    await load();
  }

  const row = (i) => {
    const days = daysLeft(i.expires_at);
    return h('div', { class: 'list-row trash-row', dataset: { flip: i.id } },
      h('div', { class: 'list-main' },
        h('span', { class: 'trash-title' }, h('strong', {}, i.label), badge(KIND[i.kind] ?? tr('trash.file'))),
        h('code', { class: 'dim trash-path' }, i.original),
        h('span', { class: 'dim' }, tr('trash.row', { size: formatBytes(i.size), ago: timeAgo(i.trashed_at), count: days }))),
      days <= SOON_DAYS ? badge(tr('trash.leaving_soon'), 'warn', { dot: true }) : null,
      button({ label: tr('common.restore'), icon: 'rotate-ccw', size: 'sm', onclick: () => restore(i) }),
      iconButton({ icon: 'trash-2', label: tr('trash.delete_label_for_good', { label: i.label }), size: 'sm', tip: true, onclick: () => purge(i) }));
  };

  const match = (i) => (!kind || i.kind === kind) && (!query || `${i.label} ${i.original}`.toLowerCase().includes(query));
  function drawList() {
    const rows = data.items.filter(match);
    flip(list, () => list.replaceChildren(...(rows.length ? rows.map(row) : [h('p', { class: 'dim trash-none' }, tr('trash.nothing_matches'))])));
  }
  function draw() {
    const { items, stats } = data;
    empty.disabled = !items.length;
    if (!items.length) { body.replaceChildren(emptyState({ iconName: 'trash-2', title: tr('trash.the_trash_is_empty'), body: tr('trash.mods_screenshots_worlds_and_instances_you') })); return; }
    const kinds = [...new Set(items.map((i) => i.kind))];
    if (!kinds.includes(kind)) kind = '';
    const chips = h('div', { class: 'trash-chips', role: 'group', 'aria-label': tr('trash.filter') }, [['', tr('trash.everything')], ...kinds.map((k) => [k, KIND[k] ?? tr('trash.file')])].map(([id, label]) => chip({ label, pressed: id === kind, onclick: () => { kind = id; draw(); } })));
    const meter = progressBar(stats.max_bytes ? stats.size / stats.max_bytes : 0, tr('trash.used'));
    const search = textInput({ name: 'trash-search', label: tr('trash.search'), placeholder: tr('trash.search'), iconName: 'search', clearable: true, value: query, onInput: (v) => { query = v.trim().toLowerCase(); drawList(); } });
    body.replaceChildren(
      h('section', { class: 'trash-meter', role: 'status' }, h('p', { class: 'dim' }, tr('trash.summary', { count: items.length, size: formatBytes(stats.size), max: formatBytes(stats.max_bytes), days: stats.keep_days })), meter),
      h('div', { class: 'trash-tools' }, chips, search),
      h('section', { class: 'card' }, list));
    drawList();
  }
  async function load() {
    try { data = await api.list_trash(); draw(); } catch (e) { body.replaceChildren(errorState(e, load)); }
  }
  const off = on('trash', () => { if (host.isConnected) load(); });
  await load();
  return off;
}
