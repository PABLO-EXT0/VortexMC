// Form controls. Each sets data-key so focus survives a redraw. Styles: forms.css.
import { h } from './dom.js';
import { icon } from './icons.js';
import { glide } from './glide.js';
import { enhanceSelect } from './select.js';
export { numberStepper, textInput } from './inputs.js';

export function field(label, control, hint) {
  return h('div', { class: 'setting' },
    h('div', { class: 'setting-text' }, h('div', { class: 'setting-label' }, label), hint ? h('div', { class: 'dim setting-hint' }, hint) : null),
    h('div', { class: 'setting-control' }, control));
}

// A labelled form field for dialogs and forms: label above, hint, error or success note below the control.
export function formField({ label, control, hint, error, ok, id }) {
  if (id) control.id = id;
  const labelEl = h('label', { for: id ?? null }, label);
  const note = error
    ? h('div', { class: 'field-error', role: 'alert' }, icon('circle-x'), error)
    : ok ? h('div', { class: 'field-ok' }, icon('circle-check'), ok)
      : hint ? h('div', { class: 'field-hint' }, hint) : null;
  if (error) control.setAttribute('aria-invalid', 'true');
  return h('div', { class: 'field' }, labelEl, control, note);
}

// Radio group drawn as one control; a raised tile glides to the chosen option. Arrow keys move natively.
export function segmented({ name, label, options, value, onChange, disabled = false }) {
  const el = h('div', { class: 'segmented', role: 'radiogroup', 'aria-label': label }, options.map(([v, text, iconName]) =>
    h('label', { class: 'segment' },
      h('input', { type: 'radio', name, value: v, checked: v === value, disabled: disabled || null, dataset: { key: `${name}-${v}` },
        onchange: () => { tile.move(); onChange(v); } }),
      h('span', {}, iconName ? icon(iconName) : null, text))));
  const tile = glide(el, 'tile', () => el.querySelector('input:checked + span'));
  return el;
}

export function toggle({ name, label, checked, onChange, disabled = false }) {
  return h('label', { class: 'toggle' },
    h('input', { type: 'checkbox', role: 'switch', 'aria-label': label, checked, disabled: disabled || null, dataset: { key: name }, onchange: (e) => onChange(e.target.checked) }),
    h('span', { class: 'toggle-track', 'aria-hidden': 'true' }));
}

// indeterminate: the "some of them" state (a parent box over a list).
export function checkbox({ name, label, hint, checked, indeterminate = false, onChange, disabled = false }) {
  const input = h('input', { type: 'checkbox', checked, disabled: disabled || null, dataset: { key: name }, onchange: (e) => onChange(e.target.checked) });
  input.indeterminate = indeterminate;
  return h('label', { class: 'check' }, input,
    h('span', { class: 'check-box', 'aria-hidden': 'true' }, icon('check')),
    h('span', { class: 'check-text' }, label, hint ? h('span', { class: 'check-hint' }, hint) : null));
}

// Several radios; use segmented for short option sets in a toolbar.
export function radioGroup({ name, label, options, value, onChange }) {
  return h('div', { class: 'stack', role: 'radiogroup', 'aria-label': label }, options.map(([v, text, disabled]) =>
    h('label', { class: 'check' },
      h('input', { type: 'radio', name, value: v, checked: v === value, disabled: disabled || null, dataset: { key: `${name}-${v}` }, onchange: () => onChange(v) }),
      h('span', { class: 'check-box', 'aria-hidden': 'true' }),
      h('span', { class: 'check-text' }, text))));
}

// onInput fires while dragging (preview), onCommit when released or changed by keyboard. format(v) draws the value.
export function slider({ name, label, min, max, step = 1, value, unit = '', format, onInput, onCommit, disabled = false }) {
  const show = (v) => (format ? format(v) : `${v}${unit}`);
  const output = h('output', { class: 'slider-value' }, show(value));
  const bubble = h('span', { class: 'slider-bubble', 'aria-hidden': 'true' }, show(value));
  const paint = (el, v) => {
    const f = (v - min) / (max - min);
    el.style.setProperty('--fill', `${f * 100}%`);
    el.parentElement?.style.setProperty('--f', String(f));
    output.textContent = show(v);
    bubble.textContent = show(v);
  };
  const input = h('input', { class: 'slider', type: 'range', min, max, step, value, disabled, 'aria-label': label, dataset: { key: name },
    oninput: (e) => { paint(e.target, Number(e.target.value)); onInput?.(Number(e.target.value)); },
    onchange: (e) => onCommit(Number(e.target.value)) });
  const box = h('div', { class: 'slider-box' }, input, bubble);
  paint(input, value);
  return h('div', { class: 'slider-row' }, box, output);
}

// Upgrades a native <select> to the drawn one (select.js). Returns the wrapper; the <select> is wrapper.firstChild.
export function selectBox(el) {
  return enhanceSelect(el);
}

// The full text of the chosen option is also the tooltip, so a long label cut by the width is still readable.
// Returns the wrapper; the <select> is wrapper.firstChild.
export function select({ name, label, options, value, onChange, disabled = false, placeholder }) {
  const el = h('select', { class: 'select', 'aria-label': label, dataset: placeholder ? { key: name, placeholder: '1' } : { key: name }, disabled: disabled || null,
    onchange: (e) => { e.target.title = e.target.selectedOptions[0]?.textContent ?? ''; onChange(e.target.value); } },
    placeholder ? h('option', { value: '', disabled: true, selected: value === '' || value == null }, placeholder) : null,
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

// Plays the tab panel's entrance from the side of the newly picked tab (dir 1 = to the right, -1 = to the left).
export function swapPanel(panel, dir) {
  panel.classList.remove('panel-in', 'is-fwd', 'is-back');
  void panel.offsetWidth;
  panel.classList.add('panel-in', dir < 0 ? 'is-back' : 'is-fwd');
  panel.addEventListener('animationend', () => panel.classList.remove('panel-in', 'is-fwd', 'is-back'), { once: true });
}

// Tabs: role=tablist with arrow-key navigation and an ink line that glides to the chosen tab. Panels are up to the
// caller (use data from onChange; onChange gets the direction as its second argument for swapPanel).
// items: [[id, text, disabled?, count?]]
export function tabs({ name, label, items, value, onChange, panel = null }) {
  const list = h('div', { class: 'tabs', role: 'tablist', 'aria-label': label });
  let current = value;
  const buttons = items.map(([id, text, disabled, count]) => h('button', {
    class: 'tab', type: 'button', role: 'tab', id: `${name}-tab-${id}`, disabled: disabled || null, dataset: { key: `${name}-${id}` },
    'aria-selected': String(id === value), tabindex: id === value ? '0' : '-1', 'aria-controls': panel?.id ?? null,
    onclick: () => choose(id) }, text, count != null ? h('span', { class: 'tab-count' }, count) : null));
  if (panel) { panel.setAttribute('role', 'tabpanel'); panel.setAttribute('aria-labelledby', `${name}-tab-${value}`); panel.tabIndex = 0; }
  const index = (id) => items.findIndex((it) => it[0] === id);
  // A row wider than its box scrolls (long languages, narrow windows): keep the chosen tab in sight. Not scrollIntoView, which would also move the page.
  const reveal = () => {
    const b = buttons[index(current)];
    if (!b) return;
    const left = b.offsetLeft, right = left + b.offsetWidth;
    if (left < list.scrollLeft) list.scrollLeft = left;
    else if (right > list.scrollLeft + list.clientWidth) list.scrollLeft = right - list.clientWidth;
  };
  const choose = (id) => {
    const dir = Math.sign(index(id) - index(current)) || 1;
    const changed = id !== current;
    current = id;
    buttons.forEach((b, i) => { const on = items[i][0] === id; b.setAttribute('aria-selected', String(on)); b.tabIndex = on ? 0 : -1; });
    panel?.setAttribute('aria-labelledby', `${name}-tab-${id}`);
    ink.move();
    reveal();
    if (changed) onChange(id, dir);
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
  const ink = glide(list, 'ink', () => list.querySelector('[aria-selected="true"]'));
  requestAnimationFrame(reveal);
  // A count can arrive after the tabs are drawn. null or 0 removes it; alert paints it as something to look at.
  list.setCount = (id, count, { alert = false } = {}) => {
    const tab = buttons[index(id)];
    if (!tab) return;
    tab.querySelector('.tab-count')?.remove();
    if (count) tab.append(h('span', { class: `tab-count${alert ? ' is-alert' : ''}` }, count));
    ink.move();
  };
  return list;
}
