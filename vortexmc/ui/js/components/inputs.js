// Text input with an icon, a clear button and an optional floating label; number stepper. Styles: forms.css.
import { h } from './dom.js';
import { icon } from './icons.js';
import { t } from '../i18n.js';

const REPEAT_WAIT_MS = 400;   // hold a stepper button this long and it starts repeating
const REPEAT_EVERY_MS = 70;

// float: the label sits inside the field and rises when it has focus or a value. clearable: an x empties the field.
export function textInput({ name, label, value = '', placeholder, type = 'text', iconName, clearable = false, float = false, invalid = false, onInput, onCommit, ...rest }) {
  const input = h('input', { class: 'input', type, value, placeholder: float ? ' ' : placeholder ?? null, 'aria-label': float ? null : label, 'aria-invalid': invalid ? 'true' : null,
    dataset: { key: name }, spellcheck: 'false', ...rest });
  const clear = clearable ? h('button', { class: 'btn btn-ghost btn-icon btn-sm input-action', type: 'button', 'aria-label': t('ui.clear'), hidden: !value,
    onclick: () => { input.value = ''; clear.hidden = true; input.focus(); onInput?.(''); onCommit?.(''); } }, icon('x')) : null;
  input.addEventListener('input', () => { if (clear) clear.hidden = !input.value; onInput?.(input.value); });
  input.addEventListener('change', () => onCommit?.(input.value));
  input.addEventListener('keydown', (e) => { if (e.key === 'Escape' && clearable && input.value) { e.stopPropagation(); clear.click(); } });
  if (float) {
    const id = `${name}-input`;
    input.id = id;
    return h('div', { class: 'float' }, input, h('label', { for: id }, label));
  }
  const cls = `input-box${iconName ? ' has-icon' : ''}${clearable ? ' has-action' : ''}`;
  return h('div', { class: cls }, iconName ? icon(iconName) : null, input, clear);
}

// Minus, value, plus. Typing works too; the value is kept inside min..max and on the step. Hold a button to repeat.
// blank: 0 shows as an empty field with the placeholder (0 = use the default). snap: false keeps a typed value off the step.
export function numberStepper({ name, label, min = -Infinity, max = Infinity, step = 1, value, unit = '', onChange, disabled = false, blank = false, placeholder, snap = true }) {
  const fit = (v) => {
    if (!Number.isFinite(v)) return value;
    const stepped = snap ? Math.round((v - (Number.isFinite(min) ? min : 0)) / step) * step + (Number.isFinite(min) ? min : 0) : v;
    return Math.min(max, Math.max(min, Number(stepped.toFixed(6))));
  };
  let current = fit(value);
  const shown = (v) => (blank && v === 0 ? '' : String(v));
  const input = h('input', { class: 'input', type: 'text', inputmode: 'numeric', value: shown(current), placeholder: placeholder ?? null, 'aria-label': label, role: 'spinbutton',
    'aria-valuemin': Number.isFinite(min) ? String(min) : null, 'aria-valuemax': Number.isFinite(max) ? String(max) : null, 'aria-valuenow': String(current),
    disabled: disabled || null, dataset: { key: name } });
  const minus = h('button', { class: 'btn btn-ghost btn-icon btn-sm', type: 'button', tabindex: '-1', 'aria-label': t('ui.decrease', { label }), disabled: disabled || null }, icon('minus'));
  const plus = h('button', { class: 'btn btn-ghost btn-icon btn-sm', type: 'button', tabindex: '-1', 'aria-label': t('ui.increase', { label }), disabled: disabled || null }, icon('plus'));
  const box = h('div', { class: 'stepper' }, minus, input, unit ? h('span', { class: 'stepper-unit', 'aria-hidden': 'true' }, unit) : null, plus);
  const set = (v, commit = true) => {
    const next = fit(v);
    input.value = shown(next);
    input.setAttribute('aria-valuenow', String(next));
    box.classList.remove('is-invalid');
    minus.disabled = disabled || next <= min;
    plus.disabled = disabled || next >= max;
    if (next !== current) { current = next; if (commit) onChange?.(next); }
  };
  const hold = (btn, dir) => {
    let wait = 0, every = 0;
    const stop = () => { clearTimeout(wait); clearInterval(every); };
    btn.addEventListener('pointerdown', (e) => {
      if (btn.disabled || e.button !== 0) return;
      set(current + dir * step);
      wait = setTimeout(() => { every = setInterval(() => set(current + dir * step), REPEAT_EVERY_MS); }, REPEAT_WAIT_MS);
    });
    ['pointerup', 'pointerleave', 'pointercancel'].forEach((ev) => btn.addEventListener(ev, stop));
    btn.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); set(current + dir * step); } });
  };
  hold(minus, -1);
  hold(plus, 1);
  input.addEventListener('keydown', (e) => {
    const d = { ArrowUp: step, ArrowDown: -step, PageUp: step * 10, PageDown: -step * 10 }[e.key];
    if (d) { e.preventDefault(); set(current + d); }
    else if (e.key === 'Home' && Number.isFinite(min)) { e.preventDefault(); set(min); }
    else if (e.key === 'End' && Number.isFinite(max)) { e.preventDefault(); set(max); }
  });
  input.addEventListener('input', () => box.classList.toggle('is-invalid', input.value.trim() !== '' && !Number.isFinite(Number(input.value))));
  input.addEventListener('change', () => set(Number(input.value)));
  set(current, false);
  return box;
}
