// The bell in the top bar and the notification center it opens. The list lives in the backend (so it survives restarts and
// fills in while the window is closed); this file keeps a copy in the store and draws it.
import { api, on } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { emptyState } from './states.js';
import { notifyRow } from './notify_item.js';
import { toast } from './toast.js';
import { flip, pulse } from '../motion.js';
import { panelButton } from './menu.js';
import { t } from '../i18n.js';

const badgeText = (n) => (n > 9 ? '9+' : String(n));

export function initNotifications(host) {
  let failed = null;          // the error from the last load, while there is nothing to show
  let loaded = false;
  let lastUnread = 0;
  const count = h('span', { class: 'bell-count', hidden: true, 'aria-hidden': 'true' });
  const button = h('button', { class: 'btn btn-ghost btn-icon bell', type: 'button' }, icon('bell'), count);
  const markAll = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => change(api.mark_all_notifications_read()) }, icon('check-check'), t('notify.mark_all_read'));
  const clear = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => change(api.clear_notifications()) }, t('notify.clear_all'));
  const list = h('ul', { class: 'notify-list' });
  const body = h('div', { class: 'notify-body-wrap' });
  const pop = h('div', { class: 'popover-panel notify-pop' },
    h('div', { class: 'row between' }, h('h2', { class: 'section-title' }, t('notify.notifications')), h('div', { class: 'row tight' }, markAll, clear)), body);

  const change = (promise) => promise.then((view) => store.set({ notifications: view }), (e) => toast.error(e.message));
  const read = (n) => (n.read ? Promise.resolve() : change(api.mark_notification_read(n.id)));

  async function load() {
    try { store.set({ notifications: await api.list_notifications() }); failed = null; loaded = true; } catch (e) { failed = e; draw(); }
  }

  function draw() {
    const { items, unread } = store.get().notifications;
    count.hidden = unread === 0;
    if (unread > lastUnread) pulse(count, 'bell-pop');
    lastUnread = unread;
    count.textContent = badgeText(unread);
    button.setAttribute('aria-label', unread ? t('notify.notifications_unread_unread', { unread }) : t('notify.notifications'));
    markAll.disabled = unread === 0;
    clear.disabled = items.length === 0;
    if (failed && !items.length) {
      body.replaceChildren(emptyState({ flat: true, iconName: 'triangle-alert', tone: 'danger', title: t('notify.could_not_load_notifications'), body: failed.message,
        action: h('button', { class: 'btn', type: 'button', onclick: () => { failed = null; load(); } }, icon('refresh-cw'), t('common.try_again')) }));
      return;
    }
    if (!items.length) {
      body.replaceChildren(emptyState({ flat: true, iconName: 'bell', title: t('notify.you_are_all_caught_up'),
        body: t('notify.finished_downloads_new_versions_crashes_and') }));
      return;
    }
    const row = (n) => notifyRow(n, { onOpen: (x) => { read(x); }, onDismiss: (x) => change(api.dismiss_notification(x.id)) });
    const label = (text) => h('li', { class: 'notify-group', 'aria-hidden': 'true' }, text);
    const fresh = items.filter((n) => !n.read); const older = items.filter((n) => n.read);
    const rows = [...(fresh.length && older.length ? [label(t('notify.new'))] : []), ...fresh.map(row), ...(fresh.length && older.length ? [label(t('notify.earlier'))] : []), ...older.map(row)];
    if (list.parentNode !== body) body.replaceChildren(list);
    flip(list, () => list.replaceChildren(...rows));
  }

  panelButton(button, pop, { label: t('notify.notifications'), onOpen: () => { if (!loaded) load(); } });
  on('notifications', (view) => store.set({ notifications: view }));
  store.select((s) => s.notifications, draw);
  host.append(button);
  draw();
  load();
}
