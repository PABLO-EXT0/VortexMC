import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../dom.js';
import { icon } from '../icons.js';
import { BASES, PRESETS } from '../../presets.js';
import { currentUi } from '../../theme.js';
import { t as tr } from '../../i18n.js';

export function doneStep(root, ctx) {
  const ui = currentUi();
  const themeName = (PRESETS.find((p) => p.id === ui.preset_id) ?? BASES.find((b) => b.id === ui.theme_id))?.name ?? tr('wizard_done.custom');
  const account = store.get().accounts.accounts.find((a) => a.id === store.get().accounts.active);
  const rows = h('dl', { class: 'kv kv-wide' },
    h('dt', {}, tr('wizard_done.look')), h('dd', {}, themeName),
    h('dt', {}, tr('common.player')), h('dd', {}, account?.name ?? tr('wizard_done.none_yet_add_one_on_the')),
    h('dt', {}, tr('common.instance')), h('dd', {}, ctx.shared.instance?.name ?? tr('wizard_done.none_yet')),
    h('dt', {}, tr('common.data_folder')), h('dd', {}, h('code', {}, '...')));
  api.get_data_folder().then((v) => { rows.lastChild.replaceChildren(h('code', {}, v.path)); }, () => { rows.lastChild.textContent = tr('wizard_done.unknown'); });
  const made = ctx.shared.instance;
  root.append(
    h('div', { class: 'stack wizard-done' }, h('span', { class: 'empty-icon', 'aria-hidden': 'true' }, icon('circle-check')),
      h('h2', { class: 't-title', tabindex: '-1' }, tr('wizard_done.you_are_all_set')),
      h('p', { class: 'dim' }, tr('wizard_done.setup_can_be_run_again_any'))),
    h('div', { class: 'card' }, rows));
  ctx.footer({ primary: { label: tr('wizard_done.open_home'), onclick: () => ctx.finish('/') },
    extra: made ? h('button', { class: 'btn', type: 'button', onclick: () => ctx.finish(`/instance?id=${encodeURIComponent(made.id)}`) }, tr('common.open_name', { name: made.name })) : null });
}
