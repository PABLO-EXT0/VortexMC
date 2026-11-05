// The Horizon instance's Mods tab: .hmod, .hnmod, .hpack and .hshader files, on/off, drop to add, and the build panel.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { banner } from '../../components/ui.js';
import { emptyState, errorState } from '../../components/states.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { preparePanel } from './horizon_prepare.js';
import { convertInstance, convertLabel } from './horizon_convert.js';
import { modRow } from './horizon_row.js';
import { previewUpdates, updatesBar } from './horizon_updates.js';
import { setsCard } from './horizon_sets.js';
import { exportPack, runPackReview } from './horizon_pack.js';
import { configCard } from './horizon_config.js';

const SECTIONS = [['content', 'horizon_native.kind_content'], ['native', 'horizon_native.kind_native'], ['pack', 'horizon_native.kind_pack'], ['shader', 'horizon_native.kind_shader']];
const MOD_FILE = /\.(hmod|hnmod|hpack|hshader)$/i;

export function readBase64(file) {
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
  const updates = updatesBar(instance, () => load());
  const sets = setsCard(instance, () => load());
  const configs = configCard(instance);
  let seq = 0;

  const fail = (e) => toast.error(e.message);
  const added = (info) => {
    if (!info) return;
    if (info.review) { runPackReview(instance, info.review, load); return; }
    toast.success(t('horizon_native.added', { id: info.id }));
    load(); sets.reload();
  };
  const remove = async (mod) => {
    try {
      const item = await api.horizon_native_remove(instance.id, mod.file);
      toast.success(t('horizon_native.removed', { name: mod.name }), { label: t('common.undo'), onclick: () => api.restore_trash(item.id).then(load, fail) });
      load();
    } catch (e) { fail(e); }
  };
  const handlers = {
    onToggle: (mod, on) => api.horizon_native_toggle(instance.id, mod.file, on).then(() => { load(); sets.reload(); }, (e) => { fail(e); load(); }),
    onRemove: remove,
    onUpdate: (mod) => previewUpdates(instance, load, mod.file),
    onReveal: (mod) => api.horizon_reveal_mod(instance.id, mod.file).catch(fail),
  };
  const section = ([kind, label], mods) => {
    const mine = mods.filter((m) => m.kind === kind);
    return mine.length ? h('section', { class: 'stack' }, h('h3', { class: 'native-section' }, t(label)), h('ul', { class: 'list' }, mine.map((m) => modRow(m, handlers)))) : null;
  };

  async function load() {
    const mine = ++seq;
    let view;
    try { view = await api.horizon_native_view(instance.id); } catch (e) {
      if (mine === seq) list.replaceChildren(errorState(e, load));
      return;
    }
    if (mine !== seq) return;
    panel.draw(view);
    updates.draw(view);
    list.replaceChildren(
      ...(view.java_mods.length ? [banner({ kind: 'warning', title: t('horizon_native.java_found', { count: view.java_mods.length }), body: view.java_mods.join(', ') })] : []),
      ...(view.mods.length ? SECTIONS.map((s) => section(s, view.mods)).filter(Boolean)
        : [emptyState({ flat: true, iconName: 'puzzle', title: t('horizon_native.empty_title'), body: t('horizon_native.empty_body'),
          action: h('a', { class: 'btn btn-primary', href: `#/discover?instance=${encodeURIComponent(instance.id)}` }, icon('compass'), t('horizon_native.browse')) })]));
  }

  const takeFiles = async (files) => {
    for (const file of files) {
      if (/\.jar$/i.test(file.name)) { toast.error(t('hmods.java_dropped', { name: file.name })); continue; }
      if (!MOD_FILE.test(file.name)) { toast.error(t('horizon_native.wrong_file', { name: file.name })); continue; }
      try { added(await api.horizon_native_add_dropped(instance.id, file.name, await readBase64(file))); } catch (e) { fail(e); }
    }
  };

  const card = h('section', { class: 'card native-mods' },
    h('div', { class: 'row between' }, h('h2', { class: 'section-title' }, t('common.mods')),
      h('div', { class: 'row' },
        h('a', { class: 'btn btn-sm', href: `#/discover?instance=${encodeURIComponent(instance.id)}` }, icon('compass'), t('horizon_native.browse')),
        h('button', { class: 'btn btn-sm', type: 'button', onclick: () => api.horizon_native_add_file(instance.id).then(added, fail) }, icon('upload'), t('horizon_native.add_file')),
        h('button', { class: 'btn btn-sm', type: 'button', onclick: () => api.horizon_native_add_folder(instance.id).then(added, fail) }, icon('folder-open'), t('horizon_native.add_folder')),
        h('button', { class: 'btn btn-sm', type: 'button', onclick: () => exportPack(instance) }, icon('package'), t('hmods.export_pack')))),
    h('p', { class: 'dim' }, t('horizon_native.java_note')),
    updates.el,
    list,
    h('p', { class: 'dim native-drop-hint' }, t('horizon_native.drop_hint')));
  card.addEventListener('dragover', (e) => { e.preventDefault(); card.classList.add('is-drop'); });
  card.addEventListener('dragleave', () => card.classList.remove('is-drop'));
  card.addEventListener('drop', (e) => { e.preventDefault(); card.classList.remove('is-drop'); takeFiles([...(e.dataTransfer?.files ?? [])]); });

  const el = h('div', { class: 'stack' }, panel.el, card, sets.el, configs.el);
  load(); sets.reload(); configs.reload();
  return { el, stop: panel.stop, reload: load };
}
