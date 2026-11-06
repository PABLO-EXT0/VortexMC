// Command palette (Ctrl+K). A <dialog>, so focus trapping, Esc and the inert page behind come for free. It grows from the
// search field that opened it, and the menus' pill glides to the highlighted row. Things run from here are remembered
// (ui.palette_recent) and come first the next time.
// ARIA: the input is a combobox that points at the listbox and names the highlighted option.
import { api } from '../api.js';
import { store } from '../store.js';
import { ROUTES } from '../routes.js';
import { commit } from '../theme.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { originFrom, trapTab } from './dialog.js';
import { motionOff, settle } from '../motion.js';
import { rank } from './palette_match.js';
import { actionItems, instanceItems, pageItems, presetItems } from './palette_items.js';
import { t } from '../i18n.js';

const RECENT_MAX = 6;                                  // PALETTE_RECENT_MAX in core/config.py
const STORABLE = /^[a-z]{2,8}:[A-Za-z0-9_.-]{1,64}$/;  // _PALETTE_ID in core/config.py
const NOT_RECENT = new Set(['act:quit']);
let open = null;

function withRecent(items) {
  const ids = store.get().config.ui.palette_recent ?? [];
  const recent = ids.map((id) => items.find((i) => i.id === id)).filter(Boolean).map((i) => ({ ...i, group: t('palette.recent') }));
  const seen = new Set(recent.map((i) => i.id));
  return [...recent, ...items.filter((i) => !seen.has(i.id))];
}

function remember(item) {
  if (!STORABLE.test(item.id) || NOT_RECENT.has(item.id)) return;
  const ids = store.get().config.ui.palette_recent ?? [];
  commit({ palette_recent: [item.id, ...ids.filter((id) => id !== item.id)].slice(0, RECENT_MAX) });
}

export function openPalette({ showShortcuts }) {
  if (open) { open.querySelector('input')?.focus(); return; }
  const from = document.activeElement;
  const ui = store.get().config.ui;
  const pages = pageItems(ROUTES, ui), actions = actionItems({ showShortcuts });
  let items = [...pages, ...actions, ...presetItems(ui)];
  let shown = [];
  let at = 0;
  let closing = false;
  let loading = true;

  const input = h('input', { class: 'input palette-input', type: 'text', role: 'combobox', placeholder: t('palette.search_pages_instances_and_actions'),
    autocomplete: 'off', spellcheck: 'false', 'aria-label': t('palette.command_palette'), 'aria-expanded': 'true', 'aria-controls': 'palette-list', 'aria-autocomplete': 'list' });
  const glide = h('div', { class: 'menu-glide is-still', 'aria-hidden': 'true' });
  const list = h('div', { class: 'palette-list', id: 'palette-list', role: 'listbox', 'aria-label': t('palette.results') });
  const live = h('div', { class: 'sr-only', role: 'status', 'aria-live': 'polite' });
  const el = h('dialog', { class: 'dialog palette', 'aria-label': t('palette.command_palette') },
    h('div', { class: 'palette-bar' }, icon('search'), input, h('span', { class: 'kbd' }, t('palette.esc'))), list, live,
    h('div', { class: 'palette-foot dim' },
      h('span', {}, h('span', { class: 'kbd' }, icon('chevron-up', 16)), ' ', h('span', { class: 'kbd' }, icon('chevron-down', 16)), ' ', t('palette.move')),
      h('span', {}, h('span', { class: 'kbd' }, t('palette.enter')), ' ', t('palette.run'))));

  const close = async () => {
    if (closing || !el.open) return;
    closing = true;
    if (!motionOff()) { el.classList.add('is-closing'); await settle(el); }
    el.close();
  };
  const run = (item) => { remember(item); close().then(() => item.run()); };

  function draw() {
    const query = input.value.trim();
    shown = rank(withRecent(items), input.value, 40);
    at = Math.min(at, Math.max(0, shown.length - 1));
    let group = null;
    const rows = [];
    shown.forEach((item, i) => {
      if (!query && item.group !== group) { group = item.group; rows.push(h('div', { class: 'palette-group', role: 'presentation' }, group)); }
      rows.push(h('div', { class: 'palette-item', role: 'option', id: `pal-${i}`, 'aria-selected': String(i === at),
        onclick: () => run(item), onpointermove: () => { if (at !== i) { at = i; mark(); } } },
        icon(item.icon ?? 'terminal'), h('span', { class: 'palette-label' }, item.label), item.hint ? h('span', { class: 'palette-hint dim' }, item.hint) : null));
    });
    const waiting = loading && query && !rows.length;
    const nothing = waiting ? h('div', { class: 'palette-sk' }, h('div', { class: 'skeleton sk-line' }), h('div', { class: 'skeleton sk-line short' }))
      : h('div', { class: 'palette-empty dim' }, t('palette.nothing_matches_slice', { slice: query.slice(0, 60) }));
    list.replaceChildren(glide, ...(rows.length ? rows : [nothing]));
    live.textContent = shown.length ? t('palette.results', { count: shown.length }) : t('palette.no_results');
    mark(false, true);
  }
  function mark(scroll = true, still = false) {
    list.querySelectorAll('[role=option]').forEach((n, i) => n.setAttribute('aria-selected', String(i === at)));
    const cur = list.querySelector(`#pal-${at}`);
    glide.classList.toggle('is-on', Boolean(cur));
    if (cur) {
      input.setAttribute('aria-activedescendant', cur.id);
      glide.classList.toggle('is-still', still);
      glide.style.setProperty('--y', `${cur.offsetTop}px`);
      glide.style.setProperty('--h', `${cur.offsetHeight}px`);
    } else input.removeAttribute('aria-activedescendant');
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
  originFrom(el, from instanceof HTMLElement && from !== document.body ? from : null);
  open = el;
  draw();
  // Instances arrive a moment later; the pages and actions are usable straight away.
  const done = (list_ = []) => {
    loading = false;
    if (!el.isConnected) return;
    items = [...pages, ...instanceItems(list_), ...actions, ...presetItems(store.get().config.ui)];
    draw();
  };
  api.list_instances().then((r) => done(r.instances)).catch(() => done());
}
