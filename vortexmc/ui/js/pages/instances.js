import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { emptyState, noticeCard } from '../components/states.js';
import { STATE_LABEL, gameState, instanceLabel, playButton } from '../components/play.js';
import { newInstanceDialog } from './instances/new.js';
import { swapContent } from '../motion.js';
import { importFromFile } from './modpacks/flow.js';
import { healthBadge, loadSummaries } from '../components/health.js';
import { applyMood } from '../hero/mood.js';

export function formatPlaytime(seconds) {
  const m = Math.floor((seconds || 0) / 60);
  if (m < 1) return 'Not played yet';
  return m < 60 ? `${m} min played` : `${(m / 60).toFixed(1)} h played`;
}

function stateBadge(instance) {
  const el = h('span', { class: 'badge' });
  let drawn = false;
  const draw = () => {
    const state = gameState(instance);
    const text = h('span', {}, STATE_LABEL[state] ?? state);
    el.className = `badge${state === 'running' ? ' badge-ok' : state === 'crashed' ? ' badge-bad' : ''}`;
    if (drawn) swapContent(el, text); else el.replaceChildren(text);   // the label rises in when the state changes
    drawn = true;
  };
  const off = store.select((s) => s.games[instance.id]?.state, () => (el.isConnected ? draw() : off()));
  draw();
  return el;
}

export function instanceCard(i) {
  return applyMood(h('article', { class: 'card instance-card', dataset: { prefetch: JSON.stringify({ kind: 'instance', ref: { id: i.id } }) } },
    h('a', { class: 'instance-link', href: `#/instance?id=${encodeURIComponent(i.id)}` },
      h('h3', {}, i.name), h('p', { class: 'dim' }, instanceLabel(i)), h('p', { class: 'dim' }, formatPlaytime(i.playtime_s))),
    h('div', { class: 'row between' }, h('div', { class: 'row' }, stateBadge(i), healthBadge(i)), playButton(i))), i);
}

export default async function mount(host) {
  const { instances, broken } = await api.list_instances();
  loadSummaries(instances);
  const create = h('button', { class: 'btn btn-primary', type: 'button', onclick: () => newInstanceDialog() }, icon('plus'), 'New instance');
  const importPack = h('button', { class: 'btn', type: 'button', onclick: () => importFromFile() }, icon('package'), 'Import modpack');
  const actions = h('div', { class: 'row' }, importPack, create);
  if (!instances.length) {
    host.append(emptyState({ iconName: 'box', title: 'No instances yet', body: 'Create one, pick a Minecraft version, and press Play. Game files download the first time you launch. Have a modpack file? Import it.', action: actions }));
  } else {
    host.append(h('div', { class: 'row between' }, h('span', { class: 'dim' }, `${instances.length} instance${instances.length === 1 ? '' : 's'}`), actions),
      h('div', { class: 'grid' }, instances.map(instanceCard)));
  }
  if (broken.length) host.append(noticeCard({ title: 'Some instance folders could not be read', body: broken.join(', ') }));
}
