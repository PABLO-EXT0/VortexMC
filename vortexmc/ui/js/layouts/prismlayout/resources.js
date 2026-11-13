// Prism's Mods, Resource packs and Shader packs pages (ExternalResourcesPage): a table with an Enable column, a search
// box and "N installed, N enabled" under it, and the actions toolbar on the right in Prism's order. VortexMC's extra
// actions (pack order, shader presets, undo) come after a "VortexMC" heading. Same bridge calls as pages/instance/mods.js
// and pages/packs.js.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { openDialog } from '../../components/dialog.js';
import { openMenu } from '../../components/menu.js';
import { askName } from '../../components/name_dialog.js';
import { gameState, isActive } from '../../components/play.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { t } from '../../i18n.js';
import { actionBar, actionPage, size, table } from './kit.js';

const MAX_DROP = 128 * 1024 * 1024;   // the bridge's limit (pages/packs.js)
const KINDS = {
  mod: { list: (v) => v.mods, id: (r) => r.path, empty: 'prismlayout.no_mods', download: 'prismlayout.download_mods', label: 'common.mods' },
  resourcepack: { list: (v) => v.resource, id: (r) => r.id, empty: 'prismlayout.no_resourcepacks', download: 'prismlayout.download_resourcepacks', label: 'packs.resource_packs', bridge: 'resourcepack' },
  shader: { list: (v) => v.shader, id: (r) => r.id, empty: 'prismlayout.no_shaders', download: 'prismlayout.download_shaders', label: 'packs.shader_packs', bridge: 'shader' },
};
const thumbs = new Map();

function thumb(instance, p) {
  const box = h('span', { class: 'pl-thumb', 'aria-hidden': 'true' }, icon('image', 16));
  if (!p.icon) return box;
  const k = `${instance.id}|${p.id}|${p.size}`;
  const show = (url) => { if (url) box.replaceChildren(h('img', { src: url, alt: '' })); };
  if (thumbs.has(k)) show(thumbs.get(k));
  else api.pack_thumbnail(instance.id, p.id).then((url) => { thumbs.set(k, url); show(url); }, () => thumbs.set(k, null));
  return box;
}

export function resourcePage(ctx, kind) {
  const { instance } = ctx;
  const K = KINDS[kind];
  const isMods = kind === 'mod';
  let view = null, query = '', updates = new Map(), busy = false;
  const running = () => isActive(gameState(instance));
  const fail = (e) => toast.error(e.message);
  const rows = () => (view ? K.list(view) ?? [] : []);
  const on = (r) => (kind === 'shader' ? Boolean(r.active) : Boolean(r.enabled));
  const status = h('span', { class: 'pl-note', role: 'status' });
  const busyNote = h('span', { class: 'pl-note', role: 'status' });

  const enableBox = (r) => h('input', { type: 'checkbox', checked: on(r), disabled: busy || running(), 'aria-label': t('prismlayout.enable_name', { name: r.title }),
    onchange: (e) => setOn([r], e.target.checked) });
  const versionCell = (r) => { const u = updates.get(K.id(r)); return u ? h('span', {}, r.version ?? '', h('span', { class: 'pl-update' }, ` ${t('prismlayout.update_to', { version: u.version })}`)) : r.version ?? ''; };
  const nameCell = (r) => {
    const trouble = r.damaged || r.problem || r.problems?.length;
    return h('span', { class: 'pl-namecell', title: trouble ? [r.problem, ...(r.problems ?? []).map((p) => p.message ?? p)].filter(Boolean).join('\n') || t('prismlayout.has_problems') : null },
      trouble ? icon('triangle-alert', 16) : null, r.title ?? r.file);
  };
  const provider = (r) => r.prov?.source_name ?? (r.source === 'manual' || !r.source ? t('prismlayout.provider_none') : r.source);
  const columns = [
    { label: kind === 'shader' ? t('prismlayout.col_active') : t('prismlayout.col_enable'), cell: enableBox, cls: 'pl-col-check' },
    ...(isMods ? [] : [{ label: t('prismlayout.col_image'), cell: (r) => thumb(instance, r), cls: 'pl-col-img' }]),
    { label: t('common.name'), cell: nameCell },
    { label: t('prismlayout.version'), cell: versionCell },
    { label: t('prismlayout.col_provider'), cell: provider },
    { label: t('prismlayout.col_size'), cell: (r) => size(r.size), cls: 'tnum' },
  ];
  const list = table({ columns, key: K.id, label: t(K.label), empty: t(K.empty),
    onSelect: (sel) => bar.update(sel), onActivate: (r) => setOn([r], !on(r)), onContext: (x, y) => openMenu({ at: { x, y }, items: menuItems(), search: false, label: t('menu.actions') }) });
  const search = h('input', { class: 'input pl-field pl-grow', type: 'search', placeholder: t('prismlayout.search'), 'aria-label': t('prismlayout.search'), dataset: { key: `${kind}-search` },
    oninput: (e) => { query = e.target.value.trim().toLowerCase(); draw(); } });

  function draw() {
    const all = rows();
    list.set(query ? all.filter((r) => `${r.title} ${r.file}`.toLowerCase().includes(query)) : all);
    status.textContent = t('prismlayout.installed_enabled', { installed: all.length, enabled: all.filter(on).length });
    busyNote.textContent = busy ? t('prismlayout.working') : '';
    bar.update(list.selected());
  }
  async function load() {
    try { view = isMods ? await api.list_mods(instance.id) : await api.packs_view(instance.id); } catch (e) { fail(e); view = null; }
    draw();
  }
  const act = async (fn) => { busy = true; draw(); try { await fn(); } catch (e) { fail(e); } busy = false; await load(); ctx.issues?.reload(); };
  const undoable = (message, changeId) => changeId && toast.success(message, { label: t('common.undo'), onclick: () => act(() => (isMods ? api.undo_mod_change : api.undo_pack_change)(instance.id, changeId)) });
  const runTask = async (start) => {
    busy = true; draw();
    try {
      const { state, error, result } = await waitTask((await start()).id);
      if (state === 'error') toast.error(error || t('common.that_did_not_work'));
      return state === 'done' ? (result ?? {}) : null;
    } catch (e) { fail(e); return null; } finally { busy = false; updates = new Map(); await load(); }
  };

  const setOn = (sel, value) => act(async () => {
    if (kind === 'shader') await api.set_active_shader(instance.id, value ? sel[0].id : '');
    else for (const r of sel) await (isMods ? api.set_mod_enabled(instance.id, r.path, value) : api.set_pack_enabled(instance.id, r.id, value));
  });
  const remove = (sel) => act(async () => {
    let last = null;
    for (const r of sel) last = await (isMods ? api.remove_mod(instance.id, r.path) : api.remove_pack(instance.id, r.id));
    undoable(sel.length === 1 ? t('instance_mods.removed_title', { title: sel[0].title }) : t('prismlayout.removed_count', { count: sel.length }), last?.change_id ?? last);
  });
  async function checkUpdates(sel) {
    busy = true; draw();
    let res;
    try { res = await (isMods ? api.check_mod_updates(instance.id) : api.check_pack_updates(instance.id)); } catch (e) { busy = false; draw(); fail(e); return; }
    busy = false;
    const wanted = new Set(sel.map(K.id));
    const found = res.updates.filter((u) => (isMods || u.kind === K.bridge) && (!wanted.size || wanted.has(u.path)));
    updates = new Map(found.map((u) => [u.path, u]));
    draw();
    if (res.failed?.length) toast.error(t('mods.could_not_check', { count: res.failed.length, message: res.failed[0].message ?? res.failed[0].reason ?? '' }));
    if (!found.length) { toast.success(t('prismlayout.no_updates')); return; }
    const picked = await updateDialog(found);
    if (!picked?.length) return;
    const result = await runTask(() => (isMods ? api.update_mods(instance.id, picked) : api.update_packs(instance.id, picked)));
    if (result) undoable(t('prismlayout.updated_count', { count: picked.length }), result.change_id ?? (isMods ? view?.history?.[0]?.id : null));
  }
  async function changeVersion([r]) {
    const { versionsDialog } = await import('../../pages/discover/versions.js');
    versionsDialog({ hit: { title: r.title, source: r.source, id: r.project_id, kind }, mc: view.mc_version, loader: view.loader, canInstall: true, target: instance.name,
      action: t('common.switch'), current: r.version_id, onInstall: async (v) => {
        const res = await runTask(() => (isMods ? api.switch_mod_version(instance.id, r.path, v.id, !v.compatible) : api.switch_pack_version(instance.id, r.id, v.id, !v.compatible)));
        if (res) undoable(t('instance_mods.title_is_now_number', { title: r.title, number: v.number || v.name }), res.change_id ?? (isMods ? view?.history?.[0]?.id : null));
      } });
  }
  const added = (info) => info && toast.success(t('packs.added', { title: info.title }));
  const download = () => import('./browse.js').then((m) => m.downloadDialog(instance, kind)).then((did) => { if (did) load(); }).catch(fail);
  const tracked = (sel) => sel.length === 1 && Boolean(sel[0].project_id) && sel[0].source !== 'manual';
  const idle = () => !busy && !running();
  const some = (sel) => sel.length > 0 && idle();
  const reorder = (sel, step) => act(async () => {
    const order = view.resource.filter((r) => r.enabled).map((r) => r.id);
    const at = order.indexOf(sel[0].id);
    const to = at + step;
    if (at < 0 || to < 0 || to >= order.length) return;
    order.splice(to, 0, order.splice(at, 1)[0]);
    await api.reorder_packs(instance.id, order);
  });
  const presetItems = () => [
    ...(view?.presets ?? []).map((p) => ({ label: p.name, icon: 'sparkles', onSelect: () => act(() => api.apply_shader_preset(instance.id, p.id)) })),
    ...(view?.presets?.length ? [{ separator: true }] : []),
    { label: t('prismlayout.preset_save'), icon: 'plus', onSelect: async () => { const name = await askName({ title: t('prismlayout.preset_save'), confirm: t('common.save') }); if (name) act(() => api.save_shader_preset(instance.id, name)); } },
    { label: t('prismlayout.preset_restore'), icon: 'rotate-ccw', disabled: !view?.previous, onSelect: () => act(() => api.restore_shader_preset(instance.id)) },
    ...(view?.presets ?? []).map((p) => ({ label: t('prismlayout.preset_delete', { name: p.name }), icon: 'trash-2', danger: true, onSelect: () => act(() => api.delete_shader_preset(instance.id, p.id)) })),
  ];
  const history = () => (isMods ? view?.history : view?.history) ?? [];
  const items = [
    { key: 'download', label: t(K.download), icon: 'download', run: download, when: () => !running() && (!isMods || Boolean(instance.loader)) },
    { key: 'update', label: t('prismlayout.check_updates'), icon: 'refresh-cw', run: (sel) => checkUpdates(sel), when: idle },
    { key: 'change-version', label: t('prismlayout.change_version'), icon: 'layers', run: changeVersion, when: (sel) => tracked(sel) && idle() },
    ...(isMods ? [{ key: 'lock', label: t('prismlayout.lock_updates'), icon: 'lock', na: true }, { key: 'unlock', label: t('prismlayout.unlock_updates'), icon: 'lock', na: true }] : []),
    { key: 'add-file', label: t('prismlayout.add_file'), icon: 'plus', na: isMods, run: () => act(async () => added(await api.add_pack_file(instance.id, K.bridge))), when: idle },
    { separator: true },
    { key: 'remove', label: t('prismlayout.remove'), icon: 'trash-2', run: remove, when: some },
    ...(kind === 'shader'
      ? [{ key: 'enable', label: t('prismlayout.use_shader'), icon: 'check', run: (sel) => setOn(sel, true), when: (sel) => sel.length === 1 && idle() && !on(sel[0]) },
        { key: 'disable', label: t('prismlayout.no_shader'), icon: 'square', run: (sel) => setOn(sel, false), when: () => idle() && rows().some(on) }]
      : [{ key: 'enable', label: t('prismlayout.enable'), icon: 'check', run: (sel) => setOn(sel, true), when: (sel) => some(sel) && sel.some((r) => !on(r)) },
        { key: 'disable', label: t('prismlayout.disable'), icon: 'square', run: (sel) => setOn(sel, false), when: (sel) => some(sel) && sel.some(on) }]),
    { separator: true },
    { key: 'homepage', label: t('prismlayout.view_homepage'), icon: 'external-link', na: true },
    ...(isMods ? [{ key: 'export-list', label: t('prismlayout.export_list'), icon: 'upload', na: true }] : []),
    { key: 'folder', label: t('prismlayout.view_folder'), icon: 'folder', run: () => api.open_instance_folder(instance.id).catch(fail) },
    ...(isMods ? [{ key: 'configs', label: t('prismlayout.view_configs'), icon: 'folder', na: true }] : []),
    { group: t('prismlayout.vortex_group') },
    ...(kind === 'resourcepack' ? [
      { key: 'move-up', label: t('prismlayout.move_up'), icon: 'chevron-up', run: (sel) => reorder(sel, -1), when: (sel) => sel.length === 1 && on(sel[0]) && idle() },
      { key: 'move-down', label: t('prismlayout.move_down'), icon: 'chevron-down', run: (sel) => reorder(sel, 1), when: (sel) => sel.length === 1 && on(sel[0]) && idle() }] : []),
    ...(kind === 'shader' ? [
      { key: 'presets', label: t('prismlayout.shader_presets'), icon: 'sparkles', menu: presetItems },
      { key: 'engine', label: t('prismlayout.install_engine'), icon: 'download', when: () => idle() && view?.engine?.state === 'missing' && view?.engine?.offer === 'iris',
        run: () => runTask(() => api.install_shader_engine(instance.id)) }] : []),
    { key: 'undo', label: t('prismlayout.undo_last'), icon: 'rotate-ccw', when: () => idle() && history().length > 0,
      run: () => act(() => (isMods ? api.undo_mod_change : api.undo_pack_change)(instance.id, history()[0].id)) },
  ];
  const bar = actionBar(items);
  const menuItems = () => items.filter((it) => !it.separator && !it.group && !it.menu && !it.na)
    .map((it) => ({ label: it.label, icon: it.icon, disabled: it.when ? !it.when(list.selected()) : false, onSelect: () => it.run(list.selected()) }));

  // Files dropped on a pack list are added, as in Prism.
  if (!isMods) {
    list.el.addEventListener('dragover', (e) => { if (e.dataTransfer?.types.includes('Files'))   // i18n-ok: a drag type
      { e.preventDefault(); list.el.classList.add('is-drop'); } });
    list.el.addEventListener('dragleave', () => list.el.classList.remove('is-drop'));
    list.el.addEventListener('drop', async (e) => {
      e.preventDefault(); list.el.classList.remove('is-drop');
      const { readBase64 } = await import('../../pages/instance/horizon_mods.js');
      await act(async () => {
        for (const file of e.dataTransfer.files) {
          if (file.size > MAX_DROP) { toast.error(t('packs.drop_too_large', { name: file.name })); continue; }
          added(await api.add_pack_dropped(instance.id, K.bridge, file.name, await readBase64(file)));
        }
      });
    });
  }
  const offGame = store.select((s) => s.games[instance.id]?.state, draw);
  load();
  const el = actionPage([list.el, h('div', { class: 'pl-row-fields' }, search, busyNote, status)], bar, kind);
  return { el, refresh: load, stop: offGame };
}

// Prism's ResourceUpdateDialog: the updates found, each with a box; OK updates the checked ones. Resolves with their ids.
function updateDialog(found) {
  return new Promise((resolve) => {
    let answer = null;
    const boxes = found.map((u) => h('input', { type: 'checkbox', checked: true, value: u.path }));
    const dlg = openDialog({ title: t('prismlayout.confirm_updates'), label: t('prismlayout.confirm_updates'),
      body: h('div', { class: 'pl-stack' }, h('p', {}, t('prismlayout.confirm_updates_text')),
        h('ul', { class: 'pl-review' }, found.map((u, i) => h('li', {}, h('label', { class: 'pl-check' }, boxes[i],
          h('span', {}, h('strong', {}, u.title), h('span', { class: 'pl-note' }, ` ${t('prismlayout.from_to', { from: u.current ?? '', to: u.version })}`))))))),
      actions: [h('button', { class: 'pl-button pl-default', type: 'button', dataset: { key: 'updates-ok' }, onclick: () => { answer = boxes.filter((b) => b.checked).map((b) => b.value); dlg.close(); } }, t('prismlayout.ok')),
        h('button', { class: 'pl-button', type: 'button', onclick: () => dlg.close() }, t('common.cancel'))] });
    dlg.el.addEventListener('close', () => resolve(answer), { once: true });
  });
}
