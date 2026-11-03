// Microsoft sign-in dialog: shows the device code and waits for the backend to report the outcome.
import { api, on } from '../api.js';
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { toast } from './toast.js';

async function copy(text, button) {
  try {
    await navigator.clipboard.writeText(text);
    button.textContent = 'Copied';
  } catch {
    toast.info?.('Select the code and copy it by hand');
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
  const status = h('p', { class: 'dim', role: 'status' }, 'Waiting for you to finish in the browser…');
  const code = h('output', { class: 'login-code' }, start.user_code);
  const copyBtn = h('button', { class: 'btn', type: 'button', onclick: (e) => copy(start.user_code, e.target) }, 'Copy code');
  const openBtn = h('button', { class: 'btn btn-primary', type: 'button', onclick: () => api.open_microsoft_login().catch((e) => toast.error(e.message)) }, 'Open sign-in page');
  let finished = false;
  const dlg = openDialog({ title: 'Sign in with Microsoft', body: h('div', { class: 'stack' },
    h('p', { class: 'dim' }, `Open ${start.verification_uri} and enter this code:`), code,
    h('div', { class: 'row' }, openBtn, copyBtn), status), actions: [
    h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, 'Cancel'),
  ] });
  const off = on('login', (e) => {
    if (e.task_id !== start.task_id) return;
    finished = true;
    if (e.state === 'done') {
      toast.success(`Signed in as ${e.message}`);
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
