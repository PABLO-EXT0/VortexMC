// The Discover filters. On a wide page they stand beside the results; on a narrow one they open under the Filters button.
// With a target instance, Minecraft and the loader follow it and are shown locked.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { segmented, select, toggle } from '../../components/controls.js';
import { LOADER_OPTIONS } from '../../components/loaderpicker.js';
import { t } from '../../i18n.js';

export const KINDS = [['mod', t('common.mods')], ['modpack', t('discover_filters.modpacks')], ['shader', t('discover_filters.shaders')], ['resourcepack', t('discover_filters.resource_packs')], ['datapack', t('discover_filters.data_packs')]];
export const SORTS = [['relevance', t('discover_filters.relevance')], ['downloads', t('common.downloads')], ['updated', t('discover_filters.recently_updated')], ['newest', t('discover_filters.newest')]];
const SOURCES = [['all', t('discover_filters.all')], ['modrinth', t('common.modrinth')], ['curseforge', t('common.curseforge')]];
const box = (label, control, hint) => h('div', { class: 'field' }, h('label', { 'aria-hidden': 'true' }, label), control, hint ? h('p', { class: 'dim disc-hint' }, hint) : null);

// ui: the shared filter state. ctx: { releases, instance(), curseforge, onChange(reason) }.
export function filterPanel(ui, ctx) {
  let categories = [];
  let catSeq = 0;
  const el = h('aside', { class: 'disc-filters', 'aria-label': t('discover.filters') });

  const loadCategories = async () => {
    const mine = ++catSeq;
    try { categories = await api.list_content_categories(ui.kind); } catch { categories = []; }
    if (mine !== catSeq) return;
    if (!categories.some((c) => c.slug === ui.category)) ui.category = '';
    draw();
  };

  function draw() {
    const inst = ctx.instance();
    const locked = Boolean(inst) && ui.kind !== 'modpack';
    const usesLoader = ui.kind === 'mod' || ui.kind === 'modpack';
    const releases = ctx.releases.includes(ui.mc) || !ui.mc ? ctx.releases : [ui.mc, ...ctx.releases];
    const lock = locked ? t('discover.set_by_instance', { name: inst.name }) : '';
    el.replaceChildren(...[
      box(t('common.minecraft'), select({ name: 'disc-mc', label: t('common.minecraft_version'), value: ui.mc, disabled: locked,
        options: [['', t('discover_filters.any_version')], ...releases.map((v) => [v, v])], onChange: (v) => { ui.mc = v; ctx.onChange('filter'); } })),
      usesLoader ? box(t('discover_filters.loader'), select({ name: 'disc-loader', label: t('common.mod_loader'), value: ui.loader, disabled: locked,
        options: [['', t('discover_filters.any_loader')], ...LOADER_OPTIONS.filter(([v]) => v)], onChange: (v) => { ui.loader = v; ctx.onChange('filter'); } }), lock) : null,
      usesLoader || !lock ? null : h('p', { class: 'dim disc-hint' }, lock),
      box(t('discover_filters.category'), select({ name: 'disc-category', label: t('discover_filters.category'), value: ui.category,
        options: [['', t('discover_filters.all_categories')], ...categories.map((c) => [c.slug, c.name])], onChange: (v) => { ui.category = v; ctx.onChange('filter'); } })),
      box(t('discover_filters.source'), segmented({ name: 'disc-source', label: t('discover_filters.source'), options: SOURCES, value: ui.sources, onChange: (v) => { ui.sources = v; ctx.onChange('filter'); } }),
        ctx.curseforge ? '' : h('span', { title: t('discover.cf_key_hint') }, t('discover.curseforge_is_not_configured'))),
      h('div', { class: 'disc-switch' }, h('span', {}, t('discover_filters.show_incompatible_results')), toggle({ name: 'disc-incompat', label: t('discover_filters.show_incompatible_results'), checked: ui.incompat,
        onChange: (v) => { ui.incompat = v; ctx.onChange('filter'); } }))].filter(Boolean));
  }
  draw();
  loadCategories();
  return { el, redraw: draw, reloadCategories: loadCategories, label: (slug) => categories.find((c) => c.slug === slug)?.name ?? slug };
}
