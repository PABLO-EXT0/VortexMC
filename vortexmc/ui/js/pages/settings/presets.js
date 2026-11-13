// Settings > Presets: the six built-in looks and the player's own. Reorder has three ways in: drag, the buttons, Alt+arrows.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { confirmDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { announce } from '../../components/live.js';
import { askName } from '../../components/name_dialog.js';
import { lookThumb } from '../../components/presetchip.js';
import { flip } from '../../motion.js';
import { adopt, currentUi } from '../../theme.js';
import { allPresets, applyPreset, deletePreset, duplicatePreset, isModified, movePreset, presetValues, renamePreset, savePreset, userPresets } from '../../preset_engine.js';
import { auditLook } from '../../theme_audit.js';
import { auditMessage } from '../../components/theme_editor_fields.js';
import { LOOK_DEFAULTS } from '../../presets.js';
import { hoverLook } from './preview.js';
import { t } from '../../i18n.js';

const fail = (e) => toast.error(e.message || String(e));
const ghost = (name, label, key, onclick, disabled = false) => h('button', { class: 'btn btn-ghost btn-icon', type: 'button', 'aria-label': label, title: label, disabled, dataset: { key }, onclick }, icon(name));

function presetRow(p, index, ui, redraw, host, count) {
  const own = !p.builtin;
  const at = index - (allPresets(ui).length - count);    // place among the player's presets
  const active = p.id === ui.preset_id;
  const after = (fn) => async (...a) => { await fn(...a); redraw(); };
  const move = (to) => { flip(host, () => { movePreset(at, to); redraw(); }); announce(t('appearance.preset_moved', { name: p.name, place: to + 1, count })); };
  const row = h('li', { class: `list-row preset-row${own ? ' is-own' : ''}`, draggable: own ? 'true' : null, dataset: { flip: p.id, preset: p.id },
    ondragstart: own ? (e) => { e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', String(at)); } : null,
    ondragover: own ? (e) => { e.preventDefault(); e.currentTarget.classList.add('drop-target'); } : null,
    ondragleave: (e) => e.currentTarget.classList.remove('drop-target'),
    ondrop: own ? (e) => { e.preventDefault(); const from = Number(e.dataTransfer.getData('text/plain')); if (from !== at) { flip(host, () => { movePreset(from, at); redraw(); }); } } : null,
    onkeydown: own ? (e) => {
      if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
      const to = at + (e.key === 'ArrowUp' ? -1 : 1);
      if (to >= 0 && to < count) { e.preventDefault(); e.stopPropagation(); move(to); }
    } : null },
  own ? h('span', { class: 'tab-grip dim', 'aria-hidden': 'true' }, icon('grip-vertical')) : null,
  lookThumb(presetValues(p)),
  h('div', { class: 'list-main' }, h('span', { class: 'preset-name' }, p.name),
    h('span', { class: 'dim preset-note' }, active && isModified(ui, p) ? t('appearance.changed') : p.builtin ? t('appearance.built_in') : t('appearance.yours'))),
  own ? ghost('chevron-up', t('appearance.move_up', { name: p.name }), `up-${p.id}`, () => move(at - 1), at === 0) : null,
  own ? ghost('chevron-down', t('appearance.move_down', { name: p.name }), `down-${p.id}`, () => move(at + 1), at === count - 1) : null,
  own ? ghost('pencil', t('appearance.rename_name', { name: p.name }), `rename-${p.id}`, after(async () => {
    const name = await askName({ title: t('appearance.rename_preset'), value: p.name, confirm: t('appearance.rename') });
    if (name) renamePreset(p.id, name);
  })) : null,
  ghost('copy', t('appearance.duplicate_name', { name: p.name }), `dup-${p.id}`, after(async () => {
    const name = await askName({ title: t('appearance.duplicate_preset'), value: t('appearance.copy_of', { name: p.name }), confirm: t('appearance.duplicate') });
    if (name) duplicatePreset({ ...p, values: presetValues(p) }, name);
  })),
  own ? ghost('download', t('appearance.export_name', { name: p.name }), `export-${p.id}`, async () => {
    try { const { name } = await api.export_preset(p.id); toast.success(t('appearance.exported_file', { name })); } catch (e) { fail(e); }
  }) : null,
  own ? ghost('trash-2', t('appearance.delete_name', { name: p.name }), `delete-${p.id}`, after(async () => {
    if (await confirmDialog({ title: t('appearance.delete_preset', { name: p.name }), body: t('appearance.delete_preset_body'), confirm: t('common.delete'), danger: true })) deletePreset(p.id);
  })) : null,
  h('button', { class: 'btn btn-sm', type: 'button', disabled: active, dataset: { key: `use-${p.id}` }, onclick: () => { applyPreset(p.id); redraw(); } }, active ? t('appearance.in_use') : t('appearance.use')));
  return active ? row : hoverLook(row, presetValues(p));
}

async function importFile(picked, redraw) {
  const text = await picked.text();
  try {
    const raw = JSON.parse(text);
    const fails = raw?.values?.theme ? auditLook({ ...LOOK_DEFAULTS, ...raw.values }) : [];
    if (fails.length) { toast.error(auditMessage(fails[0])); return; }
  } catch { /* the backend words the error */ }
  try {
    adopt(await api.import_preset(text));
    toast.success(t('settings_theme.imported_name', { name: picked.name }));
    redraw();
  } catch (e) { fail(e); }
}

export function renderPresets(host, redraw) {
  const ui = currentUi();
  const list = allPresets(ui);
  const file = h('input', { type: 'file', accept: '.json,application/json', hidden: true, onchange: (e) => {
    const picked = e.target.files[0];
    e.target.value = '';
    if (picked) importFile(picked, redraw);
  } });
  const save = async () => {
    const name = await askName({ title: t('appearance.save_preset'), confirm: t('common.save') });
    if (name) { savePreset(name); toast.success(t('appearance.preset_saved', { name })); redraw(); }
  };
  host.id = 'presets';
  host.replaceChildren(
    h('p', { class: 'dim' }, t('appearance.presets_hint')),
    h('ul', { class: 'list preset-list' }, list.map((p, i) => presetRow(p, i, ui, redraw, host, userPresets(ui).length))),
    h('div', { class: 'row' },
      h('button', { class: 'btn', type: 'button', dataset: { key: 'preset-save' }, onclick: save }, icon('plus'), t('appearance.save_current_look')),
      h('button', { class: 'btn', type: 'button', dataset: { key: 'preset-import' }, onclick: () => file.click() }, icon('upload'), t('appearance.import_preset')), file));
}
