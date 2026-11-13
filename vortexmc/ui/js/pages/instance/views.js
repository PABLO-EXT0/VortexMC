// The instance page's tabs. Java and Horizon share one model; a tab appears only if the instance has that thing.
import { h } from '../../components/dom.js';
import { appearanceView } from './appearance.js';
import { consoleCard } from './console.js';
import { contentView } from './content.js';
import { overviewView } from './overview.js';
import { performanceCard } from './performance.js';
import { repairCard } from './repair.js';
import { screenshotsTab } from './screenshots.js';
import { serversCard } from './servers.js';
import { dangerCard, settingsCard } from './settings.js';
import { worldsCard } from './worlds.js';
import { t } from '../../i18n.js';

// Horizon shares the worlds list (same saves folder) but keeps its own server list, so it gets no Servers card.
function worldsView({ instance, isHorizon }) {
  const worlds = worldsCard(instance, { isHorizon });
  const servers = isHorizon ? null : serversCard(instance);
  return { el: h('div', { class: 'stack page-stack' }, worlds.el, servers?.el), stop: () => { worlds.stop(); servers?.stop(); } };
}

function screenshotsView({ instance }) {
  const shots = screenshotsTab(instance);
  return { el: shots.el, stop: shots.stop, onShow: shots.start };
}

function consoleView({ instance }) {
  const log = consoleCard(instance);
  return { el: log.el, stop: log.stop, onShow: log.start };
}

function healthView(ctx) {
  const repair = ctx.isHorizon ? null : repairCard(ctx.instance, { onChanged: () => ctx.issues.reload() });
  return { el: h('div', { class: repair ? 'inst-split' : 'stack' }, h('div', { class: 'inst-main' }, ctx.issues.el), repair ? h('div', { class: 'inst-aside' }, repair.el) : null), onShow: ctx.issues.redraw, stop: () => repair?.stop() };
}

function settingsView(ctx) {
  const onSaved = (saved) => { ctx.instance.name = saved.name; ctx.redraw(); };
  let sheet = settingsCard(ctx.instance, onSaved);
  const perf = ctx.isHorizon ? null : performanceCard(ctx.instance, { onChanged: ctx.refresh });
  const el = h('div', { class: 'stack page-stack inst-settings' }, sheet, perf?.el, dangerCard(ctx.plate.remove));
  ctx.hooks?.settings?.(el, ctx);
  return { el, refresh: () => { const next = settingsCard(ctx.instance, onSaved); sheet.replaceWith(next); sheet = next; perf?.reload(); }, stop: () => perf?.stop() };
}

export const tabDefs = (isHorizon) => [
  ['overview', t('instance.overview'), overviewView],
  ['mods', isHorizon ? t('common.mods') : t('instance.content'), contentView],
  ['worlds', t('instance.worlds'), worldsView],
  ['screenshots', t('instance_screenshots.screenshots'), screenshotsView],
  ['console', t('instance_console.console'), consoleView],
  ['health', t('instance.health'), healthView],
  ['settings', t('common.settings'), settingsView],
  ['appearance', t('instance_appearance.title'), appearanceView],
];
