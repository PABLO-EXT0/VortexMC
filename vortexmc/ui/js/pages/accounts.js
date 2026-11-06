// Accounts: the player in use is the page's subject. Everyone else waits in a list; adding a player stays beside it.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { avatar } from '../components/avatar.js';
import { signIn } from '../components/login.js';
import { toast } from '../components/toast.js';
import { badge, banner, button } from '../components/ui.js';
import { emptyState } from '../components/states.js';
import { textInput } from '../components/controls.js';
import { accountBadges, accountRow, removeAccount, signOutAccount } from './accounts/rows.js';
import { microsoftPanel } from './accounts/microsoft.js';
import { t } from '../i18n.js';

const fail = (e) => toast.error(e.message);
const apply = (accounts) => store.set({ accounts });

function plate(a) {
  const microsoftOn = store.get().info.features.microsoft_login;
  const ms = a.type === 'microsoft';
  const expired = a.needs_login && microsoftOn;
  return h('section', { class: 'acct-plate', 'aria-label': t('accounts.playing_as') },
    h('div', { class: 'acct-face' }, avatar(a, { size: 96, status: a.needs_login ? 'error' : null })),
    h('div', { class: 'acct-who' },
      h('h2', { class: 'acct-name t-heading' }, a.name),
      h('div', { class: 'acct-marks' }, accountBadges(a))),
    h('div', { class: 'acct-acts' },
      expired ? button({ label: t('accounts.sign_in_again'), variant: 'primary', onclick: () => signIn(a) }) : null,
      button({ label: t('common.skin'), icon: 'palette', href: `#/skin?id=${encodeURIComponent(a.id)}` }),
      ms && microsoftOn && !a.needs_login ? button({ label: t('accounts.sign_out'), variant: 'ghost', onclick: () => signOutAccount(a) }) : null,
      button({ label: t('common.remove'), variant: 'ghost', 'aria-label': t('common.remove_name_2', { name: a.name }), onclick: () => removeAccount(a) })));
}

function notes(a) {
  if (!a) return null;
  if (a.needs_login) return banner({ kind: 'warning', title: t('accounts.expired_title'), body: t('accounts.expired_body') });
  if (a.type === 'microsoft' && !a.owner) return banner({ kind: 'warning', title: t('login.fail_no_license'), body: t('accounts.no_license_body') });
  return null;
}

export default async function mount(host) {
  const head = h('div', { class: 'stack' });
  const others = h('div', { class: 'acct-others' });
  const aside = h('div', { class: 'acct-aside' });
  const name = textInput({ name: 'acct-name', label: t('accounts.player_name'), placeholder: t('accounts.player_name'), maxlength: 16 });
  const add = async (e) => {
    e.preventDefault();
    const input = name.querySelector('input');
    try {
      apply(await api.add_offline_account(input.value.trim()));
      input.value = '';
    } catch (err) { fail(err); }
  };
  const form = h('section', { class: 'card stack' }, h('h3', {}, t('accounts.offline_profiles')),
    h('p', { class: 'dim' }, t('accounts.offline_profiles_play_singleplayer_and_offline')),
    h('form', { class: 'acct-add', onsubmit: add }, name, h('button', { class: 'btn', type: 'submit' }, t('accounts.add_profile'))));

  const draw = () => {
    const { accounts: data } = store.get();
    const active = data.accounts.find((a) => a.id === data.active);
    const rest = data.accounts.filter((a) => a !== active);
    head.replaceChildren(...[active ? plate(active) : emptyState({ iconName: 'user', title: t('accounts.no_player_yet'), body: t('accounts.no_player_body') }), notes(active)].filter(Boolean));
    others.replaceChildren(...(rest.length ? [h('h3', { class: 'section-title' }, t('accounts.other_players')), badge(String(rest.length), '', { count: true }), h('div', { class: 'list acct-list' }, rest.map((a) => accountRow(a)))] : []));
    others.hidden = !rest.length;
    aside.replaceChildren(microsoftPanel(data), form);
  };
  const stops = [store.select((s) => s.accounts, draw), store.select((s) => s.info, draw)];
  const page = h('div', { class: 'acct-page' }, head, h('div', { class: 'acct-split' }, others, aside));
  draw();
  host.append(page);
  if (window.__vxMockDev) import('./accounts/dev.js').then((m) => { if (page.isConnected) page.append(m.devPanel()); });
  return () => stops.forEach((s) => s());
}
