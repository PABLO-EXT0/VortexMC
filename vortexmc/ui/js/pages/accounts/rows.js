// One account: its marks, and a row for the players not in use.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { confirmDialog } from '../../components/dialog.js';
import { signIn } from '../../components/login.js';
import { signInElyby } from '../../components/elyby_login.js';
import { accountTypeName } from '../../components/accounttype.js';
import { avatar } from '../../components/avatar.js';
import { badge, button, iconButton } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';

const fail = (e) => toast.error(e.message);
const apply = (accounts) => store.set({ accounts });

export function accountBadges(a) {
  const out = [badge(accountTypeName(a))];
  if (a.id === store.get().accounts.active) out.push(badge(t('accounts.active'), 'ok', { dot: true }));
  if (a.needs_login) out.push(badge(t('accounts.sign_in_expired'), 'bad'));
  else if (a.type === 'microsoft' && !a.owner) out.push(badge(t('accounts.no_java_edition_licence_found'), 'warn'));
  return out;
}

export async function removeAccount(a) {
  const body = a.type === 'microsoft' ? t('accounts.vortexmc_forgets_this_sign_in_your') : a.type === 'elyby' ? t('elyby.remove_body') : t('accounts.worlds_stay_in_their_instances');
  if (await confirmDialog({ title: t('common.remove_name', { name: a.name }), body, confirm: t('common.remove'), danger: true })) api.remove_account(a.id).then(apply).catch(fail);
}

export async function signOutAccount(a) {
  if (!await confirmDialog({ title: t('accounts.sign_out_name', { name: a.name }), body: a.type === 'elyby' ? t('elyby.sign_out_body') : t('accounts.sign_out_body'), confirm: t('accounts.sign_out') })) return;
  api.sign_out_account(a.id).then((view) => { apply(view); toast.info(t('accounts.signed_out', { name: a.name })); }).catch(fail);
}

// Sign in again / Sign out work for an Ely.by account always, and for a Microsoft one while that sign-in is switched on.
export const canSignInAgain = (a) => a.needs_login && (a.type === 'elyby' || (a.type === 'microsoft' && store.get().info.features.microsoft_login));
export const canSignOut = (a) => !a.needs_login && (a.type === 'elyby' || (a.type === 'microsoft' && store.get().info.features.microsoft_login));
export const signInAgain = (a) => (a.type === 'elyby' ? signInElyby(a) : signIn(a));

export function accountRow(a) {
  return h('div', { class: 'list-row account-row', dataset: { flip: a.id } },
    avatar(a, { size: 40 }),
    h('div', { class: 'list-main' }, h('strong', {}, a.name), h('span', { class: 'acct-marks' }, accountBadges(a))),
    h('div', { class: 'acct-row-acts' },
      canSignInAgain(a) ? button({ label: t('accounts.sign_in_again'), size: 'sm', onclick: () => signInAgain(a) }) : null,
      button({ label: t('accounts.use'), size: 'sm', onclick: () => api.set_active_account(a.id).then(apply).catch(fail) }),
      button({ label: t('common.skin'), size: 'sm', variant: 'ghost', href: `#/skin?id=${encodeURIComponent(a.id)}` }),
      canSignOut(a) ? button({ label: t('accounts.sign_out'), size: 'sm', variant: 'ghost', onclick: () => signOutAccount(a) }) : null,
      iconButton({ icon: 'trash-2', label: t('common.remove_name_2', { name: a.name }), size: 'sm', tip: true, onclick: () => removeAccount(a) })));
}
