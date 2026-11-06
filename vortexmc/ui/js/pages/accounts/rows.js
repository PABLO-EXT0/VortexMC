// One account: its marks, and a row for the players not in use.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { confirmDialog } from '../../components/dialog.js';
import { signIn } from '../../components/login.js';
import { avatar } from '../../components/avatar.js';
import { badge, button, iconButton } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';

const fail = (e) => toast.error(e.message);
const apply = (accounts) => store.set({ accounts });

export function accountBadges(a) {
  const out = [badge(a.type === 'microsoft' ? t('accounts.microsoft') : t('common.offline'))];
  if (a.id === store.get().accounts.active) out.push(badge(t('accounts.active'), 'ok', { dot: true }));
  if (a.needs_login) out.push(badge(t('accounts.sign_in_expired'), 'bad'));
  else if (a.type === 'microsoft' && !a.owner) out.push(badge(t('accounts.no_java_edition_licence_found'), 'warn'));
  return out;
}

export async function removeAccount(a) {
  const body = a.type === 'microsoft' ? t('accounts.vortexmc_forgets_this_sign_in_your') : t('accounts.worlds_stay_in_their_instances');
  if (await confirmDialog({ title: t('common.remove_name', { name: a.name }), body, confirm: t('common.remove'), danger: true })) api.remove_account(a.id).then(apply).catch(fail);
}

export async function signOutAccount(a) {
  if (!await confirmDialog({ title: t('accounts.sign_out_name', { name: a.name }), body: t('accounts.sign_out_body'), confirm: t('accounts.sign_out') })) return;
  api.sign_out_account(a.id).then((view) => { apply(view); toast.info(t('accounts.signed_out', { name: a.name })); }).catch(fail);
}

export function accountRow(a) {
  const microsoftOn = store.get().info.features.microsoft_login;
  return h('div', { class: 'list-row account-row', dataset: { flip: a.id } },
    avatar(a, { size: 40 }),
    h('div', { class: 'list-main' }, h('strong', {}, a.name), h('span', { class: 'acct-marks' }, accountBadges(a))),
    h('div', { class: 'acct-row-acts' },
      a.needs_login && microsoftOn ? button({ label: t('accounts.sign_in_again'), size: 'sm', onclick: () => signIn(a) }) : null,
      button({ label: t('accounts.use'), size: 'sm', onclick: () => api.set_active_account(a.id).then(apply).catch(fail) }),
      button({ label: t('common.skin'), size: 'sm', variant: 'ghost', href: `#/skin?id=${encodeURIComponent(a.id)}` }),
      a.type === 'microsoft' && microsoftOn && !a.needs_login ? button({ label: t('accounts.sign_out'), size: 'sm', variant: 'ghost', onclick: () => signOutAccount(a) }) : null,
      iconButton({ icon: 'trash-2', label: t('common.remove_name_2', { name: a.name }), size: 'sm', tip: true, onclick: () => removeAccount(a) })));
}
