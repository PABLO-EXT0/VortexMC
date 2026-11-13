// XMCL layout's shell: XMCL's system bar and icon rail around the router's outlet, in place of VortexMC's sidebar and
// top bar (css/layouts/xmcllayout.css hides those; their tools are moved into the system bar, not rebuilt).
import { api, on } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { avatar } from '../../components/avatar.js';
import { menuButton } from '../../components/menu.js';
import { showShortcuts } from '../../components/shortcuts.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { taskButton } from './tasks.js';
import { watchDialogs } from './create.js';

const RAIL_INSTANCES = 6;   // XMCL lists every instance in the rail; VortexMC keeps the rest on its Instances page
// A Material Icons glyph by its ligature name (assets/fonts/material-icons.woff2, Apache 2.0).
export const mi = (name) => h('span', { class: 'xm-mi', 'aria-hidden': 'true' }, name);
const pathNow = () => (location.hash.replace(/^#/, '').split('?')[0].replace(/\/+$/, '') || '/');
const queryNow = () => new URLSearchParams(location.hash.split('?')[1] ?? '');
// XMCL's instance mark when it has no picture: the first letters of the name.
const initials = (name) => (name.match(/[\p{L}\p{N}]+/gu) ?? ['?']).slice(0, 2).map((w) => w[0].toUpperCase()).join('');
const newInstance = () => import('../../pages/instances/new.js').then((m) => m.newInstanceDialog()).catch((e) => toast.error(e.message));

// The hover card beside a rail entry: its name, and for an instance its Minecraft and loader versions (as in XMCL).
// One shared element next to the rail, so the rail's own children stay plain buttons and links.
let railTip = null;
function showRailTip(el, label, info) {
  railTip ??= document.body.appendChild(h('div', { class: 'xm-rail-tip', role: 'presentation', hidden: true }));
  railTip.replaceChildren(...[h('strong', {}, label), info ? h('span', { class: 'xm-rail-tip-meta' }, ...info.filter(Boolean)) : null].filter(Boolean));
  railTip.hidden = false;
  const r = el.getBoundingClientRect(), b = railTip.getBoundingClientRect();
  railTip.style.left = `${Math.round(r.right + 8)}px`;
  railTip.style.top = `${Math.round(Math.max(8, Math.min(r.top + r.height / 2 - b.height / 2, innerHeight - b.height - 8)))}px`;
}
const hideRailTip = () => { if (railTip) railTip.hidden = true; };

// A rail entry: a link (href) or a button (onclick). `match` says when it is the selected one. `info`: extra hover lines.
function item({ key, label, glyph, face, href, onclick, match, info }) {
  const el = h(href ? 'a' : 'button', { class: 'xm-rail-item', href: href ?? null, type: href ? null : 'button', 'aria-label': label, dataset: { key }, onclick: onclick ?? null }, face ?? mi(glyph));
  el.addEventListener('pointerenter', (e) => { if (e.pointerType !== 'touch') showRailTip(el, label, info); });
  el.addEventListener('focus', () => { if (el.matches(':focus-visible')) showRailTip(el, label, info); });
  for (const ev of ['pointerleave', 'blur', 'pointerdown']) el.addEventListener(ev, hideRailTip);
  return { el, match };
}

const helpItems = () => [
  { label: t('shortcuts.keyboard_shortcuts'), icon: 'circle-help', onSelect: () => showShortcuts() },
  { label: t('xmcllayout.view_logs'), icon: 'scroll-text', onSelect: () => { location.hash = '#/settings?section=about'; } },
  { label: t('xmcllayout.whats_new'), icon: 'bell', onSelect: () => { location.hash = '#/?focus=updates'; } },
  { separator: true },
  { label: t('xmcllayout.about_layout'), icon: 'info', key: 'about-layout', onSelect: () => import('../../components/dialog.js').then(({ openDialog }) => {
    const dlg = openDialog({ title: t('xmcllayout.about_layout'), body: h('div', { class: 'stack' }, h('p', {}, t('xmcllayout.credit_1')), h('p', {}, t('xmcllayout.credit_2'))),
      actions: [h('button', { class: 'btn btn-primary', type: 'button', onclick: () => dlg.close() }, t('common.close'))] });
  }) },
];

export function mount({ pages, view }) {
  const main = view.parentElement;
  const slot = (id) => document.getElementById(id);   // VortexMC's top-bar tools keep working; they only move
  const palette = slot('palette-button');
  // XMCL's name and key for the palette; the button itself is VortexMC's (Ctrl+K still opens it).
  const say = palette.querySelector('.search-pill-text');
  if (say) { say.textContent = t('xmcllayout.quick_action'); palette.querySelector('.kbd')?.replaceChildren(h('span', {}, 'Ctrl+Shift+C')); }   // i18n-ok: key names
  const help = h('button', { class: 'xm-sys-btn', type: 'button', dataset: { key: 'help' } }, mi('quiz'), h('span', {}, t('xmcllayout.help')));   // i18n-ok: icon name
  menuButton(help, helpItems, { label: t('xmcllayout.help'), search: false });
  const sysbar = h('div', { class: 'xm-sysbar pywebview-drag-region', role: 'toolbar', 'aria-label': t('xmcllayout.system_bar') },
    h('span', { class: 'xm-spacer' }), palette, taskButton(), slot('task-pill'), help, slot('preset-chip'), slot('notify'), slot('account-menu'));
  main.prepend(sysbar);
  watchDialogs();   // XMCL's dialog shape, and Create Game around VortexMC's New instance dialog (create.js)

  // The rail: fixed entries, then the most recently played instances, then XMCL's "+".
  const fixed = [
    item({ key: 'back', label: t('common.back'), glyph: 'arrow_back', onclick: () => history.back() }),   // i18n-ok: icon name
    item({ key: 'home', label: t('routes.home'), face: h('span', { class: 'xm-rail-face' }), href: '#/', match: (p) => p === '/' || p === '/home' || p === '/accounts' || p === '/skin' }),
    item({ key: 'store', label: t('common.discover'), glyph: 'store', href: '#/discover', match: (p) => p === '/discover' || p === '/horizon-project' }),   // i18n-ok: icon name
    item({ key: 'horizon', label: t('common.horizon'), glyph: 'bolt', href: '#/horizon', match: (p) => p === '/horizon' }),   // i18n-ok: icon name
  ];
  const instances = h('div', { class: 'xm-rail-instances', role: 'group', 'aria-label': t('common.instances') });
  const foot = [
    item({ key: 'instances', label: t('xmcllayout.all_instances'), glyph: 'apps', href: '#/instances', match: (p) => p === '/instances' }),   // i18n-ok: icon name
    item({ key: 'add', label: t('common.new_instance'), glyph: 'add', onclick: newInstance }),   // i18n-ok: icon name
  ];
  const settings = item({ key: 'settings', label: t('common.settings'), glyph: 'settings', href: '#/settings', match: (p) => ['/settings', '/security', '/trash', '/design', '/themelab'].includes(p) });   // i18n-ok: icon name
  const rail = h('nav', { class: 'xm-rail', 'aria-label': t('shell.main_nav') },
    ...fixed.map((i) => i.el), h('span', { class: 'xm-rail-rule' }), instances, ...foot.map((i) => i.el),
    h('span', { class: 'xm-spacer' }), h('span', { class: 'xm-rail-rule' }), settings.el);
  main.parentElement.insertBefore(rail, main);

  let shown = [];
  let drawn = '';
  function sync() {
    const path = pathNow();
    const id = path === '/instance' || path === '/packs' ? queryNow().get('id') : null;
    for (const i of [...fixed, ...foot, settings, ...shown]) i.el.setAttribute('aria-current', i.match?.(path, id) ? 'page' : 'false');
  }
  async function drawInstances() {
    const { instances: list } = await api.list_instances().catch(() => ({ instances: [] }));
    const recent = [...list].sort((a, b) => (b.last_played ?? 0) > (a.last_played ?? 0) ? 1 : -1).slice(0, RAIL_INSTANCES);
    const open = list.find((i) => i.id === queryNow().get('id'));   // the instance on screen is always in the rail
    if (open && !recent.includes(open)) recent.splice(RAIL_INSTANCES - 1, 1, open);
    const sig = recent.map((i) => `${i.id}\u0000${i.name}`).join('\u0001');
    if (sig === drawn) { sync(); return; }   // the same rail: rebuilding it on every page change and game event made it flash
    drawn = sig;
    shown = recent.map((i) => item({ key: `instance-${i.id}`, label: i.name, info: [h('span', {}, i.mc_version), i.loader ? h('span', {}, i.loader_version || i.loader) : null], face: h('span', { class: 'xm-rail-face xm-rail-initials' }, initials(i.name)), href: `#/instance?id=${encodeURIComponent(i.id)}`, match: (p, id) => id === i.id }));
    instances.replaceChildren(...shown.map((i) => i.el));
    sync();
  }
  const drawFace = () => {
    const a = store.get().accounts;
    const active = a.accounts.find((x) => x.id === a.active);
    fixed[1].el.firstElementChild.replaceChildren(active ? avatar(active, { size: 32 }) : mi('person'));   // i18n-ok: icon name
  };
  store.select((s) => s.accounts, drawFace);
  drawFace();
  drawInstances();
  // An instance made, deleted or played changes the rail; a finished task or a game event is when that happens.
  on('game', drawInstances);
  on('task', (task) => { if (task.state === 'done' || task.status === 'done') drawInstances(); });
  window.addEventListener('hashchange', () => { sync(); drawInstances(); });   // a page change is also when a new or deleted instance shows

  // XMCL's Home in place of VortexMC's arrangement (the pieces are VortexMC's own).
  const home = pages.findIndex((r) => r.path === '/');
  pages[home] = { ...pages[home], load: () => import('./home.js') };
  const inst = pages.findIndex((r) => r.path === '/instance');
  pages[inst] = { ...pages[inst], load: () => import('./instance.js') };

  // XMCL's Quick Action key opens VortexMC's palette; Ctrl+K keeps working.
  window.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && !e.altKey && e.key.toLowerCase() === 'c' && !document.querySelector('dialog[open]')) { e.preventDefault(); palette.querySelector('button')?.click(); }
  }, true);
}
