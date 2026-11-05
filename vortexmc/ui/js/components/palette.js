// Command palette (Ctrl+K). A <dialog>, so focus trapping, Esc and the inert page behind come for free.
// ARIA: the input is a combobox that points at the listbox and names the highlighted option.
import { api } from '../api.js';
import { store } from '../store.js';
import { ROUTES } from '../routes.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { trapTab } from './dialog.js';
import { motionOff, settle } from '../motion.js';
import { rank } from './palette_match.js';
import { actionItems, instanceItems, pageItems } from './palette_items.js';
import { t } from '../i18n.js';

let open = null;

export function openPalette({ showShortcuts }) {
  if (open) { open.querySelector('input')?.focus(); return; }
  let items = [...pageItems(ROUTES, store.get().config.ui), ...actionItems({ showShortcuts })];
  let shown = [];
  let at = 0;
  let closing = false;

  const input = h('input', { class: 'input palette-input', type: 'text', role: 'combobox', placeholder: t('palette.search_pages_instances_and_actions'),
    autocomplete: 'off', spellcheck: 'false', 'aria-label': t('palette.command_palette'), 'aria-expanded': 'true', 'aria-controls': 'palette-list', 'aria-autocomplete': 'list' });
  const list = h('div', { class: 'palette-list', id: 'palette-list', role: 'listbox', 'aria-label': t('palette.results') });
  const live = h('div', { class: 'sr-only', role: 'status', 'aria-live': 'polite' });
  const el = h('dialog', { class: 'dialog palette', 'aria-label': t('palette.command_palette') },
    h('div', { class: 'palette-bar' }, icon('search'), input, h('span', { class: 'kbd' }, t('palette.esc'))), list, live,
    h('div', { class: 'palette-foot dim' }, h('span', {}, h('span', { class: 'kbd' }, icon('chevron-up', 16)), ' ', h('span', { class: 'kbd' }, icon('chevron-down', 16)), ' move'), h('span', {}, h('span', { class: 'kbd' }, t('palette.enter')), ' run')));

  const close = async () => {
    if (closing || !el.open) return;
    closing = true;
    if (!motionOff()) { el.classList.add('is-closing'); await settle(el); }
    el.close();
  };
  const run = (item) => { close().then(() => item.run()); };

  function draw() {
    shown = rank(items, input.value, 40);
    at = Math.min(at, Math.max(0, shown.length - 1));
    let group = null;
    const rows = [];
    shown.forEach((item, i) => {
      if (!input.value.trim() && item.group !== group) { group = item.group; rows.push(h('div', { class: 'palette-group', role: 'presentation' }, group)); }
      rows.push(h('div', { class: 'palette-item', role: 'option', id: `pal-${i}`, 'aria-selected': String(i === at),
        onclick: () => run(item), onpointermove: () => { if (at !== i) { at = i; mark(); } } },
        icon(item.icon ?? 'terminal'), h('span', { class: 'palette-label' }, item.label), item.hint ? h('span', { class: 'palette-hint dim' }, item.hint) : null));
    });
    list.replaceChildren(...(rows.length ? rows : [h('div', { class: 'palette-empty dim' }, t('palette.nothing_matches_slice', { slice: input.value.trim().slice(0, 60) }))]));
    live.textContent = shown.length ? t('palette.results', { count: shown.length }) : t('palette.no_results');
    mark(false);
  }
  function mark(scroll = true) {
    list.querySelectorAll('[role=option]').forEach((n, i) => n.setAttribute('aria-selected', String(i === at)));
    const cur = list.querySelector(`#pal-${at}`);
    if (cur) input.setAttribute('aria-activedescendant', cur.id); else input.removeAttribute('aria-activedescendant');
    if (scroll) cur?.scrollIntoView({ block: 'nearest' });
  }

  input.addEventListener('input', () => { at = 0; draw(); });
  input.addEventListener('keydown', (e) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (step && shown.length) { e.preventDefault(); at = (at + step + shown.length) % shown.length; mark(); }
    else if (e.key === 'Home' && shown.length) { e.preventDefault(); at = 0; mark(); }
    else if (e.key === 'End' && shown.length) { e.preventDefault(); at = shown.length - 1; mark(); }
    else if (e.key === 'Enter' && shown[at]) { e.preventDefault(); run(shown[at]); }
  });
  el.addEventListener('cancel', (e) => { e.preventDefault(); close(); });
  el.addEventListener('close', () => { el.remove(); open = null; });
  trapTab(el);
  document.body.append(el);
  el.showModal();
  open = el;
  draw();
  // Instances arrive a moment later; the pages and actions are usable straight away.
  api.list_instances().then((r) => {
    if (!el.isConnected) return;
    const pages = items.filter((i) => i.group === 'Go to'), actions = items.filter((i) => i.group === 'Actions');
    items = [...pages, ...instanceItems(r.instances), ...actions];
    draw();
  }).catch(() => {});
}
