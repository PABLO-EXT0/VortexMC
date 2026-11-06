// Why Horizon is locked for this player, and the one thing that opens it. Each case has its own words: being told to sign in
// when you are signed in with the wrong account is worse than no message.
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { signIn } from '../../components/login.js';
import { button } from '../../components/ui.js';
import { t } from '../../i18n.js';

export function gateCase() {
  const { info, accounts } = store.get();
  if (!info.features.microsoft_login) return { id: 'flag_off', title: t('horizon.gate_flag_off'), body: t('horizon.gate_flag_off_body') };
  if (!info.configured.microsoft_client_id) return { id: 'unconfigured', title: t('horizon.sign_in_to_use_horizon'), body: t('horizon.microsoft_sign_in_is_not_configured') };
  const ms = accounts.accounts.filter((a) => a.type === 'microsoft');
  const expired = ms.find((a) => a.needs_login);
  if (expired) return { id: 'expired', title: t('horizon.gate_expired'), body: t('horizon.gate_expired_body', { name: expired.name }), action: t('accounts.sign_in_again'), run: () => signIn(expired) };
  if (ms.length) return { id: 'no_license', title: t('horizon.gate_no_license'), body: t('horizon.gate_no_license_body'), action: t('horizon.gate_other_account'), run: () => signIn() };
  return { id: 'signed_out', title: t('horizon.sign_in_to_use_horizon'), body: t('horizon.horizon_asks_launchers_to_set_it'), action: t('common.sign_in_with_microsoft'), run: () => signIn() };
}

export function gateNotice(c = gateCase()) {
  return h('section', { class: 'hz-gate', dataset: { gate: c.id } }, h('div', {}, h('h3', {}, c.title), h('p', { class: 'dim' }, c.body)),
    c.action ? button({ label: c.action, variant: 'primary', onclick: c.run }) : null);
}
