// One instance's packs: resource packs and shader packs, in tabs. The tabs share one loaded view and one set of actions.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { banner, skeletonLines } from '../components/ui.js';
import { tabs } from '../components/controls.js';
import { errorState, emptyState } from '../components/states.js';
import { gameState, instanceLabel, isActive } from '../components/play.js';
import { skyline } from '../components/skyline.js';
import { toast } from '../components/toast.js';
import { waitTask } from '../components/waittask.js';
import { announce } from '../components/live.js';
import { loadingGate } from '../motion.js';
import { versionsDialog } from './discover/versions.js';
import { readBase64 } from './instance/horizon_mods.js';
import { resourceTab } from './packs/resource.js';
import { shaderTab } from './packs/shader.js';
import { t } from '../i18n.js';

const MAX_DROP = 128 * 1024 * 1024;   // the bridge's limit; the file picker has none of this
const KIND = { resource: 'resourcepack', shader: 'shader' };

export default async function mount(host, { query }) {
  let instance;
  try { instance = await api.get_instance(query.id ?? ''); } catch (e) {
    host.append(emptyState({ iconName: 'box', tone: 'danger', title: t('instance.instance_not_found'), body: e.message, action: h('a', { class: 'btn btn-primary', href: '#/instances' }, t('instance.all_instances')) }));
    return undefined;
  }
  document.getElementById('page-title').textContent = t('packs.page_title', { name: instance.name });
  const st = { view: null, tab: query.tab === 'shader' ? 'shader' : 'resource', updates: new Map(), checked: false, busy: false };
  const panel = h('div', { id: 'packs-panel', class: 'stack' });
  const fail = (e) => toast.error(e.message);
  const running = () => isActive(gameState(instance));
  const canEdit = () => !st.busy && !running();

  async function load() {
    const gate = loadingGate({ show: () => { if (!st.view) panel.replaceChildren(skeletonLines(4)); } });
    gate.start();
    let view;
    try { view = await api.packs_view(instance.id); } catch (e) { gate.cancel(); panel.replaceChildren(errorState(e, load)); return; }
    await gate.finish();
    st.view = view;
    draw();
    if (!st.checked) checkUpdates();
  }

  async function checkUpdates() {
    st.checked = true;
    if (![...st.view.resource, ...st.view.shader].some((p) => p.tracked)) return;
    try {
      const res = await api.check_pack_updates(instance.id);
      st.updates = new Map(res.updates.map((u) => [u.path, u]));
      if (res.failed.length) toast.error(t('packs.check_failed', { count: res.failed.length, message: res.failed[0].message }));
      draw();
    } catch { /* an update check that fails only costs the button */ }
  }

  const act = async (fn) => { st.busy = true; draw(); try { await fn(); } catch (e) { fail(e); } st.busy = false; await load(); };
  const undo = (id) => act(async () => { await api.undo_pack_change(instance.id, id); st.updates = new Map(); st.checked = false; toast.info(t('instance_mods.change_undone')); });
  const undoToast = (message, id) => toast.success(message, { label: t('common.undo'), onclick: () => undo(id) });
  const task = async (start, done) => {
    st.busy = true; draw();
    try {
      const { state, error, result } = await waitTask((await start()).id);
      if (state === 'error') toast.error(error || t('common.that_did_not_work'));
      if (state === 'done') { st.updates = new Map(); st.checked = false; done?.(result); }
    } catch (e) { fail(e); }
    st.busy = false;
    await load();
  };

  const actions = {
    toggle: (p, on) => act(() => api.set_pack_enabled(instance.id, p.id, on)),
    remove: (p) => act(async () => undoToast(t('packs.removed', { title: p.title }), await api.remove_pack(instance.id, p.id))),
    update: (p) => task(() => api.update_packs(instance.id, [p.id]), (r) => r?.change_id && undoToast(t('packs.updated', { title: p.title }), r.change_id)),
    updateAll: () => task(() => api.update_packs(instance.id, []), (r) => {
      if (r?.change_id) undoToast(t('packs.updated_all', { count: r.updated }), r.change_id);
      if (r?.skipped?.length) toast.error(t('packs.skipped', { count: r.skipped.length, message: r.skipped[0].reason }));
    }),
    versions: (p, kind) => versionsDialog({ hit: { title: p.title, source: p.source, id: p.project_id, kind }, mc: st.view.mc_version, loader: st.view.loader,
      canInstall: true, target: instance.name, action: t('common.switch'), current: p.version_id,
      onInstall: (v) => task(() => api.switch_pack_version(instance.id, p.id, v.id, !v.compatible), (r) => r?.change_id && undoToast(t('instance_mods.title_is_now_number', { title: p.title, number: v.number || v.name }), r.change_id)) }),
    undo,
    // A new order is shown at once; a refusal puts the real list back.
    reorder: async (ids, moved, position) => {
      const byId = new Map(st.view.resource.map((r) => [r.id, r]));
      st.view.resource = [...ids.map((id) => byId.get(id)), ...st.view.resource.filter((r) => !r.enabled)];
      draw();
      announce(t('packs.moved', { title: moved.title, position, total: ids.length }));
      try { await api.reorder_packs(instance.id, ids); } catch (e) { fail(e); await load(); }
    },
    setActive: (id) => act(() => api.set_active_shader(instance.id, id)),
    engine: () => task(() => api.install_shader_engine(instance.id), () => toast.success(t('packs.engine_added'))),
    preset: { save: (name) => act(() => api.save_shader_preset(instance.id, name)),
      apply: (p) => act(async () => { await api.apply_shader_preset(instance.id, p.id); toast.success(t('packs.preset_applied', { name: p.name }), { label: t('common.undo'), onclick: () => actions.preset.restore() }); }),
      restore: () => act(() => api.restore_shader_preset(instance.id)),
      remove: (p) => act(() => api.delete_shader_preset(instance.id, p.id)) },
  };

  const added = (info, kind) => {
    if (!info) return;
    const turnOn = kind === 'shader' ? () => actions.setActive(info.id) : () => actions.toggle({ id: info.id }, true);
    toast.success(t('packs.added', { title: info.title }), st.view.engine.engine || kind !== 'shader' ? { label: kind === 'shader' ? t('packs.use') : t('packs.turn_on'), onclick: turnOn } : undefined);
  };
  const addFile = () => { const kind = KIND[st.tab]; act(async () => added(await api.add_pack_file(instance.id, kind), kind)); };
  const takeFiles = async (files) => {
    const kind = KIND[st.tab];
    for (const file of files) {
      if (file.size > MAX_DROP) { toast.error(t('packs.drop_too_large', { name: file.name })); continue; }
      try { added(await api.add_pack_dropped(instance.id, kind, file.name, await readBase64(file)), kind); } catch (e) { fail(e); }
    }
    load();
  };

  let counts = () => {};
  const page = { instance, st, actions, canEdit, addFile, running, reload: load };
  const resource = resourceTab(page);
  const shader = shaderTab(page);
  function draw() {
    if (!st.view) return;
    const tab = st.tab === 'shader' ? shader : resource;
    tab.draw();
    if (panel.firstChild !== tab.el) panel.replaceChildren(tab.el);
    counts();
    note.hidden = !running();
  }
  const note = banner({ kind: 'info', body: t('packs.stop_game') });
  note.hidden = true;
  const onTab = (id) => { st.tab = id; draw(); };
  const isFiles = (e) => [...(e.dataTransfer?.types ?? [])].includes('Files');   // i18n-ok
  panel.addEventListener('dragover', (e) => { if (isFiles(e) && canEdit()) { e.preventDefault(); panel.classList.add('is-drop'); } });
  panel.addEventListener('dragleave', (e) => { if (!panel.contains(e.relatedTarget)) panel.classList.remove('is-drop'); });
  panel.addEventListener('drop', (e) => { panel.classList.remove('is-drop'); if (isFiles(e) && canEdit()) { e.preventDefault(); takeFiles([...e.dataTransfer.files]); } });
  const unwatch = store.select((s) => s.games[instance.id]?.state, () => { if (panel.isConnected) draw(); });

  const nav = tabs({ name: 'packs', label: t('packs.sections'), items: [['resource', t('packs.resource_packs')], ['shader', t('packs.shader_packs')]], value: st.tab, panel, onChange: onTab });
  counts = () => { nav.setCount('resource', st.view.resource.length); nav.setCount('shader', st.view.shader.length); };
  host.append(h('div', { class: 'packs' },
    h('a', { class: 'disc-target packs-back', href: `#/instance?id=${encodeURIComponent(instance.id)}`, 'aria-label': t('packs.back_to', { name: instance.name }) }, h('span', { class: 'disc-target-art' }, skyline(instance.id)),
      h('span', { class: 'disc-target-text' }, h('strong', { class: 'disc-target-name' }, instance.name), h('span', { class: 'dim disc-target-sub' }, instanceLabel(instance))), icon('arrow-left')),
    note, nav, panel));
  await load();
  return () => { unwatch(); resource.stop(); shader.stop(); };
}
