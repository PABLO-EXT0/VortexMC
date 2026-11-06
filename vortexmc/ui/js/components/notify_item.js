// One row of the notification center, and what its button does. The backend stores only an action type and an instance id,
// never a link: this file is the only place that turns them into a page change.
import { h } from './dom.js';
import { icon } from './icons.js';
import { iconButton } from './ui.js';
import { timeAgo } from './format.js';
import { t } from '../i18n.js';

const KIND_ICON = { download: 'download', update: 'sparkles', crash: 'bug', repair: 'wrench', trash: 'trash-2' };
const instanceHash = (id, focus) => `#/instance?id=${encodeURIComponent(id)}${focus ? `&focus=${focus}` : ''}`;

export const ACTIONS = {
  analyze: { label: t('notify_item.analyze'), go: (a) => instanceHash(a.instance_id, 'issues') },
  repair: { label: t('common.repair'), go: (a) => instanceHash(a.instance_id, 'issues') },
  open_instance: { label: t('common.open'), go: (a) => instanceHash(a.instance_id) },
  view_update: { label: t('common.view'), go: () => '#/settings?focus=updates' },
  open_world_trash: { label: t('common.open'), go: () => '#/trash?tab=worlds' },
};

export function notifyRow(n, { onOpen, onDismiss }) {
  const action = n.action && ACTIONS[n.action.type];
  const go = () => { location.hash = action.go(n.action); };
  return h('li', { class: `notify-item${n.read ? '' : ' is-unread'}`, dataset: { flip: n.id, kind: n.kind, tone: n.tone } },
    h('span', { class: 'notify-icon', 'aria-hidden': 'true' }, icon(KIND_ICON[n.kind] ?? 'info')),
    h('div', { class: 'notify-text' },
      h('div', { class: 'notify-title' }, n.title),
      n.body ? h('div', { class: 'notify-body dim' }, n.body) : null,
      h('div', { class: 'notify-meta dim' }, timeAgo(n.time), n.read ? null : h('span', { class: 'notify-dot', title: t('notify_item.unread') }), n.read ? null : h('span', { class: 'sr-only' }, t('notify_item.unread'))),
      action ? h('div', { class: 'notify-actions' }, h('button', { class: 'btn btn-sm', type: 'button', onclick: () => { onOpen(n); go(); } }, action.label)) : null),
    h('div', { class: 'notify-side' },
      n.read ? null : iconButton({ icon: 'check', label: t('notify_item.mark_title_as_read', { title: n.title }), size: 'sm', onclick: () => onOpen(n) }),
      iconButton({ icon: 'x', label: t('notify_item.dismiss_title', { title: n.title }), size: 'sm', onclick: () => onDismiss(n) })));
}
