// Settings > Storage > Disk usage: where the space goes (folders, biggest worlds, each instance). Read-only: it measures
// and links to the instance, it never deletes. The numbers come from one bridge call that can take a few seconds.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button, progressBar } from '../../components/ui.js';
import { skeletonRows, inlineError } from '../../components/states.js';
import { formatBytes, formatPercent, formatWhen, formatDate } from '../../components/format.js';
import { t } from '../../i18n.js';

const CATEGORY_ICON = { worlds: 'globe', instances: 'box', runtimes: 'cpu', shared: 'package', horizon: 'zap', backups: 'layers', cache: 'hard-drive', tmp: 'download', logs: 'list', trash: 'trash-2', world_trash: 'trash-2', other: 'folder' };

const KIND = {
  worlds: () => t('storage_usage.kind_worlds'), instances: () => t('storage_usage.kind_instances'), runtimes: () => t('storage_usage.kind_runtimes'),
  shared: () => t('storage_usage.kind_shared'), horizon: () => t('storage_usage.kind_horizon'), backups: () => t('storage_usage.kind_backups'),
  cache: () => t('storage_usage.kind_cache'), tmp: () => t('storage_usage.kind_tmp'), logs: () => t('storage_usage.kind_logs'),
  trash: () => t('storage_usage.kind_trash'), world_trash: () => t('storage_usage.kind_world_trash'), other: () => t('storage_usage.kind_other'),
};

// One row: name + detail left, size right, and a bar showing the share of `of`.
function usageRow({ title, detail, size, exact, of, iconName, href }) {
  const share = of > 0 ? size / of : 0;
  const bar = progressBar(share, t('storage_usage.share_of', { name: title, percent: formatPercent(share) }));
  const main = h('div', { class: 'list-main' }, h('span', {}, title), detail ? h('span', { class: 'dim set-sub' }, detail) : null, bar);
  const end = h('div', { class: 'usage-size tnum' }, formatBytes(size, exact));
  const row = h('div', { class: 'list-row usage-row' }, iconName ? h('span', { class: 'usage-icon', 'aria-hidden': 'true' }, icon(iconName)) : null, main, end);
  if (href) row.append(h('a', { class: 'btn btn-sm', href, 'aria-label': t('storage_usage.open_named', { name: title }) }, t('storage_usage.open')));
  return row;
}

function playedText(w) {
  if (w.damaged) return t('storage_usage.damaged');
  return w.last_played ? t('storage_usage.played', { when: formatWhen(w.last_played, { lower: true }) }) : t('storage_usage.never_played');
}

function summary(r) {
  const parts = [t('storage_usage.total', { size: formatBytes(r.total, r.exact) })];
  if (r.free != null && r.disk_total) parts.push(t('storage_usage.free', { free: formatBytes(r.free), total: formatBytes(r.disk_total) }));
  return parts.join(' · ');
}

function render(host, r) {
  const biggest = r.categories.reduce((n, c) => Math.max(n, c.size), 0);
  const folders = r.categories.filter((c) => c.size > 0 && KIND[c.key]).sort((a, b) => b.size - a.size);
  const worldMax = r.worlds[0]?.size ?? 0;
  const worlds = r.worlds.length
    ? r.worlds.map((w) => usageRow({ title: w.title, detail: `${w.instance_name} · ${playedText(w)}`, size: w.size, exact: w.exact, of: worldMax, iconName: 'globe', href: `#/instance?id=${encodeURIComponent(w.instance_id)}` }))
    : [h('p', { class: 'dim' }, t('storage_usage.no_worlds'))];
  if (r.more_worlds > 0) worlds.push(h('p', { class: 'dim set-sub' }, t('storage_usage.more_worlds', { count: r.more_worlds })));
  const instMax = r.instances[0]?.size ?? 0;
  const instances = r.instances.length
    ? r.instances.map((i) => usageRow({ title: i.name, detail: t('storage_usage.instance_detail', { count: i.world_count, worlds: formatBytes(i.worlds_size) }), size: i.size, exact: i.exact, of: instMax, iconName: 'box', href: `#/instance?id=${encodeURIComponent(i.id)}` }))
    : [h('p', { class: 'dim' }, t('storage_usage.no_instances'))];
  host.replaceChildren(
    h('p', { class: 'dim', role: 'status' }, summary(r)),
    h('h3', { class: 'usage-title' }, t('storage_usage.by_type')),
    h('div', { class: 'list' }, folders.map((c) => usageRow({ title: KIND[c.key](), size: c.size, exact: c.exact, of: biggest, iconName: CATEGORY_ICON[c.key] }))),
    h('h3', { class: 'usage-title' }, t('storage_usage.biggest_worlds')),
    h('div', { class: 'list' }, worlds),
    h('h3', { class: 'usage-title' }, t('storage_usage.by_instance')),
    h('div', { class: 'list' }, instances),
    h('p', { class: 'dim set-sub' }, t('storage_usage.measured', { date: formatDate(new Date(r.scanned_at * 1000)) })));
}

export function usageSection() {
  const body = h('div', { class: 'usage-body' });
  const refresh = button({ label: t('storage_usage.refresh'), icon: 'refresh-cw', size: 'sm', onclick: () => load() });
  let run = 0;
  const load = async () => {
    const mine = ++run;
    refresh.disabled = true;
    body.setAttribute('aria-busy', 'true');
    body.replaceChildren(h('p', { class: 'dim', role: 'status' }, t('storage_usage.measuring')), skeletonRows(4));
    try {
      const r = await api.get_storage_usage();
      if (mine === run) render(body, r);
    } catch (e) {
      if (mine === run) body.replaceChildren(inlineError(e, load));
    } finally {
      if (mine === run) { refresh.disabled = false; body.removeAttribute('aria-busy'); }
    }
  };
  load();
  return h('section', { class: 'card', id: 'disk-usage' },
    h('div', { class: 'row between' }, h('h2', { class: 'section-title' }, t('storage_usage.title')), refresh),
    h('p', { class: 'dim' }, t('storage_usage.intro')),
    body);
}
