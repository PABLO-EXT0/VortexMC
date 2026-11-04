// Form controls for settings pages. Each sets data-key so focus survives a redraw.
import { h } from './dom.js';

export function field(label, control, hint) {
  return h('div', { class: 'setting' },
    h('div', { class: 'setting-text' }, h('div', { class: 'setting-label' }, label), hint ? h('div', { class: 'dim setting-hint' }, hint) : null),
    h('div', { class: 'setting-control' }, control));
}

// Radio group: arrow keys move between options natively.
export function segmented({ name, label, options, value, onChange }) {
  return h('div', { class: 'segmented', role: 'radiogroup', 'aria-label': label }, options.map(([v, text]) =>
    h('label', { class: 'segment' },
      h('input', { type: 'radio', name, value: v, checked: v === value, dataset: { key: `${name}-${v}` }, onchange: () => onChange(v) }),
      h('span', {}, text))));
}

export function toggle({ name, label, checked, onChange }) {
  return h('label', { class: 'toggle' },
    h('input', { type: 'checkbox', role: 'switch', 'aria-label': label, checked, dataset: { key: name }, onchange: (e) => onChange(e.target.checked) }),
    h('span', { class: 'toggle-track', 'aria-hidden': 'true' }));
}

// onInput fires while dragging (preview), onCommit when released or changed by keyboard.
export function slider({ name, label, min, max, step = 1, value, unit = '', onInput, onCommit }) {
  const output = h('output', { class: 'slider-value' }, `${value}${unit}`);
  const input = h('input', { class: 'slider', type: 'range', min, max, step, value, 'aria-label': label, dataset: { key: name },
    oninput: (e) => { output.textContent = `${e.target.value}${unit}`; onInput?.(Number(e.target.value)); },
    onchange: (e) => onCommit(Number(e.target.value)) });
  return h('div', { class: 'slider-row' }, input, output);
}

// The full text of the chosen option is also the tooltip, so a long label cut by the width is still readable.
export function select({ name, label, options, value, onChange }) {
  const el = h('select', { class: 'select', 'aria-label': label, dataset: { key: name },
    onchange: (e) => { e.target.title = e.target.selectedOptions[0]?.textContent ?? ''; onChange(e.target.value); } },
    options.map(([v, text]) => h('option', { value: v, selected: v === value, title: text }, text)));
  el.title = el.selectedOptions[0]?.textContent ?? '';
  return el;
}
