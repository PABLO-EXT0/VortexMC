// A fully styled select: a button that opens a grouped list. Arrow keys, Home, End, Enter and Esc work, and focus returns
// to the button. groups: [{ label, badge, options: [{ value, label, meta, badge, disabled }] }]
import { h } from './dom.js';
import { icon } from './icons.js';
import { dismissable, menuKeys } from './popover.js';

const POP_ROOM_PX = 320;

export function listbox({ name, label, groups, value, onChange, disabled = false }) {
  const all = groups.flatMap((g) => g.options);
  let current = value;
  const face = h('span', {});
  const pop = h('div', { class: 'listbox-pop', role: 'listbox', 'aria-label': label, id: `${name}-list`, hidden: true });
  const button = h('button', { class: 'listbox-button', type: 'button', role: 'combobox', 'aria-label': label, 'aria-haspopup': 'listbox', 'aria-expanded': 'false', 'aria-controls': pop.id,
    disabled: disabled || null, dataset: { key: name }, onclick: () => (pop.hidden ? open() : close()) }, face, icon('chevron-down'));
  const el = h('div', { class: 'listbox' }, button, pop);
  const body = (o) => [h('span', { class: 'listbox-main' }, h('span', { class: 'listbox-title' }, o.label), o.meta ? h('span', { class: 'listbox-meta' }, o.meta) : null), o.badge ?? null];
  const drawFace = () => {
    const chosen = all.find((o) => o.value === current);
    face.replaceChildren(h('span', { class: 'row' }, ...(chosen ? body(chosen) : [])));
  };
  const options = () => [...pop.querySelectorAll('.listbox-option:not([aria-disabled="true"])')];
  const close = () => { pop.hidden = true; button.setAttribute('aria-expanded', 'false'); };
  const pick = (o) => {
    close();
    button.focus();
    if (o.value === current) return;
    current = o.value;
    drawFace();
    onChange(o.value);
  };
  function open() {
    const rows = groups.flatMap((g) => [
      h('div', { class: 'listbox-group', role: 'presentation' }, g.badge ?? null, g.label),
      ...g.options.map((o) => h('button', { class: 'listbox-option', type: 'button', role: 'option', tabindex: '-1', 'aria-selected': String(o.value === current), 'aria-disabled': o.disabled ? 'true' : null,
        onclick: () => { if (!o.disabled) pick(o); } }, ...body(o))),
    ]);
    pop.replaceChildren(...rows);
    el.classList.toggle('is-up', window.innerHeight - button.getBoundingClientRect().bottom < POP_ROOM_PX);
    pop.hidden = false;
    button.setAttribute('aria-expanded', 'true');
    (pop.querySelector('[aria-selected="true"]') ?? options()[0])?.focus();
  }
  menuKeys(pop, { items: options, close });
  dismissable(el, { isOpen: () => !pop.hidden, close, trigger: button });
  button.addEventListener('keydown', (e) => { if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && pop.hidden) { e.preventDefault(); open(); } });
  drawFace();
  return el;
}
