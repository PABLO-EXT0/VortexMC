// Trash > Worlds: deleted, replaced and moved-away worlds, each with a live countdown to when it leaves for good.
// Restore goes back to the instance it came from (or one you pick when that instance is gone) and never overwrites
// without asking. Deleting for good asks you to type the world's name. Over the size limit, nothing leaves by itself.
import { api, on } from '../../api.js';
import { h } from '../../components/dom.js';
import { badge, banner, button, iconButton, progressBar, setProgress } from '../../components/ui.js';
import { checkbox } from '../../components/controls.js';
import { confirmDialog } from '../../components/dialog.js';
import { emptyState, errorState } from '../../components/states.js';
import { formatBytes, timeAgo } from '../../components/format.js';
import { toast } from '../../components/toast.js';
import { timeLeft, worldRow } from '../../components/world_row.js';
import { flip, removeItem, swapContent } from '../../motion.js';
import { confirmTyped, restoreFlow } from './world_restore.js';
import { t as tr } from '../../i18n.js';

const SOON_S = 86400;
const TICK_MS = 60_000;

export async function worldsPanel(host, setActions) {
  let data = null;
  const picked = new Set();
  const list = h('div', { class: 'list' });
  const body = h('div', { class: 'stack' });
  const meter = progressBar(0, tr('world_trash.used'));
  const usage = h('p', { class: 'dim' });
  const empty = button({ label: tr('world_trash.empty'), icon: 'trash-2', variant: 'danger-quiet', onclick: () => emptyAll() });
  host.append(body);
  setActions([empty]);

  const items = () => data.items.filter((i) => picked.has(i.id));
  async function restore(i, from) {
    const ok = await restoreFlow(i, from);
    if (ok) { picked.delete(i.id); await load(); }
  }
  async function purge(chosen) {
    const single = chosen.length === 1;
    const yes = await confirmTyped({
      title: single ? tr('world_trash.delete_title_for_good', { title: chosen[0].world_name }) : tr('world_trash.delete_n_for_good', { count: chosen.length }),
      body: tr('world_trash.bytes_will_be_removed', { size: formatBytes(chosen.reduce((n, i) => n + i.size, 0)) }),
      word: single ? chosen[0].world_name : String(chosen.length), confirm: tr('trash.delete_for_good') });
    if (!yes) return;
    try {
      const rows = chosen.map((i) => list.querySelector(`[data-flip="wt-${i.id}"]`)).filter(Boolean);
      await api.purge_world_trash(chosen.map((i) => i.id));
      await Promise.all(rows.map((r) => removeItem(list, r)));
      chosen.forEach((i) => picked.delete(i.id));
      toast.info(tr('world_trash.deleted_n', { count: chosen.length }));
    } catch (e) { toast.error(e.message); }
    await load();
  }
  async function emptyAll() {
    if (!data?.items.length) return;
    const yes = await confirmDialog({ title: tr('world_trash.empty_q'), body: tr('world_trash.confirm_empty', { count: data.items.length, size: formatBytes(data.stats.size) }), confirm: tr('world_trash.empty'), danger: true });
    if (!yes) return;
    try { toast.info(tr('world_trash.deleted_n', { count: await api.empty_world_trash() })); } catch (e) { toast.error(e.message); }
    picked.clear();
    await load();
  }
  async function freeUp() {
    const chosen = data.items.filter((i) => data.stats.early.includes(i.id));
    if (chosen.length) await purge(chosen);
  }

  const left = (i) => h('span', { class: 'num', dataset: { left: i.id } }, timeLeft(i.seconds_left));
  const row = (i) => {
    const pick = checkbox({ name: `wt-${i.id}`, label: tr('world_trash.select_title', { title: i.world_name }), checked: picked.has(i.id), onChange: (v) => { if (v) picked.add(i.id); else picked.delete(i.id); drawTools(); markRows(); } });
    pick.classList.add('xfer-check');
    const origin = i.instance_exists ? tr('world_trash.from_name', { name: i.instance_name }) : tr('world_trash.from_gone', { name: i.instance_name || tr('world_trash.unknown_instance') });
    const meta = [origin, formatBytes(i.size), tr('world_trash.deleted_ago', { ago: timeAgo(i.deleted_at) })].join(' · ');
    const soon = i.seconds_left <= SOON_S;
    const restoreBtn = button({ label: tr('common.restore'), icon: 'rotate-ccw', size: 'sm', onclick: (e) => restore(i, e.currentTarget) });
    return worldRow({ ...i, title: i.world_name }, { lead: pick, meta, selected: picked.has(i.id), flip: `wt-${i.id}`, cls: 'world-trash-row',
      tail: [h('div', { class: 'xfer-marks' }, badge(left(i), soon ? 'warn' : '', { dot: soon }),
        i.reason === 'replace' ? badge(tr('world_trash.replaced'), 'info') : null, i.reason === 'move' ? badge(tr('world_trash.moved_away'), 'info') : null),
      h('div', { class: 'row-acts' }, restoreBtn,
        iconButton({ icon: 'trash-2', label: tr('world_trash.delete_title_for_good', { title: i.world_name }), size: 'sm', tip: true, onclick: () => purge([i]) }))] });
  };
  const tools = h('div', { class: 'xfer-bar-host' });
  function drawTools() {
    const n = picked.size;
    tools.replaceChildren(...(n ? [h('div', { class: 'row xfer-bar', role: 'toolbar', 'aria-label': tr('world_trash.selected') },
      h('span', { class: 'xfer-bar-count', role: 'status' }, tr('worlds_move.n_selected', { count: n })),
      h('div', { class: 'row tight' },
        button({ label: tr('world_trash.restore_selected'), icon: 'rotate-ccw', size: 'sm', onclick: async () => { for (const i of items()) await restore(i); } }),
        button({ label: tr('world_trash.delete_selected'), icon: 'trash-2', size: 'sm', variant: 'danger-quiet', onclick: () => purge(items()) }),
        button({ label: tr('worlds_move.clear_selection'), icon: 'x', size: 'sm', variant: 'ghost', onclick: () => { picked.clear(); drawTools(); markRows(); } })))] : []));
  }
  function markRows() {
    for (const r of list.querySelectorAll('.world-trash-row')) {
      const id = r.dataset.flip.slice(3);
      r.setAttribute('aria-selected', String(picked.has(id)));
      const box = r.querySelector('input[type=checkbox]');
      if (box) box.checked = picked.has(id);
    }
  }
  function draw() {
    const { items: all, stats } = data;
    for (const id of [...picked]) if (!all.some((i) => i.id === id)) picked.delete(id);
    empty.disabled = !all.length;
    if (!all.length) { body.replaceChildren(emptyState({ iconName: 'globe', title: tr('world_trash.empty_title'), body: tr('world_trash.empty_body', { count: stats.keep_days }) })); return; }
    swapContent(usage, tr('world_trash.summary', { count: all.length, size: formatBytes(stats.size), max: formatBytes(stats.max_bytes), days: stats.keep_days }));
    setProgress(meter, stats.max_bytes ? Math.min(1, stats.size / stats.max_bytes) : 0);
    const over = stats.over_by > 0 ? banner({ kind: 'warning', title: tr('world_trash.over_title'), body: tr('world_trash.over_body', { size: formatBytes(stats.over_by) }),
      actions: [button({ label: tr('world_trash.free_up', { count: stats.early.length }), size: 'sm', onclick: freeUp }), button({ label: tr('common.settings'), size: 'sm', variant: 'ghost', href: '#/settings?section=storage' })] }) : null;
    if (!list.isConnected) body.replaceChildren(...[h('section', { class: 'trash-meter', role: 'status' }, usage, meter), over, tools, h('section', { class: 'card' }, list)].filter(Boolean));
    else { body.querySelector('.banner')?.remove(); if (over) body.insertBefore(over, tools); }
    flip(list, () => list.replaceChildren(...all.map(row)));
    drawTools();
  }
  async function load() {
    try { data = await api.list_world_trash(); draw(); } catch (e) { body.replaceChildren(errorState(e, load)); }
  }
  // Countdowns: the text swaps (rises in) once a minute; nothing else moves.
  const timer = setInterval(() => {
    if (!data || !host.isConnected) return;
    for (const i of data.items) {
      i.seconds_left = Math.max(0, i.seconds_left - TICK_MS / 1000);
      const el = list.querySelector(`[data-left="${i.id}"]`);
      const text = timeLeft(i.seconds_left);
      if (el && el.textContent !== text) swapContent(el, text);
    }
  }, TICK_MS);
  const off = on('world_trash', () => { if (host.isConnected) load(); });
  await load();
  return () => { clearInterval(timer); off(); };
}
