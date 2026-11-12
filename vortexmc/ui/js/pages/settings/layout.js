// Settings > Layout: the app layout (a picker, shown once more than one exists), navigation, tab order and visibility, density, shape, font, motion.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { field, segmented, select, slider, toggle } from '../../components/controls.js';
import { FONTS } from '../../presets.js';
import { ROUTES, orderedRoutes } from '../../routes.js';
import { commit, crossfade, currentUi, preview } from '../../theme.js';
import { LAYOUTS, layoutOf } from '../../layouts.js';
import { layoutThumb } from '../../layouts/thumb.js';
import { flip } from '../../motion.js';
import { setRailCompact } from '../../components/rail.js';
import { t as tr } from '../../i18n.js';

const LOCKED = new Set(['settings']); // matches LOCKED_TABS in core/config.py

function moved(ids, from, to) {
  const next = [...ids];
  next.splice(to, 0, next.splice(from, 1)[0]);
  return next;
}

function tabList(ui, redraw, scope) {
  const routes = orderedRoutes(ROUTES, ui);
  const ids = routes.map((r) => r.id);
  const move = (from, to) => { commit({ tabs_order: moved(ids, from, to) }); flip(scope, redraw); };  // rows slide to their new place
  const setHidden = (id, hide) => {
    const rest = ui.tabs_hidden.filter((t) => t !== id);
    commit({ tabs_hidden: hide ? [...rest, id] : rest });
    redraw();
  };
  let dragging = null;
  const rows = routes.map((r, i) => {
    const hidden = ui.tabs_hidden.includes(r.id);
    const locked = LOCKED.has(r.id);
    return h('li', { class: `tab-row${hidden ? ' is-hidden' : ''}`, draggable: 'true', dataset: { tab: r.id, flip: r.id },
      ondragstart: (e) => { dragging = i; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', r.id); },
      ondragover: (e) => { e.preventDefault(); e.currentTarget.classList.add('drop-target'); },
      ondragleave: (e) => e.currentTarget.classList.remove('drop-target'),
      ondrop: (e) => { e.preventDefault(); if (dragging !== null && dragging !== i) move(dragging, i); } },
    h('span', { class: 'tab-grip dim', 'aria-hidden': 'true' }, icon('grip-vertical')),
    h('span', { class: 'tab-icon', 'aria-hidden': 'true' }, icon(r.icon, 16)),
    h('span', { class: 'tab-label' }, r.label),
    h('button', { class: 'btn btn-ghost btn-icon', type: 'button', disabled: i === 0, 'aria-label': tr('settings_layout.move_label_up', { label: r.label }), dataset: { key: `up-${r.id}` }, onclick: () => move(i, i - 1) }, icon('chevron-up')),
    h('button', { class: 'btn btn-ghost btn-icon', type: 'button', disabled: i === routes.length - 1, 'aria-label': tr('settings_layout.move_label_down', { label: r.label }), dataset: { key: `down-${r.id}` }, onclick: () => move(i, i + 1) }, icon('chevron-down')),
    h('button', { class: 'btn btn-ghost btn-icon', type: 'button', disabled: locked, title: locked ? tr('settings_layout.settings_always_stays_visible') : null,
      'aria-label': `${hidden ? tr('common.show') : tr('settings_layout.hide')} ${r.label}`, 'aria-pressed': String(hidden), dataset: { key: `hide-${r.id}` }, onclick: () => setHidden(r.id, !hidden) }, icon(hidden ? 'eye-off' : 'eye')));
  });
  return h('ul', { class: 'tab-list' }, rows);
}

// One card per layout, a tiny drawing of its shell. Picking one applies its colours too (they stay editable).
function layoutPicker(ui, redraw) {
  const now = layoutOf(ui);
  const pick = (l) => () => { if (l.id === now) return; crossfade(() => commit({ layout: l.id, nav: l.nav, density: l.density, ...(l.look ?? {}), ...(l.look ? { preset_id: '' } : {}) })); redraw(); };
  return h('div', { class: 'layout-cards', role: 'list' }, LAYOUTS().map((l) => h('button', {
    class: 'layout-card', type: 'button', role: 'listitem', 'aria-pressed': String(l.id === now), dataset: { key: `layout-${l.id}`, layout: l.id }, onclick: pick(l) },
  layoutThumb(l.entry),
  h('span', { class: 'layout-name' }, l.name), h('span', { class: 'layout-hint dim' }, l.hint))));
}

export function renderLayout(host, redraw) {
  const ui = currentUi();
  host.replaceChildren(
    ...(LAYOUTS().length > 1 ? [    h('div', { class: 'layout-pick' }, h('div', { class: 'layout-pick-head' }, h('span', { class: 'layout-pick-title' }, tr('layouts.app_layout')),
      h('span', { class: 'dim t-small' }, tr('layouts.app_layout_hint'))), layoutPicker(ui, redraw))] : []),   // one layout needs no picker; it appears when another is registered
    field(tr('settings_layout.navigation'), segmented({ name: 'nav', label: tr('settings_layout.navigation'), value: ui.nav, onChange: (nav) => { commit({ nav }); redraw(); },
      options: [['sidebar', tr('settings_layout.sidebar')], ['top', tr('settings_layout.top_tabs')]] })),
    field(tr('settings_layout.compact_sidebar'), toggle({ name: 'nav_compact', label: tr('settings_layout.compact_sidebar'), checked: ui.nav_compact, disabled: ui.nav !== 'sidebar',
      onChange: (next) => setRailCompact(next) }), tr('settings_layout.compact_sidebar_hint')),
    field(tr('settings_layout.title_bar'), toggle({ name: 'title_bar', label: tr('settings_layout.title_bar'), checked: ui.title_bar,
      onChange: (title_bar) => commit({ title_bar }) }), tr('settings_layout.title_bar_hint')),
    field(tr('settings_layout.tabs'), tabList(ui, redraw, host), tr('settings_layout.drag_to_reorder_or_use_the')),
    field(tr('settings_layout.density'), segmented({ name: 'density', label: tr('settings_layout.density'), value: ui.density, onChange: (density) => commit({ density }),
      options: [['comfortable', tr('settings_layout.comfortable')], ['compact', tr('settings_layout.compact')]] })),
    field(tr('settings_layout.corner_radius'), slider({ name: 'radius', label: tr('settings_layout.corner_radius'), min: 0, max: 24, value: ui.radius, unit: ' px',
      onInput: (radius) => preview({ radius }), onCommit: (radius) => commit({ radius }) })),
    field(tr('settings_layout.font'), select({ name: 'font', label: tr('settings_layout.font'), options: FONTS, value: ui.font, onChange: (font) => commit({ font }) }),
      tr('settings_layout.inter_ships_with_the_app_the')),
    field(tr('settings_layout.reduce_motion'), toggle({ name: 'motion', label: tr('settings_layout.reduce_motion'), checked: ui.reduced_motion,
      onChange: (reduced_motion) => commit({ reduced_motion }) }), tr('settings_layout.turns_off_animations_and_transitions')),
    field(tr('settings_layout.reduce_transparency'), toggle({ name: 'transparency', label: tr('settings_layout.reduce_transparency'), checked: ui.reduced_transparency,
      onChange: (reduced_transparency) => commit({ reduced_transparency }) }), tr('settings_layout.uses_solid_surfaces_instead_of_glass')));
}
