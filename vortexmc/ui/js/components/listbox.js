// A select whose options need more than a line: groups, a meta line, a badge. A button that opens the shared menu
// engine (menu.js) as a listbox, so it grows from the button, has typeahead and a search field when long, and gives
// focus back to the button. groups: [{ label, badge, options: [{ value, label, meta, badge, disabled }] }]
import { h } from './dom.js';
import { icon } from './icons.js';
import { openMenu } from './menu.js';

export function listbox({ name, label, groups, value, onChange, disabled = false }) {
  const all = groups.flatMap((g) => g.options);
  let current = value;
  let menu = null;
  const face = h('span', {});
  const button = h('button', { class: 'listbox-button', type: 'button', role: 'combobox', 'aria-label': label, 'aria-haspopup': 'listbox', 'aria-expanded': 'false',
    disabled: disabled || null, dataset: { key: name } }, face, icon('chevron-down'));
  const el = h('div', { class: 'listbox' }, button);
  const body = (o) => [h('span', { class: 'listbox-main' }, h('span', { class: 'listbox-title' }, o.label), o.meta ? h('span', { class: 'listbox-meta' }, o.meta) : null), o.badge ?? null];
  const drawFace = () => {
    const chosen = all.find((o) => o.value === current);
    face.replaceChildren(h('span', { class: 'row' }, ...(chosen ? body(chosen) : [])));
  };
  const pick = (o) => {
    if (o.value === current) return;
    current = o.value;
    drawFace();
    onChange(o.value);
  };
  // Badges are nodes: each opening needs its own copy, the face keeps the original.
  const copy = (n) => (n ? n.cloneNode(true) : null);
  const items = () => groups.flatMap((g) => [
    ...(g.label ? [{ group: g.label, badge: copy(g.badge) }] : []),
    ...g.options.map((o) => ({ id: o.value, label: o.label, meta: o.meta, badge: copy(o.badge), disabled: o.disabled, selected: o.value === current, onSelect: () => pick(o) })),
  ]);
  const open = (keyboard = false) => {
    if (menu?.isOpen()) { menu.close('toggle'); return; }
    button.setAttribute('aria-expanded', 'true');
    menu = openMenu({ anchor: button, role: 'listbox', keyboard, label, items: items(), minWidth: button.getBoundingClientRect().width,
      onClose: () => button.setAttribute('aria-expanded', 'false') });
    button.setAttribute('aria-controls', menu.el.querySelector('.menu-scroll').id);
  };
  button.addEventListener('click', (e) => open(e.detail === 0));
  button.addEventListener('keydown', (e) => { if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && !menu?.isOpen()) { e.preventDefault(); open(true); } });
  drawFace();
  return el;
}
