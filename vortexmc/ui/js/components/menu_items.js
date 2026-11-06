// Menu rows: draws one entry and filters a list for the search field. Text goes in as text nodes only (labels can be
// instance or mod names), the match is wrapped in <mark> by splitting text, never by building HTML.
import { h } from './dom.js';
import { icon } from './icons.js';

let seq = 0;
export const uid = () => `mn${++seq}`;

// Kinds: { separator: true } | { group: 'Label' } | an item. An item is
// { id, key, label, meta, icon, hint, badge, lead, checked, radio, selected, disabled, danger, keywords, items, onSelect, keepOpen }
export const isAction = (it) => it && !it.separator && it.group == null;

export function roleOf(it, listRole) {
  if (listRole === 'listbox') return 'option';
  if (it.radio) return 'menuitemradio';
  if (typeof it.checked === 'boolean') return 'menuitemcheckbox';
  return 'menuitem';
}

function marked(text, query) {
  const s = String(text ?? '');
  const at = query ? s.toLowerCase().indexOf(query.toLowerCase()) : -1;
  if (at < 0) return [s];
  return [s.slice(0, at), h('mark', {}, s.slice(at, at + query.length)), s.slice(at + query.length)];
}

export function renderItem(it, { id, listRole, query, showMarks }) {
  const role = roleOf(it, listRole);
  const on = listRole === 'listbox' ? !!it.selected : it.checked;
  const attrs = {
    class: `menu-item${it.danger ? ' danger' : ''}`, id, role, tabindex: '-1', dataset: it.key ? { key: it.key } : undefined,
    'aria-disabled': it.disabled ? 'true' : null,
    'aria-haspopup': it.items ? 'menu' : null, 'aria-expanded': it.items ? 'false' : null,
  };
  if (role === 'option') attrs['aria-selected'] = String(on);
  else if (role !== 'menuitem') attrs['aria-checked'] = String(!!on);
  return h('div', attrs,
    showMarks ? h('span', { class: 'menu-item-mark', 'aria-hidden': 'true' }, icon('check')) : null,
    it.lead ?? (it.icon ? icon(it.icon) : null),
    h('span', { class: 'menu-item-text' },
      h('span', { class: 'menu-item-label' }, ...marked(it.label, query)),
      it.meta ? h('span', { class: 'menu-item-meta' }, ...marked(it.meta, query)) : null),
    it.badge ?? null,
    it.hint ? h('span', { class: 'menu-item-hint' }, it.hint) : null,
    it.items ? h('span', { class: 'menu-item-more', 'aria-hidden': 'true' }, icon('chevron-right')) : null);
}

// Items matching the query; group headers and separators stay only where an item under them is left.
export function filterItems(items, query) {
  const q = query.trim().toLowerCase();
  if (!q) return items;
  const hit = (it) => [it.label, it.meta, ...(it.keywords ?? [])].some((v) => String(v ?? '').toLowerCase().includes(q));
  const out = [];
  let group = null;
  for (const it of items) {
    if (it.group != null) { group = it; continue; }
    if (it.separator) continue;
    if (!hit(it)) continue;
    if (group) { out.push(group); group = null; }
    out.push(it);
  }
  return out;
}

// Typeahead: the next enabled item after `from` whose label starts with the typed text.
export function typeahead(items, buffer, from) {
  const n = items.length;
  for (let k = 1; k <= n; k++) {
    const i = (from + k) % n;
    if (!items[i].disabled && String(items[i].label).toLowerCase().startsWith(buffer)) return i;
  }
  return -1;
}
