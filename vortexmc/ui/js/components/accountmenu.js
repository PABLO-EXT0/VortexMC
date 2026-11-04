// The top-bar account switcher. Works in both navigation layouts.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { playerHead } from './skinhead.js';
import { toast } from './toast.js';

export function initAccountMenu(host) {
  const menu = h('div', { class: 'account-menu', hidden: true, role: 'menu' });
  const button = h('button', { class: 'btn btn-ghost account-chip', type: 'button', 'aria-haspopup': 'menu', 'aria-expanded': 'false' });
  const setOpen = (open) => {
    menu.hidden = !open;
    button.setAttribute('aria-expanded', String(open));
  };
  const pick = (id) => {
    setOpen(false);
    api.set_active_account(id).then((accounts) => store.set({ accounts })).catch((e) => toast.error(e.message));
  };
  function draw() {
    const data = store.get().accounts;
    const active = data.accounts.find((a) => a.id === data.active);
    button.replaceChildren(active ? playerHead(active, 22) : icon('user'), h('span', {}, active?.name ?? 'No account'));
    button.setAttribute('aria-label', `Account: ${active?.name ?? 'none'}`);
    menu.replaceChildren(
      ...data.accounts.map((a) => h('button', { class: 'account-menu-item', type: 'button', role: 'menuitemradio', 'aria-checked': String(a.id === data.active), onclick: () => pick(a.id) },
        playerHead(a, 22), h('span', { class: 'account-menu-name' }, a.name), h('span', { class: 'dim' }, a.type === 'microsoft' ? 'Microsoft' : 'Offline'))),
      h('a', { class: 'account-menu-item', href: '#/accounts', role: 'menuitem', onclick: () => setOpen(false) }, icon('user'), h('span', { class: 'account-menu-name' }, 'Manage accounts')));
  }
  button.addEventListener('click', () => setOpen(menu.hidden));
  document.addEventListener('click', (e) => { if (!host.contains(e.target)) setOpen(false); });
  host.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !menu.hidden) { setOpen(false); button.focus(); } });
  store.select((s) => s.accounts, draw);
  draw();
  host.append(button, menu);
}
