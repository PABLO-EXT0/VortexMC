// The launcher's own news and a tip, both from local text.
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { changelogFor, tipOfTheDay } from '../../whatsnew.js';

export function infoCards() {
  const version = store.get().info.version;
  const log = changelogFor(version);
  return h('section', { class: 'home-info', 'aria-label': 'What is new' },
    h('div', { class: 'card' },
      h('div', { class: 'row between' }, h('h3', {}, 'What is new'), h('span', { class: 'badge badge-accent' }, `v${log.version}`)),
      h('ul', { class: 'plain-list' }, log.items.map((t) => h('li', {}, t)))),
    h('div', { class: 'card' },
      h('div', { class: 'row tight' }, icon('lightbulb'), h('h3', {}, 'Tip')),
      h('p', { class: 'dim' }, tipOfTheDay())));
}
