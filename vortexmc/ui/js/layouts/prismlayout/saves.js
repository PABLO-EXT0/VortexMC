// Prism's Worlds and Servers pages: a table and the actions toolbar on the right. Servers has Prism's Name and Address
// fields under the table, saved as you leave them. VortexMC's world backups and world moves come after the Prism actions.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { openDialog, confirmDialog } from '../../components/dialog.js';
import { openMenu } from '../../components/menu.js';
import { gameState, isActive, launch } from '../../components/play.js';
import { removeWorlds } from '../../components/removal.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { actionBar, actionPage, field, formRow, size, table, track, when } from './kit.js';

const fail = (e) => toast.error(e.message);
const contextOf = (items, list) => (x, y) => openMenu({ at: { x, y }, search: false, label: t('menu.actions'),
  items: items.filter((it) => !it.separator && !it.group && !it.menu && !it.na).map((it) => ({ label: it.label, icon: it.icon, disabled: it.when ? !it.when(list.selected()) : false, onSelect: () => it.run(list.selected()) })) });

export function worldsPage(ctx) {
  const { instance, isHorizon } = ctx;
  let worlds = [], busy = false;
  const running = () => isActive(gameState(instance));
  const idle = () => !busy && !running();
  const one = (sel) => sel.length === 1 && !sel[0].damaged;
  const status = h('span', { class: 'pl-note', role: 'status' });
  const list = table({ key: (w) => w.folder, label: t('instance.worlds'), empty: t('prismlayout.no_worlds'),
    columns: [
      { label: t('common.name'), cell: (w) => h('span', { class: 'pl-namecell', title: w.damaged ? t('prismlayout.world_damaged') : null }, w.damaged ? icon('triangle-alert', 16) : null, w.title || w.folder) },
      { label: t('prismlayout.col_game_mode'), cell: (w) => [w.mode, w.hardcore ? t('prismlayout.hardcore') : ''].filter(Boolean).join(', ') },
      { label: t('prismlayout.col_last_played'), cell: (w) => when(w.last_played) },
      { label: t('prismlayout.col_size'), cell: (w) => `${w.size_exact === false ? '~' : ''}${size(w.size)}`, cls: 'tnum' },
      { label: t('prismlayout.col_info'), cell: (w) => w.version ?? '' },
    ],
    onSelect: (sel) => bar.update(sel), onActivate: (w) => { if (!w.damaged && !running()) join([w]); }, onContext: (x, y) => context(x, y) });
  async function load() {
    try { worlds = await api.list_worlds(instance.id); } catch (e) { fail(e); worlds = []; }
    list.set(worlds);
    status.textContent = t('prismlayout.world_count', { count: worlds.length });
  }
  const run = async (fn, done) => { busy = true; bar.update(list.selected()); try { const res = await track(fn); if (done && res != null) toast.success(done); return res; } catch (e) { fail(e); return null; } finally { busy = false; await load(); } };
  const join = ([w]) => launch(instance.id, false, { kind: 'world', folder: w.folder });
  const transfer = (sel, mode) => import('../../components/transfer_sheet.js').then((m) => m.openTransfer({ instance, worlds, selected: sel.map((w) => w.folder), mode, onDone: load })).catch(fail);
  const backups = () => backupsDialog(instance).then((changed) => changed && load());
  const items = [
    { key: 'add', label: t('prismlayout.add'), icon: 'plus', na: true },
    { key: 'join', label: t('prismlayout.join'), icon: 'play', run: join, when: (sel) => one(sel) && idle() && !isHorizon },
    { key: 'rename', label: t('prismlayout.rename'), icon: 'pencil', na: true },
    { key: 'copy', label: t('prismlayout.copy'), icon: 'copy', run: (sel) => transfer(sel, 'copy'), when: (sel) => sel.length > 0 && idle() },
    { key: 'delete', label: t('common.delete'), icon: 'trash-2', run: (sel) => removeWorlds(instance, sel, load), when: (sel) => sel.length > 0 && idle() },
    { key: 'copy-seed', label: t('prismlayout.copy_seed'), icon: 'copy', na: true },
    { key: 'refresh', label: t('prismlayout.refresh'), icon: 'refresh-cw', run: () => load() },
    { key: 'folder', label: t('prismlayout.view_folder'), icon: 'folder', run: ([w]) => api.open_world_folder(instance.id, w.folder).catch(fail), when: (sel) => sel.length === 1 },
    { key: 'reset-icon', label: t('prismlayout.reset_icon'), icon: 'image', na: true },
    { key: 'tools', label: t('prismlayout.tools'), icon: 'wrench', na: true },
    { key: 'datapacks', label: t('prismlayout.data_packs'), icon: 'package', when: () => idle() && !isHorizon,
      run: () => import('./browse.js').then((m) => m.downloadDialog(instance, 'datapack')).catch(fail) },
    { group: t('prismlayout.vortex_group') },
    { key: 'backup', label: t('prismlayout.back_up_world'), icon: 'hard-drive', when: (sel) => one(sel) && idle(),
      run: ([w]) => run(() => api.backup_world(instance.id, w.folder), t('instance_worlds.backed_up_title', { title: w.title })) },
    ...(isHorizon ? [] : [{ key: 'backup-instance', label: t('instance_worlds.back_up_instance'), icon: 'hard-drive', when: idle,
      run: () => run(() => api.backup_instance(instance.id), t('instance_worlds.instance_backed_up')) }]),
    { key: 'backups', label: t('prismlayout.backups'), icon: 'rotate-ccw', run: backups },
    { key: 'backups-folder', label: t('instance_worlds.open_backups_folder'), icon: 'folder', run: () => api.open_backups_folder(instance.id).catch(fail) },
    { key: 'move', label: t('prismlayout.move_to'), icon: 'arrow-left', run: (sel) => transfer(sel, 'move'), when: (sel) => sel.length > 0 && idle() },
  ];
  const bar = actionBar(items);
  const context = contextOf(items, list);
  const offGame = store.select((s) => s.games[instance.id]?.state, () => bar.update(list.selected()));
  load();
  return { el: actionPage([list.el, h('div', { class: 'pl-row-fields' }, status)], bar, 'worlds'), refresh: load, stop: offGame };
}

// VortexMC's backups (world and whole-instance), restore and delete, in a Prism dialog.
function backupsDialog(instance) {
  return new Promise((resolve) => {
    let changed = false;
    const body = h('div', { class: 'pl-stack' });
    const dlg = openDialog({ title: t('prismlayout.backups'), label: t('prismlayout.backups'), body, shape: 'wide',
      actions: [h('button', { class: 'pl-button', type: 'button', onclick: () => dlg.close() }, t('common.close'))] });
    const list = table({ key: (b) => b.id, label: t('prismlayout.backups'), multi: false, empty: t('prismlayout.no_backups'), onSelect: (sel) => bar.update(sel),
      columns: [
        { label: t('common.name'), cell: (b) => (b.kind === 'world' ? b.world || b.label : t('instance_backups.label_whole_instance', { label: b.label })) },
        { label: t('prismlayout.col_type'), cell: (b) => (b.kind === 'world' ? t('common.world') : t('common.instance')) },
        { label: t('prismlayout.col_created'), cell: (b) => when(b.created) },
        { label: t('prismlayout.col_size'), cell: (b) => size(b.size), cls: 'tnum' },
      ] });
    const reload = async () => { try { list.set(await api.list_backups(instance.id)); } catch (e) { fail(e); } };
    const bar = actionBar([
      { key: 'restore', label: t('common.restore'), icon: 'rotate-ccw', when: (sel) => sel.length === 1, run: async ([b]) => {
        try { const res = await track(() => api.restore_backup(instance.id, b.id)); if (!res) return; changed = true; toast.success(res.kind === 'instance' ? t('instance_backups.restored_as_a_new_instance_name', { name: res.name }) : t('instance_backups.restored_as_name', { name: res.name })); } catch (e) { fail(e); }
        reload();
      } },
      { key: 'delete', label: t('common.delete'), icon: 'trash-2', when: (sel) => sel.length === 1, run: async ([b]) => {
        if (!await confirmDialog({ title: t('instance_backups.delete_this_backup'), body: t('instance_backups.label_from_when_will_be_removed', { label: b.label || t('instance_backups.this_backup'), when: when(b.created) }), confirm: t('common.delete'), danger: true })) return;
        try { await api.delete_backup(instance.id, b.id); } catch (e) { fail(e); }
        reload();
      } },
    ]);
    body.append(actionPage([list.el], bar, 'backups'));
    dlg.el.dataset.plSize = 'backups';
    dlg.el.addEventListener('close', () => resolve(changed), { once: true });
    reload();
  });
}

export function serversPage(ctx) {
  const { instance } = ctx;
  let servers = [], results = {}, pinging = false;
  const running = () => isActive(gameState(instance));
  const name = field({ dataset: { key: 'server-name' }, disabled: true, maxlength: 64 });
  const address = field({ dataset: { key: 'server-address' }, disabled: true, maxlength: 255 });
  const resources = h('select', { class: 'input pl-field', disabled: true, title: t('prismlayout.not_available') },
    ...['prismlayout.res_ask', 'prismlayout.res_always', 'prismlayout.res_never'].map((k) => h('option', {}, t(k))));
  const ping = (s) => {
    const r = results[s.index];
    if (!r) return pinging ? t('prismlayout.pinging') : '';
    return r.ok ? t('prismlayout.ping_ms', { ms: r.latency_ms }) : t('prismlayout.ping_failed');
  };
  const list = table({ key: (s) => s.index, label: t('prismlayout.servers'), multi: false, empty: t('prismlayout.no_servers'),
    columns: [
      { label: t('prismlayout.col_icon'), cell: (s) => (results[s.index]?.favicon ? h('img', { class: 'pl-thumb', src: results[s.index].favicon, alt: '' }) : h('span', { class: 'pl-thumb' }, icon('server', 16))), cls: 'pl-col-img' },
      { label: t('common.name'), cell: (s) => s.name },
      { label: t('prismlayout.col_address'), cell: (s) => s.address },
      { label: t('prismlayout.col_version'), cell: (s) => results[s.index]?.version ?? '' },
      { label: t('prismlayout.col_players'), cell: (s) => (results[s.index]?.online != null ? `${results[s.index].online} / ${results[s.index].max}` : ''), cls: 'tnum' },
      { label: t('prismlayout.col_ping'), cell: ping, cls: 'tnum' },
    ],
    onSelect: (sel) => { bar.update(sel); fill(sel[0]); }, onActivate: (s) => { if (!running()) join([s]); }, onContext: (x, y) => context(x, y) });
  function fill(s) {
    name.disabled = address.disabled = !s || running();
    name.value = s?.name ?? ''; address.value = s?.address ?? '';
  }
  const draw = () => { const sel = list.selected().map((s) => s.index); list.set(servers); list.select(sel); };
  async function load() {
    try { servers = await api.list_servers(instance.id); } catch (e) { fail(e); servers = []; }
    results = {}; draw(); refresh();
  }
  async function refresh() {
    if (pinging || !servers.length) return;
    pinging = true; draw();
    try { Object.assign(results, await api.ping_servers(instance.id, null)); } catch (e) { fail(e); }
    pinging = false; draw();
  }
  // Prism saves the fields when you leave them.
  async function save() {
    const [s] = list.selected();
    if (!s || (name.value === s.name && address.value === s.address)) return;
    if (!address.value.trim()) { toast.error(t('prismlayout.address_required')); address.value = s.address; return; }
    try { servers = await api.update_server(instance.id, s.index, name.value.trim(), address.value.trim()); draw(); } catch (e) { fail(e); fill(s); }
  }
  name.addEventListener('change', save);
  address.addEventListener('change', save);
  const join = ([s]) => launch(instance.id, false, { kind: 'server', index: s.index });
  const items = [
    { key: 'add', label: t('prismlayout.add'), icon: 'plus', when: () => !running(), run: async () => {
      try { servers = await api.add_server(instance.id, t('prismlayout.new_server'), 'localhost'); draw(); list.select([servers[servers.length - 1].index]); name.focus(); name.select(); } catch (e) { fail(e); }
    } },
    { key: 'remove', label: t('prismlayout.remove'), icon: 'trash-2', when: (sel) => sel.length === 1 && !running(), run: async ([s]) => {
      if (!await confirmDialog({ title: t('common.remove_name', { name: s.name || s.address }), body: t('instance_servers.it_is_taken_out_of_this'), confirm: t('common.remove'), danger: true })) return;
      try { servers = await api.remove_server(instance.id, s.index); results = {}; draw(); fill(null); } catch (e) { fail(e); }
    } },
    { key: 'join', label: t('prismlayout.join'), icon: 'play', run: join, when: (sel) => sel.length === 1 && !running() },
    { separator: true },
    { key: 'refresh', label: t('prismlayout.refresh'), icon: 'refresh-cw', run: () => { results = {}; refresh(); } },
  ];
  const bar = actionBar(items);
  const context = contextOf(items, list);
  const offGame = store.select((s) => s.games[instance.id]?.state, () => { bar.update(list.selected()); fill(list.selected()[0]); });
  load();
  const form = h('div', { class: 'pl-form' }, formRow(t('prismlayout.name_label'), name, { id: 'pl-server-name' }), formRow(t('prismlayout.address_label'), address, { id: 'pl-server-address' }),
    formRow(t('prismlayout.resources_label'), resources, { na: true, id: 'pl-server-res' }));
  return { el: actionPage([list.el, form], bar, 'servers'), refresh: load, stop: offGame };
}
