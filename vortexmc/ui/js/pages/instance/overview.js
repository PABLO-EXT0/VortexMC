// Overview tab: what is happening now, the numbers, and whatever needs a look. Every tile leads to the tab that owns it.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button } from '../../components/ui.js';
import { statTile } from '../../components/stat.js';
import { SEV } from '../../components/health.js';
import { formatMemory, formatNumber, formatWhen } from '../../components/format.js';
import { horizonLimits } from '../../components/horizon.js';
import { loaderName } from '../../components/loaderpicker.js';
import { statusPanel } from '../home/status_panel.js';
import { horizonCard } from './horizon.js';
import { t } from '../../i18n.js';

const hours = (seconds) => Math.round(((seconds || 0) / 3600) * 10) / 10;
const formatHours = (v) => t('instance_overview.hours', { hours: formatNumber(v, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) });

// A tile that counts something another tab shows. count() may fail: the tile then simply stops being a number.
function countTile({ label, iconName, count, open }) {
  const box = h('button', { class: 'inst-tile', type: 'button', onclick: open }, statTile({ label, iconName, loading: true }));
  const run = async () => {
    try { box.replaceChildren(statTile({ label, iconName, value: await count() })); } catch { box.replaceChildren(statTile({ label, iconName, value: 0 })); box.querySelector('.stat-value').textContent = t('instance_overview.not_available'); }
  };
  run();
  return box;
}

function healthCard(ctx) {
  const el = h('section', { class: 'card inst-health', 'aria-label': t('instance.health') });
  const draw = () => {
    const s = store.get().health[ctx.instance.id];
    const worst = s?.worst;
    const sev = worst ? SEV[worst] : null;
    const total = s ? (s.counts.red ?? 0) + (s.counts.amber ?? 0) + (s.counts.blue ?? 0) : 0;
    el.dataset.worst = worst || 'none';
    el.replaceChildren(h('span', { class: 'inst-health-mark', 'aria-hidden': 'true' }, icon(sev?.icon ?? 'shield-check')),
      h('div', { class: 'inst-health-text' }, h('strong', {}, worst ? t('instance_overview.to_look_at', { count: total }) : t('instance_issues.no_issues_found')),
        h('p', { class: 'dim' }, worst ? sev.label : t('instance_overview.checked_before_every_launch'))),
      button({ label: t('instance_overview.open_health'), size: 'sm', variant: worst ? 'secondary' : 'ghost', onclick: () => ctx.open('health') }));
  };
  draw();
  return { el, stop: store.select((s) => s.health[ctx.instance.id], draw) };
}

function detailsCard(instance) {
  const el = h('section', { class: 'card inst-details', 'aria-label': t('instance_overview.details') });
  const row = (label, value) => [h('dt', {}, label), h('dd', {}, value)];
  const draw = () => el.replaceChildren(h('h3', {}, t('instance_overview.details')), h('dl', { class: 'kv kv-wide' },
    row(t('common.minecraft'), instance.mc_version),
    instance.type === 'horizon' ? null : row(t('common.mod_loader'), instance.loader ? `${loaderName(instance.loader)} ${instance.loader_version}` : t('instance_card.vanilla')),
    instance.type === 'horizon' ? null : row(t('common.memory'), formatMemory(instance.memory_mb)),
    row(t('instance_overview.last_played'), instance.last_played ? formatWhen(instance.last_played) : t('instances.not_played_yet'))));
  draw();
  return { el, draw };
}

export function overviewView(ctx) {
  const { instance, isHorizon } = ctx;
  const now = statusPanel(instance, {});
  now.el.classList.add('inst-now');
  const health = healthCard(ctx);
  const details = detailsCard(instance);
  const shots = () => api.list_screenshots(instance.id).then((rows) => rows.length);
  const tiles = [
    statTile({ label: t('instance_overview.time_played'), iconName: 'clock', value: hours(instance.playtime_s), format: formatHours }),
    statTile({ label: t('instance_overview.sessions'), iconName: 'play', value: instance.sessions || 0 }),
    isHorizon ? null : countTile({ label: t('common.mods'), iconName: 'puzzle', count: async () => (instance.loader ? (await api.list_mods(instance.id)).mods.length : 0), open: () => ctx.open('mods') }),
    isHorizon ? null : countTile({ label: t('instance_overview.worlds'), iconName: 'globe', count: () => api.list_worlds(instance.id).then((w) => w.length), open: () => ctx.open('worlds') }),
    countTile({ label: t('instance_screenshots.screenshots'), iconName: 'image', count: shots, open: () => ctx.open('screenshots') })];
  const main = h('div', { class: 'inst-main' }, now.el, h('div', { class: 'inst-tiles' }, tiles), health.el, ...(isHorizon ? [horizonLimits()] : []));
  const el = h('div', { class: 'inst-split' }, main, h('div', { class: 'inst-aside' }, details.el, isHorizon ? horizonCard(instance) : null));
  return { el, refresh: details.draw, stop: () => { now.stop(); health.stop(); } };
}
