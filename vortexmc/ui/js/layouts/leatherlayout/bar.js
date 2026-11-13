// The 48 px bar: VortexMC's mark, the wordmark and the style tag on the left; VortexMC's header tools and the account chip on the right.
// The page title stays in the bar, hidden: Settings and Accounts write to it.
import { t } from '../../i18n.js';
import { h } from '../critlayout/kit.js';
import { accountChip } from '../critlayout/header.js';

export function mountBar(app) {
  const slot = (id) => document.getElementById(id);
  const bar = h('header', { class: 'lr-bar pywebview-drag-region' },
    h('a', { class: 'lr-brand', href: '#/', 'aria-label': t('routes.home') }, h('span', { class: 'brand-mark' }), h('span', { class: 'lr-wordmark' }, t('shell.app_name')), h('span', { class: 'lr-tag' }, t('leatherlayout.tag'))),
    slot('page-title'),
    h('div', { class: 'lr-tools' }, slot('palette-button'), slot('preset-chip'), slot('notify'), slot('task-pill')),
    accountChip());
  app.prepend(bar);
  return bar;
}
