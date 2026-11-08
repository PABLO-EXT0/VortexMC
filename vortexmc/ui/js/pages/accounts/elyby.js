// The Ely.by side of Accounts. It needs no flag: signing in is a form, and it never depends on Microsoft.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { signInElyby } from '../../components/elyby_login.js';
import { button } from '../../components/ui.js';
import { storageNote } from './microsoft.js';
import { t } from '../../i18n.js';

export function elybyPanel(data) {
  const has = data.accounts.some((a) => a.type === 'elyby');
  const note = has ? storageNote(data) : '';
  return h('section', { class: 'card stack acct-ely' }, h('h3', {}, t('elyby.accounts')),
    h('p', { class: 'dim' }, t('elyby.panel_body')),
    h('div', {}, button({ label: t('elyby.sign_in_with'), variant: has ? 'secondary' : 'primary', onclick: () => signInElyby() })),
    note ? h('p', { class: 'dim acct-note' }, icon('lock', 16), note) : null);
}
