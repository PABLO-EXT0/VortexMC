// Gallery: every Microsoft sign-in state, the Accounts panels and the Horizon gate messages. Static and inert, nothing signs in.
import { h } from '../../components/dom.js';
import { avatar } from '../../components/avatar.js';
import { codeTimer, FAILURE_KINDS, loginView } from '../../components/login_views.js';
import { gateNotice } from '../horizon/gate.js';
import { t } from '../../i18n.js';
import { block, noop, states } from './kit.js';

const NAME = 'Quillfeather';   // i18n-ok: sample data
const code = () => loginView('code', { code: 'K7QX-M2PD', uri: 'https://www.microsoft.com/link', timer: codeTimer(900, 874), onOpen: noop, onCopy: noop, status: h('p', { class: 'dim' }, t('login.waiting_for_you_to_finish_in')) });
const box = (node) => h('div', { class: 'gx-login' }, node);
const GATES = () => [
  { id: 'flag_off', title: t('horizon.gate_flag_off'), body: t('horizon.gate_flag_off_body') },
  { id: 'signed_out', title: t('horizon.sign_in_to_use_horizon'), body: t('horizon.horizon_asks_launchers_to_set_it'), action: t('common.sign_in_with_microsoft'), run: noop },
  { id: 'expired', title: t('horizon.gate_expired'), body: t('horizon.gate_expired_body', { name: NAME }), action: t('accounts.sign_in_again'), run: noop },
  { id: 'no_license', title: t('horizon.gate_no_license'), body: t('horizon.gate_no_license_body'), action: t('horizon.gate_other_account'), run: noop },
];

export default function () {
  return [
    block(t('gx_acct.flow'), t('gx_acct.flow_note'), states([
      [t('gx_acct.starting'), box(loginView('starting'))], [t('gx_acct.code'), box(code())], [t('gx_acct.signing'), box(loginView('signing', { message: t('login.checking_licence') }))],
      [t('gx_acct.done'), box(loginView('done', { name: NAME }))], [t('gx_acct.done_no_license'), box(loginView('done', { name: NAME, owner: false }))]])),
    block(t('gx_acct.failures'), h('div', { class: 'gx-fails' }, FAILURE_KINDS.map((kind) => loginView('failed', { kind })))),
    block(t('gx_acct.faces'), states([56, 40, 32, 24].map((size) => [`${size}`, avatar({ name: NAME }, { size })]))),
    block(t('gx_acct.gates'), h('div', { class: 'stack' }, GATES().map(gateNotice))),
  ];
}
