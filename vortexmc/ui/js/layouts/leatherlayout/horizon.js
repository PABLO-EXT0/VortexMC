// Leather's Horizon page, its own item at the end of the rail: VortexMC's Horizon page (install, prepare and rebuild the runtime, the
// dedicated server) and under it the mods of every Horizon instance.
import { api } from '../../api.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { h, icon, button, instanceFace } from '../critlayout/kit.js';
import { openAddons } from '../critlayout/modals.js';

// One row per Horizon instance: its mods and native build (the Horizon manager of the Crit modals), and the registry.
async function modsCard() {
  const { instances } = await api.list_instances();
  const rows = instances.filter((i) => i.type === 'horizon').map((i) => h('div', { class: 'cr-irow lr-hz-row', dataset: { id: i.id } },
    h('span', { class: 'cr-tile' }, instanceFace(i, 20)),
    h('div', { class: 'cr-irow-main' }, h('div', { class: 'cr-iname' }, i.name), h('div', { class: 'cr-irow-meta' }, h('span', {}, i.mc_version))),
    h('div', { class: 'cr-irow-acts' },
      button({ ic: 'package', label: t('leatherlayout.mods_and_build'), onclick: () => openAddons(i).catch((e) => toast.error(e.message)), dataset: { key: 'horizon-mods' } }),
      h('a', { class: 'cr-btn', href: `#/discover?instance=${encodeURIComponent(i.id)}`, dataset: { key: 'horizon-browse' } }, icon('search', 16), h('span', {}, t('leatherlayout.browse_mods'))))));
  return h('section', { class: 'card stack lr-hz-mods' }, h('h3', {}, t('leatherlayout.horizon_mods')), h('p', { class: 'dim' }, t('leatherlayout.horizon_mods_hint')),
    rows.length ? h('div', { class: 'lr-hz-list' }, rows) : h('p', { class: 'dim' }, t('leatherlayout.no_horizon_instances')));
}

export default async function mount(host, ctx) {
  const inner = h('div', { class: 'lr-hz' });
  host.append(h('div', { class: 'lr-panel' }, inner, await modsCard()));
  return (await import('../../pages/horizon.js')).default(inner, ctx);
}
