// What an instance is doing right now, in one place: cards, the instance page and the gallery all read this.
import { store } from '../store.js';
import { h } from './dom.js';
import { badge } from './ui.js';
import { gameState } from './play.js';
import { chipState } from '../pages/home/side.js';
import { clock, launchTask } from '../pages/home/status_panel.js';
import { t } from '../i18n.js';

const backgroundWork = (s, instance) => Object.values(s.tasks).find((x) => x.state === 'running' && x.name.includes(instance.name) && !x.name.startsWith('Launching '));   // i18n-ok: backend task name, not shown

// Pure table on top of chipState: a launch and a crash say so; everything else reads as it does on Home.
export function statusOf({ state, updating, worst }) {
  if (state === 'preparing') return ['preparing', 'info', t('play.preparing')];
  if (state === 'crashed') return ['crashed', 'bad', t('common.crashed')];
  return chipState({ state, updating, worst });
}

export function instanceStatus(instance) {
  const s = store.get();
  const state = gameState(instance);
  const work = backgroundWork(s, instance);
  const [id, kind, label] = statusOf({ state, updating: Boolean(work), worst: s.health[instance.id]?.worst });
  const task = id === 'preparing' ? launchTask(instance) : work;
  return { id, kind, label, step: id === 'preparing' ? task?.message ?? '' : '', progress: id === 'preparing' || id === 'updating' ? task?.progress ?? null : null, started: s.games[instance.id]?.started ?? 0 };
}

export const runningFor = (started) => clock(Date.now() / 1000 - started);

export const statusBadge = (status) => badge(status.label, status.kind, { dot: status.id !== 'ready', live: status.id === 'running' });

// The chip for places outside a card (the instance plate): follows the state until it leaves the page.
export function statusChip(instance) {
  const el = h('span', { class: 'inst-chip' });
  let last = '';
  const draw = () => {
    const status = instanceStatus(instance);
    if (status.id === last) return;
    last = status.id;
    el.dataset.status = status.id;
    el.replaceChildren(statusBadge(status));
  };
  draw();
  return { el, draw };
}
