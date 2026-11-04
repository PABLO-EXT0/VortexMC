// Settings > Layout: navigation, tab order and visibility, density, shape, font, motion.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { field, segmented, select, slider, toggle } from '../../components/controls.js';
import { FONTS } from '../../presets.js';
import { ROUTES, orderedRoutes } from '../../routes.js';
import { commit, currentUi, preview } from '../../theme.js';
import { flip } from '../../motion.js';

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
    h('button', { class: 'btn btn-ghost btn-icon', type: 'button', disabled: i === 0, 'aria-label': `Move ${r.label} up`, dataset: { key: `up-${r.id}` }, onclick: () => move(i, i - 1) }, icon('chevron-up')),
    h('button', { class: 'btn btn-ghost btn-icon', type: 'button', disabled: i === routes.length - 1, 'aria-label': `Move ${r.label} down`, dataset: { key: `down-${r.id}` }, onclick: () => move(i, i + 1) }, icon('chevron-down')),
    h('button', { class: 'btn btn-ghost btn-icon', type: 'button', disabled: locked, title: locked ? 'Settings always stays visible' : null,
      'aria-label': `${hidden ? 'Show' : 'Hide'} ${r.label}`, 'aria-pressed': String(hidden), dataset: { key: `hide-${r.id}` }, onclick: () => setHidden(r.id, !hidden) }, icon(hidden ? 'eye-off' : 'eye')));
  });
  return h('ul', { class: 'tab-list' }, rows);
}

export function renderLayout(host, redraw) {
  const ui = currentUi();
  host.replaceChildren(
    field('Navigation', segmented({ name: 'nav', label: 'Navigation', value: ui.nav, onChange: (nav) => commit({ nav }),
      options: [['sidebar', 'Sidebar'], ['top', 'Top tabs']] })),
    field('Tabs', tabList(ui, redraw, host), 'Drag to reorder, or use the arrows. Hidden tabs keep working by link.'),
    field('Density', segmented({ name: 'density', label: 'Density', value: ui.density, onChange: (density) => commit({ density }),
      options: [['comfortable', 'Comfortable'], ['compact', 'Compact']] })),
    field('Corner radius', slider({ name: 'radius', label: 'Corner radius', min: 0, max: 24, value: ui.radius, unit: ' px',
      onInput: (radius) => preview({ radius }), onCommit: (radius) => commit({ radius }) })),
    field('Font', select({ name: 'font', label: 'Font', options: FONTS, value: ui.font, onChange: (font) => commit({ font }) }),
      'Inter ships with the app. The other choices use fonts already on your computer, so they vary by system.'),
    field('Reduce motion', toggle({ name: 'motion', label: 'Reduce motion', checked: ui.reduced_motion,
      onChange: (reduced_motion) => commit({ reduced_motion }) }), 'Turns off animations and transitions.'),
    field('Reduce transparency', toggle({ name: 'transparency', label: 'Reduce transparency', checked: ui.reduced_transparency,
      onChange: (reduced_transparency) => commit({ reduced_transparency }) }), 'Uses solid surfaces instead of glass and background tints.'));
}
