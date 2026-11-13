// Crit's Addons page = VortexMC's Discover with two Crit controls added beside it: the source switch next to the kind switch and a
// Search button. Both drive Discover's own controls (the Source filter and the search box), so no search logic is repeated.
import { h, button, segmented } from './kit.js';
import { t } from '../../i18n.js';

export default async function mount(host, ctx) {
  const stop = await (await import('../../pages/discover.js')).default(host, ctx);
  const top = host.querySelector('.disc-top');
  const filters = host.querySelector('.disc-filters');
  if (!top || !filters) return stop;      // a Horizon instance's page has no source or kind switch
  const radio = (v) => filters.querySelector(`input[name="disc-source"][value="${v}"]`);
  const source = segmented({ name: 'addons-source', label: t('discover_filters.source'), value: filters.querySelector('input[name="disc-source"]:checked')?.value ?? 'all',
    items: [['all', t('discover_filters.all')], ['modrinth', t('common.modrinth')], ['curseforge', t('common.curseforge')]], onChange: (v) => radio(v)?.click() });
  filters.addEventListener('change', (e) => { if (e.target.name === 'disc-source') source.set(e.target.value); });
  const box = top.querySelector('.input-box');
  const row = h('div', { class: 'cr-searchrow' });
  box.replaceWith(row);
  row.append(box, button({ label: t('critlayout.search'), ic: 'search', kind: 'primary', onclick: () => box.querySelector('input').dispatchEvent(new Event('input', { bubbles: true })) }));
  const kinds = h('div', { class: 'cr-kinds' }, top.querySelector('.tabs'), source.el);
  row.before(kinds);
  return stop;
}
