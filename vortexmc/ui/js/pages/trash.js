// Trash: everything deleted from instances waits here for a few days. Restore never overwrites.
import { api, on } from '../api.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { badge, button, pageHeader } from '../components/ui.js';
import { confirmDialog } from '../components/dialog.js';
import { emptyState, errorState } from '../components/states.js';
import { formatBytes, timeAgo } from '../components/format.js';
import { toast } from '../components/toast.js';
import { t as tr } from '../i18n.js';

const KIND = { mod: tr('trash.mod'), pack: tr('trash.pack'), screenshot: tr('trash.screenshot'), world: tr('common.world'), instance: tr('common.instance'), file: tr('trash.file') };
const daysLeft = (t) => Math.max(0, Math.ceil((t - Date.now() / 1000) / 86400));

export default async function mount(host) {
  let data = null;
  const list = h('div', { class: 'list' });
  const summary = h('p', { class: 'dim', role: 'status' });
  const empty = button({ label: tr('trash.empty_trash'), icon: 'trash-2', variant: 'danger', onclick: () => emptyAll() });
  const body = h('div', { class: 'stack' });
  host.append(pageHeader({ title: tr('common.trash'), subtitle: tr('trash.deleted_items_wait_here_then_are'), actions: [empty] }), body);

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

  const row = (i) => h('div', { class: 'list-row trash-row' },
    h('div', { class: 'list-main' },
      h('span', {}, h('strong', {}, i.label), ' ', badge(KIND[i.kind] ?? tr('trash.file'))),
      h('code', { class: 'dim trash-path' }, i.original),
      h('span', { class: 'dim' }, tr('trash.row', { size: formatBytes(i.size), ago: timeAgo(i.trashed_at), count: daysLeft(i.expires_at) }))),
    button({ label: tr('common.restore'), icon: 'rotate-ccw', size: 'sm', onclick: () => restore(i) }),
    button({ label: tr('common.delete'), icon: 'trash-2', size: 'sm', variant: 'ghost', onclick: () => purge(i) }));

  function draw() {
    const { items, stats } = data;
    empty.disabled = !items.length;
    summary.textContent = items.length ? tr('trash.summary', { count: items.length, size: formatBytes(stats.size), max: formatBytes(stats.max_bytes), days: stats.keep_days }) : '';
    if (!items.length) { body.replaceChildren(emptyState({ iconName: 'trash-2', title: tr('trash.the_trash_is_empty'), body: tr('trash.mods_screenshots_worlds_and_instances_you') })); return; }
    list.replaceChildren(...items.map(row));
    body.replaceChildren(summary, h('section', { class: 'card' }, list));
  }
  async function load() {
    try { data = await api.list_trash(); draw(); } catch (e) { body.replaceChildren(errorState(e, load)); }
  }
  const off = on('trash', () => { if (host.isConnected) load(); });
  await load();
  return off;
}
