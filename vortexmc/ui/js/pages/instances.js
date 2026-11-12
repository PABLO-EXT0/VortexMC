// The Instances page: find one, see what state it is in, press Play. Cards are built once and moved, so filtering, sorting
// and changing the view are FLIPs of the same nodes.
import { api } from '../api.js';
import { store } from '../store.js';
import { commit, currentUi } from '../theme.js';
import { h } from '../components/dom.js';
import { banner, button, chip } from '../components/ui.js';
import { segmented, select } from '../components/controls.js';
import { textInput } from '../components/inputs.js';
import { menuButton } from '../components/menu.js';
import { emptyState } from '../components/states.js';
import { loadSummaries } from '../components/health.js';
import { gameState, isActive } from '../components/play.js';
import { flip, stagger } from '../motion.js';
import { importFromFile, importInstanceZip, importWizard, newInstanceDialog } from './instances/lazy.js';
import { formatPlaytime, instanceCard, instanceHash } from './instances/card.js';
import { filterCounts, matches, sortInstances } from './instances/query.js';
import { t } from '../i18n.js';

export { formatPlaytime };

const SEARCH_MS = 150;
const FLIP_LIMIT = 60;   // past this a filter simply applies: moving hundreds of cards at once would drop frames
const TOOLS_FROM = 3;    // two instances need no search

function importMenu() {
  const open = button({ label: t('instances.import'), icon: 'upload' });
  menuButton(open, () => [
    { label: t('instances.import_from_launcher'), icon: 'folder-open', onSelect: async () => { const made = await importWizard(); if (made) location.hash = instanceHash(made.id); } },
    { label: t('instances.import_instance_zip'), icon: 'upload', onSelect: () => importInstanceZip() },
    { label: t('instances.import_modpack'), icon: 'package', onSelect: () => importFromFile() },
  ], { label: t('instances.import'), align: 'end', search: false });
  return open;
}

const newButton = () => button({ label: t('common.new_instance'), icon: 'plus', variant: 'primary', onclick: () => newInstanceDialog() });

export default async function mount(host) {
  const { instances, broken } = await api.list_instances();
  loadSummaries(instances);
  const notice = broken.length ? banner({ kind: 'warning', title: t('instances.some_instance_folders_could_not_be'), body: broken.join(', ') }) : null;
  if (!instances.length) {
    host.append(emptyState({ iconName: 'box', title: t('instances.no_instances_yet'), body: t('instances.create_one_pick_a_minecraft_version'), action: h('div', { class: 'row inst-empty-acts' }, newButton(), importMenu()) }));
    if (notice) host.append(notice);
    return undefined;
  }

  const ui = currentUi();
  const st = { q: '', filter: 'all', sort: ui.instances_sort ?? 'recent', view: ui.instances_view ?? 'grid', list: instances };
  const isRunning = (i) => isActive(gameState(i));
  const twin = (i) => instances.some((o) => o !== i && o.name === i.name);
  const cards = new Map();
  const cardFor = (i) => {
    if (!cards.has(i.id)) cards.set(i.id, instanceCard(i, { twin: twin(i), onRemoved }));
    return cards.get(i.id);
  };
  const grid = h('div', { class: 'inst-grid', dataset: { view: st.view } });
  const none = h('div', { hidden: true });
  const count = h('span', { class: 'dim tnum', role: 'status' });
  const chips = h('div', { class: 'inst-filters', role: 'group', 'aria-label': t('instances.filter') });
  const FILTERS = [['all', t('instances.filter_all')], ['running', t('common.running')], ['attention', t('instances.filter_attention')], ['modded', t('instances.filter_modded')], ['vanilla', t('instances.filter_vanilla')], ['horizon', t('common.horizon')]];

  const shown = () => sortInstances(st.list.filter((i) => matches(i, { q: st.q, filter: st.filter, health: store.get().health, running: isRunning })), st.sort);
  function drawChips() {
    const n = filterCounts(st.list, { health: store.get().health, running: isRunning });
    if (st.filter !== 'all' && !n[st.filter]) st.filter = 'all';
    const offered = FILTERS.filter(([id]) => id === 'all' || (n[id] && n[id] !== n.all));
    const key = offered.map(([id]) => `${id}:${n[id]}`).join() + st.filter;
    if (chips.dataset.drawn === key) return;
    chips.dataset.drawn = key;
    chips.hidden = offered.length < 2;
    chips.replaceChildren(...offered.map(([id, label]) => chip({ label: id === 'all' ? label : `${label} ${n[id]}`, pressed: st.filter === id, onclick: () => { st.filter = id; apply(); } })));
  }
  function place(rows) {
    grid.replaceChildren(...rows.map((i) => cardFor(i).el));
    grid.dataset.view = st.view;
    grid.hidden = !rows.length;
    none.hidden = Boolean(rows.length);
    if (!rows.length) none.replaceChildren(emptyState({ iconName: 'search', title: t('instances.no_match_title'), body: t('instances.no_match_body'), action: button({ label: t('instances.clear_filters'), onclick: clear }) }));
    count.textContent = rows.length === st.list.length ? t('instances.count', { count: st.list.length }) : t('instances.count_of', { shown: rows.length, count: st.list.length });
  }
  function apply({ animate = true } = {}) {
    drawChips();
    const rows = shown();
    if (animate && rows.length <= FLIP_LIMIT && grid.children.length <= FLIP_LIMIT) flip(grid, () => place(rows)); else place(rows);
  }
  const search = textInput({ name: 'instances-search', label: t('instances.search'), placeholder: t('instances.search'), iconName: 'search', clearable: true, type: 'search',
    onInput: (v) => { st.q = v; clearTimeout(searchTimer); searchTimer = setTimeout(apply, SEARCH_MS); } });
  let searchTimer = 0;
  function clear() {
    st.q = ''; st.filter = 'all';
    const input = search.querySelector('input');
    input.value = '';
    search.querySelector('.input-action').hidden = true;
    apply();
    input.focus();
  }
  function onRemoved(i) {
    st.list = st.list.filter((x) => x.id !== i.id);
    cards.delete(i.id);
    apply();
  }

  const sort = select({ name: 'instances-sort', label: t('instances.sort'), value: st.sort,
    options: [['recent', t('instances.sort_recent')], ['name', t('instances.sort_name')], ['played', t('instances.sort_played')]],
    onChange: (v) => { st.sort = v; commit({ instances_sort: v }); apply(); } });
  const view = segmented({ name: 'instances-view', label: t('instances.view'), value: st.view,
    options: [['grid', h('span', { class: 'sr-only' }, t('instances.view_grid')), 'layout-grid'], ['list', h('span', { class: 'sr-only' }, t('instances.view_list')), 'list']],
    onChange: (v) => { st.view = v; commit({ instances_view: v }); apply(); } });
  // Sort and view sit with the page's other controls; the second row is only "find one": search and filters.
  const many = instances.length >= TOOLS_FROM;
  const tools = many ? h('div', { class: 'inst-tools' }, search, chips) : null;
  host.append(...[h('div', { class: 'inst-head' }, count, h('div', { class: 'row inst-head-acts' }, ...(many ? [sort, view] : []), importMenu(), newButton())), notice, tools, grid, none].filter(Boolean));
  apply({ animate: false });
  stagger([...grid.children].slice(0, 8));

  // One watcher for the whole page: only cards whose state moved do any work, and the chips follow.
  const redraw = () => { for (const c of cards.values()) c.draw(); drawChips(); };
  const offs = [store.select((s) => s.games, redraw), store.select((s) => s.tasks, redraw), store.select((s) => s.health, redraw)];
  const timer = setInterval(() => { if (!document.hidden) for (const c of cards.values()) if (c.running()) c.draw(); }, 1000);
  return () => { offs.forEach((off) => off()); clearInterval(timer); clearTimeout(searchTimer); };
}
