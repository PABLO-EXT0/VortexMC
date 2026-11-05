// Microsoft accounts and offline profiles.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { confirmDialog } from '../components/dialog.js';
import { signIn } from '../components/login.js';
import { playerHead } from '../components/skinhead.js';
import { noticeCard } from '../components/states.js';
import { toast } from '../components/toast.js';
import { t } from '../i18n.js';

const fail = (e) => toast.error(e.message);
// The backend returns the new account list; use it at once so the chip never waits for the event.
const apply = (accounts) => store.set({ accounts });

function badges(a, active) {
  const out = [h('span', { class: 'badge' }, a.type === 'microsoft' ? t('accounts.microsoft') : t('common.offline'))];
  if (active) out.push(h('span', { class: 'badge badge-ok' }, t('accounts.active')));
  if (a.needs_login) out.push(h('span', { class: 'badge badge-bad' }, t('accounts.sign_in_expired')));
  else if (a.type === 'microsoft' && !a.owner) out.push(h('span', { class: 'badge badge-warn' }, t('accounts.no_java_edition_licence_found')));
  return out;
}

function row(a, active) {
  const remove = async () => {
    const body = a.type === 'microsoft' ? t('accounts.vortexmc_forgets_this_sign_in_your') : t('accounts.worlds_stay_in_their_instances');
    if (await confirmDialog({ title: t('common.remove_name', { name: a.name }), body, confirm: t('common.remove'), danger: true })) api.remove_account(a.id).then(apply).catch(fail);
  };
  const signOut = async () => {
    if (!await confirmDialog({ title: t('accounts.sign_out_name', { name: a.name }), body: t('accounts.sign_out_body'), confirm: t('accounts.sign_out') })) return;
    api.sign_out_account(a.id).then((view) => { apply(view); toast.info(t('accounts.signed_out', { name: a.name })); }).catch(fail);
  };
  const microsoftOn = store.get().info.features.microsoft_login;
  return h('div', { class: 'row between account-row' },
    h('div', { class: 'row' }, playerHead(a, 36), h('div', {}, h('strong', {}, a.name), ' ', badges(a, active))),
    h('div', { class: 'row' },
      a.needs_login && microsoftOn ? h('button', { class: 'btn btn-sm btn-primary', type: 'button', onclick: () => signIn(a) }, t('accounts.sign_in_again')) : null,
      active ? null : h('button', { class: 'btn btn-sm', type: 'button', onclick: () => api.set_active_account(a.id).then(apply).catch(fail) }, t('accounts.use')),
      a.type === 'microsoft' || a.type === 'offline' ? h('a', { class: 'btn btn-sm', href: `#/skin?id=${encodeURIComponent(a.id)}` }, t('common.skin')) : null,
      a.type === 'microsoft' && microsoftOn && !a.needs_login ? h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: signOut }, t('accounts.sign_out')) : null,
      h('button', { class: 'btn btn-sm btn-ghost', type: 'button', 'aria-label': t('common.remove_name_2', { name: a.name }), onclick: remove }, t('common.remove'))));
}

function microsoftCard(configured, list) {
  if (!store.get().info.features.microsoft_login) return h('p', { class: 'dim', id: 'ms-later' }, t('accounts.microsoft_sign_in_is_coming_in'));
  if (!configured) {
    return noticeCard({ title: t('accounts.microsoft_sign_in_is_not_configured'),
      body: [store.get().info.microsoft_problem, t('accounts.ms_client_id_hint')].filter(Boolean).join(' ') });
  }
  return h('section', { class: 'card' }, h('div', { class: 'row between' },
    h('h2', { class: 'section-title' }, t('accounts.microsoft_accounts')),
    h('button', { class: 'btn btn-primary', type: 'button', onclick: () => signIn() }, t('common.sign_in_with_microsoft'))), list);
}

export default async function mount(host) {
  const microsoft = h('div', { class: 'stack' });
  const offline = h('div', { class: 'stack' });
  const storage = h('p', { class: 'dim' });
  const draw = (data) => {
    const rows = (type) => data.accounts.filter((a) => a.type === type).map((a) => row(a, a.id === data.active));
    microsoft.replaceChildren(...rows('microsoft'));
    if (!microsoft.children.length) microsoft.append(h('p', { class: 'dim' }, t('accounts.signing_in_unlocks_online_servers_skins')));
    offline.replaceChildren(...rows('offline'));
    if (!offline.children.length) offline.append(h('p', { class: 'dim' }, t('accounts.no_offline_profiles')));
    storage.textContent = data.token_unsaved === 'full' ? t('accounts.tokens_full') : data.token_unsaved ? t('accounts.tokens_unsaved')
      : data.token_store === 'memory' ? t('accounts.tokens_in_memory') : '';
  };
  const name = h('input', { class: 'input', type: 'text', maxlength: 16, placeholder: t('accounts.player_name'), 'aria-label': t('accounts.player_name') });
  const add = async (e) => {
    e.preventDefault();
    try {
      apply(await api.add_offline_account(name.value.trim()));
      name.value = '';
    } catch (err) { fail(err); }
  };
  const off = store.select((s) => s.accounts, draw);
  draw(store.get().accounts);
  const signInCard = microsoftCard(store.get().info.configured.microsoft_client_id, h('div', { class: 'stack' }, microsoft, storage));
  if (signInCard) host.append(signInCard);
  host.append(
    h('section', { class: 'card' }, h('h2', { class: 'section-title' }, t('accounts.offline_profiles')), offline,
      h('form', { class: 'row', onsubmit: add }, name, h('button', { class: 'btn', type: 'submit' }, t('accounts.add_profile'))),
      h('p', { class: 'dim' }, t('accounts.offline_profiles_play_singleplayer_and_offline'))));
  return off;
}
