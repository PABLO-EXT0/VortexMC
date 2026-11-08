// Ely.by sign-in dialog: a form (name or email, password, and the code when the account has two-factor sign-in).
// The password goes to the backend once and is cleared from the field as soon as the answer comes back.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { formField, textInput } from './controls.js';
import { toast } from './toast.js';
import { setButtonState } from './ui.js';
import { t } from '../i18n.js';

const MESSAGES = {
  bad_credentials: 'elyby.bad_credentials', bad_totp: 'elyby.bad_totp', banned: 'elyby.banned', refused: 'elyby.refused',
  no_profile: 'elyby.no_profile', other_account: 'elyby.other_account', offline: 'elyby.offline', rate_limited: 'elyby.rate_limited', keychain: 'elyby.keychain',
};
const kindOf = (e) => e.details?.kind ?? (e.code === 'rate_limited' ? 'rate_limited' : e.code === 'network' ? 'offline' : e.code === 'keychain' ? 'keychain' : '');

// account: the Ely.by account a "Sign in again" is for; left out to add one.
export function signInElyby(account = null) {
  const user = textInput({ name: 'ely-user', label: t('elyby.username'), value: account?.name ?? '', autocomplete: 'username', autocapitalize: 'off' });
  const pass = textInput({ name: 'ely-pass', label: t('elyby.password'), type: 'password', autocomplete: 'current-password' });
  const code = textInput({ name: 'ely-code', label: t('elyby.code'), autocomplete: 'one-time-code', inputmode: 'numeric', maxlength: 16 });
  const fields = h('div', { class: 'stack' });
  const submit = h('button', { class: 'btn btn-primary', type: 'submit' }, t('elyby.sign_in'));
  const cancel = h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel'));
  const form = h('form', { class: 'stack', onsubmit: (e) => { e.preventDefault(); go(); } }, fields);
  let needCode = false;
  let error = '';
  const input = (el) => el.querySelector('input');

  const draw = () => {
    fields.replaceChildren(...[
      h('p', { class: 'dim' }, t('elyby.intro')),
      formField({ label: t('elyby.username'), control: user, id: 'ely-user-field' }),
      formField({ label: t('elyby.password'), control: pass, id: 'ely-pass-field' }),
      needCode ? formField({ label: t('elyby.code'), control: code, id: 'ely-code-field', hint: t('elyby.code_hint') }) : null,
      error ? h('div', { class: 'field-error', role: 'alert' }, error) : null,
    ].filter(Boolean));
  };

  async function go() {
    const name = input(user).value.trim();
    const secret = input(pass).value;
    if (!name || !secret) { error = t('elyby.fill_in'); draw(); return; }
    error = '';
    setButtonState(submit, 'busy');
    submit.disabled = true;
    try {
      const view = await api.sign_in_elyby(name, secret, needCode ? input(code).value.trim() || null : null, account?.id ?? null);
      store.set({ accounts: view });
      toast.success(t('login.signed_in_as_message', { message: view.accounts.find((a) => a.id === view.active)?.name ?? name }));
      dlg.close();
      return;
    } catch (e) {
      const kind = kindOf(e);
      if (kind === 'two_factor') { needCode = true; error = ''; } else if (kind === 'bad_totp') { needCode = true; error = t(MESSAGES[kind]); } else error = MESSAGES[kind] ? t(MESSAGES[kind]) : e.message;
    }
    input(pass).value = '';     // never keep the password around once it has been tried
    setButtonState(submit, null);
    submit.disabled = false;
    draw();
    (needCode ? input(code) : input(pass))?.focus();
  }

  const dlg = openDialog({ title: account ? t('login.sign_in_as', { name: account.name }) : t('elyby.title'), body: form, actions: [submit, cancel] });
  submit.addEventListener('click', (e) => { e.preventDefault(); go(); });
  dlg.el.addEventListener('close', () => { input(pass).value = ''; });
  draw();
  input(user).focus();
}
