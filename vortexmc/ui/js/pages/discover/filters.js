// The Discover toolbar: search, sort, content type, target instance and filters.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { segmented, select, toggle } from '../../components/controls.js';
import { LOADER_OPTIONS } from '../../components/loaderpicker.js';
import { instanceLabel } from '../../components/play.js';

export const KINDS = [['mod', 'Mods'], ['modpack', 'Modpacks'], ['shader', 'Shaders'], ['resourcepack', 'Resource packs'], ['datapack', 'Data packs']];
const SORTS = [['relevance', 'Relevance'], ['downloads', 'Downloads'], ['updated', 'Recently updated'], ['newest', 'Newest']];
const SOURCES = [['all', 'All'], ['modrinth', 'Modrinth'], ['curseforge', 'CurseForge']];
const box = (label, control, cls = '') => h('div', { class: `field ${cls}`.trim() }, h('label', { 'aria-hidden': 'true' }, label), control);

// ui: the shared filter state. ctx: { targets, releases, onChange(), instance() }.
export function filterBar(ui, ctx) {
  let categories = [];
  let catSeq = 0;
  const bar = h('div', { class: 'filter-row' });
  const search = h('input', { class: 'input wide', type: 'search', placeholder: 'Search…', 'aria-label': 'Search', value: ui.query,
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
      ui.kind === 'modpack' ? null : box('Install to', select({ name: 'disc-instance', label: 'Install to', value: ui.instance,   // a modpack makes its own instance
        options: [['', 'No instance (browse only)'], ...ctx.targets.map((i) => [i.id, `${i.name} · ${instanceLabel(i)}`])],
        onChange: (v) => { ui.instance = v; ctx.pickInstance(); drawBar(); ctx.onChange('instance'); } }), 'grow'),
      box('Minecraft', withLock(select({ name: 'disc-mc', label: 'Minecraft version', value: ui.mc,
        options: [['', 'Any version'], ...releases.map((v) => [v, v])], onChange: (v) => { ui.mc = v; ctx.onChange('filter'); } }), Boolean(inst) && ui.kind !== 'modpack')),
      usesLoader ? box('Loader', withLock(select({ name: 'disc-loader', label: 'Mod loader', value: ui.loader,
        options: [['', 'Any loader'], ...LOADER_OPTIONS.filter(([v]) => v)], onChange: (v) => { ui.loader = v; ctx.onChange('filter'); } }), Boolean(inst) && ui.kind !== 'modpack')) : null,
      box('Category', select({ name: 'disc-category', label: 'Category', value: ui.category,
        options: [['', 'All categories'], ...categories.map((c) => [c.slug, c.name])], onChange: (v) => { ui.category = v; ctx.onChange('filter'); } })),
      box('Source', segmented({ name: 'disc-source', label: 'Source', options: SOURCES, value: ui.sources, onChange: (v) => { ui.sources = v; ctx.onChange('filter'); } }), 'fit'),
      box('Incompatible', h('div', { class: 'row' }, toggle({ name: 'disc-incompat', label: 'Show incompatible results', checked: ui.incompat,
        onChange: (v) => { ui.incompat = v; ctx.onChange('filter'); } }), h('span', { class: 'dim' }, 'Show')), 'fit'));
  }

  const el = h('section', { class: 'card discover-bar' },
    h('div', { class: 'row' }, search, select({ name: 'disc-sort', label: 'Sort by', value: ui.sort, options: SORTS, onChange: (v) => { ui.sort = v; ctx.onChange('filter'); } })),
    segmented({ name: 'disc-kind', label: 'Content type', options: KINDS, value: ui.kind,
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
  if (locked) control.title = `Set by the chosen instance: ${control.selectedOptions[0]?.textContent ?? ''}`;
  return wrap;
}
