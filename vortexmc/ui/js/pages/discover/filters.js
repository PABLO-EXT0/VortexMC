// The Discover toolbar: search, sort, content type, target instance and filters.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { segmented, select, toggle } from '../../components/controls.js';
import { LOADER_OPTIONS } from '../../components/loaderpicker.js';
import { instanceLabel } from '../../components/play.js';
import { t } from '../../i18n.js';

export const KINDS = [['mod', t('common.mods')], ['modpack', t('discover_filters.modpacks')], ['shader', t('discover_filters.shaders')], ['resourcepack', t('discover_filters.resource_packs')], ['datapack', t('discover_filters.data_packs')]];
const SORTS = [['relevance', t('discover_filters.relevance')], ['downloads', t('common.downloads')], ['updated', t('discover_filters.recently_updated')], ['newest', t('discover_filters.newest')]];
const SOURCES = [['all', t('discover_filters.all')], ['modrinth', t('common.modrinth')], ['curseforge', t('common.curseforge')]];
const box = (label, control, cls = '') => h('div', { class: `field ${cls}`.trim() }, h('label', { 'aria-hidden': 'true' }, label), control);

// ui: the shared filter state. ctx: { targets, releases, onChange(), instance() }.
export function filterBar(ui, ctx) {
  let categories = [];
  let catSeq = 0;
  const bar = h('div', { class: 'filter-row' });
  const search = h('input', { class: 'input wide', type: 'search', placeholder: t('discover_filters.search'), 'aria-label': t('discover_filters.search_2'), value: ui.query,
    oninput: (e) => { ui.query = e.target.value.trim(); ctx.onChange('typing'); } });

  const loadCategories = async () => {
    const mine = ++catSeq;
    try { categories = await api.list_content_categories(ui.kind); } catch { categories = []; }
    if (mine !== catSeq) return;
    if (!categories.some((c) => c.slug === ui.category)) ui.category = '';
    drawBar();
  };

  function drawBar() {
    const inst = ctx.instance();
    const usesLoader = ui.kind === 'mod' || ui.kind === 'modpack';
    const releases = ctx.releases.includes(ui.mc) || !ui.mc ? ctx.releases : [ui.mc, ...ctx.releases];
    bar.replaceChildren(
      ui.kind === 'modpack' ? null : box(t('discover_filters.install_to'), select({ name: 'disc-instance', label: t('discover_filters.install_to'), value: ui.instance,   // a modpack makes its own instance
        options: [['', t('discover_filters.no_instance_browse_only')], ...ctx.targets.map((i) => [i.id, `${i.name} · ${instanceLabel(i)}`])],
        onChange: (v) => { ui.instance = v; ctx.pickInstance(); drawBar(); ctx.onChange('instance'); } }), 'grow'),
      box(t('common.minecraft'), withLock(select({ name: 'disc-mc', label: t('common.minecraft_version'), value: ui.mc,
        options: [['', t('discover_filters.any_version')], ...releases.map((v) => [v, v])], onChange: (v) => { ui.mc = v; ctx.onChange('filter'); } }), Boolean(inst) && ui.kind !== 'modpack')),
      usesLoader ? box(t('discover_filters.loader'), withLock(select({ name: 'disc-loader', label: t('common.mod_loader'), value: ui.loader,
        options: [['', t('discover_filters.any_loader')], ...LOADER_OPTIONS.filter(([v]) => v)], onChange: (v) => { ui.loader = v; ctx.onChange('filter'); } }), Boolean(inst) && ui.kind !== 'modpack')) : null,
      box(t('discover_filters.category'), select({ name: 'disc-category', label: t('discover_filters.category'), value: ui.category,
        options: [['', t('discover_filters.all_categories')], ...categories.map((c) => [c.slug, c.name])], onChange: (v) => { ui.category = v; ctx.onChange('filter'); } })),
      box(t('discover_filters.source'), segmented({ name: 'disc-source', label: t('discover_filters.source'), options: SOURCES, value: ui.sources, onChange: (v) => { ui.sources = v; ctx.onChange('filter'); } }), 'fit'),
      box(t('discover_filters.incompatible'), h('div', { class: 'row' }, toggle({ name: 'disc-incompat', label: t('discover_filters.show_incompatible_results'), checked: ui.incompat,
        onChange: (v) => { ui.incompat = v; ctx.onChange('filter'); } }), h('span', { class: 'dim' }, t('common.show'))), 'fit'));
  }

  const el = h('section', { class: 'card discover-bar' },
    h('div', { class: 'row' }, search, select({ name: 'disc-sort', label: t('discover_filters.sort_by'), value: ui.sort, options: SORTS, onChange: (v) => { ui.sort = v; ctx.onChange('filter'); } })),
    segmented({ name: 'disc-kind', label: t('discover_filters.content_type'), options: KINDS, value: ui.kind,
      onChange: (v) => { ui.kind = v; ui.category = ''; if (v === 'modpack') { ui.mc = ''; ui.loader = ''; } else ctx.pickInstance(); loadCategories(); drawBar(); ctx.onChange('kind'); } }),
    bar);
  drawBar();
  loadCategories();
  return { el, redraw: drawBar };
}

// With an instance chosen the version and loader follow it, so they are shown but not editable.
function withLock(wrap, locked) {
  const control = wrap.firstChild;
  control.disabled = locked;
  if (locked) control.title = t('discover_filters.set_by_the_chosen_instance_textcontent', { textContent: control.selectedOptions[0]?.textContent ?? '' });
  return wrap;
}
