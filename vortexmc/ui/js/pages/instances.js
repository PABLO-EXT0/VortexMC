import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { emptyState, noticeCard } from '../components/states.js';
import { STATE_LABEL, gameState, instanceLabel, playButton } from '../components/play.js';
import { importFromFile, importInstanceZip, importWizard, newInstanceDialog } from './instances/lazy.js';
import { swapContent } from '../motion.js';
import { formatNumber } from '../components/format.js';
import { healthBadge, loadSummaries } from '../components/health.js';
import { applyMood } from '../hero/mood.js';
import { badge } from '../components/ui.js';
import { channelBadge } from '../components/channel.js';
import { loaderName } from '../components/loaderpicker.js';
import { t } from '../i18n.js';

export function formatPlaytime(seconds) {
  const m = Math.floor((seconds || 0) / 60);
  if (m < 1) return t('instances.not_played_yet');
  return m < 60 ? t('instances.minutes_played', { minutes: formatNumber(m) }) : t('instances.hours_played', { hours: formatNumber(m / 60, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) });
}

function statusMark(instance) {
  const el = h('span', { class: 'status-mark' });
  let drawn = false;
  const draw = () => {
    const state = gameState(instance);
    const text = h('span', {}, STATE_LABEL[state] ?? state);
    el.className = `status-mark${['running', 'preparing', 'crashed'].includes(state) ? ` is-${state}` : ''}`;
    if (drawn) swapContent(el, text); else el.replaceChildren(text);   // the label rises in when the state changes
    drawn = true;
  };
  const off = store.select((s) => s.games[instance.id]?.state, () => (el.isConnected ? draw() : off()));
  draw();
  return el;
}

// What kind of instance this is, at a glance.
function typeMark(i) {
  if (i.type === 'horizon') return h('div', { class: 'instance-marks' }, badge(t('common.horizon'), 'accent'), channelBadge(i.horizon_channel));
  const name = i.fast ? t('instance_card.fast') : i.loader ? loaderName(i.loader) : t('instance_card.vanilla');
  return h('div', { class: 'instance-marks' }, badge(name));
}

// twin: another instance has the same name, so the short id tells them apart.
export function instanceCard(i, { twin = false } = {}) {
  const sub = [instanceLabel(i), twin ? `#${i.id.slice(-6)}` : ''].filter(Boolean).join(' · ');
  return applyMood(h('article', { class: 'card instance-card', dataset: { prefetch: JSON.stringify({ kind: 'instance', ref: { id: i.id } }) } },
    h('a', { class: 'instance-link', href: `#/instance?id=${encodeURIComponent(i.id)}` },
      h('h3', {}, i.name), h('p', { class: 'dim instance-sub' }, sub), h('p', { class: 'dim' }, formatPlaytime(i.playtime_s))),
    typeMark(i),
    h('div', { class: 'row between' }, h('div', { class: 'row' }, statusMark(i), healthBadge(i)), playButton(i))), i);
}

export default async function mount(host) {
  const { instances, broken } = await api.list_instances();
  loadSummaries(instances);
  const create = h('button', { class: 'btn btn-primary', type: 'button', onclick: () => newInstanceDialog() }, icon('plus'), t('common.new_instance'));
  const importPack = h('button', { class: 'btn', type: 'button', onclick: () => importFromFile() }, icon('package'), t('instances.import_modpack'));
  const importZip = h('button', { class: 'btn', type: 'button', onclick: () => importInstanceZip() }, icon('upload'), t('instances.import_instance_zip'));
  const importOther = h('button', { class: 'btn', type: 'button', onclick: async () => { const made = await importWizard(); if (made) location.hash = `#/instance?id=${encodeURIComponent(made.id)}`; } }, icon('folder-open'), t('instances.import_from_launcher'));
  const actions = h('div', { class: 'row' }, importOther, importZip, importPack, create);
  if (!instances.length) {
    host.append(emptyState({ iconName: 'box', title: t('instances.no_instances_yet'), body: t('instances.create_one_pick_a_minecraft_version'), action: actions }));
  } else {
    host.append(h('div', { class: 'row between' }, h('span', { class: 'dim' }, t('instances.count', { count: instances.length })), actions),
      h('div', { class: 'grid' }, instances.map((i) => instanceCard(i, { twin: instances.some((o) => o !== i && o.name === i.name) }))));
  }
  if (broken.length) host.append(noticeCard({ title: t('instances.some_instance_folders_could_not_be'), body: broken.join(', ') }));
}
