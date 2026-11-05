// One instance: actions, settings and the live console.
import { api } from '../api.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { removeInstance } from '../components/removal.js';
import { emptyState } from '../components/states.js';
import { instanceLabel, playButton } from '../components/play.js';
import { horizonLimits } from '../components/horizon.js';
import { tabs } from '../components/controls.js';
import { channelBadge } from '../components/channel.js';
import { toast } from '../components/toast.js';
import { formatPlaytime } from './instances.js';
import { settingsCard } from './instance/settings.js';
import { consoleCard } from './instance/console.js';
import { applyMood } from '../hero/mood.js';
import { horizonCard } from './instance/horizon.js';
import { horizonMods } from './instance/horizon_mods.js';
import { loaderCard } from './instance/loader.js';
import { modsCard } from './instance/mods.js';
import { modpackCard } from './instance/modpack.js';
import { issuesCard } from './instance/issues.js';
import { repairCard } from './instance/repair.js';
import { performanceCard } from './instance/performance.js';
import { worldsCard } from './instance/worlds.js';
import { screenshotsCard, screenshotsTab } from './instance/screenshots.js';
import { serversCard } from './instance/servers.js';
import { t } from '../i18n.js';

export default async function mount(host, { query }) {
  let instance;
  try {
    instance = await api.get_instance(query.id ?? '');
  } catch (e) {
    host.append(emptyState({ iconName: 'box', tone: 'danger', title: t('instance.instance_not_found'), body: e.message, action: h('a', { class: 'btn btn-primary', href: '#/instances' }, t('instance.all_instances')) }));
    return undefined;
  }
  const title = h('h2', {}, instance.name);
  const heading = h('div', { class: 'hero-title' }, title, instance.type === 'horizon' ? channelBadge(instance.horizon_channel) : null);
  document.getElementById('page-title').textContent = instance.name;
  const remove = async () => {
    if (await removeInstance(instance, () => { location.hash = `#/instance?id=${encodeURIComponent(instance.id)}`; })) location.hash = '#/instances';
  };
  const consoleView = consoleCard(instance);
  const pack = instance.type === 'horizon' ? null : modpackCard(instance);   // modpack info and export; Horizon has neither
  let mods = null;   // the mod manager exists only while the instance has a loader
  const syncMods = () => {
    const want = instance.type !== 'horizon' && Boolean(instance.loader);
    if (want && !mods) { mods = modsCard(instance, { onChanged: () => issues?.reload() }); (issues?.el ?? hero).after(mods.el); }
    else if (!want && mods) { mods.el.remove(); mods.stop(); mods = null; }
    else mods?.reload();
  };
  const isHorizon = instance.type === 'horizon';
  // A fix can change settings, Java or the loader: re-read the instance and redraw what shows them.
  const refresh = async () => {
    try { Object.assign(instance, await api.get_instance(instance.id)); } catch { return; }
    drawSub();
    const next = settingsCard(instance, onSaved);
    settings.replaceWith(next); settings = next;
    if (!isHorizon) { const l = loaderCard(instance, onLoader); loader.replaceWith(l); loader = l; }
    syncMods();
    perf?.reload();
  };
  const onSaved = (saved) => { title.textContent = saved.name; document.getElementById('page-title').textContent = saved.name; };
  const onLoader = (saved) => { Object.assign(instance, saved); drawSub(); syncMods(); };
  const sub = h('p', { class: 'dim' });
  const drawSub = () => { sub.textContent = `${instanceLabel(instance)} · ${instance.sessions ? t('instance.played_sessions', { played: formatPlaytime(instance.playtime_s), count: instance.sessions }) : formatPlaytime(instance.playtime_s)}`; };
  drawSub();
  const hero = applyMood(h('section', { class: 'card card-hero' },
      heading,
      sub,
      h('div', { class: 'row' }, playButton(instance),
        h('button', { class: 'btn', type: 'button', onclick: () => api.open_instance_folder(instance.id).catch((e) => toast.error(e.message)) }, icon('folder'), t('instance.open_folder')),
        h('a', { class: 'btn', href: `#/discover?instance=${encodeURIComponent(instance.id)}` }, icon('compass'), t('instance.add_content')),
        h('a', { class: 'btn', href: `#/packs?id=${encodeURIComponent(instance.id)}`, dataset: { key: 'open-packs' } }, icon('image'), t('packs.packs')),
        h('button', { class: 'btn btn-ghost', type: 'button', onclick: remove }, icon('trash-2'), t('common.delete')))), instance);
  let settings = settingsCard(instance, onSaved);
  let loader = isHorizon ? null : loaderCard(instance, onLoader);
  const perf = isHorizon ? null : performanceCard(instance, { onChanged: refresh });
  const issues = issuesCard(instance, { onChanged: refresh });
  const repair = isHorizon ? null : repairCard(instance, { onChanged: () => issues.reload() });
  const play = isHorizon ? [] : [worldsCard(instance), screenshotsCard(instance), serversCard(instance)];   // Horizon keeps these elsewhere
  // A Horizon instance has tabs: Mods is where its native build lives, Screenshots watches the folder while it is open.
  const overview = h('div', { class: 'stack page-stack' }, consoleView.el,
    ...(isHorizon ? [horizonCard(instance), horizonLimits()] : [loader, perf.el]),
    ...(pack ? [pack.el] : []),
    ...play.map((c) => c.el),
    settings,
    ...(repair ? [repair.el] : []));
  const modsTab = isHorizon ? horizonMods(instance) : null;
  const shotsTab = isHorizon ? screenshotsTab(instance) : null;
  if (isHorizon) {
    const panel = h('div', { id: 'instance-tab-panel', class: 'stack' });
    const show = (id) => {
      panel.replaceChildren(id === 'mods' ? modsTab.el : id === 'screenshots' ? shotsTab.el : overview);
      if (id === 'screenshots') shotsTab.start();
    };
    const start = ['mods', 'screenshots'].includes(query.tab) ? query.tab : 'overview';
    host.append(hero, issues.el, tabs({ name: 'instance', label: t('instance.sections'), items: [['overview', t('instance.overview')], ['mods', t('common.mods')], ['screenshots', t('instance_screenshots.screenshots')]], value: start, panel, onChange: show }), panel);
    show(start);
  } else {
    host.append(hero, issues.el, ...overview.children);
  }
  syncMods();
  await consoleView.start();
  if (query.focus === 'console') setTimeout(() => consoleView.el.isConnected && consoleView.el.scrollIntoView({ block: 'start' }), 450);   // from Home's Show console
  if (query.focus === 'issues') setTimeout(() => issues.el.isConnected && issues.el.scrollIntoView({ block: 'start' }), 450);   // from a notification
  return () => { consoleView.stop(); modsTab?.stop(); mods?.stop(); pack?.stop(); play.forEach((c) => c.stop()); issues?.stop(); repair?.stop(); perf?.stop(); };
}
