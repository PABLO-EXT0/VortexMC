// The Horizon instance's Mods tab: .hmod, .hnmod, .hpack and .hshader files, on/off, drop to add, and the build panel.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { banner, badge } from '../../components/ui.js';
import { toggle } from '../../components/controls.js';
import { emptyState, errorState } from '../../components/states.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { preparePanel } from './horizon_prepare.js';
import { convertInstance, convertLabel } from './horizon_convert.js';

const KIND = { native: 'horizon_native.kind_native', content: 'horizon_native.kind_content', pack: 'horizon_native.kind_pack', shader: 'horizon_native.kind_shader' };
const SOURCE = { registry: 'horizon_native.from_registry', local: 'horizon_native.from_file' };
const MOD_FILE = /\.(hmod|hnmod|hpack|hshader)$/i;

function readBase64(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(',')[1] ?? '');
    reader.onerror = () => reject(new Error(t('horizon_native.read_failed')));
    reader.readAsDataURL(file);
  });
}

// Nightly plays unmodified: there is nothing to manage, so the tab says why and shows the way across.
function nightlyNote(instance) {
  return emptyState({ iconName: 'lock', title: t('channel.mods_off_title'), body: t('channel.mods_off_body'),
    action: h('button', { class: 'btn btn-primary', type: 'button', onclick: () => convertInstance(instance) }, icon('copy'), convertLabel(instance)) });
}

export function horizonMods(instance) {
  if (instance.horizon_channel !== 'native') return { el: nightlyNote(instance), stop: () => {}, reload: () => {} };
  const list = h('div', { class: 'stack' }, h('div', { class: 'skeleton sk-card' }));
  const panel = preparePanel(instance, { onChanged: () => load() });
  let seq = 0;

  const added = (info) => { if (info) { toast.success(t('horizon_native.added', { id: info.id })); load(); } };
  const fail = (e) => toast.error(e.message);
  const turn = (mod, on) => api.horizon_native_toggle(instance.id, mod.file, on).then(load, (e) => { fail(e); load(); });
  const remove = async (mod) => {
    try {
      const item = await api.horizon_native_remove(instance.id, mod.file);
      toast.success(t('horizon_native.removed', { name: mod.name }), { label: t('common.undo'), onclick: () => api.restore_trash(item.id).then(load, fail) });
      load();
    } catch (e) { fail(e); }
  };

  function row(mod) {
    const badges = [badge(t(KIND[mod.kind]))];
    if (mod.signature === 'minisign') badges.push(badge(t('horizon_native.sig_minisign'), 'ok'));
    else if (mod.signature === 'registry') badges.push(badge(t('horizon_native.sig_registry')));
    else if (mod.kind === 'native') badges.push(badge(t('horizon_native.sig_unsigned'), 'warn'));
    if (mod.revoked) badges.push(badge(t('horizon_native.revoked'), 'bad'));
    const notes = mod.error || mod.revoked;
    return h('li', { class: 'list-row native-row', dataset: { flip: mod.file } },
      h('div', { class: 'list-main' },
        h('div', { class: 'row' }, h('strong', {}, mod.name), mod.version ? h('span', { class: 'dim' }, mod.version) : null, ...badges),
        h('div', { class: 'dim' }, [t(SOURCE[mod.source] ?? SOURCE.local), mod.horizon ? t(mod.hooks ? 'horizon_native.hooks_note' : 'horizon_native.pin_note', { commit: mod.horizon.slice(0, 7), hooks: mod.hooks }) : ''].filter(Boolean).join(' · ')),
        notes ? h('div', { class: 'native-error' }, notes) : null),
      mod.toggle ? toggle({ name: `mod-${mod.id || mod.name}`, label: t('horizon_native.turn_on', { name: mod.name }), checked: mod.enabled, disabled: Boolean(mod.error), onChange: (v) => turn(mod, v) }) : null,
      h('button', { class: 'btn btn-sm btn-ghost', type: 'button', 'aria-label': t('horizon_native.remove_named', { name: mod.name }), onclick: () => remove(mod) }, icon('trash-2'), t('common.delete')));
  }

  async function load() {
    const mine = ++seq;
    let view;
    try { view = await api.horizon_native_view(instance.id); } catch (e) {
      if (mine === seq) list.replaceChildren(errorState(e, load));
      return;
    }
    if (mine !== seq) return;
    panel.draw(view);
    list.replaceChildren(
      ...(view.java_mods.length ? [banner({ kind: 'warning', title: t('horizon_native.java_found', { count: view.java_mods.length }), body: view.java_mods.join(', ') })] : []),
      view.mods.length ? h('ul', { class: 'list' }, view.mods.map(row))
        : emptyState({ flat: true, iconName: 'puzzle', title: t('horizon_native.empty_title'), body: t('horizon_native.empty_body'),
          action: h('a', { class: 'btn btn-primary', href: `#/discover?instance=${encodeURIComponent(instance.id)}` }, icon('compass'), t('horizon_native.browse')) }));
  }

  const takeFiles = async (files) => {
    for (const file of files) {
      if (!MOD_FILE.test(file.name)) { toast.error(t('horizon_native.wrong_file', { name: file.name })); continue; }
      try { added(await api.horizon_native_add_dropped(instance.id, file.name, await readBase64(file))); } catch (e) { fail(e); }
    }
  };

  const card = h('section', { class: 'card native-mods' },
    h('div', { class: 'row between' }, h('h2', { class: 'section-title' }, t('common.mods')),
      h('div', { class: 'row' },
        h('a', { class: 'btn btn-sm', href: `#/discover?instance=${encodeURIComponent(instance.id)}` }, icon('compass'), t('horizon_native.browse')),
        h('button', { class: 'btn btn-sm', type: 'button', onclick: () => api.horizon_native_add_file(instance.id).then(added, fail) }, icon('upload'), t('horizon_native.add_file')),
        h('button', { class: 'btn btn-sm', type: 'button', onclick: () => api.horizon_native_add_folder(instance.id).then(added, fail) }, icon('folder-open'), t('horizon_native.add_folder')))),
    h('p', { class: 'dim' }, t('horizon_native.java_note')),
    list,
    h('p', { class: 'dim native-drop-hint' }, t('horizon_native.drop_hint')));
  card.addEventListener('dragover', (e) => { e.preventDefault(); card.classList.add('is-drop'); });
  card.addEventListener('dragleave', () => card.classList.remove('is-drop'));
  card.addEventListener('drop', (e) => { e.preventDefault(); card.classList.remove('is-drop'); takeFiles([...(e.dataTransfer?.files ?? [])]); });

  const el = h('div', { class: 'stack' }, panel.el, card);
  load();
  return { el, stop: panel.stop, reload: load };
}
