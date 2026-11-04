// Trash: everything deleted from instances waits here for a few days. Restore never overwrites.
import { api, on } from '../api.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { badge, button, pageHeader } from '../components/ui.js';
import { confirmDialog } from '../components/dialog.js';
import { emptyState, errorState } from '../components/states.js';
import { formatBytes, timeAgo } from '../components/format.js';
import { toast } from '../components/toast.js';

const KIND = { mod: 'Mod', pack: 'Pack', screenshot: 'Screenshot', world: 'World', instance: 'Instance', file: 'File' };
const daysLeft = (t) => Math.max(0, Math.ceil((t - Date.now() / 1000) / 86400));

export default async function mount(host) {
  let data = null;
  const list = h('div', { class: 'list' });
  const summary = h('p', { class: 'dim', role: 'status' });
  const empty = button({ label: 'Empty trash', icon: 'trash-2', variant: 'danger', onclick: () => emptyAll() });
  const body = h('div', { class: 'stack' });
  host.append(pageHeader({ title: 'Trash', subtitle: 'Deleted items wait here, then are removed for good. Restoring never replaces anything.', actions: [empty] }), body);

  async function restore(item) {
    try {
      const r = await api.restore_trash(item.id, 'ask');
      toast.success(`Restored ${r.name}`);
    } catch (e) {
      if (e.code !== 'trash_conflict') { toast.error(e.message); return; }
      // The name is taken: restoring never overwrites, so ask for a copy instead.
      if (!(await confirmDialog({ title: 'Already exists', body: `${e.message} It will be restored as "${item.label} (restored)".`, confirm: 'Restore as copy' }))) return;
      try { const r = await api.restore_trash(item.id, 'copy'); toast.success(`Restored as ${r.name}`); } catch (err) { toast.error(err.message); }
    }
    await load();
  }
  async function purge(item) {
    if (!(await confirmDialog({ title: `Delete ${item.label} for good?`, body: `${formatBytes(item.size)} will be removed from this computer. This cannot be undone.`, confirm: 'Delete for good', danger: true }))) return;
    try { await api.purge_trash(item.id); } catch (e) { toast.error(e.message); }
    await load();
  }
  async function emptyAll() {
    if (!(await confirmDialog({ title: 'Empty the trash?', body: `${data.items.length} item${data.items.length === 1 ? '' : 's'} (${formatBytes(data.stats.size)}) will be removed for good. This cannot be undone.`, confirm: 'Empty trash', danger: true }))) return;
    try { const n = await api.empty_trash(); toast.info(`Removed ${n} item${n === 1 ? '' : 's'}`); } catch (e) { toast.error(e.message); }
    await load();
  }

  const row = (i) => h('div', { class: 'list-row trash-row' },
    h('div', { class: 'list-main' },
      h('span', {}, h('strong', {}, i.label), ' ', badge(KIND[i.kind] ?? 'File')),
      h('code', { class: 'dim trash-path' }, i.original),
      h('span', { class: 'dim' }, `${formatBytes(i.size)} · deleted ${timeAgo(i.trashed_at)} · removed for good in ${daysLeft(i.expires_at)} day${daysLeft(i.expires_at) === 1 ? '' : 's'}`)),
    button({ label: 'Restore', icon: 'rotate-ccw', size: 'sm', onclick: () => restore(i) }),
    button({ label: 'Delete', icon: 'trash-2', size: 'sm', variant: 'ghost', onclick: () => purge(i) }));

  function draw() {
    const { items, stats } = data;
    empty.disabled = !items.length;
    summary.textContent = items.length ? `${items.length} item${items.length === 1 ? '' : 's'}, ${formatBytes(stats.size)} of ${formatBytes(stats.max_bytes)}. Kept ${stats.keep_days} days. Change this in Settings.` : '';
    if (!items.length) { body.replaceChildren(emptyState({ iconName: 'trash-2', title: 'The trash is empty', body: 'Mods, screenshots, worlds and instances you delete show up here, so you can change your mind.' })); return; }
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
