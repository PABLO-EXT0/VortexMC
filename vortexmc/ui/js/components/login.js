// Microsoft sign-in dialog: starts the login, follows the backend through its states and draws each from login_views.js.
import { api, on } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { toast } from './toast.js';
import { setButtonState } from './ui.js';
import { codeTimer, loginView, NO_RETRY } from './login_views.js';
import { swapContent } from '../motion.js';
import { t } from '../i18n.js';

const DONE_HOLD_MS = 700;   // the success state is read before the dialog leaves
const kindOf = (e) => e.details?.kind ?? (e.code === 'rate_limited' ? 'rate_limited' : e.code === 'network' ? 'offline'
  : e.code === 'not_configured' ? 'not_configured' : e.code === 'keychain' ? 'keychain' : '');

async function copy(text, button) {
  try {
    await navigator.clipboard.writeText(text);
    button.querySelector('span:not(.btn-done)').textContent = t('login.copied');
    setButtonState(button, 'success');
  } catch {
    toast.info?.(t('login.select_the_code_and_copy_it'));
  }
}

// account: the one a "Sign in again" is for; left out to add a new account.
export function signIn(account = null) {
  const body = h('div', { class: 'stack' });
  const again = h('button', { class: 'btn btn-primary', type: 'button', hidden: true, onclick: () => start() }, t('common.try_again'));
  const cancel = h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel'));
  let stops = [];
  let running = null;
  const dlg = openDialog({ title: account ? t('login.sign_in_as', { name: account.name }) : t('common.sign_in_with_microsoft'), body, actions: [again, cancel] });
  const settle = () => { stops.forEach((s) => s()); stops = []; running = null; };
  const show = (state, data) => swapContent(body, loginView(state, data));
  const failed = (kind, message) => {
    settle();
    show('failed', { kind, message });
    again.hidden = NO_RETRY.has(kind);
    cancel.textContent = t('common.close');
  };
  const finish = (e) => {
    settle();
    cancel.hidden = true;
    show('done', { name: e.message, owner: e.owner !== false });
    setTimeout(() => {
      dlg.close();
      if (e.owner === false) toast.info(t('login.signed_in_no_license', { message: e.message }));
      else toast.success(t('login.signed_in_as_message', { message: e.message }));
    }, DONE_HOLD_MS);
  };

  async function start() {
    again.hidden = true;
    cancel.textContent = t('common.cancel');
    body.replaceChildren(loginView('starting'));
    let begun;
    try {
      begun = await api.start_microsoft_login(...(account ? [account.id] : []));
    } catch (e) {
      failed(kindOf(e), e.message);
      return;
    }
    running = begun.task_id;
    const status = h('p', { class: 'dim', role: 'status' }, t('login.waiting_for_you_to_finish_in'));
    const total = begun.expires_in || 900;
    const timer = codeTimer(total);
    const ends = Date.now() + total * 1000;
    const tock = setInterval(() => timer.tick(Math.max(0, Math.round((ends - Date.now()) / 1000))), 1000);
    stops.push(() => clearInterval(tock));
    show('code', { code: begun.user_code, uri: begun.verification_uri, name: account?.name, timer, status,
      onOpen: () => api.open_microsoft_login().catch((e) => toast.error(e.message)), onCopy: (e) => copy(begun.user_code, e.currentTarget) });
    // The code is accepted once the login task moves past waiting: from there it is only the Xbox and Minecraft checks.
    let signing = false;
    stops.push(store.select((s) => s.tasks[begun.task_id], (task) => {
      if (!task || task.finished || !(task.progress > 0)) return;
      if (!signing) clearInterval(tock);
      if (!signing) body.replaceChildren(loginView('signing', { message: task.message }));
      else body.querySelector('.login-center .dim').textContent = task.message;
      signing = true;
    }));
    stops.push(on('login', (e) => {
      if (e.task_id !== begun.task_id) return;
      if (e.state === 'retrying') { status.textContent = t('login.connection_lost_still_trying'); return; }
      if (e.state === 'error') { failed(e.kind, e.message); return; }
      if (e.state === 'done') { finish(e); return; }
      settle();
      dlg.close();
    }));
  }

  dlg.el.addEventListener('close', () => {
    const task = running;
    settle();
    if (task) api.cancel_task(task).catch(() => {});
  });
  start();
}
