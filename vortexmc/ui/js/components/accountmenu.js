// The top-bar account switcher. Works in both navigation layouts.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { playerHead } from './skinhead.js';
import { toast } from './toast.js';
import { dismissable, menuKeys } from './popover.js';
import { t } from '../i18n.js';

export function initAccountMenu(host) {
  const menu = h('div', { class: 'popover account-menu', hidden: true, role: 'menu' });
  const button = h('button', { class: 'btn btn-ghost account-chip', type: 'button', 'aria-haspopup': 'menu', 'aria-expanded': 'false' });
  const setOpen = (open) => {
    menu.hidden = !open;
    button.setAttribute('aria-expanded', String(open));
    if (open) (menu.querySelector('[aria-checked="true"]') ?? menu.firstElementChild)?.focus();
  };
  const pick = (id) => {
    setOpen(false);
    api.set_active_account(id).then((accounts) => store.set({ accounts })).catch((e) => toast.error(e.message));
  };
  function draw() {
    const data = store.get().accounts;
    const active = data.accounts.find((a) => a.id === data.active);
    button.replaceChildren(active ? playerHead(active, 22) : icon('user', 16), h('span', { class: 'sr-only' }, t('accountmenu.account')), h('span', {}, active?.name ?? t('accountmenu.no_account')));
    menu.replaceChildren(
      ...data.accounts.map((a) => h('button', { class: 'menu-item', type: 'button', role: 'menuitemradio', 'aria-checked': String(a.id === data.active), onclick: () => pick(a.id) },
        playerHead(a, 22), h('span', { class: 'account-menu-name' }, a.name), h('span', { class: 'dim' }, a.type === 'microsoft' ? t('accountmenu.microsoft') : t('common.offline')))),
      h('a', { class: 'menu-item', href: '#/accounts', role: 'menuitem', onclick: () => setOpen(false) }, icon('settings'), h('span', { class: 'account-menu-name' }, t('accountmenu.manage_accounts'))));
  }
  button.addEventListener('click', () => setOpen(menu.hidden));
  dismissable(host, { isOpen: () => !menu.hidden, close: () => setOpen(false), trigger: button });
  menuKeys(menu, { items: () => [...menu.children], close: () => setOpen(false) });
  store.select((s) => s.accounts, draw);
  draw();
  host.append(button, menu);
}
