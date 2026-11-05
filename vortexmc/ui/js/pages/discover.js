// Discover: one search over Modrinth and CurseForge, one-click installs with dependencies.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { contentCard } from '../components/contentcard.js';
import { emptyState, noticeCard } from '../components/states.js';
import { toast } from '../components/toast.js';
import { openPage } from '../components/external.js';
import { KINDS, filterBar } from './discover/filters.js';
import { instanceLabel } from '../components/play.js';
import { installFlow } from './discover/install.js';
import { mountHorizonDiscover } from './discover/horizon.js';
import { installFromSite } from './modpacks/flow.js';
import { enterItem, loadingGate } from '../motion.js';
import { versionsDialog } from './discover/versions.js';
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

  let token = 0, timer = null, page = 0, hits = [], hasMore = false, stale = false, notes = [];
  let installed = new Map();
  const busy = new Set();
  const results = h('div', { class: 'content-grid' });
  const notices = h('div', { class: 'stack' });
  const more = h('div', { class: 'row discover-more' });

  async function refreshInstalled() {
    installed = new Map();
    if (!ui.instance) return;
    try {
      for (const e of await api.list_installed_content(ui.instance)) if (e.present) installed.set(`${e.source}:${e.project_id}`, e);
    } catch { /* badges are a convenience */ }
  }

  function actions(hit) {
    const inst = current();
    const key = `${hit.source}:${hit.id}`;
    const pageBtn = (label) => h('button', { class: 'btn btn-sm', type: 'button', onclick: () => openPage(hit.page) }, label);
    const details = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => versionsDialog({ hit, mc: ui.mc, loader: ui.loader, canInstall: canInstall(hit), target: inst ? `${inst.name} (${instanceLabel(inst)})` : '',
      onInstall: (v) => run(hit, v.id) }) }, t('discover.versions'));
    if (hit.kind === 'modpack') {   // a modpack always becomes a new instance, whatever instance is picked above
      const key = `${hit.source}:${hit.id}`;
      const packs = h('button', { class: 'btn btn-sm btn-primary', type: 'button', disabled: busy.has(key) || null, onclick: () => runPack(hit, '') }, busy.has(key) ? t('discover.working') : t('discover.install_as_new'));
      const all = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => versionsDialog({ hit, mc: '', loader: '', canInstall: true, target: 'a new instance', onInstall: (v) => runPack(hit, v.id) }) }, t('discover.versions'));
      return [hit.manual ? pageBtn(t('discover.open_on_curseforge')) : packs, hit.page && !hit.manual ? pageBtn(t('discover.view_online')) : null, all];
    }
    if (hit.manual) return [pageBtn(t('discover.open_on_curseforge'))];
    const label = installed.has(key) ? t('common.installed') : busy.has(key) ? t('discover.installing') : t('common.install');
    const title = !inst ? t('discover.pick_an_instance_above') : (hit.kind === 'mod' && !inst.loader) ? t('discover.this_instance_has_no_mod_loader')
      : hit.compatible === false ? t('discover.not_listed_for_name_instancelabel_open', { name: inst.name, instanceLabel: instanceLabel(inst) }) : '';
    const install = h('button', { class: 'btn btn-sm btn-primary', type: 'button', disabled: !canInstall(hit) || label !== 'Install' || hit.compatible === false, onclick: () => run(hit, '') }, label);
    return [h('span', { title }, install), details];
  }
  const canInstall = (hit) => { const i = current(); return Boolean(i) && !(hit.kind === 'mod' && !i.loader) && hit.kind !== 'modpack'; };

  async function runPack(hit, versionId) {
    const key = `${hit.source}:${hit.id}`;
    busy.add(key); drawCards();
    await installFromSite(hit, versionId);
    busy.delete(key);
    if (host.isConnected) drawCards();
  }

  async function run(hit, versionId) {
    const inst = current();
    if (!inst) return;
    const key = `${hit.source}:${hit.id}`;
    busy.add(key); drawCards();
    await installFlow({ instance: inst, hit, versionId });
    busy.delete(key);
    await refreshInstalled();
    if (host.isConnected) drawCards();
  }

  function drawNotices() {
    const inst = current();
    const out = [];
    if (!targets.length && ui.kind !== 'modpack') out.push(noticeCard({ title: t('discover.create_an_instance_to_install_content'), body: t('discover.you_can_browse_now_to_install') }));
    if (inst && ui.kind === 'mod' && !inst.loader) out.push(noticeCard({ title: t('discover.this_instance_has_no_mod_loader_2'), body: t('discover.mods_need_fabric_quilt_forge_or') }));
    if (ui.kind === 'modpack') out.push(noticeCard({ title: t('discover.modpacks_create_a_new_instance'), body: t('discover.a_modpack_sets_up_its_own') }));
    if (!store.get().info.configured.curseforge_api_key) out.push(noticeCard({ title: t('discover.curseforge_is_not_configured'), body: t('discover.cf_key_hint') }));
    for (const n of notes.filter((x) => x.code !== 'not_configured')) out.push(noticeCard({ title: `${n.source === 'curseforge' ? t('common.curseforge') : t('common.modrinth')}: ${n.code === 'skipped' ? 'skipped' : 'problem'}`, body: n.message, kind: n.code === 'skipped' ? '' : 'error' }));
    if (stale) out.push(h('p', { class: 'dim' }, t('discover.could_not_reach_the_sites_showing')));
    notices.replaceChildren(...out);
  }

  // enterFrom: index of the first card that is new (they rise in one after another); null redraws quietly.
  function drawCards(enterFrom = null) {
    drawNotices();
    results.classList.remove('is-stale');
    const cards = hits.map((hit) => contentCard(hit, { actions: actions(hit), prefetch: { kind: 'discover', ref: { source: hit.source, project_id: hit.id, kind: hit.kind, mc_version: ui.mc, loader: ui.loader } } }));
    results.replaceChildren(...cards);
    if (enterFrom !== null) cards.slice(enterFrom).forEach((c, i) => { c.style.setProperty('--i', String(Math.min(i, 8))); enterItem(c); });
    more.replaceChildren(...(hasMore ? [h('button', { class: 'btn', type: 'button', onclick: () => load(false) }, t('discover.load_more'))] : []),
      ...(hits.length ? [h('span', { class: 'dim' }, t('discover.results_from_modrinth_and_curseforge'))] : []));
  }

  async function load(reset) {
    const mine = ++token;
    remember({ tab: ui.kind, query: ui.query, filters: Object.fromEntries(FILTER_KEYS.map((k) => [k, ui[k]])) });
    let gate = null;
    if (reset) {
      // Old results stay (dimmed) while a fast search runs; skeletons appear only if it is slow.
      page = 0; hits = []; more.replaceChildren();
      results.classList.add('is-stale');
      gate = loadingGate({ delay: SKELETON_DELAY_MS, show: () => {
        if (mine !== token) return;
        results.classList.remove('is-stale');
        results.replaceChildren(...Array.from({ length: 8 }, () => h('div', { class: 'skeleton sk-content' })));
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
      if (!reset) page -= 1;
      results.classList.remove('is-stale');
      results.replaceChildren(emptyState({ iconName: 'triangle-alert', tone: 'danger', title: t('discover.search_failed'), body: e.message, action: h('button', { class: 'btn', type: 'button', onclick: () => load(true) }, t('common.try_again')) }));
      return;
    }
    await gate?.finish();
    if (mine !== token) return;
    hits = reset ? res.hits : [...hits, ...res.hits];
    hasMore = res.has_more; stale = res.stale; notes = res.errors;
    if (!hits.length) {
      drawNotices();
      results.classList.remove('is-stale');
      results.replaceChildren(emptyState({ iconName: 'search', title: t('discover.nothing_found'), body: ui.incompat ? t('discover.try_different_words_or_filters') : t('discover.nothing_matches_these_filters_try_other') }));
      more.replaceChildren();
      return;
    }
    drawCards(before);
  }

  const bar = filterBar(ui, { targets, releases, instance: current, pickInstance,
    onChange: (reason) => {
      clearTimeout(timer);
      timer = setTimeout(() => load(true), reason === 'typing' ? DEBOUNCE_MS : 0);
    } });
  host.append(
    h('div', { class: 'row between' }, h('span', { class: 'dim' }, t('discover.mods_shaders_resource_packs_and_data')),
      h('a', { class: 'btn btn-sm', href: '#/instances' }, icon('box'), t('common.instances'))),
    bar.el, notices, results, more);
  load(true);
  return () => { token += 1; clearTimeout(timer); };
}
