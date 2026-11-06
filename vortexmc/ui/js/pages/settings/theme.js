// Settings > Theme: base and saved themes, accent, tint, glass, the editor, import and export.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { field, select, slider } from '../../components/controls.js';
import { confirmDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { askName } from '../../components/name_dialog.js';
import { BASES, ACCENTS, LOOK_DEFAULTS, THEME_KEYS, activeThemeId } from '../../presets.js';
import { adopt, commit, crossfade, currentUi, preview } from '../../theme.js';
import { auditLook, lookSwatch } from '../../theme_audit.js';
import { newId } from '../../preset_engine.js';
import { auditMessage } from '../../components/theme_editor_fields.js';
import { t as tr } from '../../i18n.js';
import { colorField } from '../../components/colorpicker.js';

const HEX = /^#?([0-9a-fA-F]{6})$/;
const fail = (e) => toast.error(e.message || String(e));

// A card is a tiny launcher window drawn in the theme's own colors.
function themeCard({ id, name, swatch, active, onPick }) {
  return h('button', { class: 'theme-card', type: 'button', 'aria-pressed': String(active), dataset: { key: `theme-${id}` }, onclick: onPick },
    h('span', { class: 'theme-mini', 'aria-hidden': 'true', style: { background: swatch.bg } },
      h('i', { class: 'mini-side', style: { background: swatch.surface } }, h('b', { style: { background: swatch.accent } })),
      h('i', { class: 'mini-main' },
        h('b', { style: { background: swatch.surface } }),
        h('b', { style: { background: swatch.surface } }))),
    h('span', { class: 'theme-name' }, name));
}

// saved: false lists only the base themes (the first-run setup keeps it short).
export function themeCards(ui, redraw, { saved = true } = {}) {
  const active = activeThemeId(ui);
  const pick = (patch) => () => { crossfade(() => commit({ ...patch, preset_id: '' })); redraw(); };
  const list = [
    ...BASES.map((b) => themeCard({ ...b, active: active === b.id, swatch: lookSwatch({ ...ui, theme: b.id, colors: {} }),
      onPick: pick({ theme: b.id, theme_id: b.id, colors: {}, surface_style: 'auto' }) })),
    ...(saved ? ui.themes : []).map((r) => themeCard({ id: r.id, name: r.name, active: active === r.id, swatch: lookSwatch({ ...LOOK_DEFAULTS, ...r.values }),
      onPick: pick({ ...r.values, theme_id: r.id }) })),
  ];
  if (active === 'custom') list.push(themeCard({ id: 'custom', name: tr('settings_theme.imported'), active: true, swatch: lookSwatch(ui), onPick: () => {} }));
  return h('div', { class: 'theme-grid' }, list);
}

export function accentControl(ui, redraw) {
  const hex = h('input', { class: 'input hex', value: ui.accent, maxlength: 7, spellcheck: 'false', 'aria-label': tr('settings_theme.accent_hex_code'), dataset: { key: 'accent-hex' } });
  const picker = colorField({ value: ui.accent, name: 'accent-picker', label: tr('settings_theme.pick_accent_color'),
    onInput: (c) => { hex.value = c; preview({ accent: c }); }, onChange: (c) => { hex.value = c; commit({ accent: c, preset_id: '' }); } });
  hex.addEventListener('input', () => {
    const m = hex.value.trim().match(HEX);
    hex.setAttribute('aria-invalid', String(!m));
    if (m) { const v = `#${m[1].toLowerCase()}`; picker.set(v); commit({ accent: v, preset_id: '' }); }
  });
  hex.addEventListener('blur', () => { hex.value = currentUi().accent; hex.removeAttribute('aria-invalid'); });
  const swatches = ACCENTS.map((c) => h('button', { class: 'swatch', type: 'button', style: { background: c }, title: c, 'aria-label': tr('settings_theme.accent_c', { c }),
    'aria-pressed': String(c === ui.accent), dataset: { key: `swatch-${c}` }, onclick: () => { commit({ accent: c, preset_id: '' }); redraw(); } }));
  return h('div', { class: 'row' }, picker.el, hex, h('div', { class: 'swatches' }, swatches));
}

function tintControls(ui) {
  const on = (key) => ({ onInput: (v) => preview({ [key]: v }), onCommit: (v) => commit({ [key]: v, preset_id: '' }) });
  return h('div', { class: 'stack tint-controls' },
    slider({ name: 'tint-hue', label: tr('appearance.tint_hue'), min: 0, max: 360, value: ui.tint_hue, unit: '°', ...on('tint_hue') }),
    slider({ name: 'tint-strength', label: tr('appearance.tint_strength'), min: 0, max: 100, value: ui.tint_strength, unit: '%', ...on('tint_strength') }));
}

function savedActions(ui, record, redraw) {
  const edit = () => import('../../components/theme_editor.js').then((m) => m.openThemeEditor({ record, onDone: redraw }));
  const rename = async () => {
    const name = await askName({ title: tr('appearance.rename_theme'), value: record.name, confirm: tr('appearance.rename') });
    if (name) { commit({ themes: ui.themes.map((r) => (r.id === record.id ? { ...r, name } : r)) }); redraw(); }
  };
  const duplicate = async () => {
    const name = await askName({ title: tr('appearance.duplicate_theme'), value: tr('appearance.copy_of', { name: record.name }), confirm: tr('appearance.duplicate') });
    if (name) { commit({ themes: [...ui.themes, { id: newId(), name, values: { ...record.values } }] }); redraw(); }
  };
  const remove = async () => {
    if (!(await confirmDialog({ title: tr('appearance.delete_theme', { name: record.name }), body: tr('appearance.delete_theme_body'), confirm: tr('common.delete'), danger: true }))) return;
    commit({ themes: ui.themes.filter((r) => r.id !== record.id), theme_id: ui.theme });   // what is on screen stays until another pick
    redraw();
  };
  return h('div', { class: 'row' },
    h('button', { class: 'btn', type: 'button', dataset: { key: 'theme-edit' }, onclick: edit }, icon('pencil'), tr('appearance.edit_theme')),
    h('button', { class: 'btn btn-ghost', type: 'button', dataset: { key: 'theme-rename' }, onclick: rename }, tr('appearance.rename')),
    h('button', { class: 'btn btn-ghost', type: 'button', dataset: { key: 'theme-duplicate' }, onclick: duplicate }, tr('appearance.duplicate')),
    h('button', { class: 'btn btn-ghost', type: 'button', dataset: { key: 'theme-delete' }, onclick: remove }, tr('common.delete')));
}

function transfer(ui, redraw) {
  const record = ui.themes.find((r) => r.id === ui.theme_id);
  const name = h('input', { class: 'input', value: record?.name ?? tr('settings_theme.my_theme'), maxlength: 60, 'aria-label': tr('settings_theme.theme_name'), dataset: { key: 'theme-name' } });
  const saved = h('div', { class: 'row', hidden: true });
  const exportNow = async () => {
    const fails = auditLook(ui);
    if (fails.length) { toast.error(auditMessage(fails[0])); return; }
    try {
      const { path } = await api.export_theme(name.value);
      saved.replaceChildren(h('code', { class: 'saved-path' }, path),
        h('button', { class: 'btn btn-sm', type: 'button', onclick: () => api.open_folder('themes').catch(fail) }, tr('settings_theme.open_folder')));
      saved.hidden = false;
      toast.success(tr('settings_theme.theme_exported'));
    } catch (e) { fail(e); }
  };
  const file = h('input', { type: 'file', accept: '.json,application/json', hidden: true, onchange: async (e) => {
    const picked = e.target.files[0];
    e.target.value = '';
    if (!picked) return;
    const text = await picked.text();
    try {   // the contrast guard is the UI's job; the backend validates every value
      const raw = JSON.parse(text);
      const look = { ...LOOK_DEFAULTS, ...Object.fromEntries(THEME_KEYS.filter((k) => raw?.[k] !== undefined).map((k) => [k, raw[k]])) };
      const fails = raw?.format === 'vortexmc-theme' && typeof raw.accent === 'string' ? auditLook(look) : [];
      if (fails.length) { toast.error(auditMessage(fails[0])); return; }
    } catch { /* the backend words the error */ }
    try {
      adopt(await api.import_theme(text));
      toast.success(tr('settings_theme.imported_name', { name: picked.name }));
      redraw();
    } catch (err) { fail(err); }
  } });
  return h('div', {},
    h('div', { class: 'row' }, name,
      h('button', { class: 'btn', type: 'button', onclick: exportNow, dataset: { key: 'theme-export' } }, tr('settings_theme.export_theme')),
      h('button', { class: 'btn', type: 'button', onclick: () => file.click(), dataset: { key: 'theme-import' } }, tr('settings_theme.import_theme')), file),
    saved);
}

export function renderTheme(host, redraw) {
  const ui = currentUi();
  const record = ui.themes.find((r) => r.id === ui.theme_id);
  const customize = () => import('../../components/theme_editor.js').then((m) => m.openThemeEditor({ onDone: redraw }));
  const glassy = globalThis.__vxColor.surfaceOf(ui) !== 'solid';
  host.replaceChildren(...[themeCards(ui, redraw),
    record ? savedActions(ui, record, redraw)
      : h('div', { class: 'row' }, h('button', { class: 'btn', type: 'button', dataset: { key: 'theme-customize' }, onclick: customize }, icon('sliders-horizontal'), tr('appearance.customize'))),
    field(tr('settings_theme.accent_color'), accentControl(ui, redraw)),
    ui.theme === 'high-contrast' ? null : field(tr('appearance.tint'), tintControls(ui), tr('appearance.tint_hint')),
    ui.theme === 'high-contrast' ? null : field(tr('appearance.auto_tint'), select({ name: 'tint-auto', label: tr('appearance.auto_tint'), value: ui.tint_auto, onChange: (tint_auto) => commit({ tint_auto }),
      options: [['off', tr('common.off')], ['skin', tr('appearance.auto_skin')], ['backdrop', tr('appearance.auto_backdrop')], ['instance', tr('appearance.auto_instance')]] }), tr('appearance.auto_tint_hint')),
    glassy
      ? field(tr('settings_theme.glass_intensity'), slider({ name: 'glass', label: tr('settings_theme.glass_intensity'), min: 0, max: 100, value: ui.glass_intensity, unit: '',
        onInput: (glass_intensity) => preview({ glass_intensity }), onCommit: (glass_intensity) => commit({ glass_intensity }) }),
        tr('settings_theme.higher_is_clearer_glass_with_a'))
      : null,
    field(tr('settings_theme.share'), transfer(ui, redraw), tr('settings_theme.exports_go_to_the_themes_folder'))].filter(Boolean));
}
