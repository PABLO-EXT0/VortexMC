// The quick-launch row: the few instances played most recently, one press to start.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { instanceLabel, launch, gameState, isActive } from '../../components/play.js';
import { sceneFor } from '../../hero/scene.js';
import { t } from '../../i18n.js';

export const QUICK_COUNT = 4;

export function recentInstances(instances, count = QUICK_COUNT) {
  return [...instances].sort((a, b) => (b.last_played || 0) - (a.last_played || 0)).slice(0, count);
}

export function quickRow(instances, { onPick, onSound }) {
  const rows = recentInstances(instances);
  if (rows.length < 2) return null;
  return h('div', { class: 'quick-row', role: 'group', 'aria-label': t('home_quick.quick_launch') }, rows.map((i) => {
    const running = isActive(gameState(i));
    return h('button', { class: 'quick-tile accent-scope', type: 'button', style: { '--accent': sceneFor(i).accent },
      onclick: () => { onPick(i); if (!running) { onSound?.('launch'); launch(i.id); } } },
    h('span', { class: 'quick-mark', 'aria-hidden': 'true' }, [...i.name][0]?.toUpperCase() ?? '?'),
    h('span', { class: 'sr-only' }, running ? t('common.show') : t('common.play')),
    h('span', { class: 'quick-text' }, h('span', { class: 'quick-name' }, i.name), h('span', { class: 'quick-sub dim' }, instanceLabel(i))),
    icon(running ? 'circle-check' : 'play', 16));
  }));
}
