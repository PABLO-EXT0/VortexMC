// Microsoft sign-in dialog: shows the device code and waits for the backend to report the outcome.
import { api, on } from '../api.js';
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { toast } from './toast.js';
import { t } from '../i18n.js';

async function copy(text, button) {
  try {
    await navigator.clipboard.writeText(text);
    button.textContent = t('login.copied');
  } catch {
    toast.info?.(t('login.select_the_code_and_copy_it'));
  }
}

export async function signIn() {
  let start;
  try {
    start = await api.start_microsoft_login();
  } catch (e) {
    toast.error(e.message);
    return;
  }
  const status = h('p', { class: 'dim', role: 'status' }, t('login.waiting_for_you_to_finish_in'));
  const code = h('output', { class: 'login-code' }, start.user_code);
  const copyBtn = h('button', { class: 'btn', type: 'button', onclick: (e) => copy(start.user_code, e.target) }, t('login.copy_code'));
  const openBtn = h('button', { class: 'btn btn-primary', type: 'button', onclick: () => api.open_microsoft_login().catch((e) => toast.error(e.message)) }, t('login.open_sign_in_page'));
  let finished = false;
  const dlg = openDialog({ title: t('common.sign_in_with_microsoft'), body: h('div', { class: 'stack' },
    h('p', { class: 'dim' }, t('login.open_verification_uri_and_enter_this', { verification_uri: start.verification_uri })), code,
    h('div', { class: 'row' }, openBtn, copyBtn), status), actions: [
    h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')),
  ] });
  const off = on('login', (e) => {
    if (e.task_id !== start.task_id) return;
    finished = true;
    if (e.state === 'done') {
      toast.success(t('login.signed_in_as_message', { message: e.message }));
      dlg.close();
    } else if (e.state === 'error') {
      status.textContent = e.message;
      status.classList.add('login-error');
      code.hidden = true; openBtn.hidden = true; copyBtn.hidden = true;
    } else dlg.close();
  });
  dlg.el.addEventListener('close', () => {
    off();
    if (!finished) api.cancel_task(start.task_id).catch(() => {});
  });
}
