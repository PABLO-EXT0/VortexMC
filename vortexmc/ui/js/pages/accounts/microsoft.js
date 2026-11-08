// The Microsoft side of Accounts, one state per way the flag and the build can be set. The offline side never depends on it.
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { signIn } from '../../components/login.js';
import { button } from '../../components/ui.js';
import { t } from '../../i18n.js';

export const storageNote = (data) => (data.token_unsaved === 'full' ? t('accounts.tokens_full') : data.token_unsaved ? t('accounts.tokens_unsaved')
  : data.token_store === 'memory' ? t('accounts.tokens_in_memory') : '');

export function microsoftPanel(data) {
  const { info } = store.get();
  if (!info.features.microsoft_login) {
    return h('section', { class: 'card stack acct-ms is-quiet', id: 'ms-later' }, h('h3', {}, t('accounts.microsoft_accounts')), h('p', { class: 'dim' }, t('accounts.microsoft_sign_in_is_coming_in')));
  }
  if (!info.configured.microsoft_client_id) {
    return h('section', { class: 'card stack acct-ms is-quiet' }, h('h3', {}, t('accounts.microsoft_sign_in_is_not_configured')),
      h('p', { class: 'dim' }, [info.microsoft_problem, t('accounts.ms_client_id_hint')].filter(Boolean).join(' ')));
  }
  const has = data.accounts.some((a) => a.type === 'microsoft');
  const note = storageNote(data);
  return h('section', { class: 'card stack acct-ms' }, h('h3', {}, t('accounts.microsoft_accounts')),
    h('p', { class: 'dim' }, t('accounts.signing_in_unlocks_online_servers_skins')),
    h('div', {}, button({ label: t('common.sign_in_with_microsoft'), variant: has ? 'secondary' : 'primary', onclick: () => signIn() })),
    note ? h('p', { class: 'dim acct-note' }, icon('lock', 16), note) : null);
}
