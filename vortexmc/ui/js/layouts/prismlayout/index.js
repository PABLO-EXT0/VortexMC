// Prism Layout's shell: Prism Launcher's main toolbar, news bar and status bar around the router's outlet, in place of the
// sidebar and top bar (css/layouts/prismlayout.css hides those). The main window is the Instances route; every other
// route is a VortexMC page shown as a window with a title strip and Close. Spec: docs/layouts/prism/SPEC.md.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { menuButton } from '../../components/menu.js';
import { openDialog } from '../../components/dialog.js';
import { watchDialogs } from './chrome.js';
import { showShortcuts } from '../../components/shortcuts.js';
import { toast, undoLast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { prismState, saveState } from './state.js';

export const MAIN = '/instances';
const WINDOWS = new Set(['/instance', '/settings', '/accounts']);   // Prism windows with their own buttons: no Close in the title strip
// Prism's New Instance dialog, loaded when first asked for. group: the group the new instance joins.
export const addInstance = (opts) => import('./addinstance.js').then((m) => m.addInstanceDialog(opts)).catch((e) => toast.error(e.message));
const go = (hash) => { location.hash = hash; };
const pathNow = () => (location.hash.replace(/^#/, '').split('?')[0].replace(/\/+$/, '') || '/');

// The status bar's two texts. The main window writes them; other windows leave them alone.
const status = { left: h('span', { class: 'pl-status-left' }), right: h('span', { class: 'pl-status-right tnum' }) };
export function setStatus({ left, right } = {}) {
  if (left != null) status.left.textContent = left;
  if (right != null) status.right.textContent = right;
}

// The title strip over a window. The route's name by default; a window may say more ("Edit Instance (name)").
const hostTitle = h('span', { class: 'pl-host-title' });
export const setWindowTitle = (text) => { hostTitle.textContent = text; };

// A toolbar entry: icon and label; with getItems it opens a menu (the small arrow Prism draws beside Folders and Help).
function tool(iconName, label, { onclick, getItems, key, tip } = {}) {
  const b = h('button', { class: 'pl-tool', type: 'button', title: tip ?? null, dataset: { key }, onclick: getItems ? null : onclick },
    icon(iconName, 24), h('span', {}, label), getItems ? h('span', { class: 'pl-tool-arrow', 'aria-hidden': 'true' }) : null);
  if (getItems) menuButton(b, getItems, { label, search: false });
  return b;
}

const open = (which) => api.open_folder(which).catch((e) => toast.error(e.message));
const off = (label) => ({ label, icon: 'folder', disabled: true });   // Prism has it, VortexMC has no such folder (SPEC.md 6)
// Prism's entries in the order of the reference screenshot, then VortexMC's own folders.
const folderItems = () => [
  { label: t('prismlayout.folder_root'), icon: 'folder', key: 'data', onSelect: () => open('data') },
  { label: t('common.instances'), icon: 'folder', key: 'instances', onSelect: () => open('instances') },
  off(t('prismlayout.folder_central_mods')), off(t('prismlayout.folder_skins')), off(t('prismlayout.folder_java')), off(t('prismlayout.folder_icon_theme')),
  { label: t('prismlayout.folder_widget_themes'), icon: 'folder', key: 'themes', onSelect: () => open('themes') },
  off(t('prismlayout.folder_cat_packs')), off(t('prismlayout.folder_instance_icons')),
  { label: t('prismlayout.folder_logs'), icon: 'folder', key: 'logs', onSelect: () => open('logs') },
  { separator: true },
  { group: t('prismlayout.vortex_group') },
  { label: t('prismlayout.folder_backups'), icon: 'folder', key: 'backups', onSelect: () => open('backups') },
  { label: t('prismlayout.folder_exports'), icon: 'folder', key: 'exports', onSelect: () => open('exports') },
  { label: t('common.trash'), icon: 'folder', key: 'trash', onSelect: () => open('trash') },
];

// The layout's own credits: who it is modelled on, and that nothing of theirs is inside (docs/layouts/prism/ASSETS.md).
function aboutLayout() {
  const dlg = openDialog({ title: t('prismlayout.about_layout'), body: h('div', { class: 'pl-stack' },
    h('p', {}, t('prismlayout.credit_1')), h('p', {}, t('prismlayout.credit_2')), h('p', {}, t('prismlayout.credit_3'))),
    actions: [h('button', { class: 'pl-button', type: 'button', onclick: () => dlg.close() }, t('common.close'))] });
}

// Prism's News dialog: the article list on the left, the article on the right. VortexMC's news is its release notes.
async function newsDialog() {
  const version = store.get().info.version;
  const body = h('div', { class: 'pl-news-article' }, h('p', { class: 'pl-note' }, t('prismlayout.loading_news')));
  const listEl = h('div', { class: 'pl-sidelist pl-news-list', role: 'listbox' }, h('div', { class: 'pl-side-item', role: 'option', 'aria-selected': 'true' }, h('span', {}, t('prismlayout.news_line', { version }))));
  const dlg = openDialog({ title: t('prismlayout.news'), label: t('prismlayout.news'), shape: 'wide', body: h('div', { class: 'pl-news-dialog' }, listEl, body),
    actions: [h('button', { class: 'pl-button', type: 'button', dataset: { key: 'news-whatsnew' }, onclick: () => { dlg.close(); go('#/?focus=updates'); } }, t('prismlayout.open_whats_new')),
      h('span', { class: 'pl-spacer' }), h('button', { class: 'pl-button pl-default', type: 'button', onclick: () => dlg.close() }, t('common.close'))] });
  dlg.el.dataset.plSize = 'news';
  try {
    const notes = await api.get_release_notes(version);
    body.replaceChildren(h('h3', {}, t('prismlayout.news_line', { version })), ...(notes?.date ? [h('p', { class: 'pl-note' }, notes.date)] : []),
      ...(notes?.sections?.length ? notes.sections.flatMap((sec) => [h('h4', {}, sec.title), h('ul', {}, sec.items.map((it) => h('li', {}, it)))]) : [h('p', {}, t('prismlayout.no_news'))]));
  } catch { body.replaceChildren(h('p', {}, t('prismlayout.no_news'))); }
}

const helpItems = () => [
  { label: t('prismlayout.view_logs'), icon: 'scroll-text', onSelect: () => go('#/settings?section=about') },
  { label: t('shortcuts.keyboard_shortcuts'), icon: 'circle-help', onSelect: () => showShortcuts() },
  { separator: true },
  { label: t('prismlayout.more_news'), icon: 'bell', key: 'news', onSelect: () => newsDialog() },
  { label: t('prismlayout.update'), icon: 'download', onSelect: () => go('#/settings?section=updates') },
  { label: t('prismlayout.about'), icon: 'info', onSelect: () => go('#/settings?section=about') },
  { label: t('prismlayout.about_layout'), icon: 'info', key: 'about-layout', onSelect: () => aboutLayout() },
];

// VortexMC's own pages, which Prism has no place for (SPEC.md 5). Each opens as a window over the main one.
const vortexItems = () => [
  { label: t('routes.home'), icon: 'house', key: 'home', onSelect: () => go('#/') },
  { label: t('common.discover'), icon: 'compass', key: 'discover', onSelect: () => go('#/discover') },
  { label: t('common.horizon'), icon: 'zap', key: 'horizon', onSelect: () => go('#/horizon') },
  { separator: true },
  { label: t('common.trash'), icon: 'trash-2', key: 'trash', onSelect: () => go('#/trash') },
  { label: t('common.security_privacy'), icon: 'shield-check', key: 'security', onSelect: () => go('#/security') },
  { label: t('lab.title'), icon: 'palette', key: 'themelab', onSelect: () => go('#/themelab') },
  { label: t('routes.design_gallery'), icon: 'layers', key: 'design', onSelect: () => go('#/design') },
];

// The main window tells the shell what its File menu can do with the selected instance (main.js sets it while mounted).
let instanceItems = () => [];
export const setInstanceMenu = (fn) => { instanceItems = fn ?? (() => []); };

// Prism's menu bar ("Replace toolbar with menubar" in Settings > General): File, Edit, View, Folders, Accounts, Help.
function menubar() {
  const menu = (label, key, items) => {
    const b = h('button', { class: 'pl-menubar-item', type: 'button', dataset: { key: `menu-${key}` } }, label);
    menuButton(b, items, { label, search: false });
    return b;
  };
  const viewItems = () => [
    { label: t('prismlayout.status_bar'), checked: !prismState().statusbar_hidden, key: 'toggle-statusbar', onSelect: () => saveState({ statusbar_hidden: !prismState().statusbar_hidden }) },
    { label: t('prismlayout.menubar_instead'), checked: true, key: 'toggle-menubar', onSelect: () => saveState({ menubar: false }) },
    { label: t('prismlayout.lock_toolbars'), disabled: true },
  ];
  const accountItems = () => [
    ...store.get().accounts.accounts.map((a, i) => ({ label: a.name, radio: true, checked: a.id === store.get().accounts.active, hint: i < 9 ? `Ctrl+${i + 1}` : '',   // i18n-ok: key names
      onSelect: () => api.set_active_account(a.id).then((accounts) => store.set({ accounts }), (e) => toast.error(e.message)) })),
    { separator: true },
    { label: t('prismlayout.manage_accounts'), icon: 'settings', onSelect: () => go('#/accounts') },
    { label: t('prismlayout.manage_skins'), icon: 'palette', onSelect: () => go('#/skin') },
  ];
  const fileItems = () => [
    { label: t('prismlayout.add_instance'), icon: 'plus', hint: 'Ctrl+N', onSelect: () => addInstance() },   // i18n-ok: key name
    { separator: true }, ...instanceItems(), { separator: true },
    { label: t('common.settings'), icon: 'settings', hint: 'Ctrl+,', onSelect: () => go('#/settings') },   // i18n-ok: key name
    { label: t('prismlayout.close_window'), hint: 'Ctrl+W', disabled: pathNow() === MAIN, onSelect: () => go('#' + MAIN) },   // i18n-ok: key name
  ];
  const editItems = () => [{ label: t('prismlayout.undo_delete'), icon: 'rotate-ccw', hint: 'Ctrl+Z', onSelect: () => { if (!undoLast()) toast.info(t('prismlayout.nothing_to_undo')); } }];   // i18n-ok: key name
  return h('div', { class: 'pl-menubar', role: 'menubar', 'aria-label': t('prismlayout.menu_bar') },
    menu(t('prismlayout.menu_file'), 'file', fileItems), menu(t('prismlayout.menu_edit'), 'edit', editItems), menu(t('prismlayout.menu_view'), 'view', viewItems),
    menu(t('prismlayout.folders'), 'folders', folderItems), menu(t('routes.accounts'), 'accounts', accountItems), menu(t('prismlayout.help'), 'help', helpItems),
    menu(t('prismlayout.vortex_group'), 'vortex', vortexItems));
}

export function mount({ pages, view }) {
  const main = view.parentElement;
  const slot = (id) => document.getElementById(id);   // VortexMC's top-bar tools keep working; they only move
  const tools = [slot('palette-button'), slot('preset-chip'), slot('notify'), slot('task-pill')];   // looked up before they leave the document
  const account = slot('account-menu');
  const toolbar = h('div', { class: 'pl-toolbar', role: 'toolbar', 'aria-label': t('prismlayout.main_toolbar') },
    tool('plus', t('prismlayout.add_instance'), { key: 'add', tip: t('prismlayout.add_instance_tip'), onclick: () => addInstance() }),
    tool('folder', t('prismlayout.folders'), { key: 'folders', tip: t('prismlayout.folders_tip'), getItems: folderItems }),
    tool('settings', t('common.settings'), { key: 'settings', tip: t('prismlayout.settings_tip'), onclick: () => go('#/settings') }),
    tool('circle-help', t('prismlayout.help'), { key: 'help', getItems: helpItems }),
    tool('download', t('prismlayout.update'), { key: 'update', tip: t('prismlayout.update_tip'), onclick: () => go('#/settings?section=updates') }),
    tool('layers', t('prismlayout.vortex_group'), { key: 'vortex', tip: t('prismlayout.vortex_tip'), getItems: vortexItems }),
    h('span', { class: 'pl-spacer' }), account);
  // Shown over every window except the main one: what it is, and the way back.
  const hostbar = h('div', { class: 'pl-hostbar', hidden: true }, hostTitle,
    h('button', { class: 'pl-button', type: 'button', dataset: { key: 'close-window' }, onclick: () => go('#' + MAIN) }, t('common.close')));
  const news = h('div', { class: 'pl-newsbar' },
    h('button', { class: 'pl-news', type: 'button', dataset: { key: 'news-line' }, onclick: () => newsDialog() }, icon('bell', 16), h('span', {}, t('prismlayout.news_line', { version: store.get().info.version }))),
    h('span', { class: 'pl-spacer' }),
    h('button', { class: 'pl-news', type: 'button', dataset: { key: 'more-news' }, onclick: () => newsDialog() }, icon('bell', 16), h('span', {}, t('prismlayout.more_news'))));
  const statusbar = h('div', { class: 'pl-statusbar' }, status.left, h('span', { class: 'pl-spacer' }), ...tools, status.right);
  const bar = menubar();
  const menuSpacer = h('span', { class: 'pl-spacer' });
  watchDialogs();   // every dialog becomes a movable, resizable Prism window (chrome.js)
  main.prepend(bar, toolbar, hostbar);
  main.append(news, statusbar);
  setStatus({ left: t('prismlayout.no_instance_selected') });
  // The menu bar replaces the toolbar; with the status bar hidden, VortexMC's tools move up beside the account menu.
  const applyBars = () => {
    const st = prismState();
    bar.hidden = !st.menubar;
    toolbar.hidden = Boolean(st.menubar);
    statusbar.hidden = Boolean(st.statusbar_hidden);
    const home = st.statusbar_hidden ? (st.menubar ? bar : toolbar) : statusbar;
    if (st.menubar && account.parentElement !== bar) bar.append(menuSpacer, account);
    else if (!st.menubar && account.parentElement !== toolbar) { menuSpacer.remove(); toolbar.append(account); }
    const before = home === statusbar ? status.right : home === bar || home === toolbar ? account : null;
    for (const el of tools) if (el.parentElement !== home || el.nextElementSibling === null) home.insertBefore(el, before);
  };
  store.select((s) => s.config.ui.prismlayout, applyBars);
  applyBars();
  // Prism shows the console when the game crashes (Settings > Minecraft > Console window; on by default in Prism).
  store.subscribe((s, prev) => {
    for (const [id, g] of Object.entries(s.games)) if (g.state === 'crashed' && prev.games[id]?.state !== 'crashed') go(`#/instance?id=${encodeURIComponent(id)}&tab=console`);
  });

  function sync() {
    const path = pathNow();
    const route = pages.find((r) => r.path === path || r.alias?.includes(path));
    const isMain = path === MAIN;
    document.documentElement.dataset.plWindow = isMain ? 'main' : WINDOWS.has(path) ? 'window' : 'page';
    hostbar.hidden = isMain;
    hostTitle.textContent = route?.label ?? '';
  }
  // The main window is this layout's own page; VortexMC's Instances page is not used here.
  const at = pages.findIndex((r) => r.path === MAIN);
  pages[at] = { ...pages[at], load: () => import('./main.js') };
  const edit = pages.findIndex((r) => r.path === '/instance');
  pages[edit] = { ...pages[edit], load: () => import('./instance.js') };
  const settings = pages.findIndex((r) => r.path === '/settings');
  pages[settings] = { ...pages[settings], load: () => import('./settings.js') };
  const accounts = pages.findIndex((r) => r.path === '/accounts');
  pages[accounts] = { ...pages[accounts], load: () => import('./settings.js').then((m) => ({ default: m.accounts })) };
  // Prism opens on its instance list. "#/" typed or linked is VortexMC's Home; only an empty address means "start".
  if (location.hash === '' || location.hash === '#') history.replaceState(null, '', '#' + MAIN);
  window.addEventListener('hashchange', sync);
  sync();

  // Prism's shortcuts that are not VortexMC's already (SPEC.md 3). Capture phase, so Ctrl+N never reaches a page.
  window.addEventListener('keydown', (e) => {
    const mod = e.ctrlKey || e.metaKey;
    if (mod && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'n' && !document.querySelector('dialog[open]')) { e.preventDefault(); addInstance(); }
    else if (mod && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'w' && pathNow() !== MAIN && !document.querySelector('dialog[open]')) { e.preventDefault(); go('#' + MAIN); }
  }, true);
}
