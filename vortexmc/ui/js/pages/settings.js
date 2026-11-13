// Settings: an index on the left, one subpage at a time. The route stays #/settings; ?section= picks the subpage, ?focus=
// (older links) lands on a card inside it. Searching looks through the real rows of every subpage, so it can never disagree
// with the page; the subpages are built in idle time after the first one is up, so the first keystroke is not the slow one.
// "/" jumps to the search box.
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { swapPanel, textInput } from '../components/controls.js';
import { pulse } from '../motion.js';
import { FOCUS_SECTION, GROUPS, liveGroups, navIcon } from './settings/sections.js';
import { clearHoverLook } from './settings/preview.js';
import { t } from '../i18n.js';

const norm = (s) => s.toLowerCase().normalize('NFKD');
// The title with the matched text in <mark>. Done on the original text: NFKD can change its length, so no match inside accents.
function marked(text, q) {
  const at = text.toLowerCase().indexOf(q);
  return at < 0 ? text : [text.slice(0, at), h('mark', {}, text.slice(at, at + q.length)), text.slice(at + q.length)];
}

export default async function mount(host, { query = {}, groups: makeGroups = GROUPS, alias = {} } = {}) {      // a layout may regroup the sections (Crit's pages) and say where the old ids went
  const groups = makeGroups();
  const defs = groups.flatMap(([, items]) => items);
  const groupsLive = liveGroups();
  const built = new Map();
  const panel = h('div', { class: 'set-panel', id: 'set-panel', tabindex: '-1' });
  const results = h('div', { class: 'set-results', hidden: true, role: 'status' });
  const wanted0 = FOCUS_SECTION[query.focus] ?? query.section;
  const wanted = alias[wanted0] ?? wanted0;
  let current = defs.some(([id]) => id === wanted) ? wanted : defs[0][0];

  const buttons = new Map();
  let first = true;
  const build = (id) => {
    if (built.has(id)) return built.get(id);
    const [, label, , hint, make] = defs.find(([key]) => key === id);
    const el = h('div', { class: 'set-view stack-lg', dataset: { section: id }, hidden: true },
      h('header', { class: 'set-head' }, h('h2', { class: 't-heading' }, label), h('p', { class: 'dim' }, hint)), ...make(groupsLive).filter(Boolean));
    built.set(id, el);
    panel.append(el);
    return el;
  };
  const order = (id) => defs.findIndex(([key]) => key === id);
  function show(id, { animate = true } = {}) {
    const dir = Math.sign(order(id) - order(current)) || 1;
    const el = build(id);
    current = id;
    for (const [key, view] of built) view.hidden = key !== id;
    for (const [key, b] of buttons) { if (key === id) b.setAttribute('aria-current', 'page'); else b.removeAttribute('aria-current'); }
    if (first) { first = false; return el; }
    history.replaceState(null, '', `#/settings?section=${id}`);   // no hashchange: the page stays
    if (animate) swapPanel(panel, dir);
    document.getElementById('view')?.scrollTo?.({ top: 0 });
    return el;
  }

  const nav = h('nav', { class: 'set-nav', 'aria-label': t('settings.sections') },
    groups.map(([title, items]) => h('div', { class: 'set-nav-group' }, h('div', { class: 'set-nav-title' }, title), items.map(([id, label, name]) => {
      const b = h('button', { class: 'set-nav-item', type: 'button', dataset: { section: id }, onclick: () => { clearSearch(); show(id); } }, navIcon(name), h('span', {}, label));
      buttons.set(id, b);
      return b;
    }))));

  // The rows of every subpage, read from the page itself: labels, hints and group titles.
  const rowsOf = () => defs.flatMap(([id, label]) => [...build(id).querySelectorAll('.setting, .card > .section-title')].map((el) => ({
    id, section: label, el, title: (el.querySelector('.setting-label') ?? el).textContent, hint: el.querySelector('.setting-hint')?.textContent ?? '' })));
  function land(row) {
    clearSearch();
    show(row.id, { animate: false });
    const target = row.el.closest('.setting, .card');
    target.scrollIntoView({ block: 'center' });
    pulse(target, 'is-found');
  }
  function search(text) {
    const q = norm(text.trim());
    results.hidden = !q;
    panel.hidden = Boolean(q);
    if (!q) return;
    const hits = rowsOf().filter((r) => norm(`${r.title} ${r.hint}`).includes(q)).slice(0, 40);
    results.replaceChildren(hits.length
      ? h('ul', { class: 'list set-hits' }, hits.map((r) => h('li', {}, h('button', { class: 'list-row set-hit', type: 'button', onclick: () => land(r) },
        h('span', { class: 'list-main' }, h('strong', {}, ...[].concat(marked(r.title, q))), h('span', { class: 'dim' }, t('settings.search_in', { section: r.section }), r.hint ? ` · ${r.hint.slice(0, 90)}` : '')), icon('chevron-right', 16)))))
      : h('p', { class: 'dim' }, t('settings.search_none', { text: text.trim() })));
  }
  const find = textInput({ name: 'set-search', label: t('settings.search'), placeholder: t('settings.search'), iconName: 'search', clearable: true, onInput: search });
  const clearSearch = () => { const i = find.querySelector('input'); if (i.value) { i.value = ''; find.querySelector('.input-action').hidden = true; search(''); } };

  host.append(h('div', { class: 'set-wrap' }, h('div', { class: 'set-page' }, h('div', { class: 'set-side' }, find, nav), h('div', { class: 'set-main' }, results, panel))));
  show(current);
  // Links from a notification or the Home page land on that card. The router puts the page in after this returns, so wait
  // for the card to be on screen (a few frames) instead of a fixed delay.
  if (query.focus) {
    let tries = 0;
    const scrollToCard = () => {
      const el = document.getElementById(query.focus);
      // two frames later: the router resets the scroll position on the frame after it shows the page
      if (el?.isConnected && el.offsetParent !== null) requestAnimationFrame(() => requestAnimationFrame(() => el.scrollIntoView({ block: 'start' })));
      else if (++tries < 60) requestAnimationFrame(scrollToCard);
    };
    requestAnimationFrame(scrollToCard);
  }
  // Build the other subpages one per idle slot, so searching never starts from nothing.
  const idle = window.requestIdleCallback ?? ((fn) => setTimeout(fn, 120));
  const cancelIdle = window.cancelIdleCallback ?? clearTimeout;
  let handle = 0;
  const queue = defs.map(([id]) => id).filter((id) => !built.has(id));
  const warm = () => { const id = queue.shift(); if (id) { build(id); handle = idle(warm); } };
  handle = idle(warm);
  const slash = (e) => {
    if (e.key !== '/' || e.ctrlKey || e.metaKey || e.altKey || e.target.closest?.('input, textarea, select, [contenteditable], dialog')) return;
    e.preventDefault();
    find.querySelector('input').focus();
  };
  document.addEventListener('keydown', slash);
  return () => { cancelIdle(handle); document.removeEventListener('keydown', slash); clearHoverLook(); groupsLive.stop(); };
}
