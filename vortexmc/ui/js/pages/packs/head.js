// The top of a pack tab: title, count, the actions every tab has, and the last undoable change.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button } from '../../components/ui.js';
import { timeAgo } from '../../components/format.js';
import { t } from '../../i18n.js';

export function tabHead(page, { title, count, kind, kindKey }) {
  const { st, instance, actions, canEdit, addFile } = page;
  const mine = [...st.updates.values()].filter((u) => u.kind === kindKey).length;
  const last = st.view.history[0];
  return h('div', { class: 'stack' },
    h('div', { class: 'mods-head' },
      h('div', {}, h('h3', {}, title), h('p', { class: 'dim' }, count)),
      h('div', { class: 'row' },
        mine ? button({ label: t('instance_mods.update_all_pending', { pending: mine }), icon: 'download', variant: 'primary', disabled: !canEdit(), onclick: actions.updateAll }) : null,
        button({ label: t('packs.add_file'), icon: 'upload', disabled: !canEdit(), onclick: addFile }),
        h('a', { class: 'btn', href: `#/discover?instance=${encodeURIComponent(instance.id)}&kind=${kind}` }, icon('compass'), t('packs.browse')))),
    last ? h('div', { class: 'mods-last' }, h('span', { class: 'dim' }, `${last.label} · ${timeAgo(last.time)}`),
      h('button', { class: 'btn btn-sm btn-ghost', type: 'button', disabled: !canEdit() || null, onclick: () => actions.undo(last.id) }, icon('rotate-ccw'), t('common.undo'))) : null);
}
