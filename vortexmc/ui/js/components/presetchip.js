// The top-bar look switcher: current preset as a chip, the rest in a menu with thumbnails.
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { menuButton } from './menu.js';
import { allPresets, applyPreset, findPreset, isModified, presetValues, returnToDefault } from '../preset_engine.js';
import { lookSwatch } from '../theme_audit.js';
import { BASES, activeThemeId } from '../presets.js';
import { t } from '../i18n.js';

// A tiny window painted in the look's own colors.
export function lookThumb(values) {
  const c = lookSwatch(values);
  return h('span', { class: 'look-thumb', 'aria-hidden': 'true', style: { background: c.bg } },
    h('i', { style: { background: c.surface } }), h('b', { style: { background: c.accent } }));
}

function items() {
  const ui = store.get().config.ui;
  const rows = allPresets(ui).map((p, i) => ({ key: `preset-${p.id}`, label: p.name, radio: true, checked: p.id === ui.preset_id, lead: lookThumb(presetValues(p)),
    hint: i < 9 ? t('appearance.alt_key', { n: i + 1 }) : '', onSelect: () => applyPreset(p.id) }));
  return [...rows, { separator: true },
    ...(store.get().boundPreset ? [{ key: 'preset-default', label: t('appearance.return_to_default'), icon: 'rotate-ccw', onSelect: returnToDefault }] : []),
    { key: 'preset-manage', label: t('appearance.manage_presets'), icon: 'sliders-horizontal', onSelect: () => { location.hash = '#/settings?focus=presets'; } }];
}

// Picking a theme card clears the preset, but the look is not "custom": it is that theme.
const themeName = (ui) => [...BASES, ...ui.themes].find((x) => x.id === activeThemeId(ui))?.name ?? t('appearance.custom_look');

export function initPresetChip(host) {
  const button = h('button', { class: 'btn btn-ghost preset-chip', type: 'button', dataset: { key: 'preset-chip' } });
  function draw() {
    const ui = store.get().config.ui;
    const bound = store.get().boundPreset;
    const current = findPreset(ui.preset_id, ui);
    const changed = current && isModified(ui, current);
    button.replaceChildren(lookThumb(current ? presetValues(current) : ui), h('span', { class: 'sr-only' }, t('appearance.look')),
      h('span', { class: 'preset-chip-name' }, bound ? bound.name : current?.name ?? themeName(ui)), icon('chevron-down', 16));
    button.classList.toggle('is-changed', Boolean(changed));
    button.title = changed ? t('appearance.preset_changed', { name: current.name }) : '';
  }
  menuButton(button, items, { label: t('appearance.presets'), align: 'end', className: 'preset-menu', search: false });
  store.subscribe((s, prev) => { if (s.config?.ui !== prev.config?.ui || s.boundPreset !== prev.boundPreset) draw(); });
  draw();
  host.append(button);
}
