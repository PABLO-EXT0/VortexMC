// Discover: one search over Modrinth and CurseForge. The search is the page; the target says where an install lands, and
// each result installs in place, with its dependencies, without leaving the list.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { banner, button, chip, toggleButton } from '../components/ui.js';
import { emptyState } from '../components/states.js';
import { select, tabs } from '../components/controls.js';
import { textInput } from '../components/inputs.js';
import { KINDS, SORTS, filterPanel } from './discover/filters.js';
import { instanceLabel } from '../components/play.js';
import { installFlow } from './discover/install.js';
import { mountHorizonDiscover } from './discover/horizon.js';
import { installFromSite } from './modpacks/flow.js';
import { enterItem, loadingGate } from '../motion.js';
import { versionsDialog } from './discover/versions.js';
import { targetPicker } from './discover/target.js';
import { resultStore } from './discover/results.js';
import { SOURCE_LABEL } from '../components/contentcard.js';
import { remember, savedFor } from '../session.js';
import { t } from '../i18n.js';

// Filters survive leaving and coming back to the page.
const ui = { query: '', kind: 'mod', sources: 'all', instance: null, mc: '', loader: '', category: '', sort: 'relevance', incompat: false };
const DEBOUNCE_MS = 180;
const SKELETON_DELAY_MS = 260;   // the sites usually answer sooner: dim the old results instead of flashing a skeleton
const FILTER_KEYS = ['sources', 'mc', 'loader', 'category', 'sort', 'incompat'];
let restored = false;

export default async function mount(host, { query: route }) {
  const [{ instances }, versions] = await Promise.all([api.list_instances(), api.list_versions(false).catch(() => null)]);
  const horizon = instances.find((i) => i.id === route.instance && i.type === 'horizon');
  if (horizon) return mountHorizonDiscover(host, horizon, route.kind);   // Horizon has one source of its own; Java mods do not run on it
  const targets = instances.filter((i) => i.type !== 'horizon');
  if (!restored) {   // first visit since the launcher started: pick up the saved tab, search and filters
    restored = true;
    const saved = savedFor('/discover');
    if (saved) {
      if (KINDS.some(([k]) => k === saved.tab)) ui.kind = saved.tab;
      ui.query = saved.query;
      for (const k of FILTER_KEYS) if (saved.filters[k] !== undefined && typeof saved.filters[k] === typeof ui[k]) ui[k] = saved.filters[k];
    }
  }
  const releases = (versions?.versions ?? []).filter((v) => v.type === 'release').map((v) => v.id);
  if (KINDS.some(([k]) => k === route.kind)) ui.kind = route.kind;
  if (typeof route.q === 'string') ui.query = route.q.slice(0, 100);
  const wanted = route.instance ?? ui.instance;
  ui.instance = targets.some((i) => i.id === wanted) ? wanted : (ui.instance === null && route.instance === undefined ? targets[0]?.id ?? '' : '');
  const current = () => targets.find((i) => i.id === ui.instance) ?? null;
  const pickInstance = () => { const i = current(); if (i && ui.kind !== 'modpack') { ui.mc = i.mc_version; ui.loader = i.loader || ''; } };
  if (current()) pickInstance();
  if (ui.kind === 'modpack') { ui.mc = ''; ui.loader = ''; }   // packs are not tied to an instance

  let token = 0, timer = null, page = 0, hits = [], hasMore = false, stale = false, notes = [], total = 0;
  const installed = new Map();
  const grid = h('div', { class: 'content-grid' });
  const notices = h('div', { class: 'stack disc-notices' });
  const more = h('div', { class: 'row discover-more' });
  const count = h('span', { class: 'dim disc-count' });
  const active = h('div', { class: 'inst-filters disc-active' });
  const panel = h('div', { id: 'disc-panel', class: 'disc-results' });

  async function refreshInstalled() {
    installed.clear();
    if (!ui.instance) return;
    try {
      for (const e of await api.list_installed_content(ui.instance)) if (e.present) installed.set(`${e.source}:${e.project_id}`, e);
    } catch { /* badges are a convenience */ }
  }

  const canInstall = (hit) => { const i = current(); return Boolean(i) && !(hit.kind === 'mod' && !i.loader) && hit.kind !== 'modpack'; };
  async function install(hit, versionId) {
    results.begin(hit);
    const done = hit.kind === 'modpack'
      ? await installFromSite(hit, versionId, results.tracking(hit))
      : await installFlow({ instance: current(), hit, versionId, onTask: results.tracking(hit) });
    if (hit.kind !== 'modpack') await refreshInstalled();
    if (host.isConnected) results.end(hit, done);
  }
  function openVersions(hit, from) {
    const inst = current();
    const pack = hit.kind === 'modpack';
    versionsDialog({ hit, from, mc: pack ? '' : ui.mc, loader: pack ? '' : ui.loader, canInstall: pack || canInstall(hit), target: pack ? t('discover.a_new_instance') : inst ? `${inst.name} (${instanceLabel(inst)})` : '', onInstall: (v) => install(hit, v.id) });
  }
  const results = resultStore({ ui, current, installed, install, openVersions, pickTarget: () => target.open() });

  function drawNotices() {
    const inst = current();
    const out = [];
    if (inst && ui.kind === 'mod' && !inst.loader) out.push(banner({ kind: 'info', title: t('discover.this_instance_has_no_mod_loader_2'), body: t('discover.mods_need_fabric_quilt_forge_or'),
      actions: [h('a', { class: 'btn btn-sm', href: `#/instance?id=${encodeURIComponent(inst.id)}&tab=mods` }, t('discover.choose_loader'))] }));
    if (stale) out.push(banner({ kind: 'offline', body: t('discover.could_not_reach_the_sites_showing') }));
    for (const n of notes.filter((x) => x.code !== 'not_configured')) out.push(banner({ kind: n.code === 'skipped' ? 'info' : 'warning', title: n.code === 'skipped' ? t('discover.source_skipped', { source: SOURCE_LABEL[n.source] ?? n.source }) : t('discover.source_problem', { source: SOURCE_LABEL[n.source] ?? n.source }), body: n.message }));
    notices.replaceChildren(...out);
  }

  // What narrows the list now, each with a way out. Filters set by the target instance are not listed: the target says them.
  function drawActive() {
    const locked = Boolean(current()) && ui.kind !== 'modpack';
    const take = (key, empty, label) => (ui[key] === empty ? null : chip({ label, onRemove: () => { ui[key] = empty; filters.redraw(); change('filter'); } }));
    const chips = [ui.sources === 'all' ? null : take('sources', 'all', SOURCE_LABEL[ui.sources]), locked ? null : take('mc', '', ui.mc), locked || !ui.loader ? null : take('loader', '', ui.loader),
      take('category', '', filters.label(ui.category)), take('incompat', false, t('discover.incompatible_shown'))].filter(Boolean);
    active.replaceChildren(...chips);
    active.hidden = !chips.length;
    filtersBtn.querySelector('.disc-filter-count')?.remove();
    if (chips.length) filtersBtn.append(h('span', { class: 'tab-count disc-filter-count' }, chips.length));
  }

  // enterFrom: index of the first card that is new (they rise in one after another).
  function drawCards(enterFrom) {
    drawNotices();
    grid.classList.remove('is-stale');
    if (enterFrom === 0) { results.clear(); grid.replaceChildren(); }
    const cards = hits.slice(enterFrom).map(results.card);
    grid.append(...cards);
    cards.forEach((c, i) => { c.style.setProperty('--i', String(Math.min(i, 8))); enterItem(c); });
    more.replaceChildren(...(hasMore ? [button({ label: t('discover.load_more'), onclick: () => load(false) })] : []));
    count.textContent = t('discover.results', { count: total });
  }

  function failed(e) {
    const offline = e.code === 'offline' || e.code === 'network';
    grid.classList.remove('is-stale');
    count.textContent = '';
    grid.replaceChildren(emptyState({ iconName: offline ? 'wifi-off' : 'triangle-alert', tone: offline ? '' : 'danger', title: offline ? t('states.you_are_offline') : t('discover.search_failed'), body: e.message, action: button({ label: t('common.try_again'), onclick: () => load(true) }) }));
  }

  async function load(reset) {
    const mine = ++token;
    remember({ tab: ui.kind, query: ui.query, filters: Object.fromEntries(FILTER_KEYS.map((k) => [k, ui[k]])) });
    drawActive();
    let gate = null;
    if (reset) {
      // Old results stay (dimmed) while a fast search runs; skeletons appear only if it is slow.
      page = 0; hits = []; more.replaceChildren();
      grid.classList.add('is-stale');
      gate = loadingGate({ delay: SKELETON_DELAY_MS, show: () => {
        if (mine !== token) return;
        grid.classList.remove('is-stale');
        results.clear();
        grid.replaceChildren(...Array.from({ length: 8 }, () => h('div', { class: 'skeleton sk-content' })));
      } });
      gate.start();
    } else page += 1;
    const before = hits.length;
    let res;
    try {
      [res] = await Promise.all([api.search_content({ query: ui.query, kind: ui.kind, sources: ui.sources === 'all' ? ['modrinth', 'curseforge'] : [ui.sources],
        mc_version: ui.mc, loader: ui.loader, category: ui.category, sort: ui.sort, page, show_incompatible: ui.incompat }), reset ? refreshInstalled() : null]);
    } catch (e) {
      gate?.cancel();
      if (mine !== token) return;
      if (!reset) { page -= 1; grid.classList.remove('is-stale'); return; }
      results.clear();
      failed(e);
      return;
    }
    await gate?.finish();
    if (mine !== token) return;
    hits = reset ? res.hits : [...hits, ...res.hits];
    hasMore = res.has_more; stale = res.stale; notes = res.errors; total = res.total ?? hits.length;
    if (!hits.length) {
      drawNotices();
      grid.classList.remove('is-stale');
      results.clear();
      count.textContent = '';
      grid.replaceChildren(emptyState({ iconName: 'search', title: t('discover.nothing_found'), body: ui.incompat ? t('discover.try_different_words_or_filters') : t('discover.nothing_matches_these_filters_try_other') }));
      more.replaceChildren();
      return;
    }
    drawCards(before);
  }

  function change(reason) {
    clearTimeout(timer);
    timer = setTimeout(() => load(true), reason === 'typing' ? DEBOUNCE_MS : 0);
  }
  const filters = filterPanel(ui, { releases, instance: current, curseforge: store.get().info.configured.curseforge_api_key, onChange: change });
  const target = targetPicker({ targets, current, onPick: (id) => { ui.instance = id; pickInstance(); target.draw(ui.kind); filters.redraw(); change('instance'); } });
  const filtersBtn = toggleButton({ label: t('discover.filters'), icon: 'sliders-horizontal', class: 'btn btn-toggle disc-filter-toggle', onChange: (on) => filters.el.classList.toggle('is-open', on) });
  const kinds = tabs({ name: 'disc-kind', label: t('discover_filters.content_type'), items: KINDS, value: ui.kind, panel,
    onChange: (v) => { ui.kind = v; ui.category = ''; if (v === 'modpack') { ui.mc = ''; ui.loader = ''; } else pickInstance(); target.draw(v); filters.reloadCategories(); filters.redraw(); change('kind'); } });
  const search = textInput({ name: 'disc-search', label: t('discover_filters.search_2'), placeholder: t('discover_filters.search'), iconName: 'search', clearable: true, type: 'search', value: ui.query,
    onInput: (v) => { ui.query = v.trim(); change('typing'); } });
  const sort = select({ name: 'disc-sort', label: t('discover_filters.sort_by'), value: ui.sort, options: SORTS, onChange: (v) => { ui.sort = v; change('filter'); } });

  panel.append(h('div', { class: 'disc-context' }, target.el, h('div', { class: 'disc-context-end' }, filtersBtn, sort)), active, notices, count, grid, more);
  host.append(h('div', { class: 'disc' },
    h('div', { class: 'disc-top' }, search, kinds),
    h('div', { class: 'disc-body' }, filters.el, panel)));
  target.draw(ui.kind);
  load(true);
  return () => { token += 1; clearTimeout(timer); results.stop(); };
}
