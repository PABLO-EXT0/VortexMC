// Fully drawn select. The native <select> stays in the DOM as the source of truth (value, change events, forms,
// tests), invisible under a face button; the list that opens is our menu (role listbox), not the system's.
// Long lists get a search field. Pages that set select.value, .disabled or the options in code see the face follow.
import { h } from './dom.js';
import { icon } from './icons.js';
import { openMenu } from './menu.js';

const PROTO = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value');

export function enhanceSelect(native, { label } = {}) {
  native.classList.remove('select');
  native.classList.add('select-native');
  native.tabIndex = -1;
  native.setAttribute('aria-hidden', 'true');
  const name = label || native.getAttribute('aria-label') || '';
  const text = h('span', { class: 'select-face-text' });
  const face = h('button', { class: 'select select-face', type: 'button', role: 'combobox', 'aria-haspopup': 'listbox', 'aria-expanded': 'false', 'aria-label': name,
    dataset: native.dataset.key ? { key: `${native.dataset.key}-face` } : {} }, text);
  const wrap = h('div', { class: 'select-wrap' }, native, face, icon('chevron-down'));
  let menu = null;

  const sync = () => {
    const opt = native.selectedOptions[0];
    text.textContent = opt?.textContent ?? '';
    text.classList.toggle('is-placeholder', !opt || opt.value === '' && !!native.dataset.placeholder);
    face.title = native.title || opt?.textContent || '';
    face.disabled = native.disabled;
    face.setAttribute('aria-invalid', native.getAttribute('aria-invalid') ?? 'false');
  };
  const choose = (value) => {
    if (native.value === value) return;
    PROTO.set.call(native, value);
    sync();
    native.dispatchEvent(new Event('input', { bubbles: true }));
    native.dispatchEvent(new Event('change', { bubbles: true }));
  };
  const items = () => {
    const out = [];
    for (const node of native.children) {
      const opts = node.tagName === 'OPTGROUP' ? [...node.children] : [node];
      if (node.tagName === 'OPTGROUP') out.push({ group: node.label });
      for (const o of opts) out.push({ id: o.value, label: o.textContent, selected: o.selected, disabled: o.disabled, onSelect: () => choose(o.value) });
    }
    return out;
  };
  const open = (keyboard = false) => {
    if (face.disabled) return;
    if (menu?.isOpen()) { menu.close('toggle'); return; }
    face.setAttribute('aria-expanded', 'true');
    menu = openMenu({ anchor: face, role: 'listbox', keyboard, label: name, items: items(), minWidth: face.getBoundingClientRect().width,
      onClose: () => face.setAttribute('aria-expanded', 'false') });
    face.setAttribute('aria-controls', menu.el.querySelector('.menu-scroll').id);
  };
  face.addEventListener('click', (e) => open(e.detail === 0));
  face.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp' || e.key === 'Enter' || e.key === ' ') { e.preventDefault(); if (!menu?.isOpen()) open(true); return; }
    // Typing on the closed face picks the next option starting with that letter, like the native control.
    if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const list = [...native.options].filter((o) => !o.disabled);
      const at = list.findIndex((o) => o.selected);
      const next = [...list.slice(at + 1), ...list.slice(0, at + 1)].find((o) => o.textContent.toLowerCase().startsWith(e.key.toLowerCase()));
      if (next) choose(next.value);
    }
  });
  // Something focused the native control (a redraw restoring focus by data-key): hand focus to the face.
  native.addEventListener('focus', () => face.focus({ preventScroll: true }));
  native.addEventListener('change', sync);
  Object.defineProperty(native, 'value', { configurable: true, get: () => PROTO.get.call(native), set: (v) => { PROTO.set.call(native, v); sync(); } });
  new MutationObserver(sync).observe(native, { attributes: true, childList: true, subtree: true, attributeFilter: ['disabled', 'title', 'aria-invalid', 'selected'] });
  sync();
  return wrap;
}
