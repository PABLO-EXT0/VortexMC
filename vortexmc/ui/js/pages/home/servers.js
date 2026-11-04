// "Your servers": only servers the player added here (never a pack's servers.dat). Each card pings its own address
// when Home opens and on Refresh; one press starts the selected instance straight into it (Minecraft 1.20+).
// Names and MOTDs are text, never markup; the favicon must be the PNG data URL the backend already checked.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button, iconButton } from '../../components/ui.js';
import { formField } from '../../components/controls.js';
import { confirmDialog, openDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { launch } from '../../components/play.js';
import { quickPlayOk } from './quickplay.js';

const REPING_MS = 120000;

function addDialog(onSaved) {
  const name = h('input', { class: 'input', type: 'text', maxlength: 64, autocomplete: 'off' });
  const address = h('input', { class: 'input', type: 'text', maxlength: 260, placeholder: 'play.example.com or 192.168.1.20:25566', autocomplete: 'off', spellcheck: 'false' });
  const body = h('div', { class: 'stack' });
  const save = h('button', { class: 'btn btn-primary', type: 'button' }, 'Add server');
  const draw = (error = '') => body.replaceChildren(
    formField({ label: 'Name', control: name, id: 'hs-name' }),
    formField({ label: 'Address', control: address, id: 'hs-address', hint: 'Port is optional and defaults to 25565. VortexMC asks this address for its status when Home opens.', error }));
  draw();
  const dlg = openDialog({ title: 'Add a server to Home', body, actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, 'Cancel'), save] });
  const submit = async () => {
    save.disabled = true;
    try { const rows = await api.add_home_server(name.value, address.value); dlg.close(); onSaved(rows); } catch (e) { draw(e.message); save.disabled = false; }
  };
  save.addEventListener('click', submit);
  dlg.el.addEventListener('keydown', (e) => { if (e.key === 'Enter' && e.target instanceof HTMLInputElement) { e.preventDefault(); submit(); } });
}

export function serversSection({ getInstance }) {
  let rows = null; let results = {}; let busy = false; let lastPing = 0; let gone = false;
  const body = h('div', { class: 'server-grid' });
  const refresh = button({ label: 'Refresh', icon: 'refresh-cw', size: 'sm', onclick: () => ping() });
  const add = button({ label: 'Add server', icon: 'plus', size: 'sm', onclick: () => addDialog((next) => { rows = next; draw(); ping(); }) });
  const el = h('section', { class: 'card stack servers-home', 'aria-label': 'Your servers' },
    h('div', { class: 'row between card-head' }, h('div', {}, h('h3', {}, 'Your servers'), h('p', { class: 'dim' }, 'Servers you add here. Nothing is added for you.')), h('div', { class: 'row tight' }, refresh, add)), body);

  async function ping() {
    if (busy || !rows?.length) return;
    busy = true; draw();
    try { results = await api.ping_home_servers(); lastPing = Date.now(); } catch (e) { toast.error(e.message); }
    busy = false;
    if (!gone) draw();
  }
  async function remove(s) {
    if (!(await confirmDialog({ title: `Remove ${s.name}?`, body: 'It is taken off Home. You can add it again.', confirm: 'Remove', danger: true }))) return;
    try { rows = await api.remove_home_server(s.id); delete results[s.id]; draw(); } catch (e) { toast.error(e.message); }
  }
  function card(s) {
    const r = results[s.id];
    const inst = getInstance();
    const canJoin = inst && quickPlayOk(inst.mc_version, inst.type);
    const state = busy && !r ? 'checking' : r?.ok ? 'online' : r ? 'offline' : 'unknown';
    const icon_ = r?.favicon && /^data:image\/png;base64,/.test(r.favicon) ? h('img', { class: 'server-icon', src: r.favicon, alt: '', width: 40, height: 40 }) : h('span', { class: 'server-icon server-letter', 'aria-hidden': 'true' }, [...s.name][0]?.toUpperCase() ?? '?');
    return h('article', { class: 'server-card', dataset: { state } },
      icon_,
      h('div', { class: 'server-text' },
        h('div', { class: 'server-head' }, h('strong', { class: 'server-name' }, s.name), h('span', { class: 'server-count' }, state === 'online' ? r.online != null && r.max != null ? `${r.online}/${r.max}` : 'Online' : state === 'checking' ? 'Checking' : state === 'offline' ? 'Offline' : '')),
        h('p', { class: 'server-motd dim' }, state === 'offline' ? (r.error || 'No answer') : (r?.motd || s.address)),
        state === 'online' && r.latency_ms ? h('span', { class: 'server-ping dim' }, `${r.latency_ms} ms`) : null),
      h('div', { class: 'server-actions' },
        h('button', { class: 'btn btn-sm btn-primary', type: 'button', disabled: !canJoin, title: canJoin ? null : 'Quick join needs a Java instance on Minecraft 1.20 or newer: pick one in the Launch menu.', 'aria-label': `Join ${s.name}${inst ? ` with ${inst.name}` : ''}`,
          onclick: () => launch(inst.id, false, { kind: 'home_server', id: s.id }) }, icon('play', 16), 'Join'),
        iconButton({ icon: 'trash-2', label: `Remove ${s.name}`, size: 'sm', onclick: () => remove(s) })));
  }
  function draw() {
    refresh.disabled = busy || !rows?.length;
    if (!rows) { body.replaceChildren(h('div', { class: 'skeleton dialog-sk' })); return; }
    if (!rows.length) { body.replaceChildren(h('div', { class: 'home-empty' }, h('span', { class: 'empty-icon', 'aria-hidden': 'true' }, icon('server')), h('strong', {}, 'No servers yet'), h('p', { class: 'dim' }, 'Add a server you play on to see who is online and join in one press.'))); return; }
    body.replaceChildren(...rows.map(card));
  }
  api.list_home_servers().then((r) => { rows = r; draw(); if (r.length && Date.now() - lastPing > REPING_MS) ping(); }, (e) => { rows = []; draw(); toast.error(e.message); });
  draw();
  return { el, redraw: draw, stop() { gone = true; } };
}
