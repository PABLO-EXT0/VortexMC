// The top-bar account switcher. Works in both navigation layouts.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { menuButton } from './menu.js';
import { playerHead } from './skinhead.js';
import { toast } from './toast.js';
import { accountTypeName } from './accounttype.js';
import { t } from '../i18n.js';

const pick = (id) => api.set_active_account(id).then((accounts) => store.set({ accounts })).catch((e) => toast.error(e.message));

function items() {
  const data = store.get().accounts;
  return [...data.accounts.map((a) => ({ label: a.name, meta: accountTypeName(a), radio: true,
    checked: a.id === data.active, lead: playerHead(a, 22), onSelect: () => pick(a.id) })),
  ...(data.accounts.length ? [{ separator: true }] : []),
  { label: t('accountmenu.manage_accounts'), icon: 'settings', onSelect: () => { location.hash = '#/accounts'; } }];
}

export function initAccountMenu(host) {
  const button = h('button', { class: 'btn btn-ghost account-chip', type: 'button' });
  function draw() {
    const data = store.get().accounts;
    const active = data.accounts.find((a) => a.id === data.active);
    const kind = active ? h('span', { class: 'account-kind' }, accountTypeName(active)) : [];   // the account type, drawn by layouts that show it over the name
    button.replaceChildren(active ? playerHead(active, 22) : icon('user', 16), h('span', { class: 'sr-only' }, t('accountmenu.account')),
      h('span', { class: 'account-text' }, kind, h('span', { class: 'account-name' }, active?.name ?? t('accountmenu.no_account'))));
  }
  menuButton(button, items, { label: t('accountmenu.account'), align: 'end', className: 'account-menu', search: false });
  store.select((s) => s.accounts, draw);
  draw();
  host.append(button);
}
