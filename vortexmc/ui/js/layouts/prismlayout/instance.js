// Prism Layout's instance window, "Edit Instance (name)" (SPEC.md 1.2): Prism's page list on the left in Prism's order,
// then VortexMC's own pages; the page on the right; Launch, Kill and Close below. Each page hosts the VortexMC card that
// already does that job (pages/instance/*), so every action and bridge call is the one the VortexMC layout uses.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button } from '../../components/ui.js';
import { emptyState } from '../../components/states.js';
import { gameState, instanceLabel, isActive, launch } from '../../components/play.js';
import { loaderName } from '../../components/loaderpicker.js';
import { toast } from '../../components/toast.js';
import { consoleCard } from '../../pages/instance/console.js';
import { instancePlate } from '../../pages/instance/header.js';
import { horizonCard } from '../../pages/instance/horizon.js';
import { horizonMods } from '../../pages/instance/horizon_mods.js';
import { issuesCard } from '../../pages/instance/issues.js';
import { loaderCard } from '../../pages/instance/loader.js';
import { modpackCard } from '../../pages/instance/modpack.js';
import { modsCard } from '../../pages/instance/mods.js';
import { overviewView } from '../../pages/instance/overview.js';
import { performanceCard } from '../../pages/instance/performance.js';
import { repairCard } from '../../pages/instance/repair.js';
import { screenshotsTab } from '../../pages/instance/screenshots.js';
import { serversCard } from '../../pages/instance/servers.js';
import { dangerCard, settingsCard } from '../../pages/instance/settings.js';
import { worldsCard } from '../../pages/instance/worlds.js';
import { t } from '../../i18n.js';
import { MAIN, setStatus, setWindowTitle } from './index.js';
import { prismState, saveState } from './state.js';

const NOTE_MAX = 8000;                                   // PRISM_NOTE_MAX in core/appearance_schema.py
const ALIAS = { content: 'mods', logs: 'console' };      // tab ids other pages link to
const FOCUS_TAB = { console: 'console', issues: 'health' };
const fail = (e) => toast.error(e.message);

// Prism's Version page lists what the instance is made of. VortexMC knows two parts: the game and the loader.
function versionPane(ctx) {
  const { instance } = ctx;
  const body = h('tbody');
  let card = null;
  const el = h('div', { class: 'pl-stack' });
  const draw = () => {
    const rows = instance.type === 'horizon' ? [[t('common.horizon'), instance.horizon_build ?? instance.mc_version]]
      : [[t('prismlayout.minecraft'), instance.mc_version], ...(instance.loader ? [[loaderName(instance.loader), instance.loader_version]] : [])];
    body.replaceChildren(...rows.map(([name, version]) => h('tr', {}, h('td', {}, name), h('td', { class: 'tnum' }, version))));
    const next = instance.type === 'horizon' ? null : loaderCard(instance, (saved) => { Object.assign(instance, saved); ctx.refresh(); });
    el.replaceChildren(...[h('table', { class: 'pl-table' }, h('thead', {}, h('tr', {}, h('th', {}, t('common.name')), h('th', {}, t('prismlayout.version')))), body), next].filter(Boolean));
    card = next;
  };
  draw();
  return { el, refresh: draw, stop: () => { card = null; } };
}

function modsPane(ctx) {
  const { instance } = ctx;
  if (ctx.isHorizon) { const mods = horizonMods(instance); return { el: mods.el, stop: mods.stop }; }
  const el = h('div', { class: 'pl-stack' });
  let mods = null;
  const sync = () => {
    if (instance.loader && !mods) { mods = modsCard(instance, { onChanged: () => ctx.issues.reload() }); el.replaceChildren(mods.el); }
    else if (!instance.loader) {
      mods?.stop(); mods = null;
      el.replaceChildren(emptyState({ iconName: 'puzzle', title: t('instance_content.no_loader_title'), body: t('instance_content.no_loader_body'),
        action: button({ label: t('prismlayout.install_loader'), variant: 'primary', onclick: () => ctx.open('version') }) }));
    } else mods.reload();
  };
  sync();
  return { el, refresh: sync, onShow: () => mods?.show(), stop: () => mods?.stop() };
}

// Resource and shader packs are VortexMC's Packs page, one of its two tabs at a time. Built when shown and removed when
// left, because that page owns element ids and can only be in the document once.
function packsPane(tab) {
  return (ctx) => {
    const el = h('div', { class: 'pl-packs' });
    let cleanup = null, token = 0;
    return { el, transient: true,
      onShow: async () => {
        const mine = ++token;
        const host = h('div', {});
        try {
          const done = await (await import('../../pages/packs.js')).default(host, { query: { id: ctx.instance.id, tab } });
          if (mine !== token) { done?.(); return; }
          cleanup = done; el.replaceChildren(host);
        } catch (e) { fail(e); }
      },
      onHide: () => { token += 1; cleanup?.(); cleanup = null; el.replaceChildren(); },
      stop: () => { token += 1; cleanup?.(); } };
  };
}

function notesPane({ instance }) {
  const area = h('textarea', { class: 'pl-notes', maxlength: NOTE_MAX, spellcheck: 'true', 'aria-label': t('prismlayout.notes'), dataset: { key: 'notes' } });
  area.value = prismState().notes[instance.id] ?? '';
  const save = () => {
    const { [instance.id]: before = '', ...rest } = prismState().notes;
    if (area.value !== before) saveState({ notes: area.value ? { ...rest, [instance.id]: area.value } : rest });
  };
  area.addEventListener('change', save);   // on leaving the box, as Prism saves on leaving the page
  return { el: area, onHide: save, stop: save };
}

function settingsPane(ctx) {
  const onSaved = (saved) => { Object.assign(ctx.instance, saved); ctx.redraw(); };
  let sheet = settingsCard(ctx.instance, onSaved);
  const el = h('div', { class: 'pl-stack inst-settings' }, sheet, dangerCard(ctx.plate.remove));
  return { el, refresh: () => { const next = settingsCard(ctx.instance, onSaved); sheet.replaceWith(next); sheet = next; } };
}

function healthPane(ctx) {
  const repair = ctx.isHorizon ? null : repairCard(ctx.instance, { onChanged: () => ctx.issues.reload() });
  return { el: h('div', { class: 'pl-stack' }, ctx.issues.el, repair?.el), onShow: ctx.issues.redraw, stop: () => repair?.stop() };
}

const card = (make) => (ctx) => { const c = make(ctx); return { el: c.el, stop: c.stop, onShow: c.start ?? c.show, refresh: c.reload }; };
const overviewPane = (ctx) => { const v = overviewView(ctx); return { el: h('div', { class: 'pl-stack' }, ctx.plate.el, v.el), refresh: v.refresh, stop: v.stop }; };

// [id, label, icon, build, vortex]. Prism's pages first, in InstancePageProvider's order; VortexMC's after them.
function paneDefs(instance) {
  const horizon = instance.type === 'horizon';
  return [
    ['console', t('prismlayout.minecraft_log'), 'scroll-text', card(({ instance: i }) => consoleCard(i))],
    ['version', t('prismlayout.version'), 'package', versionPane],
    ['mods', t('common.mods'), 'puzzle', modsPane],
    ['resourcepacks', t('packs.resource_packs'), 'image', packsPane('resource')],
    ['shaderpacks', t('packs.shader_packs'), 'sparkles', packsPane('shader')],
    ['notes', t('prismlayout.notes'), 'pencil', notesPane],
    ['worlds', t('instance.worlds'), 'globe', card(({ instance: i }) => worldsCard(i, { isHorizon: horizon }))],
    horizon ? null : ['servers', t('prismlayout.servers'), 'server', card(({ instance: i }) => serversCard(i))],
    ['screenshots', t('instance_screenshots.screenshots'), 'image', card(({ instance: i }) => screenshotsTab(i))],
    ['settings', t('common.settings'), 'settings', settingsPane],
    ['overview', t('instance.overview'), 'activity', overviewPane, true],
    ['health', t('instance.health'), 'shield-check', healthPane, true],
    horizon ? null : ['modpack', t('prismlayout.modpack'), 'package', card(({ instance: i }) => modpackCard(i)), true],
    horizon ? null : ['performance', t('prismlayout.performance'), 'cpu', card((ctx) => performanceCard(ctx.instance, { onChanged: ctx.refresh })), true],
    horizon ? ['horizon', t('common.horizon'), 'zap', (ctx) => ({ el: horizonCard(ctx.instance) }), true] : null,
  ].filter(Boolean);
}

export default async function mount(host, { query }) {
  let instance;
  try { instance = await api.get_instance(query.id ?? ''); } catch (e) {
    host.append(emptyState({ iconName: 'box', tone: 'danger', title: t('instance.instance_not_found'), body: e.message, action: h('a', { class: 'btn btn-primary', href: '#' + MAIN }, t('instance.all_instances')) }));
    return undefined;
  }
  const defs = paneDefs(instance);
  const built = new Map();
  let shown = null;
  const title = h('h2', { class: 'pl-page-title' });
  const panel = h('div', { class: 'pl-pane', id: 'pl-pane', role: 'tabpanel', tabindex: '0' });
  const plate = instancePlate(instance);
  const drawTitle = () => { setWindowTitle(t('prismlayout.edit_instance_title', { name: instance.name })); setStatus({ left: instanceLabel(instance), right: '' }); };
  const refresh = async () => {
    try { Object.assign(instance, await api.get_instance(instance.id)); } catch { return; }
    plate.draw(); drawTitle(); drawButtons();
    for (const pane of built.values()) pane.refresh?.();
  };
  const ctx = { instance, isHorizon: instance.type === 'horizon', plate, refresh, redraw: () => { plate.draw(); drawTitle(); built.get('overview')?.refresh?.(); }, open: (id) => show(id) };
  ctx.issues = issuesCard(instance, { onChanged: refresh, onReport: (r) => store.set((s) => ({ health: { ...s.health, [instance.id]: r.summary } })) });

  const tabs = defs.map(([id, label, iconName, , vortex]) => h('button', { class: 'pl-side-item', type: 'button', role: 'tab', id: `pl-tab-${id}`, 'aria-controls': 'pl-pane', 'aria-selected': 'false', tabindex: '-1',
    title: vortex ? t('prismlayout.vortex_page_tip') : null, dataset: vortex ? { key: `instance-${id}`, vortex: '' } : { key: `instance-${id}` }, onclick: () => show(id) }, icon(iconName, 24), h('span', {}, label)));
  const firstVortex = defs.findIndex((d) => d[4]);
  const list = h('div', { class: 'pl-sidelist', role: 'tablist', 'aria-orientation': 'vertical', 'aria-label': t('instance.sections') },
    tabs.slice(0, firstVortex), h('div', { class: 'pl-side-sep', role: 'presentation' }, t('prismlayout.vortex_group')), tabs.slice(firstVortex));
  list.addEventListener('keydown', (e) => {
    const at = defs.findIndex(([id]) => id === shown);
    const to = e.key === 'ArrowDown' ? at + 1 : e.key === 'ArrowUp' ? at - 1 : e.key === 'Home' ? 0 : e.key === 'End' ? defs.length - 1 : -1;   // i18n-ok: key names
    if (to < 0 || to >= defs.length || !['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) return;   // i18n-ok: key names
    e.preventDefault();
    show(defs[to][0]);
    tabs[to].focus();
  });

  function show(id) {
    if (id === shown) return;
    const def = defs.find(([key]) => key === id) ?? defs[0];
    id = def[0];
    const leaving = built.get(shown);
    leaving?.onHide?.();
    let pane = built.get(id);
    if (!pane) {
      pane = def[3](ctx);
      pane.el.dataset.pane = id;
      built.set(id, pane);
      panel.append(pane.el);
    }
    for (const [key, other] of built) other.el.hidden = key !== id;
    shown = id;
    tabs.forEach((tab, i) => { const on = defs[i][0] === id; tab.setAttribute('aria-selected', String(on)); tab.tabIndex = on ? 0 : -1; });
    title.textContent = def[1];
    panel.setAttribute('aria-labelledby', `pl-tab-${id}`);
    panel.scrollTop = 0;
    history.replaceState(null, '', `#/instance?id=${encodeURIComponent(instance.id)}&tab=${id}`);   // no hashchange: the window stays
    pane.onShow?.();
  }

  const running = () => isActive(gameState(instance));
  const launchBtn = h('button', { class: 'pl-button', type: 'button', title: t('prismlayout.launch_tip'), dataset: { key: 'win-launch' }, onclick: () => launch(instance.id) }, t('prismlayout.launch'));
  const killBtn = h('button', { class: 'pl-button', type: 'button', title: t('prismlayout.kill_tip'), 'aria-keyshortcuts': 'Control+K', dataset: { key: 'win-kill' }, onclick: () => api.stop_instance(instance.id).catch(fail) }, t('prismlayout.kill'));
  const closeBtn = h('button', { class: 'pl-button', type: 'button', dataset: { key: 'win-close' }, onclick: () => { location.hash = '#' + MAIN; } }, t('common.close'));
  function drawButtons() { launchBtn.disabled = running(); killBtn.disabled = !running(); }
  const sub = h('span', { class: 'pl-window-sub' }, instanceLabel(instance));
  host.classList.add('pl-window');
  host.append(list, h('div', { class: 'pl-window-main' }, title, panel, h('div', { class: 'pl-window-buttons' }, sub, h('span', { class: 'pl-spacer' }), launchBtn, killBtn, closeBtn)));

  const onKey = (e) => {
    if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== 'k' || document.querySelector('dialog[open]')) return;
    e.preventDefault(); e.stopImmediatePropagation();
    if (running()) killBtn.click();
  };
  window.addEventListener('keydown', onKey, true);
  const offGame = store.select((s) => s.games[instance.id]?.state, drawButtons);
  drawTitle(); drawButtons();
  const wanted = FOCUS_TAB[query.focus] ?? ALIAS[query.tab] ?? query.tab;
  show(defs.some(([id]) => id === wanted) ? wanted : 'console');
  return () => {
    window.removeEventListener('keydown', onKey, true); offGame();
    built.get(shown)?.onHide?.();
    plate.stop(); ctx.issues.stop();
    for (const pane of built.values()) pane.stop?.();
  };
}
