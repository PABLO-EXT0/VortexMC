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
import { emptyState, inlineError, skeletonRows } from '../../components/states.js';
import { serverSignal } from '../../components/server_signal.js';
import { t } from '../../i18n.js';

function serverDialog(instance, existing, onSaved) {
  const name = h('input', { class: 'input', type: 'text', maxlength: 64, value: existing?.name ?? '', autocomplete: 'off' });
  const address = h('input', { class: 'input', type: 'text', maxlength: 260, value: existing?.address ?? '', placeholder: t('instance_servers.play_example_com_or_192_168'), autocomplete: 'off', spellcheck: 'false' });
  const body = h('div', { class: 'stack' });
  const save = h('button', { class: 'btn btn-primary', type: 'button' }, existing ? t('instance_servers.save') : t('instance_servers.add_server'));
  const draw = (error = '') => body.replaceChildren(
    formField({ label: t('common.name'), control: name, id: 'srv-name' }),
    formField({ label: t('instance_servers.address'), control: address, id: 'srv-address', hint: t('instance_servers.port_is_optional_and_defaults_to'), error }));
  draw();
  const dlg = openDialog({ title: existing ? t('instance_servers.edit_server') : t('instance_servers.add_server'), body, actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')), save] });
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
  const body = h('div', { class: 'stack' }, skeletonRows(2));
  const check = button({ label: t('instance_servers.check_status'), icon: 'refresh-cw', size: 'sm', onclick: () => ping(null) });
  const add = button({ label: t('instance_servers.add_server'), icon: 'plus', size: 'sm', onclick: () => serverDialog(instance, null, setRows) });
  const note = h('p', { class: 'dim' }, t('instance_servers.status_is_checked_only_when_you'));
  const card = h('section', { class: 'card stack servers-card' },
    h('div', { class: 'row between card-head' }, h('div', {}, h('h3', {}, t('instance_servers.servers')), note), h('div', { class: 'row tight' }, check, add)), body);
  const locked = () => isActive(gameState(instance));

  function setRows(next) { rows = next; results = {}; draw(); }
  async function ping(indices) {
    if (checking || !rows?.length) return;
    checking = true; draw();
    try { Object.assign(results, await api.ping_servers(instance.id, indices)); } catch (e) { toast.error(e.message); }
    checking = false; draw();
  }
  async function remove(s) {
    const yes = await confirmDialog({ title: t('common.remove_name', { name: s.name || s.address }), body: t('instance_servers.it_is_taken_out_of_this'), confirm: t('common.remove'), danger: true });
    if (!yes) return;
    try { setRows(await api.remove_server(instance.id, s.index)); } catch (e) { toast.error(e.message); }
  }
  function status(r) {
    if (checking && !r) return h('span', { class: 'skeleton srv-sk' });
    if (!r) return h('span', { class: 'dim' }, t('instance_servers.not_checked'));
    if (!r.ok) return h('span', { class: 'srv-line' }, badge(t('common.offline'), 'bad'), h('span', { class: 'dim' }, r.error));
    const bits = [r.online != null && r.max != null ? t('instance_servers.online_of_max_players', { online: r.online, max: r.max }) : '', r.latency_ms ? `${r.latency_ms} ms` : '', r.version].filter(Boolean);
    return h('span', { class: 'srv-line' }, badge(t('instance_servers.online'), 'ok'), r.latency_ms ? serverSignal(r.latency_ms) : null, h('span', { class: 'dim' }, bits.join(' · ')));
  }
  const row = (s) => {
    const r = results[s.index];
    const icn = r?.favicon || s.icon;
    return h('div', { class: 'list-row srv-row' },
      icn ? h('img', { class: 'world-icon', src: icn, alt: '', width: 40, height: 40 }) : h('span', { class: 'world-icon world-icon-none' }, icon('server')),
      h('div', { class: 'list-main' }, h('span', {}, s.name || s.address), h('span', { class: 'dim world-meta srv-addr' }, s.address),
        r?.ok && r.motd ? h('span', { class: 'srv-motd' }, r.motd) : null, status(r)),
      h('div', { class: 'row-acts' },
        iconButton({ icon: 'refresh-cw', label: t('instance_servers.check_name', { name: s.name || s.address }), size: 'sm', tip: true, disabled: checking, onclick: () => ping([s.index]) }),
        iconButton({ icon: 'pencil', label: t('instance_servers.edit_name', { name: s.name || s.address }), size: 'sm', tip: true, disabled: locked(), onclick: () => serverDialog(instance, s, setRows) }),
        iconButton({ icon: 'trash-2', label: t('common.remove_name_2', { name: s.name || s.address }), size: 'sm', tip: true, disabled: locked(), onclick: () => remove(s) })));
  };
  function draw() {
    if (!rows) return;
    check.disabled = checking || !rows.length;
    check.setAttribute('aria-busy', checking ? 'true' : 'false');
    add.disabled = locked();
    body.replaceChildren(rows.length ? h('div', { class: 'list' }, rows.map(row)) : emptyState({ flat: true, iconName: 'server', title: t('instance_servers.no_servers_title'), body: t('instance_servers.no_servers_yet_add_one_to') }),
      ...(locked() ? [h('p', { class: 'dim world-meta' }, t('instance_servers.stop_the_game_to_edit_the'))] : []));
  }
  async function load() {
    try { rows = await api.list_servers(instance.id); draw(); } catch (e) {
      body.replaceChildren(inlineError(e, load));
    }
  }
  const offGame = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected) draw(); });
  whenVisible(card, load);
  return { el: card, reload: () => { if (rows) load(); }, stop: offGame };
}
