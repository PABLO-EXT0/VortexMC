// Menus, dropdowns and context menus. One engine for every list that floats: it grows from its trigger, the first
// eight rows arrive one after another, a pill glides to the active row, letters jump to a row (typeahead), arrows,
// Home, End, Enter, Space, Right/Left for submenus, Esc and presses outside close, and focus goes back to the trigger.
// Long lists get a search field. role 'listbox' makes the same thing a select's option list.
import { h } from './dom.js';
import { icon } from './icons.js';
import { mountLayer, place, pushLayer } from './float.js';
import { filterItems, isAction, renderItem, typeahead, uid } from './menu_items.js';
import { motionOff, settle } from '../motion.js';
import { t } from '../i18n.js';

const SEARCH_FROM = 10;     // more actionable rows than this: a search field appears
const STAGGER_MAX = 8;
const TYPE_RESET_MS = 600;

// openMenu({ anchor, at, items, label, role, search, side, align, className, onClose, parent }) -> { el, close, isOpen, setItems }
export function openMenu(opts) {
  const { anchor = null, at = null, label = '', role = 'menu', side = 'bottom', align = 'start', onClose, parent = null, minWidth, className = '' } = opts;
  let items = opts.items ?? [];
  const base = uid();
  const showMarks = items.some((it) => isAction(it) && (typeof it.checked === 'boolean' || it.radio || role === 'listbox'));
  const wantSearch = opts.search ?? (items.filter(isAction).length > SEARCH_FROM);
  const list = h('div', { class: 'menu-scroll', role, id: `${base}-list`, 'aria-label': label, tabindex: wantSearch ? null : '-1' });
  const glide = h('div', { class: 'menu-glide is-still', 'aria-hidden': 'true' });
  const input = wantSearch ? h('input', { class: 'input', type: 'search', placeholder: t('menu.search'), 'aria-label': t('menu.search_label', { label }),
    role: 'combobox', 'aria-expanded': 'true', 'aria-controls': list.id, 'aria-autocomplete': 'list', autocomplete: 'off', spellcheck: 'false' }) : null;
  const el = h('div', { class: `menu is-opening ${className}`.trim() }, input ? h('div', { class: 'menu-search' }, input) : null, list);
  if (minWidth) el.style.minWidth = `${Math.round(minWidth)}px`;
  const focusEl = input ?? list;

  let rows = [];        // [{ it, node }] actionable rows in view
  let active = -1;
  let child = null;     // open submenu
  let open = true;
  let typed = '', typedAt = 0;

  function draw(query = '', first = false) {
    const shown = filterItems(items, query);
    rows = [];
    const nodes = shown.map((it) => {
      if (it.separator) return h('hr', { class: 'menu-sep', role: 'separator' });
      if (it.group != null) return h('div', { class: 'menu-group', role: 'presentation' }, it.badge ?? null, it.group);
      const node = renderItem(it, { id: `${base}-${rows.length}`, listRole: role, query, showMarks });
      const index = rows.length;
      node.addEventListener('pointermove', () => { if (active !== index) setActive(index, { pointer: true }); });
      node.addEventListener('click', (e) => { e.stopPropagation(); choose(index); });
      rows.push({ it, node });
      return node;
    });
    list.replaceChildren(glide, ...(nodes.length ? nodes : [h('div', { class: 'menu-empty', role: 'presentation' }, t('menu.no_matches'))]));
    if (first) rows.slice(0, STAGGER_MAX).forEach(({ node }, i) => { node.classList.add('is-staggered'); node.style.setProperty('--i', String(i)); });
  }

  function setActive(i, { pointer = false, still = false, ring = true } = {}) {
    rows[active]?.node.classList.remove('is-current');
    active = i;
    const row = rows[i];
    el.classList.toggle('is-keyboard', !pointer && ring);
    if (!row) { glide.classList.remove('is-on'); focusEl.removeAttribute('aria-activedescendant'); return; }
    row.node.classList.add('is-current');
    focusEl.setAttribute('aria-activedescendant', row.node.id);
    glide.classList.toggle('is-still', still || !glide.classList.contains('is-on'));
    glide.classList.toggle('is-danger', !!row.it.danger);
    glide.style.setProperty('--y', `${row.node.offsetTop}px`);
    glide.style.setProperty('--h', `${row.node.offsetHeight}px`);
    void glide.offsetWidth;
    glide.classList.add('is-on');
    requestAnimationFrame(() => glide.classList.remove('is-still'));
    if (!pointer) row.node.scrollIntoView({ block: 'nearest' });
    if (pointer && row.it.items && !row.it.disabled) openChild(i, false);
    else if (child && pointer) closeChild();
  }

  const enabled = (i) => rows[i] && !rows[i].it.disabled;
  function step(dir) {
    if (!rows.length) return;
    let i = active;
    for (let k = 0; k < rows.length; k++) { i = (i + dir + rows.length) % rows.length; if (enabled(i)) break; }
    setActive(i);
  }
  const edge = (first, ring = true) => { const order = rows.map((_, i) => i); const i = (first ? order : order.reverse()).find(enabled); if (i != null) setActive(i, { ring }); };

  function openChild(i, focus = true) {
    const row = rows[i];
    if (child?.row === row) { if (focus) child.menu.focusFirst(); return; }
    closeChild();
    row.node.setAttribute('aria-expanded', 'true');
    const menu = openMenu({ anchor: row.node, items: row.it.items, label: row.it.label, side: 'right', parent: api, onClose: () => row.node.setAttribute('aria-expanded', 'false') });
    child = { row, menu };
    if (focus) menu.focusFirst(); else focusEl.focus();
  }
  function closeChild() { if (child) { child.menu.close('child'); child = null; } }

  function choose(i) {
    const row = rows[i];
    if (!row || row.it.disabled) return;
    if (row.it.items) { setActive(i); openChild(i); return; }
    if (typeof row.it.checked === 'boolean' && row.it.keepOpen) {
      row.it.checked = !row.it.checked;
      row.node.setAttribute('aria-checked', String(row.it.checked));
      row.it.onSelect?.(row.it);
      return;
    }
    const pick = row.it;
    closeAll('select');
    pick.onSelect?.(pick);
  }

  function closeAll(reason) { let m = api; while (m.parent) m = m.parent; m.close(reason); }

  function onKey(e) {
    const k = e.key;
    if (k === 'ArrowDown') { e.preventDefault(); step(1); }
    else if (k === 'ArrowUp') { e.preventDefault(); step(-1); }
    else if (k === 'Home' && !input) { e.preventDefault(); edge(true); }
    else if (k === 'End' && !input) { e.preventDefault(); edge(false); }
    else if (k === 'Enter' || (k === ' ' && !input)) { e.preventDefault(); if (active >= 0) choose(active); }
    else if (k === 'ArrowRight' && rows[active]?.it.items) { e.preventDefault(); openChild(active); }
    else if (k === 'ArrowLeft' && parent) { e.preventDefault(); close('back'); }
    else if (k === 'Tab') { closeAll('tab'); }
    else if (!input && k.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const now = performance.now();
      typed = (now - typedAt > TYPE_RESET_MS ? '' : typed) + k.toLowerCase();
      typedAt = now;
      const i = typeahead(rows.map((r) => r.it), typed, typed.length > 1 ? active - 1 : active);
      if (i >= 0) setActive(i);
    }
  }

  async function close(reason = 'close') {
    if (!open) return;
    open = false;
    closeChild();
    unregister();
    onClose?.(reason);
    const back = reason === 'escape' || reason === 'select' || reason === 'tab' || reason === 'back';
    if (back) (parent ? parent.focusSelf() : anchor)?.focus?.({ preventScroll: true });
    if (!motionOff() && el.isConnected) { el.classList.remove('is-opening'); el.classList.add('is-closing'); await settle(el); }
    el.remove();
  }

  const api = {
    el, parent, close, isOpen: () => open,
    focusFirst: () => { focusEl.focus({ preventScroll: true }); edge(true); },
    focusSelf: () => focusEl.focus({ preventScroll: true }),
    setItems: (next) => { items = next; draw(input?.value ?? ''); setActive(-1); },
  };
  const unregister = pushLayer({ owns: (n) => el.contains(n) || (!!anchor && anchor.contains?.(n)), close: (r) => close(r) });

  focusEl.addEventListener('keydown', onKey);
  list.addEventListener('pointerleave', () => { if (!child) setActive(-1, { pointer: true }); });
  input?.addEventListener('input', () => { draw(input.value); if (rows.length) edge(true); else setActive(-1); });
  draw('', true);
  mountLayer(el, anchor);
  place(el, { anchor, at, side, align });
  const startAt = role === 'listbox' ? rows.findIndex((r) => r.it.selected) : rows.findIndex((r) => r.it.checked === true && r.it.radio);
  focusEl.focus({ preventScroll: true });
  if (startAt >= 0) setActive(startAt, { still: true, ring: !!opts.keyboard }); else if (opts.focusFirst !== false) edge(true, !!opts.keyboard);
  return api;
}

// A menu bound to a trigger button: toggles on click, ArrowDown/ArrowUp open it, aria-expanded follows.
export function menuButton(button, getItems, opts = {}) {
  let menu = null;
  button.setAttribute('aria-haspopup', opts.role === 'listbox' ? 'listbox' : 'menu');
  button.setAttribute('aria-expanded', 'false');
  const show = (keyboard = false) => {
    if (menu?.isOpen()) { menu.close('toggle'); return; }
    button.setAttribute('aria-expanded', 'true');
    menu = openMenu({ anchor: button, items: getItems(), minWidth: button.getBoundingClientRect().width, keyboard, ...opts,
      onClose: (r) => { button.setAttribute('aria-expanded', 'false'); opts.onClose?.(r); } });
    button.setAttribute('aria-controls', menu.el.querySelector('.menu-scroll').id);
  };
  button.addEventListener('click', (e) => show(e.detail === 0));   // detail 0 = Enter or Space
  button.addEventListener('keydown', (e) => { if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && !menu?.isOpen()) { e.preventDefault(); show(true); } });
  return { open: show, close: () => menu?.close('close') };
}

// Right click, the context-menu key or Shift+F10 on `target` opens a menu where it was asked for.
export function contextMenu(target, getItems, { label = t('menu.actions') } = {}) {
  let menu = null;
  const at = (x, y, keyboard = false) => { menu?.close('replace'); menu = openMenu({ at: { x, y }, anchor: target, items: getItems(), label, keyboard }); };
  target.addEventListener('contextmenu', (e) => { e.preventDefault(); at(e.clientX, e.clientY); });
  target.addEventListener('keydown', (e) => {
    if (e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey)) {
      e.preventDefault();
      const r = target.getBoundingClientRect();
      at(r.left + Math.min(r.width / 2, 48), r.top + r.height / 2, true);
    }
  });
}

// A small panel that floats next to a trigger (not a list of commands): the color picker uses it.
// focusPanel: the panel takes focus itself (a list you read), instead of its first control.
export function openPopover({ anchor, content, label, align = 'start', onClose, focusPanel = false }) {
  const el = h('div', { class: 'popover is-floating', role: 'dialog', 'aria-label': label }, content);
  let open = true;
  const close = async (reason = 'close') => {
    if (!open) return;
    open = false;
    unregister();
    onClose?.(reason);
    if (reason === 'escape' || reason === 'done') anchor?.focus?.({ preventScroll: true });
    if (!motionOff()) { el.classList.add('is-closing'); await settle(el); }
    el.remove();
  };
  const unregister = pushLayer({ owns: (n) => el.contains(n) || !!anchor?.contains?.(n), close });
  mountLayer(el, anchor);
  place(el, { anchor, align });
  (focusPanel ? content : el.querySelector('input, button, [tabindex="0"]'))?.focus({ preventScroll: true });
  return { el, close, isOpen: () => open };
}

// A top-bar button that opens a panel whose content lives on between opens (the bell, the task tray).
export function panelButton(button, panel, { label, onOpen }) {
  let pop = null;
  button.setAttribute('aria-haspopup', 'dialog');
  button.setAttribute('aria-expanded', 'false');
  panel.tabIndex = -1;
  const show = () => {
    button.setAttribute('aria-expanded', 'true');
    pop = openPopover({ anchor: button, content: panel, label, align: 'end', focusPanel: true, onClose: () => { pop = null; button.setAttribute('aria-expanded', 'false'); } });
    onOpen?.();
  };
  button.addEventListener('click', () => { if (pop) pop.close('toggle'); else show(); });
  return { isOpen: () => pop !== null };
}

export const chevron = () => icon('chevron-down');
