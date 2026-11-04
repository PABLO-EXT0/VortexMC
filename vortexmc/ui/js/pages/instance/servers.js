// Server list of the instance (servers.dat). Status is only asked when the player presses Check: a pack can ship a list,
// and opening a page must not contact its hosts. MOTDs and names are shown as text, never as markup.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, button, iconButton } from '../../components/ui.js';
import { formField } from '../../components/controls.js';
import { confirmDialog, openDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { gameState, isActive } from '../../components/play.js';
import { whenVisible } from '../../components/lazy.js';
import { emptyNote } from '../../components/lightbox.js';

function serverDialog(instance, existing, onSaved) {
  const name = h('input', { class: 'input', type: 'text', maxlength: 64, value: existing?.name ?? '', autocomplete: 'off' });
  const address = h('input', { class: 'input', type: 'text', maxlength: 260, value: existing?.address ?? '', placeholder: 'play.example.com or 192.168.1.20:25566', autocomplete: 'off', spellcheck: 'false' });
  const body = h('div', { class: 'stack' });
  const save = h('button', { class: 'btn btn-primary', type: 'button' }, existing ? 'Save' : 'Add server');
  const draw = (error = '') => body.replaceChildren(
    formField({ label: 'Name', control: name, id: 'srv-name' }),
    formField({ label: 'Address', control: address, id: 'srv-address', hint: 'Port is optional and defaults to 25565.', error }));
  draw();
  const dlg = openDialog({ title: existing ? 'Edit server' : 'Add server', body, actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, 'Cancel'), save] });
  const submit = async () => {
    save.disabled = true;
    try {
      const rows = existing ? await api.update_server(instance.id, existing.index, name.value, address.value) : await api.add_server(instance.id, name.value, address.value);
      dlg.close();
      onSaved(rows);
    } catch (e) { draw(e.message); save.disabled = false; }
  };
  save.addEventListener('click', submit);
  dlg.el.addEventListener('keydown', (e) => { if (e.key === 'Enter' && e.target instanceof HTMLInputElement) { e.preventDefault(); submit(); } });
}

export function serversCard(instance) {
  let rows = null;
  let results = {};
  let checking = false;
  const body = h('div', { class: 'stack' }, h('div', { class: 'skeleton dialog-sk' }));
  const check = button({ label: 'Check status', icon: 'refresh-cw', size: 'sm', onclick: () => ping(null) });
  const add = button({ label: 'Add server', icon: 'plus', size: 'sm', onclick: () => serverDialog(instance, null, setRows) });
  const note = h('p', { class: 'dim' }, 'Status is checked only when you press Check, so nothing contacts a server behind your back.');
  const card = h('section', { class: 'card stack servers-card' },
    h('div', { class: 'row between card-head' }, h('div', {}, h('h3', {}, 'Servers'), note), h('div', { class: 'row tight' }, check, add)), body);
  const locked = () => isActive(gameState(instance));

  function setRows(next) { rows = next; results = {}; draw(); }
  async function ping(indices) {
    if (checking || !rows?.length) return;
    checking = true; draw();
    try { Object.assign(results, await api.ping_servers(instance.id, indices)); } catch (e) { toast.error(e.message); }
    checking = false; draw();
  }
  async function remove(s) {
    const yes = await confirmDialog({ title: `Remove ${s.name || s.address}?`, body: 'It is taken out of this instance\'s server list. You can add it again.', confirm: 'Remove', danger: true });
    if (!yes) return;
    try { setRows(await api.remove_server(instance.id, s.index)); } catch (e) { toast.error(e.message); }
  }
  function status(r) {
    if (checking && !r) return h('span', { class: 'skeleton srv-sk' });
    if (!r) return h('span', { class: 'dim' }, 'Not checked');
    if (!r.ok) return h('span', { class: 'srv-line' }, badge('Offline', 'bad'), h('span', { class: 'dim' }, r.error));
    const bits = [r.online != null && r.max != null ? `${r.online} of ${r.max} players` : '', r.latency_ms ? `${r.latency_ms} ms` : '', r.version].filter(Boolean);
    return h('span', { class: 'srv-line' }, badge('Online', 'ok'), h('span', { class: 'dim' }, bits.join(' · ')));
  }
  const row = (s) => {
    const r = results[s.index];
    const icn = r?.favicon || s.icon;
    return h('div', { class: 'list-row srv-row' },
      icn ? h('img', { class: 'world-icon', src: icn, alt: '', width: 40, height: 40 }) : h('span', { class: 'world-icon world-icon-none' }, icon('server')),
      h('div', { class: 'list-main' }, h('span', {}, s.name || s.address), h('span', { class: 'dim world-meta srv-addr' }, s.address),
        r?.ok && r.motd ? h('span', { class: 'srv-motd' }, r.motd) : null, status(r)),
      iconButton({ icon: 'refresh-cw', label: `Check ${s.name || s.address}`, size: 'sm', disabled: checking, onclick: () => ping([s.index]) }),
      iconButton({ icon: 'pencil', label: `Edit ${s.name || s.address}`, size: 'sm', disabled: locked(), onclick: () => serverDialog(instance, s, setRows) }),
      iconButton({ icon: 'trash-2', label: `Remove ${s.name || s.address}`, size: 'sm', disabled: locked(), onclick: () => remove(s) }));
  };
  function draw() {
    if (!rows) return;
    check.disabled = checking || !rows.length;
    check.setAttribute('aria-busy', checking ? 'true' : 'false');
    add.disabled = locked();
    body.replaceChildren(rows.length ? h('div', { class: 'list' }, rows.map(row)) : emptyNote('server', 'No servers yet. Add one to see who is online before you join.'),
      ...(locked() ? [h('p', { class: 'dim world-meta' }, 'Stop the game to edit the list: it rewrites the file when it exits.')] : []));
  }
  async function load() {
    try { rows = await api.list_servers(instance.id); draw(); } catch (e) {
      body.replaceChildren(h('p', { class: 'badge-bad' }, e.message), button({ label: 'Try again', icon: 'refresh-cw', size: 'sm', onclick: load }));
    }
  }
  const offGame = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected) draw(); });
  whenVisible(card, load);
  return { el: card, reload: () => { if (rows) load(); }, stop: offGame };
}
