// The stopped part of the Downloads panel: downloads a restart, a pause or an error left unfinished.
// Running ones are task rows (progress, speed, ETA, Pause, Cancel). This list gives each stopped install its
// state, its failed files with the reason, and Resume (retry) or Discard. A banner offers "Resume N downloads".
import { api, on } from '../api.js';
import { h } from './dom.js';
import { badge, banner, button } from './ui.js';
import { formatBytes } from './format.js';
import { toast } from './toast.js';
import { t as tr } from '../i18n.js';

const STATE = { interrupted: [tr('downloads.interrupted'), 'warn'], paused: [tr('downloads.paused'), 'info'], error: [tr('downloads.failed'), 'bad'] };
const fail = (e) => toast.error(e.message || String(e));

export function downloadsPanel() {
  const el = h('div', { class: 'stack downloads-stopped', hidden: true });
  let view = { groups: [], resumable: 0, policy: 'ask' };

  async function resume(group = null) {
    try {
      const t = await api.resume_downloads(group);
      if (!t) toast.info(tr('downloads.nothing_to_resume'));
    } catch (e) { fail(e); }
    await refresh();
  }
  async function discard(group) {
    try { await api.dismiss_downloads(group); } catch (e) { fail(e); }
    await refresh();
  }

  function groupRow(g) {
    const [label, kind] = STATE[g.state] ?? STATE.interrupted;
    const done = g.bytes_total ? `${formatBytes(g.bytes_done)} of ${formatBytes(g.bytes_total)}` : tr('common.files', { count: g.files });
    return h('div', { class: 'task-item', dataset: { group: g.group } },
      h('div', { class: 'row between' }, h('strong', {}, g.owner || tr('downloads.download')), badge(label, kind)),
      h('span', { class: 'dim' }, g.resumable ? done : tr('downloads.done_start_the_install_again_to', { done })),
      ...g.errors.slice(0, 3).map((x) => h('span', { class: 'badge-bad' }, `${x.name}: ${x.error}`)),
      g.errors.length > 3 ? h('span', { class: 'dim' }, tr('common.and_value1_more', { value1: g.errors.length - 3 })) : null,
      h('div', { class: 'row' },
        g.resumable ? button({ label: g.state === 'error' ? tr('downloads.retry') : tr('downloads.resume'), icon: 'refresh-cw', size: 'sm', onclick: () => resume(g.group) }) : null,
        button({ label: tr('downloads.discard'), size: 'sm', variant: 'ghost', onclick: () => discard(g.group) })));
  }

  function draw() {
    const { groups, resumable, policy } = view;
    el.hidden = !groups.length;
    if (!groups.length) { el.replaceChildren(); return; }
    const offer = resumable && policy !== 'auto'
      ? banner({ kind: 'info', title: tr('downloads.did_not_finish', { count: resumable }), body: tr('downloads.they_continue_where_they_stopped'),
        actions: [button({ label: tr('downloads.resume', { count: resumable }), icon: 'download', size: 'sm', variant: 'primary', onclick: () => resume() })] })
      : null;
    el.replaceChildren(...[offer, ...groups.map(groupRow)].filter(Boolean));
  }
  async function refresh() {
    try { view = await api.list_downloads(); } catch { view = { groups: [], resumable: 0, policy: 'ask' }; }
    draw();
  }
  on('downloads', (v) => { view = v; draw(); });
  refresh();
  return { el, count: () => view.groups.length, onChange: (fn) => on('downloads', () => fn()) };
}
