// Discover: one search over Modrinth and CurseForge, one-click installs with dependencies.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { contentCard } from '../components/contentcard.js';
import { emptyState, noticeCard } from '../components/states.js';
import { toast } from '../components/toast.js';
import { KINDS, filterBar } from './discover/filters.js';
import { instanceLabel } from '../components/play.js';
import { installFlow } from './discover/install.js';
import { installFromSite } from './modpacks/flow.js';
import { enterItem, loadingGate } from '../motion.js';
import { versionsDialog } from './discover/versions.js';
import { remember, savedFor } from '../session.js';

// Filters survive leaving and coming back to the page.
const ui = { query: '', kind: 'mod', sources: 'all', instance: null, mc: '', loader: '', category: '', sort: 'relevance', incompat: false };
const DEBOUNCE_MS = 300;
const FILTER_KEYS = ['sources', 'mc', 'loader', 'category', 'sort', 'incompat'];
let restored = false;

export default async function mount(host, { query: route }) {
  const [{ instances }, versions] = await Promise.all([api.list_instances(), api.list_versions(false).catch(() => null)]);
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
    const pageBtn = (label) => h('button', { class: 'btn btn-sm', type: 'button', onclick: () => api.open_content_page(hit.page).catch((e) => toast.error(e.message)) }, label);
    const details = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => versionsDialog({ hit, mc: ui.mc, loader: ui.loader, canInstall: canInstall(hit), target: inst ? `${inst.name} (${instanceLabel(inst)})` : '',
      onInstall: (v) => run(hit, v.id) }) }, 'Versions');
    if (hit.kind === 'modpack') {   // a modpack always becomes a new instance, whatever instance is picked above
      const key = `${hit.source}:${hit.id}`;
      const packs = h('button', { class: 'btn btn-sm btn-primary', type: 'button', disabled: busy.has(key) || null, onclick: () => runPack(hit, '') }, busy.has(key) ? 'Working…' : 'Install as new');
      const all = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => versionsDialog({ hit, mc: '', loader: '', canInstall: true, target: 'a new instance', onInstall: (v) => runPack(hit, v.id) }) }, 'Versions');
      return [hit.manual ? pageBtn('Open on CurseForge') : packs, hit.page && !hit.manual ? pageBtn('View online') : null, all];
    }
    if (hit.manual) return [pageBtn('Open on CurseForge')];
    const label = installed.has(key) ? 'Installed' : busy.has(key) ? 'Installing…' : 'Install';
    const title = !inst ? 'Pick an instance above' : (hit.kind === 'mod' && !inst.loader) ? 'This instance has no mod loader yet'
      : hit.compatible === false ? `Not listed for ${inst.name} (${instanceLabel(inst)}). Open Versions to see its builds.` : '';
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
    if (!targets.length && ui.kind !== 'modpack') out.push(noticeCard({ title: 'Create an instance to install content', body: 'You can browse now. To install, add a Vanilla, Fabric, Quilt, Forge or NeoForge instance first. Horizon instances do not use Modrinth or CurseForge content.' }));
    if (inst && ui.kind === 'mod' && !inst.loader) out.push(noticeCard({ title: 'This instance has no mod loader', body: 'Mods need Fabric, Quilt, Forge or NeoForge.' }));
    if (ui.kind === 'modpack') out.push(noticeCard({ title: 'Modpacks create a new instance', body: 'A modpack sets up its own instance with its own Minecraft version and loader. You review what it contains before anything is installed.' }));
    if (!store.get().info.configured.curseforge_api_key) out.push(noticeCard({ title: 'CurseForge is not configured', body: 'Set VORTEX_CF_API_KEY (environment, .env, or config.local.json) to include CurseForge. Modrinth needs no key.' }));
    for (const n of notes.filter((x) => x.code !== 'not_configured')) out.push(noticeCard({ title: `${n.source === 'curseforge' ? 'CurseForge' : 'Modrinth'}: ${n.code === 'skipped' ? 'skipped' : 'problem'}`, body: n.message, kind: n.code === 'skipped' ? '' : 'error' }));
    if (stale) out.push(h('p', { class: 'dim' }, 'Could not reach the sites, showing saved results.'));
    notices.replaceChildren(...out);
  }

  // enterFrom: index of the first card that is new (they rise in one after another); null redraws quietly.
  function drawCards(enterFrom = null) {
    drawNotices();
    results.classList.remove('is-stale');
    const cards = hits.map((hit) => contentCard(hit, { actions: actions(hit), prefetch: { kind: 'discover', ref: { source: hit.source, project_id: hit.id, kind: hit.kind, mc_version: ui.mc, loader: ui.loader } } }));
    results.replaceChildren(...cards);
    if (enterFrom !== null) cards.slice(enterFrom).forEach((c, i) => { c.style.setProperty('--i', String(Math.min(i, 8))); enterItem(c); });
    more.replaceChildren(...(hasMore ? [h('button', { class: 'btn', type: 'button', onclick: () => load(false) }, 'Load more')] : []),
      ...(hits.length ? [h('span', { class: 'dim' }, 'Results from Modrinth and CurseForge.')] : []));
  }

  async function load(reset) {
    const mine = ++token;
    remember({ tab: ui.kind, query: ui.query, filters: Object.fromEntries(FILTER_KEYS.map((k) => [k, ui[k]])) });
    let gate = null;
    if (reset) {
      // Old results stay (dimmed) while a fast search runs; skeletons appear only if it is slow.
      page = 0; hits = []; more.replaceChildren();
      results.classList.add('is-stale');
      gate = loadingGate({ show: () => {
        if (mine !== token) return;
        results.classList.remove('is-stale');
        results.replaceChildren(...Array.from({ length: 8 }, () => h('div', { class: 'skeleton sk-content' })));
      } });
      gate.start();
      await refreshInstalled();
    } else page += 1;
    const before = hits.length;
    let res;
    try {
      res = await api.search_content({ query: ui.query, kind: ui.kind, sources: ui.sources === 'all' ? ['modrinth', 'curseforge'] : [ui.sources],
        mc_version: ui.mc, loader: ui.loader, category: ui.category, sort: ui.sort, page, show_incompatible: ui.incompat });
    } catch (e) {
      gate?.cancel();
      if (mine !== token) return;
      if (!reset) page -= 1;
      results.classList.remove('is-stale');
      results.replaceChildren(emptyState({ iconName: 'triangle-alert', tone: 'danger', title: 'Search failed', body: e.message, action: h('button', { class: 'btn', type: 'button', onclick: () => load(true) }, 'Try again') }));
      return;
    }
    await gate?.finish();
    if (mine !== token) return;
    hits = reset ? res.hits : [...hits, ...res.hits];
    hasMore = res.has_more; stale = res.stale; notes = res.errors;
    if (!hits.length) {
      drawNotices();
      results.classList.remove('is-stale');
      results.replaceChildren(emptyState({ iconName: 'search', title: 'Nothing found', body: ui.incompat ? 'Try different words or filters.' : 'Nothing matches these filters. Try other words, or turn on incompatible results.' }));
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
    h('div', { class: 'row between' }, h('span', { class: 'dim' }, 'Mods, shaders, resource packs and data packs from Modrinth and CurseForge'),
      h('a', { class: 'btn btn-sm', href: '#/instances' }, icon('box'), 'Instances')),
    bar.el, notices, results, more);
  load(true);
  return () => { token += 1; clearTimeout(timer); };
}
