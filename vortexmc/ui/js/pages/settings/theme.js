// Settings > Theme: theme cards, accent color, import/export.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { field, slider } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { BASES, PRESETS, ACCENTS, activeThemeId } from '../../presets.js';
import { adopt, commit, currentUi, preview } from '../../theme.js';
import { t as tr } from '../../i18n.js';

const HEX = /^#?([0-9a-fA-F]{6})$/;
const fail = (e) => toast.error(e.message || String(e));

// A card is a tiny launcher window drawn in the theme's own colors.
function themeCard({ id, name, swatch, accent, active, onPick }) {
  return h('button', { class: 'theme-card', type: 'button', 'aria-pressed': String(active), dataset: { key: `theme-${id}` }, onclick: onPick },
    h('span', { class: 'theme-mini', 'aria-hidden': 'true', style: { background: swatch.bg } },
      h('i', { class: 'mini-side', style: { background: swatch.surface } }, h('b', { style: { background: accent } })),
      h('i', { class: 'mini-main' },
        h('b', { style: { background: swatch.surface } }),
        h('b', { style: { background: swatch.surface } }))),
    h('span', { class: 'theme-name' }, name));
}

// presets: false lists only the five base themes (the first-run setup keeps it short).
export function themeCards(ui, redraw, { presets = true } = {}) {
  const active = activeThemeId(ui);
  const pick = (patch) => () => { commit(patch); redraw(); };
  const list = [
    ...BASES.map((b) => themeCard({ ...b, accent: ui.accent, active: active === b.id, onPick: pick({ theme: b.id, colors: {} }) })),
    ...(presets ? PRESETS : []).map((p) => themeCard({ id: p.id, name: p.name, accent: p.accent, active: active === p.id,
      swatch: { bg: p.colors.bg, surface: p.colors['surface-2'] },
      onPick: pick({ theme: p.theme, accent: p.accent, colors: p.colors }) })),
  ];
  if (active === 'custom') {
    const c = ui.colors;
    list.push(themeCard({ id: 'custom', name: tr('settings_theme.imported'), accent: ui.accent, active: true,
      swatch: { bg: c.bg ?? 'var(--bg)', surface: c['surface-2'] ?? 'var(--surface-2)' }, onPick: () => {} }));
  }
  return h('div', { class: 'theme-grid' }, list);
}

export function accentControl(ui, redraw) {
  const hex = h('input', { class: 'input hex', value: ui.accent, maxlength: 7, spellcheck: 'false', 'aria-label': tr('settings_theme.accent_hex_code'), dataset: { key: 'accent-hex' } });
  const picker = h('input', { class: 'color-input', type: 'color', value: ui.accent, 'aria-label': tr('settings_theme.pick_accent_color'), dataset: { key: 'accent-picker' } });
  picker.addEventListener('input', () => { hex.value = picker.value; preview({ accent: picker.value }); });
  picker.addEventListener('change', () => commit({ accent: picker.value }));
  hex.addEventListener('input', () => {
    const m = hex.value.trim().match(HEX);
    hex.setAttribute('aria-invalid', String(!m));
    if (m) { const v = `#${m[1].toLowerCase()}`; picker.value = v; commit({ accent: v }); }
  });
  hex.addEventListener('blur', () => { hex.value = currentUi().accent; hex.removeAttribute('aria-invalid'); });
  const swatches = ACCENTS.map((c) => h('button', { class: 'swatch', type: 'button', style: { background: c }, title: c, 'aria-label': tr('settings_theme.accent_c', { c }),
    'aria-pressed': String(c === ui.accent), dataset: { key: `swatch-${c}` }, onclick: () => { commit({ accent: c }); redraw(); } }));
  return h('div', { class: 'row' }, picker, hex, h('div', { class: 'swatches' }, swatches));
}

function transfer(ui, redraw) {
  const active = activeThemeId(ui);
  const known = [...BASES, ...PRESETS].find((t) => t.id === active);
  const name = h('input', { class: 'input', value: known ? tr('settings_theme.my_name', { name: known.name }) : tr('settings_theme.my_theme'), maxlength: 60, 'aria-label': tr('settings_theme.theme_name'), dataset: { key: 'theme-name' } });
  const saved = h('div', { class: 'row', hidden: true });
  const exportNow = async () => {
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
    try {
      adopt(await api.import_theme(await picked.text()));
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
  host.replaceChildren(...[themeCards(ui, redraw),
    field(tr('settings_theme.accent_color'), accentControl(ui, redraw)),
    ui.theme.startsWith('glass-')
      ? field(tr('settings_theme.glass_intensity'), slider({ name: 'glass', label: tr('settings_theme.glass_intensity'), min: 0, max: 100, value: ui.glass_intensity, unit: '',
        onInput: (glass_intensity) => preview({ glass_intensity }), onCommit: (glass_intensity) => commit({ glass_intensity }) }),
        tr('settings_theme.higher_is_clearer_glass_with_a'))
      : null,
    field(tr('settings_theme.share'), transfer(ui, redraw), tr('settings_theme.exports_go_to_the_themes_folder'))].filter(Boolean));
}
