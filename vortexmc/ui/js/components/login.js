// Microsoft sign-in dialog: shows the device code, waits for the backend, and gives every failure its own state.
import { api, on } from '../api.js';
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { toast } from './toast.js';
import { banner } from './ui.js';
import { t } from '../i18n.js';

// What the player can do next, per failure. The backend's English message is the fallback for a kind not listed here.
const FAILURE = {
  offline: () => [t('login.fail_offline'), t('login.fail_offline_hint')],
  rate_limited: () => [t('login.fail_rate_limited'), t('login.fail_rate_limited_hint')],
  denied: () => [t('login.fail_denied'), t('login.fail_denied_hint')],
  code_expired: () => [t('login.fail_code_expired'), t('login.fail_code_expired_hint')],
  no_license: () => [t('login.fail_no_license'), t('login.fail_no_license_hint')],
  no_profile: () => [t('login.fail_no_profile'), t('login.fail_no_profile_hint')],
  no_xbox: () => [t('login.fail_no_xbox'), t('login.fail_no_xbox_hint')],
  region: () => [t('login.fail_region'), t('login.fail_region_hint')],
  adult: () => [t('login.fail_adult'), t('login.fail_adult_hint')],
  child: () => [t('login.fail_child'), t('login.fail_child_hint')],
  banned: () => [t('login.fail_banned'), t('login.fail_banned_hint')],
  keychain: () => [t('login.fail_keychain'), t('login.fail_keychain_hint')],
  not_approved: () => [t('login.fail_not_approved'), t('login.fail_not_approved_hint')],
  app_config: () => [t('login.fail_app_config'), t('login.fail_app_config_hint')],
  not_configured: () => [t('login.fail_not_configured'), t('login.fail_not_configured_hint')],
};
const NO_RETRY = new Set(['no_license', 'banned', 'region', 'not_approved', 'app_config', 'not_configured']);

function failure(kind, message) {
  const [title, body] = FAILURE[kind]?.() ?? [t('login.fail_generic'), message];
  return banner({ kind: 'danger', title, body });
}

const kindOf = (e) => e.details?.kind ?? (e.code === 'rate_limited' ? 'rate_limited' : e.code === 'network' ? 'offline'
  : e.code === 'not_configured' ? 'not_configured' : e.code === 'keychain' ? 'keychain' : '');

async function copy(text, button) {
  try {
    await navigator.clipboard.writeText(text);
    button.textContent = t('login.copied');
  } catch {
    toast.info?.(t('login.select_the_code_and_copy_it'));
  }
}

// account: the one a "Sign in again" is for; left out to add a new account.
export function signIn(account = null) {
  const body = h('div', { class: 'stack' });
  const again = h('button', { class: 'btn btn-primary', type: 'button', hidden: true, onclick: () => start() }, t('common.try_again'));
  let off = () => {};
  let running = null;
  const dlg = openDialog({ title: account ? t('login.sign_in_as', { name: account.name }) : t('common.sign_in_with_microsoft'), body, actions: [
    again, h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')),
  ] });
  const settle = () => { off(); off = () => {}; running = null; };
  const failed = (kind, message) => {
    settle();
    body.replaceChildren(failure(kind, message));
    again.hidden = NO_RETRY.has(kind);
  };

  async function start() {
    again.hidden = true;
    body.replaceChildren(h('p', { class: 'dim', role: 'status' }, t('login.starting')));
    let begun;
    try {
      begun = await api.start_microsoft_login(...(account ? [account.id] : []));
    } catch (e) {
      failed(kindOf(e), e.message);
      return;
    }
    running = begun.task_id;
    const status = h('p', { class: 'dim', role: 'status' }, t('login.waiting_for_you_to_finish_in'));
    body.replaceChildren(
      h('p', { class: 'dim' }, account ? t('login.open_and_sign_in_as', { verification_uri: begun.verification_uri, name: account.name }) : t('login.open_verification_uri_and_enter_this', { verification_uri: begun.verification_uri })),
      h('output', { class: 'login-code' }, begun.user_code),
      h('div', { class: 'row' },
        h('button', { class: 'btn btn-primary', type: 'button', onclick: () => api.open_microsoft_login().catch((e) => toast.error(e.message)) }, t('login.open_sign_in_page')),
        h('button', { class: 'btn', type: 'button', onclick: (e) => copy(begun.user_code, e.target) }, t('login.copy_code'))),
      status);
    off = on('login', (e) => {
      if (e.task_id !== begun.task_id) return;
      if (e.state === 'retrying') { status.textContent = t('login.connection_lost_still_trying'); return; }
      if (e.state === 'error') { failed(e.kind, e.message); return; }
      settle();
      dlg.close();
      if (e.state !== 'done') return;
      if (e.owner === false) toast.info(t('login.signed_in_no_license', { message: e.message }));
      else toast.success(t('login.signed_in_as_message', { message: e.message }));
    });
  }

  dlg.el.addEventListener('close', () => {
    const task = running;
    settle();
    if (task) api.cancel_task(task).catch(() => {});
  });
  start();
}
