import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../dom.js';
import { icon } from '../icons.js';
import { activeThemeId, BASES, PRESETS } from '../../presets.js';
import { currentUi } from '../../theme.js';

export function doneStep(root, ctx) {
  const themeName = [...BASES, ...PRESETS].find((t) => t.id === activeThemeId(currentUi()))?.name ?? 'Custom';
  const account = store.get().accounts.accounts.find((a) => a.id === store.get().accounts.active);
  const rows = h('dl', { class: 'kv kv-wide' },
    h('dt', {}, 'Look'), h('dd', {}, themeName),
    h('dt', {}, 'Player'), h('dd', {}, account?.name ?? 'None yet: add one on the Accounts page'),
    h('dt', {}, 'Instance'), h('dd', {}, ctx.shared.instance?.name ?? 'None yet'),
    h('dt', {}, 'Data folder'), h('dd', {}, h('code', {}, '...')));
  api.get_data_folder().then((v) => { rows.lastChild.replaceChildren(h('code', {}, v.path)); }, () => { rows.lastChild.textContent = 'Unknown'; });
  const made = ctx.shared.instance;
  root.append(
    h('div', { class: 'stack wizard-done' }, h('span', { class: 'empty-icon', 'aria-hidden': 'true' }, icon('circle-check')),
      h('h2', { class: 't-title', tabindex: '-1' }, 'You are all set'),
      h('p', { class: 'dim' }, 'Setup can be run again any time from Settings.')),
    h('div', { class: 'card' }, rows));
  ctx.footer({ primary: { label: 'Open Home', onclick: () => ctx.finish('/') },
    extra: made ? h('button', { class: 'btn', type: 'button', onclick: () => ctx.finish(`/instance?id=${encodeURIComponent(made.id)}`) }, `Open ${made.name}`) : null });
}
