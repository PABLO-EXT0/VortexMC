// Microsoft accounts and offline profiles.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { confirmDialog } from '../components/dialog.js';
import { signIn } from '../components/login.js';
import { playerHead } from '../components/skinhead.js';
import { noticeCard } from '../components/states.js';
import { toast } from '../components/toast.js';

const fail = (e) => toast.error(e.message);
// The backend returns the new account list; use it at once so the chip never waits for the event.
const apply = (accounts) => store.set({ accounts });

function badges(a, active) {
  const out = [h('span', { class: 'badge' }, a.type === 'microsoft' ? 'Microsoft' : 'Offline')];
  if (active) out.push(h('span', { class: 'badge badge-ok' }, 'Active'));
  if (a.needs_login) out.push(h('span', { class: 'badge badge-bad' }, 'Sign-in expired'));
  else if (a.type === 'microsoft' && !a.owner) out.push(h('span', { class: 'badge badge-warn' }, 'No Java Edition licence found'));
  return out;
}

function row(a, active) {
  const remove = async () => {
    const body = a.type === 'microsoft' ? 'VortexMC forgets this sign-in. Your Microsoft account and game are not touched.' : 'Worlds stay in their instances.';
    if (await confirmDialog({ title: `Remove ${a.name}?`, body, confirm: 'Remove', danger: true })) api.remove_account(a.id).then(apply).catch(fail);
  };
  return h('div', { class: 'row between account-row' },
    h('div', { class: 'row' }, playerHead(a, 36), h('div', {}, h('strong', {}, a.name), ' ', badges(a, active))),
    h('div', { class: 'row' },
      a.needs_login ? h('button', { class: 'btn btn-sm btn-primary', type: 'button', onclick: signIn }, 'Sign in again') : null,
      active ? null : h('button', { class: 'btn btn-sm', type: 'button', onclick: () => api.set_active_account(a.id).then(apply).catch(fail) }, 'Use'),
      a.type === 'microsoft' || a.type === 'offline' ? h('a', { class: 'btn btn-sm', href: `#/skin?id=${encodeURIComponent(a.id)}` }, 'Skin') : null,
      h('button', { class: 'btn btn-sm btn-ghost', type: 'button', 'aria-label': `Remove ${a.name}`, onclick: remove }, 'Remove')));
}

function microsoftCard(configured, list) {
  if (!store.get().info.features.microsoft_login) return h('p', { class: 'dim', id: 'ms-later' }, 'Microsoft sign-in is coming in a later update.');
  if (!configured) {
    return noticeCard({ title: 'Microsoft sign-in is not configured',
      body: 'Set VORTEX_MS_CLIENT_ID (environment, .env, or config.local.json) to your Azure app client ID. The README lists the steps.' });
  }
  return h('section', { class: 'card' }, h('div', { class: 'row between' },
    h('h2', { class: 'section-title' }, 'Microsoft accounts'),
    h('button', { class: 'btn btn-primary', type: 'button', onclick: signIn }, 'Sign in with Microsoft')), list);
}

export default async function mount(host) {
  const microsoft = h('div', { class: 'stack' });
  const offline = h('div', { class: 'stack' });
  const storage = h('p', { class: 'dim' });
  const draw = (data) => {
    const rows = (type) => data.accounts.filter((a) => a.type === type).map((a) => row(a, a.id === data.active));
    microsoft.replaceChildren(...rows('microsoft'));
    if (!microsoft.children.length) microsoft.append(h('p', { class: 'dim' }, 'Signing in unlocks online servers, skins and Horizon.'));
    offline.replaceChildren(...rows('offline'));
    if (!offline.children.length) offline.append(h('p', { class: 'dim' }, 'No offline profiles.'));
    storage.textContent = data.token_store === 'file' ? 'No system keychain was found, so sign-ins are kept in a private file in the VortexMC folder.' : '';
  };
  const name = h('input', { class: 'input', type: 'text', maxlength: 16, placeholder: 'Player name', 'aria-label': 'Player name' });
  const add = async (e) => {
    e.preventDefault();
    try {
      apply(await api.add_offline_account(name.value.trim()));
      name.value = '';
    } catch (err) { fail(err); }
  };
  const off = store.select((s) => s.accounts, draw);
  draw(store.get().accounts);
  const signInCard = microsoftCard(store.get().info.configured.microsoft_client_id, h('div', { class: 'stack' }, microsoft, storage));
  if (signInCard) host.append(signInCard);
  host.append(
    h('section', { class: 'card' }, h('h2', { class: 'section-title' }, 'Offline profiles'), offline,
      h('form', { class: 'row', onsubmit: add }, name, h('button', { class: 'btn', type: 'submit' }, 'Add profile')),
      h('p', { class: 'dim' }, 'Offline profiles play singleplayer and offline-mode servers. Online-mode servers refuse them.')));
  return off;
}
