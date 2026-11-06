// The custom theme editor: a panel beside the real UI, so every change is seen on the page behind it, and you can
// walk to another page while it stays open. Nothing is saved until Save; closing puts the look back.
import { h } from './dom.js';
import { icon } from './icons.js';
import { iconButton } from './ui.js';
import { toast } from './toast.js';
import { select, segmented, slider } from './controls.js';
import { auditMessage, group, labelled } from './theme_editor_fields.js';
import { commit, crossfade, currentUi, preview } from '../theme.js';
import { auditLook } from '../theme_audit.js';
import { captureTheme, newId } from '../preset_engine.js';
import { ACCENTS, FONTS } from '../presets.js';
import { t } from '../i18n.js';
import { colorField } from './colorpicker.js';

const core = globalThis.__vxColor;
const HEX = /^#[0-9a-fA-F]{6}$/;
const modeOf = (theme) => (theme === 'amoled' ? 'amoled' : core.isLight(theme) ? 'light' : 'dark');
const themeFor = (mode, surface) => (surface === 'glass' ? (mode === 'light' ? 'glass-light' : 'glass-dark') : mode);
const autoBlur = (i) => Math.round(8 + 0.28 * i);
const autoOpacity = (i) => Math.round(94 - 14 * i / 100);

let open = null;

export function openThemeEditor({ record = null, onDone = () => {} } = {}) {
  if (open) { open.focus(); return; }
  const start = captureTheme(currentUi());
  const opener = document.activeElement;
  const values = { ...start };
  let name = record?.name ?? t('settings_theme.my_theme');

  const body = h('div', { class: 'te-body' });
  const guard = h('div', { class: 'te-guard', role: 'status', dataset: { key: 'te-guard' } });
  const saveBtn = h('button', { class: 'btn btn-primary', type: 'button', dataset: { key: 'te-save' } }, t('common.save'));
  const newBtn = record ? h('button', { class: 'btn', type: 'button', dataset: { key: 'te-save-new' } }, t('appearance.save_as_new')) : null;

  function checkGuard() {
    const fails = auditLook(values);
    saveBtn.disabled = fails.length > 0;
    if (newBtn) newBtn.disabled = fails.length > 0;
    guard.classList.toggle('is-failing', fails.length > 0);
    guard.replaceChildren(icon(fails.length ? 'triangle-alert' : 'circle-check', 16),
      h('span', {}, fails.length ? t('appearance.cannot_save', { first: auditMessage(fails[0]) }) : t('appearance.readable')));
  }
  const set = (patch, redraw = false) => {
    Object.assign(values, patch);
    preview(patch);
    checkGuard();
    if (redraw) draw();
  };
  const range = (key, label, min, max, unit = '', shown = values[key], step = 1) => slider({ name: `te-${key}`, label, min, max, step, value: shown, unit,
    onInput: (v) => set({ [key]: v }), onCommit: (v) => set({ [key]: v }) });

  function accentField() {
    const hex = h('input', { class: 'input hex', value: values.accent, maxlength: 7, spellcheck: 'false', 'aria-label': t('settings_theme.accent_hex_code'), dataset: { key: 'te-accent' },
      oninput: (e) => { const v = e.target.value.trim(); e.target.setAttribute('aria-invalid', String(!HEX.test(v))); if (HEX.test(v)) set({ accent: v.toLowerCase() }); } });
    const swatches = ACCENTS.map((c) => h('button', { class: 'swatch', type: 'button', style: { background: c }, 'aria-label': t('settings_theme.accent_c', { c }), 'aria-pressed': String(c === values.accent),
      onclick: () => set({ accent: c }, true) }));
    const pick = colorField({ value: values.accent, label: t('settings_theme.pick_accent_color'), onInput: (c) => { hex.value = c; set({ accent: c }); }, onChange: (c) => { hex.value = c; set({ accent: c }); } });
    return labelled(t('settings_theme.accent_color'), h('div', { class: 'stack te-tight' }, h('div', { class: 'row tight' }, pick.el, hex), h('div', { class: 'swatches' }, swatches)));
  }

  function draw() {
    const surface = core.surfaceOf(values);
    const mode = modeOf(values.theme);
    const glassy = surface !== 'solid';
    body.replaceChildren(...[
      group(t('appearance.base'),
        labelled(t('appearance.mode'), segmented({ name: 'te-mode', label: t('appearance.mode'), value: mode, options: [['dark', t('presets.dark')], ['light', t('presets.light')], ['amoled', 'AMOLED']],
          onChange: (next) => set({ theme: themeFor(next, surface) }, true) })),
        labelled(t('appearance.surfaces'), segmented({ name: 'te-surface', label: t('appearance.surfaces'), value: surface, options: [['solid', t('appearance.solid')], ['frosted', t('appearance.frosted')], ['glass', t('appearance.glass')]],
          onChange: (next) => set({ surface_style: next, theme: themeFor(mode, next) }, true) }))),
      group(t('appearance.color'), accentField(),
        labelled(t('appearance.tint_hue'), range('tint_hue', t('appearance.tint_hue'), 0, 360, '°')),
        labelled(t('appearance.tint_strength'), range('tint_strength', t('appearance.tint_strength'), 0, 100, '%')),
        labelled(t('appearance.warmth'), range('warmth', t('appearance.warmth'), -100, 100, ''), t('appearance.warmth_hint'))),
      glassy ? group(t('appearance.glass'),
        labelled(t('appearance.blur'), range('glass_blur', t('appearance.glass_blur'), 0, 40, ' px', values.glass_blur >= 0 ? values.glass_blur : autoBlur(values.glass_intensity))),
        labelled(t('appearance.opacity'), range('glass_opacity', t('appearance.glass_opacity'), 50, 100, '%', values.glass_opacity >= 0 ? values.glass_opacity : autoOpacity(values.glass_intensity))),
        labelled(t('appearance.saturation'), range('glass_sat', t('appearance.glass_saturation'), 100, 240, '%'))) : null,
      group(t('appearance.shape'),
        labelled(t('appearance.borders'), range('border_strength', t('appearance.border_strength'), 0, 100, '%')),
        labelled(t('appearance.shadows'), range('shadow_strength', t('appearance.shadow_strength'), 0, 200, '%')),
        labelled(t('settings_layout.corner_radius'), range('radius', t('settings_layout.corner_radius'), 0, 24, ' px'))),
      group(t('appearance.type_and_size'),
        labelled(t('settings_layout.density'), segmented({ name: 'te-density', label: t('settings_layout.density'), value: values.density, options: [['comfortable', t('settings_layout.comfortable')], ['compact', t('settings_layout.compact')]], onChange: (density) => set({ density }) })),
        labelled(t('settings_layout.font'), select({ name: 'te-font', label: t('settings_layout.font'), options: FONTS, value: values.font, onChange: (font) => set({ font }) })),
        labelled(t('appearance.ui_scale'), range('ui_scale', t('appearance.ui_scale'), 80, 130, '%', values.ui_scale, 5))),
      group(t('appearance.backdrop'),
        labelled(t('appearance.backdrop_type'), select({ name: 'te-backdrop', label: t('appearance.backdrop_type'), value: values.backdrop, onChange: (backdrop) => set({ backdrop }),
          options: [['auto', t('appearance.backdrop_auto')], ['scene', t('appearance.backdrop_scene')], ['panorama', t('settings_panorama.from_library')], ['game', t('settings_panorama.from_game')], ['image', t('appearance.backdrop_image')], ['screenshot', t('appearance.backdrop_screenshot')]] }))),
    ].filter(Boolean));
  }

  const nameInput = h('input', { class: 'input', value: name, maxlength: 60, spellcheck: 'false', 'aria-label': t('settings_theme.theme_name'), dataset: { key: 'te-name' }, oninput: (e) => { name = e.target.value; } });
  const panel = h('aside', { class: 'theme-editor', role: 'dialog', 'aria-label': t('appearance.edit_theme'), tabindex: '-1', dataset: { key: 'theme-editor' } },
    h('div', { class: 'te-head' }, h('h2', { class: 'section-title' }, t('appearance.edit_theme')), iconButton({ icon: 'x', label: t('common.close'), size: 'sm', onclick: () => finish(false) })),
    h('div', { class: 'te-name' }, nameInput), body, guard,
    h('div', { class: 'row te-foot' },
      h('button', { class: 'btn btn-ghost', type: 'button', dataset: { key: 'te-reset' }, onclick: () => { Object.assign(values, start); crossfade(() => preview(start)); checkGuard(); draw(); } }, t('appearance.reset')),
      h('div', { class: 'spacer' }), newBtn, saveBtn));

  function finish(saved) {
    if (!saved) crossfade(() => preview(start));
    panel.remove();
    open = null;
    delete document.documentElement.dataset.editor;
    if (opener?.isConnected) opener.focus();
    onDone();
  }
  function save(id) {
    const clean = name.trim();
    if (!clean || /[<>{}]|:\/\/|url\(/i.test(clean)) { toast.error(t('appearance.name_plain')); nameInput.focus(); return; }
    const entry = { id, name: clean, values: { ...values } };
    const list = currentUi().themes;
    const themes = list.some((r) => r.id === id) ? list.map((r) => (r.id === id ? entry : r)) : [...list, entry];
    commit({ ...values, themes, theme_id: id, preset_id: '' });
    toast.success(t('appearance.theme_saved', { name: clean }));
    finish(true);
  }
  saveBtn.addEventListener('click', () => save(record?.id ?? newId()));
  newBtn?.addEventListener('click', () => save(newId()));
  panel.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.stopPropagation(); finish(false); } });

  draw();
  checkGuard();
  document.documentElement.dataset.editor = 'on';
  document.body.append(panel);
  panel.focus();
  open = panel;
}
