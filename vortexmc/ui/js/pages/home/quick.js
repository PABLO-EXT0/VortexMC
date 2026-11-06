// The quick-launch row under the Launch button: the few instances played most recently, then Add an instance.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { instanceLabel, launch, gameState, isActive } from '../../components/play.js';
import { newInstanceDialog } from '../instances/lazy.js';
import { t } from '../../i18n.js';

export const QUICK_COUNT = 3;

export function recentInstances(instances, count = QUICK_COUNT) {
  return [...instances].sort((a, b) => (b.last_played || 0) - (a.last_played || 0)).slice(0, count);
}

export function quickRow(instances, { current, onPick, onSound }) {
  const rows = recentInstances(instances.filter((i) => i.id !== current?.id));
  const tiles = rows.map((i) => {
    const running = isActive(gameState(i));
    return h('button', { class: 'quick-tile', type: 'button', title: instanceLabel(i),
      onclick: () => { onPick(i); if (!running) { onSound?.('launch'); launch(i.id); } } },
    h('span', { class: 'quick-mark', 'aria-hidden': 'true' }, [...i.name][0]?.toUpperCase() ?? '?'),
    h('span', { class: 'sr-only' }, running ? t('common.show') : t('common.play')),
    h('span', { class: 'quick-name' }, i.name));
  });
  return h('div', { class: 'quick-row', role: 'group', 'aria-label': t('home_quick.quick_launch') }, tiles,
    h('button', { class: 'quick-tile quick-add', type: 'button', onclick: () => newInstanceDialog() }, icon('plus', 16), h('span', { class: 'quick-name' }, t('home_quick.add_an_instance'))));
}
