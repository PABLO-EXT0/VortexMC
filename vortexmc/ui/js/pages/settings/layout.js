// Settings > Interface: navigation, tab order and visibility, density, shape, font. (Reduce motion and transparency live in Motion and accessibility.)
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { choiceCards, field, segmented, select, slider, toggle } from '../../components/controls.js';
import { api } from '../../api.js';
import { LAYOUTS, layoutOf } from '../../layouts.js';
import { FONTS } from '../../presets.js';
import { ROUTES, orderedRoutes } from '../../routes.js';
import { commit, currentUi, preview } from '../../theme.js';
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
      'aria-label': tr(hidden ? 'settings_layout.show_label' : 'settings_layout.hide_label', { label: r.label }), 'aria-pressed': String(hidden), dataset: { key: `hide-${r.id}` }, onclick: () => setHidden(r.id, !hidden) }, icon(hidden ? 'eye-off' : 'eye')));
  });
  return h('ul', { class: 'tab-list' }, rows);
}

// Shown once there is more than one layout. Picking one saves its navigation, density and look (all editable afterwards)
// and reloads, because a layout may bring its own shell.
export function layoutPicker(ui) {
  const layouts = LAYOUTS();
  if (layouts.length < 2) return null;
  const pick = async (id) => {
    const l = layouts.find((x) => x.id === id);
    await api.set_config({ ui: { layout: l.id, nav: l.nav, density: l.density, preset_id: '', ...l.look } });
    location.hash = '';
    location.reload();
  };
  return field(tr('settings_layout.app_layout'), choiceCards({ name: 'layout', label: tr('settings_layout.app_layout'), value: layoutOf(ui), onChange: pick,
    options: layouts.map((l) => [l.id, l.name, l.hint, l.icon]) }), tr('settings_layout.app_layout_hint'));
}

export function renderLayout(host, redraw, { picker = true } = {}) {
  const ui = currentUi();
  host.replaceChildren(
    ...[picker ? layoutPicker(ui) : null].filter(Boolean),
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
      tr('settings_layout.inter_ships_with_the_app_the')));
}
