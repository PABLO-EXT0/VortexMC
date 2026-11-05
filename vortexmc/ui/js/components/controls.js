// Form controls. Each sets data-key so focus survives a redraw. Styles: forms.css.
import { h } from './dom.js';
import { icon } from './icons.js';

export function field(label, control, hint) {
  return h('div', { class: 'setting' },
    h('div', { class: 'setting-text' }, h('div', { class: 'setting-label' }, label), hint ? h('div', { class: 'dim setting-hint' }, hint) : null),
    h('div', { class: 'setting-control' }, control));
}

// A labelled form field for dialogs and forms: label above, hint or error below the control.
export function formField({ label, control, hint, error, id }) {
  if (id) control.id = id;
  const labelEl = h('label', { for: id ?? null }, label);
  const note = error
    ? h('div', { class: 'field-error', role: 'alert' }, icon('circle-x'), error)
    : hint ? h('div', { class: 'field-hint' }, hint) : null;
  if (error) control.setAttribute('aria-invalid', 'true');
  return h('div', { class: 'field' }, labelEl, control, note);
}

// Radio group: arrow keys move between options natively.
export function segmented({ name, label, options, value, onChange }) {
  return h('div', { class: 'segmented', role: 'radiogroup', 'aria-label': label }, options.map(([v, text]) =>
    h('label', { class: 'segment' },
      h('input', { type: 'radio', name, value: v, checked: v === value, dataset: { key: `${name}-${v}` }, onchange: () => onChange(v) }),
      h('span', {}, text))));
}

export function toggle({ name, label, checked, onChange, disabled = false }) {
  return h('label', { class: 'toggle' },
    h('input', { type: 'checkbox', role: 'switch', 'aria-label': label, checked, disabled: disabled || null, dataset: { key: name }, onchange: (e) => onChange(e.target.checked) }),
    h('span', { class: 'toggle-track', 'aria-hidden': 'true' }));
}

export function checkbox({ name, label, checked, onChange, disabled = false }) {
  return h('label', { class: 'check' },
    h('input', { type: 'checkbox', checked, disabled: disabled || null, dataset: { key: name }, onchange: (e) => onChange(e.target.checked) }),
    h('span', { class: 'check-box', 'aria-hidden': 'true' }, icon('check')),
    h('span', { class: 'check-text' }, label));
}

// Several radios; use segmented for short option sets in a toolbar.
export function radioGroup({ name, label, options, value, onChange }) {
  return h('div', { class: 'stack', role: 'radiogroup', 'aria-label': label }, options.map(([v, text]) =>
    h('label', { class: 'check' },
      h('input', { type: 'radio', name, value: v, checked: v === value, dataset: { key: `${name}-${v}` }, onchange: () => onChange(v) }),
      h('span', { class: 'check-box', 'aria-hidden': 'true' }),
      h('span', { class: 'check-text' }, text))));
}

// onInput fires while dragging (preview), onCommit when released or changed by keyboard.
export function slider({ name, label, min, max, step = 1, value, unit = '', onInput, onCommit, disabled = false }) {
  const output = h('output', { class: 'slider-value' }, `${value}${unit}`);
  const fill = (v) => `${((v - min) / (max - min)) * 100}%`;
  const input = h('input', { class: 'slider', type: 'range', min, max, step, value, disabled, 'aria-label': label, dataset: { key: name },
    style: { '--fill': fill(value) },
    oninput: (e) => { output.textContent = `${e.target.value}${unit}`; e.target.style.setProperty('--fill', fill(Number(e.target.value))); onInput?.(Number(e.target.value)); },
    onchange: (e) => onCommit(Number(e.target.value)) });
  return h('div', { class: 'slider-row' }, input, output);
}

// Wraps a native <select> so the closed control is fully styled (the list that opens is the system's).
export function selectBox(el) {
  return h('div', { class: 'select-wrap' }, el, icon('chevron-down'));
}

// The full text of the chosen option is also the tooltip, so a long label cut by the width is still readable.
// Returns the wrapper; the <select> is wrapper.firstChild.
export function select({ name, label, options, value, onChange }) {
  const el = h('select', { class: 'select', 'aria-label': label, dataset: { key: name },
    onchange: (e) => { e.target.title = e.target.selectedOptions[0]?.textContent ?? ''; onChange(e.target.value); } },
    options.map(([v, text]) => h('option', { value: v, selected: v === value, title: text }, text)));
  el.title = el.selectedOptions[0]?.textContent ?? '';
  return selectBox(el);
}

// Options that need a sentence each: a radio group drawn as cards, so arrow keys and screen readers work as usual.
// options: [[id, title, description, iconName?], ...]
export function choiceCards({ name, label, options, value, onChange }) {
  return h('div', { class: 'choices', role: 'radiogroup', 'aria-label': label }, options.map(([id, title, text, iconName]) => h('label', { class: 'choice' },
    h('input', { class: 'sr-only', type: 'radio', name, value: id, checked: id === value, onchange: () => onChange(id) }),
    h('span', { class: 'choice-body' },
      h('span', { class: 'choice-title' }, iconName ? icon(iconName, 16) : null, title),
      h('span', { class: 'choice-text' }, text)))));
}

// Tabs: role=tablist with arrow-key navigation. Panels are up to the caller (use data from onChange).
export function tabs({ name, label, items, value, onChange, panel = null }) {
  const list = h('div', { class: 'tabs', role: 'tablist', 'aria-label': label });
  const buttons = items.map(([id, text, disabled]) => h('button', {
    class: 'tab', type: 'button', role: 'tab', id: `${name}-tab-${id}`, disabled: disabled || null, dataset: { key: `${name}-${id}` },
    'aria-selected': String(id === value), tabindex: id === value ? '0' : '-1', 'aria-controls': panel?.id ?? null,
    onclick: () => choose(id) }, text));
  if (panel) { panel.setAttribute('role', 'tabpanel'); panel.setAttribute('aria-labelledby', `${name}-tab-${value}`); panel.tabIndex = 0; }
  const choose = (id) => {
    buttons.forEach((b, i) => { const on = items[i][0] === id; b.setAttribute('aria-selected', String(on)); b.tabIndex = on ? 0 : -1; });
    panel?.setAttribute('aria-labelledby', `${name}-tab-${id}`);
    onChange(id);
  };
  list.addEventListener('keydown', (e) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!step && e.key !== 'Home' && e.key !== 'End') return;
    const enabled = buttons.filter((b) => !b.disabled);
    const at = enabled.indexOf(document.activeElement);
    const next = e.key === 'Home' ? enabled[0] : e.key === 'End' ? enabled.at(-1) : enabled[(at + step + enabled.length) % enabled.length];
    e.preventDefault();
    next.focus();
    next.click();
  });
  list.append(...buttons);
  return list;
}
