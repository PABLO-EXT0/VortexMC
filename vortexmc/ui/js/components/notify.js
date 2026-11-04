// The bell in the top bar and the notification center it opens. The list lives in the backend (so it survives restarts and
// fills in while the window is closed); this file keeps a copy in the store and draws it.
import { api, on } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { emptyState } from './states.js';
import { notifyRow } from './notify_item.js';
import { toast } from './toast.js';
import { flip } from '../motion.js';

const badgeText = (n) => (n > 9 ? '9+' : String(n));

export function initNotifications(host) {
  let open = false;
  let failed = null;          // the error from the last load, while there is nothing to show
  let loaded = false;
  const count = h('span', { class: 'bell-count', hidden: true, 'aria-hidden': 'true' });
  const button = h('button', { class: 'btn btn-ghost btn-icon bell', type: 'button', 'aria-haspopup': 'dialog', 'aria-expanded': 'false', onclick: () => setOpen(!open) }, icon('bell'), count);
  const markAll = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => change(api.mark_all_notifications_read()) }, icon('check-check'), 'Mark all read');
  const clear = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => change(api.clear_notifications()) }, 'Clear all');
  const list = h('ul', { class: 'notify-list' });
  const body = h('div', { class: 'notify-body-wrap' });
  const pop = h('div', { class: 'popover popover-panel notify-pop', role: 'dialog', 'aria-label': 'Notifications', hidden: true },
    h('div', { class: 'row between' }, h('h2', { class: 'section-title' }, 'Notifications'), h('div', { class: 'row tight' }, markAll, clear)), body);

  const change = (promise) => promise.then((view) => store.set({ notifications: view }), (e) => toast.error(e.message));
  const read = (n) => (n.read ? Promise.resolve() : change(api.mark_notification_read(n.id)));

  function setOpen(next) {
    open = next;
    pop.hidden = !open;
    button.setAttribute('aria-expanded', String(open));
    if (open && !loaded) load();
  }

  async function load() {
    try { store.set({ notifications: await api.list_notifications() }); failed = null; loaded = true; } catch (e) { failed = e; draw(); }
  }

  function draw() {
    const { items, unread } = store.get().notifications;
    count.hidden = unread === 0;
    count.textContent = badgeText(unread);
    button.setAttribute('aria-label', unread ? `Notifications, ${unread} unread` : 'Notifications');
    markAll.disabled = unread === 0;
    clear.disabled = items.length === 0;
    if (failed && !items.length) {
      body.replaceChildren(emptyState({ flat: true, iconName: 'triangle-alert', tone: 'danger', title: 'Could not load notifications', body: failed.message,
        action: h('button', { class: 'btn', type: 'button', onclick: () => { failed = null; load(); } }, icon('refresh-cw'), 'Try again') }));
      return;
    }
    if (!items.length) {
      body.replaceChildren(emptyState({ flat: true, iconName: 'bell', title: 'You are all caught up',
        body: 'Finished downloads, new versions, crashes and repair suggestions show up here.' }));
      return;
    }
    const rows = items.map((n) => notifyRow(n, { onOpen: (x) => { read(x); }, onDismiss: (x) => change(api.dismiss_notification(x.id)) }));
    if (list.parentNode !== body) body.replaceChildren(list);
    flip(list, () => list.replaceChildren(...rows));
  }

  document.addEventListener('click', (e) => { if (open && !host.contains(e.target)) setOpen(false); });
  host.addEventListener('keydown', (e) => { if (e.key === 'Escape' && open) { setOpen(false); button.focus(); } });
  on('notifications', (view) => store.set({ notifications: view }));
  store.select((s) => s.notifications, draw);
  host.append(button, pop);
  draw();
  load();
}
