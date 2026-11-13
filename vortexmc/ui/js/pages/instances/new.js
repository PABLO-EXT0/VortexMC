// "New instance" dialog.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { openDialog } from '../../components/dialog.js';
import { choiceCards, segmented, select, slider } from '../../components/controls.js';
import { LOADER_OPTIONS, drawBuilds, loaderName } from '../../components/loaderpicker.js';
import { toast } from '../../components/toast.js';
import { progressBar, setButtonState, setProgress } from '../../components/ui.js';
import { inlineError } from '../../components/states.js';
import { store } from '../../store.js';
import { waitTask } from '../../components/waittask.js';
import { fastPanel } from './fast.js';
import { t as tr } from '../../i18n.js';

const KINDS = [['release', tr('instances_new.releases')], ['snapshot', tr('instances_new.snapshots')], ['old', tr('instances_new.old')]];
const inKind = (v, kind) => (kind === 'old' ? v.type.startsWith('old') : v.type === kind);

// host: draw the same form into this element (a layout's page) instead of a dialog; onCreated(instance): where to go after it is made.
export function newInstanceDialog({ host = null, onCreated = (made) => { location.hash = `#/instance?id=${encodeURIComponent(made.id)}`; } } = {}) {
  let versions = null;
  let kind = 'release';
  let memory = 4096;
  const name = h('input', { class: 'input', type: 'text', maxlength: 64, placeholder: tr('instances_new.uses_the_version_if_left_empty'), 'aria-label': tr('common.instance_name') });
  const kindHost = h('div', {});
  const versionHost = h('div', { class: 'skeleton dialog-sk' });
  const buildHost = h('div', { hidden: true });
  const status = h('p', { class: 'dim' });
  const create = h('button', { class: 'btn btn-primary', type: 'button', disabled: true }, tr('instances_new.create'));
  let picked = null;
  let type = 'vanilla';
  let loader = '';
  let games = null;  // Minecraft versions the chosen loader supports; null while loading
  let build = '';
  let seq = 0;

  const fast = fastPanel();
  let fastOk = false;
  const sync = () => { create.disabled = type !== 'horizon' && (!picked || (loader && !build) || (type === 'fast' && !fastOk)); };
  const loadFast = () => { if (type === 'fast' && picked) fast.load(picked, (ok) => { fastOk = ok; sync(); }); };
  const loadBuilds = () => {
    const mine = ++seq;
    build = '';
    buildHost.hidden = !loader || !picked;
    if (!loader || !picked) { sync(); return; }
    loadFast();
    drawBuilds(buildHost, { loader, mc: picked, onChange: (v) => { build = v; sync(); }, isCurrent: () => mine === seq });
  };
  const drawVersions = () => {
    const rows = versions.versions.filter((v) => inKind(v, kind) && (!loader || games?.has(v.id)));
    picked = rows[0]?.id ?? null;
    versionHost.className = '';
    versionHost.replaceChildren(rows.length
      ? select({ name: 'version', label: tr('common.minecraft_version'), options: rows.map((v) => [v.id, v.id]), value: picked, onChange: (v) => { picked = v; loadBuilds(); } })
      : h('p', { class: 'dim' }, loader ? tr('instances_new.no_loadername_support_for_this_kind', { loaderName: loaderName(loader) }) : tr('instances_new.no_versions_of_this_kind')));
    loadBuilds();
  };
  const drawKinds = () => kindHost.replaceChildren(segmented({ name: 'kind', label: tr('instances_new.version_kind'), options: KINDS, value: kind,
    onChange: (k) => { kind = k; if (versions) drawVersions(); } }));

  const load = async () => {
    status.textContent = '';
    try {
      versions = await api.list_versions(false);
      if (versions.stale) status.textContent = tr('instances_new.could_not_reach_mojang_showing_the');
      if (loader && !games) await setLoader(loader); else drawVersions();
    } catch (e) {
      versionHost.className = '';
      versionHost.replaceChildren(inlineError(e, load));
    }
  };
  const setLoader = async (l) => {
    loader = l;
    games = null;
    if (!versions) return;
    if (!l) { drawVersions(); return; }
    const mine = loader;
    versionHost.className = 'skeleton dialog-sk';
    versionHost.replaceChildren();
    create.disabled = true;
    try {
      const res = await api.list_loader_games(l, false);
      if (loader !== mine) return;
      games = new Set(res.versions);
      drawVersions();
    } catch (e) {
      if (loader !== mine) return;
      versionHost.className = '';
      versionHost.replaceChildren(inlineError(e, () => setLoader(l)));
    }
  };

  const loaderField = h('div', { class: 'field' }, h('label', {}, tr('common.mod_loader')), segmented({ name: 'loader', label: tr('common.mod_loader'), options: LOADER_OPTIONS, value: loader, onChange: setLoader }));
  const memoryField = h('div', { class: 'field' }, h('label', {}, tr('common.memory')), slider({ name: 'memory', label: tr('common.memory'), min: 1, max: 16, step: 0.5, value: memory / 1024, unit: ' GB', onCommit: (v) => { memory = v * 1024; } }));
  const bar = progressBar(null);
  bar.hidden = true;
  const progressText = h('p', { class: 'dim', role: 'status' });
  const vanillaFields = h('div', { class: 'stack' },
    loaderField,
    h('div', { class: 'field' }, h('label', {}, tr('common.version')), kindHost, versionHost, buildHost),
    memoryField,
    status,
    fast.el, bar, progressText,
    h('p', { class: 'dim' }, tr('instances_new.game_files_come_straight_from_mojang')));
  let channel = 'nightly';
  const horizonFields = h('div', { class: 'stack', hidden: true },
    h('p', { class: 'dim' }, tr('instances_new.a_native_rust_version_of_minecraft')),
    h('div', { class: 'field' }, h('label', {}, tr('channel.choose')), choiceCards({ name: 'channel', label: tr('channel.choose'), value: channel, onChange: (c) => { channel = c; },
      options: [['nightly', tr('channel.nightly'), tr('channel.nightly_text')], ['native', tr('channel.native'), tr('channel.native_text')]] })),
    h('p', { class: 'dim' }, tr('channel.fixed')));
  const pickLoader = (id) => { const radio = loaderField.querySelector(`input[value="${id}"]`); if (radio) radio.checked = true; };
  const setType = (t) => {
    const was = type;
    type = t;
    vanillaFields.hidden = t === 'horizon';
    horizonFields.hidden = t !== 'horizon';
    loaderField.hidden = memoryField.hidden = t === 'fast';
    fast.show(t === 'fast');
    name.placeholder = t === 'vanilla' ? tr('instances_new.uses_the_version_if_left_empty') : t === 'fast' ? tr('instances_new.uses_the_version_and_fast') : tr('common.horizon');
    if (t === 'fast') { pickLoader('fabric'); setLoader('fabric'); fastOk = false; }
    else if (was === 'fast') { pickLoader(''); setLoader(''); }
    sync();
  };
  const bodyParts = [
      h('div', { class: 'field' }, h('label', {}, tr('common.name')), name),
      h('div', { class: 'field' }, h('label', {}, tr('instances_new.type')), choiceCards({ name: 'type', label: tr('instances_new.instance_type'), value: type, onChange: setType,
        options: [['vanilla', tr('common.minecraft'), tr('instances_new.type_vanilla_text'), 'box'], ['fast', tr('instances_new.fast'), tr('instances_new.type_fast_text'), 'zap'], ['horizon', tr('common.horizon'), tr('instances_new.type_horizon_text'), 'sparkles']] })),
      vanillaFields, horizonFields,
  ];
  let dlg;
  if (host) {
    dlg = { close: () => {} };
    host.append(h('div', { class: 'dialog-body' }, bodyParts), h('div', { class: 'row dialog-actions' }, create));
  } else {
    dlg = openDialog({ title: tr('common.new_instance'), shape: 'wide', body: bodyParts,
      actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, tr('common.cancel')), create] });
  }
  const follow = async (task) => {
    bar.hidden = false;
    const off = store.select((x) => x.tasks[task.id], () => { const t = store.get().tasks[task.id]; if (t) { setProgress(bar, t.state === 'running' ? t.progress : null); progressText.textContent = t.message ?? ''; } });
    const res = await waitTask(task.id);
    off();
    return res;
  };
  create.addEventListener('click', async () => {
    create.disabled = true;
    setButtonState(create, 'busy');
    try {
      let made;
      if (type === 'fast') {
        const v = fast.values();
        const res = await api.create_fast_instance({ name: name.value.trim(), mc_version: picked, loader_version: build, mods: v.mods, tune: v.tune });
        made = res.instance;
        const { state, error } = await follow(res.task);
        if (state === 'error') toast.error(tr('instances_new.name_was_created_but_the_mods', { name: made.name, error: error || tr('instances_new.unknown_error') }));
      } else {
        const spec = type === 'horizon' ? { type, name: name.value.trim(), channel }
          : { name: name.value.trim(), mc_version: picked, memory_mb: memory, loader, loader_version: build };
        made = await api.create_instance(spec);
      }
      dlg.close();
      onCreated(made);
    } catch (e) {
      toast.error(e.message);
      bar.hidden = true;
      setButtonState(create, 'idle');
      sync();
    }
  });
  drawKinds();
  load();
}
