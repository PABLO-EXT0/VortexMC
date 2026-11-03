import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { noticeCard } from '../components/states.js';
import { toast } from '../components/toast.js';

export default async function mount(host) {
  const list = h('div', { class: 'stack' });

  const act = async (fn) => {
    try { draw(await fn()); } catch (e) { toast.error(e.message); }
  };
  function draw(data) {
    const rows = data.accounts.map((a) => {
      const active = a.id === data.active;
      return h('div', { class: 'row between account-row' },
        h('div', {}, h('strong', {}, a.name), ' ', h('span', { class: 'badge' }, 'Offline'), active ? h('span', { class: 'badge badge-ok' }, 'Active') : null),
        h('div', { class: 'row' },
          active ? null : h('button', { class: 'btn btn-sm', type: 'button', onclick: () => act(() => api.set_active_account(a.id)) }, 'Use'),
          h('button', { class: 'btn btn-sm btn-ghost', type: 'button', 'aria-label': `Remove ${a.name}`, onclick: () => act(() => api.remove_account(a.id)) }, 'Remove')));
    });
    if (rows.length) list.replaceChildren(...rows);
    else list.replaceChildren(h('p', { class: 'dim' }, 'No profiles yet. Add one to play.'));
  }

  const name = h('input', { class: 'input', type: 'text', maxlength: 16, placeholder: 'Player name', 'aria-label': 'Player name' });
  const add = (e) => {
    e.preventDefault();
    act(async () => {
      const data = await api.add_offline_account(name.value.trim());
      name.value = '';
      return data;
    });
  };
  draw(await api.list_accounts());
  host.append(
    h('section', { class: 'card' }, h('h2', { class: 'section-title' }, 'Offline profiles'),
      list,
      h('form', { class: 'row', onsubmit: add }, name, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Add profile')),
      h('p', { class: 'dim' }, 'Offline profiles play singleplayer and servers in offline mode. Online servers and skins need Microsoft sign-in, which arrives in a later version.')));
  const { configured } = store.get().info;
  if (!configured.microsoft_client_id) {
    host.append(noticeCard({ title: 'Microsoft sign-in is not configured',
      body: 'Set VORTEX_MS_CLIENT_ID (environment, .env, or config.local.json) with your Azure app client ID. Needed from M4.' }));
  }
}
