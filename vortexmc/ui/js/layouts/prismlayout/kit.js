// Prism Layout's widgets: the item table, the actions toolbar on the right of an instance page, group boxes and form rows.
// Pages build on these so every page has Prism's shape: list on the left, actions on the right.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { menuButton } from '../../components/menu.js';
import { formatBytes } from '../../components/format.js';
import { waitTask } from '../../components/waittask.js';
import { intlLocale, t } from '../../i18n.js';

export const NA = () => t('prismlayout.not_available');
export const size = (bytes) => (bytes == null ? '' : formatBytes(bytes));
export const when = (seconds) => {
  if (!seconds) return '';
  const d = new Date(seconds * 1000);
  return d.toLocaleString(intlLocale(), { year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: '2-digit' });
};

// table({ columns, key, multi, label, onActivate, onSelect, onContext, empty })
//   columns: [{ label, cell: (row) => node | string, cls?, width? }]
// Click picks a row; Ctrl/Shift-click and Ctrl+A pick more (multi); arrows, Home and End move; Enter and double-click activate.
export function table({ columns, key, multi = true, label, onActivate, onSelect, onContext, empty = '' }) {
  let rows = [];
  let picked = new Set();
  let anchor = null;
  const body = h('tbody');
  const note = h('div', { class: 'pl-table-empty', hidden: true });
  const el = h('div', { class: 'pl-tablebox pl-grow', tabindex: '0', role: 'grid', 'aria-label': label, 'aria-multiselectable': String(multi) },
    h('table', { class: 'pl-table' }, h('thead', {}, h('tr', {}, columns.map((c) => h('th', { class: c.cls ?? null, style: c.width ? { width: c.width } : null }, c.label)))), body), note);
  const idOf = (row) => String(key(row));
  const mark = () => {
    for (const tr of body.children) tr.setAttribute('aria-selected', String(picked.has(tr.dataset.id)));
    onSelect?.(selected());
  };
  const selected = () => rows.filter((r) => picked.has(idOf(r)));
  const index = (id) => rows.findIndex((r) => idOf(r) === id);
  function pickRange(to) {
    const a = index(anchor ?? to), b = index(to);
    picked = new Set(rows.slice(Math.min(a, b), Math.max(a, b) + 1).map(idOf));
  }
  function choose(id, { add = false, range = false } = {}) {
    if (range && multi && anchor) pickRange(id);
    else if (add && multi) { if (picked.has(id)) picked.delete(id); else picked.add(id); anchor = id; }
    else { picked = new Set([id]); anchor = id; }
    mark();
    body.querySelector(`tr[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'nearest' });
  }
  body.addEventListener('click', (e) => {
    const tr = e.target.closest('tr');
    if (!tr || e.target.closest('input, button, a')) return;
    choose(tr.dataset.id, { add: e.ctrlKey || e.metaKey, range: e.shiftKey });
  });
  body.addEventListener('dblclick', (e) => { const tr = e.target.closest('tr'); if (tr && !e.target.closest('input, button, a')) onActivate?.(rows[index(tr.dataset.id)]); });
  body.addEventListener('contextmenu', (e) => {
    const tr = e.target.closest('tr');
    if (!tr || !onContext) return;
    e.preventDefault();
    if (!picked.has(tr.dataset.id)) choose(tr.dataset.id);
    onContext(e.clientX, e.clientY);
  });
  el.addEventListener('keydown', (e) => {
    if (e.target.closest('input, button') && e.target !== el) return;
    const at = rows.findIndex((r) => idOf(r) === anchor);
    const keys = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: rows.length - 1, PageDown: at + 10, PageUp: at - 10 };   // i18n-ok: key names
    if (e.key in keys && rows.length) {
      e.preventDefault();
      const to = rows[Math.max(0, Math.min(rows.length - 1, keys[e.key]))];
      choose(idOf(to), { range: e.shiftKey });
    } else if (e.key === 'Enter' && anchor) { e.preventDefault(); onActivate?.(rows[at]); }   // i18n-ok: key name
    else if (multi && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') { e.preventDefault(); picked = new Set(rows.map(idOf)); mark(); }
    else if ((e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey)) && onContext) {   // i18n-ok: key names
      e.preventDefault();
      const r = (body.querySelector('tr[aria-selected="true"]') ?? el).getBoundingClientRect();
      onContext(r.left + 40, r.top + r.height / 2);
    }
  });
  return {
    el, selected,
    set(next) {
      rows = next;
      const ids = new Set(rows.map(idOf));
      picked = new Set([...picked].filter((id) => ids.has(id)));
      if (anchor && !ids.has(anchor)) anchor = null;
      body.replaceChildren(...rows.map((r) => h('tr', { dataset: { id: idOf(r) }, 'aria-selected': 'false' }, columns.map((c) => h('td', { class: c.cls ?? null }, c.cell(r))))));
      note.hidden = rows.length > 0;
      note.textContent = empty;
      mark();
    },
    select(ids) { picked = new Set(ids.map(String)); anchor = ids[0] ?? null; mark(); },
  };
}

// The actions toolbar on the right of an instance page. items: { key, label, icon, tip, run(sel), when(sel) -> bool,
// na (Prism has it, VortexMC has no backend: always disabled), menu: () => items, separator }.
export function actionBar(items, { label = t('prismlayout.actions') } = {}) {
  const buttons = [];
  const el = h('div', { class: 'pl-actions', role: 'toolbar', 'aria-label': label, 'aria-orientation': 'vertical' }, items.map((it) => {
    if (it.separator) return h('hr', { class: 'pl-actions-sep' });
    if (it.group) return h('div', { class: 'pl-actions-group' }, it.group);
    const b = h('button', { class: 'pl-action', type: 'button', title: it.na ? NA() : it.tip ?? null, dataset: { key: it.key } },
      it.icon ? icon(it.icon, 16) : null, h('span', {}, it.label), it.menu ? h('span', { class: 'pl-tool-arrow', 'aria-hidden': 'true' }) : null);
    if (it.menu) menuButton(b, it.menu, { label: it.label, align: 'end', search: false });
    else if (it.run) b.addEventListener('click', () => it.run(current));
    buttons.push([b, it]);
    return b;
  }));
  let current = [];
  const update = (sel = current) => {
    current = sel;
    for (const [b, it] of buttons) b.disabled = Boolean(it.na) || (it.when ? !it.when(sel) : false);
  };
  update([]);
  return { el, update };
}

// Prism's QGroupBox: a titled frame.
export const groupBox = (title, ...kids) => h('fieldset', { class: 'pl-groupbox' }, title ? h('legend', {}, title) : null, ...kids);

// A form row: label on the left, control on the right. na: the control is disabled with the "not available" tip.
export function formRow(label, control, { na = false, id } = {}) {
  if (na) { for (const c of control.querySelectorAll?.('input, select, button, textarea') ?? []) c.disabled = true; if (/^(INPUT|SELECT|BUTTON|TEXTAREA)$/.test(control.tagName)) control.disabled = true; }
  if (id) control.id = id;
  return h('div', { class: 'pl-formrow', title: na ? NA() : null }, h('label', { for: id ?? null }, label), control);
}

export function check(label, { checked = false, onChange, na = false, key, tip } = {}) {
  return h('label', { class: 'pl-check', title: na ? NA() : tip ?? null },
    h('input', { type: 'checkbox', checked, disabled: na, dataset: { key }, onchange: (e) => onChange?.(e.target.checked) }), h('span', {}, label));
}

export function radios(name, options, { value, onChange, na = [] } = {}) {
  return h('div', { class: 'pl-radios', role: 'radiogroup' }, options.map(([id, label]) => h('label', { class: 'pl-radio', title: na.includes(id) ? NA() : null },
    h('input', { type: 'radio', name, value: id, checked: id === value, disabled: na.includes(id), dataset: { key: `${name}-${id}` }, onchange: () => onChange?.(id) }), h('span', {}, label))));
}

export const field = (props = {}) => h('input', { class: 'input pl-field', spellcheck: 'false', ...props });
export const pushButton = (label, onclick, props = {}) => h('button', { class: 'pl-button', type: 'button', onclick, ...props }, label);

// An instance page in Prism's shape: the list (and anything under it) on the left, the actions toolbar on the right.
export const actionPage = (main, bar, key) => h('div', { class: 'pl-actionpage', dataset: { pane: key } }, h('div', { class: 'pl-actionpage-main' }, ...main), bar.el);

// Start something that may answer with a background task ({ task } or the task itself) and wait for it to finish.
// Resolves with the task's result (or the plain answer), or null when it failed (already shown to the player).
export async function track(start) {
  const res = await start();
  const task = res?.task ?? (res?.id && res?.state ? res : null);
  if (!task) return res;
  const { state, error, result } = await waitTask(task.id);
  if (state === 'error') throw new Error(error || t('common.that_did_not_work'));
  return state === 'done' ? (result ?? res) : null;
}
