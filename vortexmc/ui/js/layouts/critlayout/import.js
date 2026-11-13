// Crit layout's Import view: the instances other launchers already have on this PC, grouped by launcher, a row each. A row opens
// VortexMC's own import review (pages/instances/importwizard.js, started on that source). Use custom folder and Rescan sit
// where the reference has them; importing a modpack file or an instance zip, which Crit has no page for, is a second block.
import { api } from '../../api.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { h, icon, button } from './kit.js';

export default async function mount(host) {
  document.getElementById('page-title').textContent = t('instances.import');   // Crit titles this view "Import"; the router puts the route's name back on the next page
  const groups = h('div', { class: 'cr-igroups' });
  const state = { sources: [] };
  const open = async (source) => {
    const { importWizard } = await import('../../pages/instances/importwizard.js');
    const made = await importWizard({ source });
    if (made) location.hash = '#/instances';
  };
  const draw = () => {
    const by = new Map();
    for (const s of state.sources) by.set(s.launcher, [...(by.get(s.launcher) ?? []), s]);
    groups.replaceChildren(...(by.size ? [...by].map(([launcher, list]) => h('section', { class: 'cr-igroup' },
      h('h2', { class: 'cr-overline' }, icon('layers', 14), h('span', {}, t('critlayout.found', { launcher, count: list.length }))),
      ...list.map((s) => h('button', { class: 'cr-srow', type: 'button', disabled: Boolean(s.problem), onclick: () => open(s).catch((e) => toast.error(e.message)) },
        h('span', { class: 'cr-tile cr-sky' }, icon('box', 20)),
        h('span', { class: 'cr-srow-main' }, h('strong', {}, s.name), h('span', {}, s.problem || [s.mc_version || t('import.version_not_stated'), s.loader ? `${s.loader_label} ${s.loader_version}` : t('instance_card.vanilla')].join(' · '))),
        ...(s.problem ? [] : [icon('chevron-right', 16)])))))
      : [h('div', { class: 'cr-empty' }, icon('folder-open', 28), h('span', {}, t('import.nothing_found')))]));
  };
  async function scan() {
    groups.replaceChildren(h('div', { class: 'skeleton cr-sk' }));
    try { state.sources = (await api.list_import_sources()).sources; } catch (e) { toast.error(e.message); state.sources = []; }
    draw();
  }
  const folder = async () => {
    try {
      const picked = await api.pick_import_folder();
      if (!picked) return;
      const seen = new Set(picked.sources.map((s) => s.id));
      state.sources = [...picked.sources, ...state.sources.filter((s) => !seen.has(s.id))];
      draw();
    } catch (e) { toast.error(e.message); }
  };
  const files = async (which) => { const m = await import('../../pages/modpacks/flow.js'); return which === 'zip' ? m.importInstanceZip() : m.importFromFile(); };
  host.append(
    h('div', { class: 'cr-phead' }, h('div', {}, h('h2', { class: 'cr-title' }, t('instances.import')), h('p', { class: 'cr-sub' }, t('critlayout.import_sub'))),
      h('div', { class: 'cr-pacts' }, button({ ic: 'folder-open', label: t('critlayout.use_custom_folder'), onclick: folder, dataset: { key: 'folder' } }),
        button({ ic: 'refresh-cw', label: t('critlayout.rescan'), onclick: scan, dataset: { key: 'rescan' } }))),
    groups,
    h('section', { class: 'cr-igroup' }, h('h2', { class: 'cr-overline' }, icon('package', 14), h('span', {}, t('critlayout.from_a_file'))),
      h('div', { class: 'cr-file-acts' }, button({ ic: 'package', label: t('instances.import_modpack'), onclick: () => files('pack').catch((e) => toast.error(e.message)), dataset: { key: 'modpack' } }),
        button({ ic: 'upload', label: t('instances.import_instance_zip'), onclick: () => files('zip').catch((e) => toast.error(e.message)), dataset: { key: 'zip' } }))));
  await scan();
  return undefined;
}
