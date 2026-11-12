// Prism Layout's main window (SPEC.md 1.1): instances as 48 px tiles in collapsible groups, and the instance toolbar on
// the right for the selected one. Groups are Prism's idea, not VortexMC's, so they live in ui.prismlayout (state.js).
import { api } from '../../api.js';
import { store } from '../../store.js';
import { currentUi } from '../../theme.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { menuButton, openMenu } from '../../components/menu.js';
import { askName } from '../../components/name_dialog.js';
import { gameState, instanceLabel, isActive, launch } from '../../components/play.js';
import { loadSummaries, worst } from '../../components/health.js';
import { removeInstance } from '../../components/removal.js';
import { startSafeMode } from '../../components/safemode.js';
import { skyline } from '../../components/skyline.js';
import { banner } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { instanceHash } from '../../pages/instances/card.js';
import { sortInstances } from '../../pages/instances/query.js';
import { newInstanceDialog } from '../../pages/instances/lazy.js';
import { t } from '../../i18n.js';
import { setStatus } from './index.js';
import { changeGroupDialog, groupOf, groupsOf, prismState, saveState } from './state.js';

const TYPE_RESET_MS = 800;
const MARKS = { running: t('prismlayout.mark_running'), crashed: t('prismlayout.mark_crashed'), attention: t('prismlayout.mark_attention') };
const fail = (e) => toast.error(e.message);
const NA = () => t('prismlayout.not_available');
const typing = (el) => el instanceof Element && el.closest('input, textarea, select, [contenteditable]') !== null;

function playtime(seconds) {
  const s = Math.floor(seconds || 0);
  const hrs = Math.floor(s / 3600), min = Math.floor((s % 3600) / 60);
  if (hrs) return t('prismlayout.playtime_h_min', { hours: hrs, minutes: min });
  return min ? t('prismlayout.playtime_min_s', { minutes: min, seconds: s % 60 }) : t('prismlayout.playtime_s', { seconds: s });
}

export default async function mount(host) {
  let { instances, broken } = await api.list_instances();
  loadSummaries(instances);
  let selected = null;        // instance id
  let typed = '', typedAt = 0;
  let dragged = null;
  const byId = (id) => instances.find((i) => i.id === id) ?? null;
  const current = () => byId(selected);
  const running = (i) => isActive(gameState(i));

  const view = h('div', { class: 'pl-view', tabindex: '0', role: 'listbox', 'aria-label': t('common.instances'), 'aria-orientation': 'horizontal' });
  const bar = h('aside', { class: 'pl-instbar', 'aria-label': t('prismlayout.instance_toolbar') });
  host.classList.add('pl-main');
  host.append(view, bar);

  // --- actions on the selected instance (the instance toolbar, the context menu and the shortcuts share them) ----------
  const edit = (i, tab) => { location.hash = instanceHash(i.id, tab); };
  const kill = (i) => api.stop_instance(i.id).catch(fail);
  const activate = (i) => (prismState().edit_on_double_click ? edit(i) : launch(i.id));
  async function rename(i) {
    const name = await askName({ title: t('prismlayout.rename_title', { name: i.name }), value: i.name, confirm: t('prismlayout.rename') });
    if (!name || name === i.name) return;
    try { await api.update_instance(i.id, { name }); await reload(); } catch (e) { fail(e); }
  }
  async function changeGroup(i) {
    const group = await changeGroupDialog(i, instances);
    if (group !== null) { moveTo(i.id, group); }
  }
  function moveTo(id, group) {
    const st = prismState();
    const groups = Object.fromEntries(Object.entries(st.groups).map(([name, ids]) => [name, ids.filter((x) => x !== id)]).filter(([, ids]) => ids.length));
    if (group) groups[group] = [...(groups[group] ?? []), id];
    saveState({ groups, collapsed: st.collapsed.filter((name) => groups[name]) });
    draw();
  }
  async function remove(i) {
    if (await removeInstance(i, reload)) { if (selected === i.id) selected = null; await reload(); }
  }
  const exportAs = (i) => import('../../pages/instance/export.js').then((m) => m.exportDialog(i)).catch(fail);
  async function launchAs(i, accountId) {
    try { store.set({ accounts: await api.set_active_account(accountId) }); launch(i.id); } catch (e) { fail(e); }
  }

  const launchItems = (i) => {
    const { accounts } = store.get().accounts;
    return [
      { label: t('prismlayout.launch'), icon: 'play', key: 'launch', disabled: running(i), onSelect: () => launch(i.id) },
      { label: t('prismlayout.launch_offline'), icon: 'play', key: 'launch-offline', hint: 'Ctrl+Shift+O', disabled: true },
      { label: t('prismlayout.launch_demo'), icon: 'play', key: 'launch-demo', disabled: true },
      ...(accounts.length ? [{ label: t('prismlayout.launch_as'), icon: 'user', key: 'launch-as', disabled: running(i),
        items: accounts.map((a) => ({ label: a.name, onSelect: () => launchAs(i, a.id) })) }] : []),
      { separator: true }, { group: t('prismlayout.vortex_group') },
      { label: t('common.start_in_safe_mode'), icon: 'shield-check', key: 'safe-mode', disabled: running(i), onSelect: () => startSafeMode(i) },
    ];
  };
  const exportItems = (i) => [
    { label: t('prismlayout.export_mrpack'), icon: 'package', key: 'export-mrpack', onSelect: () => exportAs(i) },
    { label: t('prismlayout.export_prism'), icon: 'package', key: 'export-zip', disabled: true },
    { label: t('prismlayout.export_curseforge'), icon: 'package', key: 'export-cf', disabled: true },
  ];
  // Prism's order (reference/Right_click_instance.png). Entries VortexMC cannot do stay visible and disabled (SPEC.md D4).
  const instanceItems = (i) => [
    { group: i.name },
    { label: t('prismlayout.rename'), icon: 'pencil', key: 'rename', onSelect: () => rename(i) },
    { label: t('prismlayout.change_icon'), icon: 'image', key: 'change-icon', disabled: true },
    { separator: true },
    { label: t('prismlayout.launch'), icon: 'play', key: 'launch-menu', items: launchItems(i) },
    { label: t('prismlayout.kill'), icon: 'square', key: 'kill', hint: 'Ctrl+K', disabled: !running(i), onSelect: () => kill(i) },
    { separator: true },
    { label: t('prismlayout.edit_dots'), icon: 'settings', key: 'edit', hint: 'Ctrl+I', onSelect: () => edit(i) },
    { label: t('prismlayout.change_group_dots'), icon: 'layers', key: 'change-group', hint: 'Ctrl+G', onSelect: () => changeGroup(i) },
    { label: t('prismlayout.folder'), icon: 'folder', key: 'folder', onSelect: () => api.open_instance_folder(i.id).catch(fail) },
    { label: t('prismlayout.export_dots'), icon: 'upload', key: 'export-menu', items: exportItems(i) },
    { label: t('prismlayout.copy_dots'), icon: 'copy', key: 'copy', hint: 'Ctrl+D', disabled: true },
    { label: t('common.delete'), icon: 'trash-2', key: 'delete', hint: t('prismlayout.key_backspace'), onSelect: () => remove(i) },
    { label: t('prismlayout.create_shortcut'), icon: 'external-link', key: 'shortcut', disabled: true },
  ];
  const create = (group) => newInstanceDialog().then(() => { if (group) pendingGroup = group; });
  let pendingGroup = null;   // "Create instance" on a group: the next instance that appears joins it
  const groupItems = (name) => [
    { group: name ?? t('prismlayout.vortex_group') },
    { label: t('prismlayout.create_instance'), icon: 'plus', key: 'create', onSelect: () => create(name) },
    ...(name ? [
      { label: t('prismlayout.delete_group'), icon: 'trash-2', key: 'delete-group', onSelect: () => { const st = prismState(); const { [name]: _gone, ...groups } = st.groups; saveState({ groups, collapsed: st.collapsed.filter((n) => n !== name) }); draw(); } },
      { label: t('prismlayout.rename_group'), icon: 'pencil', key: 'rename-group', onSelect: async () => {
        const next = await askName({ title: t('prismlayout.rename_group'), value: name, confirm: t('prismlayout.rename') });
        if (!next || next === name) return;
        const st = prismState();
        const { [name]: ids, ...rest } = st.groups;
        saveState({ groups: { ...rest, [next]: [...(rest[next] ?? []), ...ids] }, collapsed: st.collapsed.map((n) => (n === name ? next : n)) });
        draw();
      } },
      { label: t('prismlayout.change_group_icon'), icon: 'image', key: 'group-icon', disabled: true },
    ] : []),
  ];

  // --- the instance toolbar ------------------------------------------------------------------------------------------
  function row(iconName, label, { key, onclick, getItems, disabled = false, tip } = {}) {
    const b = h('button', { class: 'pl-row', type: 'button', disabled, title: disabled && !onclick && !getItems ? NA() : tip ?? null, dataset: { key } },
      icon(iconName, 16), h('span', {}, label));
    if (!getItems) { if (onclick) b.addEventListener('click', onclick); return b; }
    // Prism's split entry: the label runs the action, the arrow opens the menu.
    const arrow = h('button', { class: 'pl-row-arrow', type: 'button', disabled, 'aria-label': t('prismlayout.more_for', { label }), dataset: { key: `${key}-more` } }, h('span', { class: 'pl-tool-arrow', 'aria-hidden': 'true' }));
    menuButton(arrow, getItems, { label, align: 'end', search: false });
    if (onclick) b.addEventListener('click', onclick);
    return h('div', { class: 'pl-row-split' }, b, arrow);
  }
  function drawBar() {
    const i = current();
    if (!i) { bar.replaceChildren(); bar.hidden = true; setStatus({ left: t('prismlayout.no_instance_selected') }); return; }
    bar.hidden = false;
    const run = running(i);
    bar.replaceChildren(
      h('div', { class: 'pl-instbar-icon' }, skyline(i.id)),
      h('button', { class: 'pl-instbar-name', type: 'button', title: t('prismlayout.rename_tip'), dataset: { key: 'bar-name' }, onclick: () => rename(i) }, i.name),
      row('play', t('prismlayout.launch'), { key: 'bar-launch', disabled: run, tip: t('prismlayout.launch_tip'), onclick: () => launch(i.id), getItems: () => launchItems(i) }),
      row('square', t('prismlayout.kill'), { key: 'bar-kill', disabled: !run, tip: t('prismlayout.kill_tip'), onclick: () => kill(i) }),
      h('hr', { class: 'pl-row-sep' }),
      row('settings', t('prismlayout.edit'), { key: 'bar-edit', tip: t('prismlayout.edit_tip'), onclick: () => edit(i) }),
      row('layers', t('prismlayout.change_group'), { key: 'bar-group', tip: t('prismlayout.change_group_tip'), onclick: () => changeGroup(i) }),
      row('folder', t('prismlayout.folder'), { key: 'bar-folder', tip: t('prismlayout.folder_tip'), onclick: () => api.open_instance_folder(i.id).catch(fail) }),
      row('upload', t('prismlayout.export'), { key: 'bar-export', tip: t('prismlayout.export_tip'), onclick: () => exportAs(i), getItems: () => exportItems(i) }),
      row('copy', t('prismlayout.copy'), { key: 'bar-copy', disabled: true }),
      row('trash-2', t('common.delete'), { key: 'bar-delete', tip: t('prismlayout.delete_tip'), onclick: () => remove(i) }),
      row('external-link', t('prismlayout.create_shortcut'), { key: 'bar-shortcut', disabled: true }));
    setStatus({ left: instanceLabel(i) });
  }

  // --- the instance view ---------------------------------------------------------------------------------------------
  const tiles = () => [...view.querySelectorAll('.pl-tile')];
  function select(id, { focus = false } = {}) {
    selected = id;
    for (const el of tiles()) {
      const on = el.dataset.id === id;
      el.setAttribute('aria-selected', String(on));
      if (on) { view.setAttribute('aria-activedescendant', el.id); el.scrollIntoView({ block: 'nearest' }); }
    }
    if (!id) view.removeAttribute('aria-activedescendant');
    if (focus) view.focus({ preventScroll: true });
    drawBar();
  }
  function tile(i) {
    const state = gameState(i);
    const mark = running(i) ? 'running' : state === 'crashed' ? 'crashed' : ['red', 'amber'].includes(worst(i.id)) ? 'attention' : '';
    return h('div', { class: 'pl-tile', id: `pl-tile-${i.id}`, role: 'option', 'aria-selected': String(i.id === selected), draggable: 'true', title: i.name, dataset: { id: i.id, mark },
      ondragstart: (e) => { dragged = i.id; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', i.id); } },
      h('span', { class: 'pl-tile-icon' }, skyline(i.id), mark ? h('span', { class: 'pl-tile-mark', title: MARKS[mark] }) : null),
      h('span', { class: 'pl-tile-name' }, i.name));
  }
  function draw() {
    const st = prismState();
    const sorted = sortInstances(instances, currentUi().instances_sort);
    const sections = groupsOf(st, sorted).map(({ name, list }) => {
      const collapsed = name != null && st.collapsed.includes(name) || (name == null && st.collapsed.includes(''));
      const key = name ?? '';
      const head = h('button', { class: 'pl-group-head', type: 'button', 'aria-expanded': String(!collapsed), dataset: { group: key },
        onclick: () => { const s = prismState(); saveState({ collapsed: s.collapsed.includes(key) ? s.collapsed.filter((n) => n !== key) : [...s.collapsed, key] }); draw(); } },
        h('span', { class: 'pl-group-chevron', 'aria-hidden': 'true' }), h('span', { class: 'pl-group-name' }, name ?? t('prismlayout.ungrouped')), h('span', { class: 'pl-group-rule', 'aria-hidden': 'true' }));
      const body = h('div', { class: 'pl-group-body', role: 'group', 'aria-label': name ?? t('prismlayout.ungrouped'), hidden: collapsed }, list.map(tile));
      return h('section', { class: 'pl-group', dataset: { group: key },
        ondragover: (e) => { if (dragged) { e.preventDefault(); e.currentTarget.classList.add('is-drop'); } },
        ondragleave: (e) => e.currentTarget.classList.remove('is-drop'),
        ondrop: (e) => { e.preventDefault(); e.currentTarget.classList.remove('is-drop'); if (dragged && groupOf(prismState(), dragged) !== name) moveTo(dragged, name); dragged = null; } },
      head, body);
    });
    const notice = broken.length ? banner({ kind: 'warning', title: t('instances.some_instance_folders_could_not_be'), body: broken.join(', ') }) : null;
    view.replaceChildren(...[notice].filter(Boolean), ...sections,
      ...(instances.length ? [] : [h('p', { class: 'pl-empty' }, t('prismlayout.no_instances'))]));
    if (selected && !byId(selected)) selected = null;
    select(selected);
    setStatus({ right: t('prismlayout.total_playtime', { time: playtime(instances.reduce((n, i) => n + (i.playtime_s || 0), 0)) }) });
  }
  async function reload() {
    const before = new Set(instances.map((i) => i.id));
    ({ instances, broken } = await api.list_instances());
    const fresh = instances.find((i) => !before.has(i.id));
    if (fresh && pendingGroup) { const g = pendingGroup; pendingGroup = null; moveTo(fresh.id, g); }
    if (fresh) selected = fresh.id;
    draw();
  }

  view.addEventListener('click', (e) => {
    const el = e.target.closest('.pl-tile');
    if (el) select(el.dataset.id, { focus: true });
    else if (!e.target.closest('.pl-group-head, .banner')) select(null);
  });
  view.addEventListener('dblclick', (e) => { const i = byId(e.target.closest('.pl-tile')?.dataset.id); if (i) activate(i); });
  function menuAt(x, y, target, keyboard = false) {
    const el = target.closest('.pl-tile');
    if (el) select(el.dataset.id);
    const i = el ? byId(el.dataset.id) : null;
    const section = target.closest('.pl-group');
    const name = section && target.closest('.pl-group-head') ? section.dataset.group || null : null;
    openMenu({ at: { x, y }, anchor: view, keyboard, search: false, label: i ? i.name : t('menu.actions'), items: i ? instanceItems(i) : groupItems(name) });
  }
  view.addEventListener('contextmenu', (e) => { e.preventDefault(); menuAt(e.clientX, e.clientY, e.target); });

  // Arrow keys walk the tiles as they are laid out, across groups, the way Prism's view does.
  function step(key) {
    const all = tiles().filter((el) => el.offsetParent !== null);
    if (!all.length) return;
    const at = all.findIndex((el) => el.dataset.id === selected);
    if (at < 0) { select(all[0].dataset.id); return; }
    if (key === 'ArrowLeft' || key === 'ArrowRight') { const next = all[at + (key === 'ArrowRight' ? 1 : -1)]; if (next) select(next.dataset.id); return; }
    if (key === 'Home' || key === 'End') { select(all[key === 'Home' ? 0 : all.length - 1].dataset.id); return; }   // i18n-ok: key names
    const from = all[at].getBoundingClientRect();
    const down = key === 'ArrowDown';
    const rows = all.map((el) => [el, el.getBoundingClientRect()]).filter(([, r]) => (down ? r.top > from.top + 1 : r.top < from.top - 1));
    if (!rows.length) return;
    const edge = down ? Math.min(...rows.map(([, r]) => r.top)) : Math.max(...rows.map(([, r]) => r.top));
    const best = rows.filter(([, r]) => Math.abs(r.top - edge) < 2).sort((a, b) => Math.abs(a[1].left - from.left) - Math.abs(b[1].left - from.left))[0];
    select(best[0].dataset.id);
  }
  view.addEventListener('keydown', (e) => {
    const i = current();
    const mod = e.ctrlKey || e.metaKey;
    if (['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(e.key) && !mod && !e.altKey) { e.preventDefault(); step(e.key); }   // i18n-ok: key names
    else if (e.key === 'F5') { e.preventDefault(); reload().catch(fail); }
    else if (!i) return;
    else if (e.key === 'Enter') { e.preventDefault(); activate(i); }
    else if (e.key === 'F2') { e.preventDefault(); rename(i); }
    else if ((e.key === 'Delete' || e.key === 'Backspace') && !mod) { e.preventDefault(); remove(i); }
    else if (e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey)) {
      e.preventDefault();
      const el = view.querySelector(`.pl-tile[data-id="${CSS.escape(i.id)}"]`);
      const r = el.getBoundingClientRect();
      menuAt(r.left + r.width / 2, r.top + r.height / 2, el, true);
    }
    else if (e.key.length === 1 && !mod && !e.altKey && e.key !== ' ') {   // type a name to jump to it
      const now = performance.now();
      typed = (now - typedAt > TYPE_RESET_MS ? '' : typed) + e.key.toLowerCase();
      typedAt = now;
      const hit = tiles().find((el) => el.offsetParent !== null && byId(el.dataset.id)?.name.toLowerCase().startsWith(typed));
      if (hit) select(hit.dataset.id);
    }
  });
  // Prism's instance shortcuts work wherever the focus is in the main window. Capture phase: Ctrl+K is Kill here, as in
  // Prism; VortexMC's palette answers Ctrl+Shift+P instead.
  const onKey = (e) => {
    const mod = e.ctrlKey || e.metaKey;
    if (!mod || e.altKey || typing(e.target) || document.querySelector('dialog[open]')) return;
    const key = e.key.toLowerCase();
    if (e.shiftKey && key === 'p') { e.preventDefault(); e.stopImmediatePropagation(); import('../../components/palette.js').then((m) => m.openPalette({})).catch(fail); return; }
    if (e.shiftKey) return;
    const i = current();
    if (key === 'k') { e.preventDefault(); e.stopImmediatePropagation(); if (i && running(i)) kill(i); }
    else if (key === 'i' && i) { e.preventDefault(); edit(i); }
    else if (key === 'g' && i) { e.preventDefault(); changeGroup(i); }
    else if (/^[1-9]$/.test(e.key)) {
      const a = store.get().accounts.accounts[Number(e.key) - 1];
      if (a) { e.preventDefault(); api.set_active_account(a.id).then((accounts) => store.set({ accounts })).catch(fail); }
    }
  };
  window.addEventListener('keydown', onKey, true);

  // A launch, a stop or a finished health check changes tiles and the toolbar; a new or removed instance changes the list.
  const stops = [
    store.select((s) => s.games, draw),
    store.select((s) => s.health, draw),
    store.select((s) => s.config.ui.instances_sort, draw),
    store.select((s) => Object.values(s.tasks).filter((x) => x.state === 'running').length, () => reload().catch(() => {})),
  ];
  draw();
  if (instances.length) select(sortInstances(instances, 'recent')[0].id);
  return () => { stops.forEach((stop) => stop()); window.removeEventListener('keydown', onKey, true); setStatus({ left: '', right: '' }); };
}
