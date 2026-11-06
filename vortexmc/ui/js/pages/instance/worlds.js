// Worlds and backups card. Backups never overwrite: a world comes back as a new folder, an instance as a new instance.
// P10: pick worlds with their checkboxes, copy or move them to other instances from the per-world menu (also right click
// or Shift+F10), the selection toolbar or by dragging onto the drop shelf; deleting sends them to the world trash.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { badge, button, iconButton, progressBar, setProgress } from '../../components/ui.js';
import { checkbox } from '../../components/controls.js';
import { emptyState, inlineError, skeletonRows } from '../../components/states.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { gameState, isActive } from '../../components/play.js';
import { whenVisible } from '../../components/lazy.js';
import { contextMenu, menuButton } from '../../components/menu.js';
import { removeWorld, removeWorlds } from '../../components/removal.js';
import { worldRow } from '../../components/world_row.js';
import { openTransfer } from '../../components/transfer_sheet.js';
import { flip, sharedTransition } from '../../motion.js';
import { backupList } from './backups.js';
import { dropShelf, selectionBar, worldMenuItems } from './worlds_tools.js';
import { t as tr } from '../../i18n.js';

export function worldsCard(instance, { isHorizon = false } = {}) {
  let worlds = null;
  let backups = [];
  let working = false;
  const selected = new Set();
  const bar = progressBar(null);
  const status = h('p', { class: 'dim', role: 'status' });
  const progress = h('div', { class: 'stack', hidden: true }, bar, status);
  const toolbar = h('div', { class: 'xfer-bar-host' });
  const worldHost = h('div', { class: 'list' }, skeletonRows(3));
  const backupHost = h('div', { class: 'stack' });
  const shelf = dropShelf(instance, (folder, target, mode, el) => {
    const w = worlds?.find((x) => x.folder === folder);
    if (w) transfer([folder], mode, el, [target]);
  });
  const card = h('section', { class: 'card stack worlds-card' },
    h('div', { class: 'row between card-head' },
      h('div', {}, h('h3', {}, tr('instance_worlds.worlds_and_backups')), h('p', { class: 'dim' }, isHorizon ? tr('instance_worlds.horizon_worlds_hint') : tr('instance_worlds.a_backup_is_a_zip_you'))),
      h('div', { class: 'row tight' },
        isHorizon ? null : button({ label: tr('instance_worlds.back_up_instance'), icon: 'hard-drive', size: 'sm', onclick: () => run(() => api.backup_instance(instance.id), tr('instance_worlds.instance_backed_up')) }),
        iconButton({ icon: 'folder', label: tr('instance_worlds.open_backups_folder'), onclick: () => api.open_backups_folder(instance.id).catch((e) => toast.error(e.message)) }))),
    progress, shelf.el, toolbar, h('div', { class: 'worlds-split' }, h('div', { class: 'stack' }, worldHost), backupHost));
  const locked = () => isActive(gameState(instance));

  async function run(start, done, after = null) {
    if (working) return;
    working = true; draw();
    progress.hidden = false; setProgress(bar, null); status.textContent = '';
    let off = () => {};
    try {
      const res = await start();
      const task = res.task ?? res;
      off = store.select((s) => s.tasks[task.id], () => { const t = store.get().tasks[task.id]; if (t) { setProgress(bar, t.state === 'running' ? t.progress : null); status.textContent = t.message ?? ''; } });
      const { state, error } = await waitTask(task.id);
      if (state === 'error') toast.error(error || tr('instance_worlds.that_did_not_finish'));
      else if (state === 'done') after ? after(res) : toast.success(done);
    } catch (e) { toast.error(e.message); }
    off();
    progress.hidden = true; working = false;
    await loadBackups();
    if (worlds) await loadWorlds();
  }

  const reload = () => { selected.clear(); loadWorlds(); loadBackups(); };
  const transfer = (folders, mode, from, targets = []) => {
    // The list is rebuilt when the transfer ends, so the opener may be gone: focus goes to its stand-in (same label).
    const label = from?.getAttribute?.('aria-label') ?? from?.textContent;
    const refocus = () => { if (!from?.isConnected) [...card.querySelectorAll('button')].find((b) => (b.getAttribute('aria-label') ?? b.textContent) === label)?.focus({ preventScroll: true }); };
    const open = () => openTransfer({ instance, worlds, selected: folders, mode, from, targets, onDone: reload }).then((dlg) => dlg?.el.addEventListener('close', () => setTimeout(refocus)));
    const row = worldHost.querySelector(`[data-flip="w-${CSS.escape(folders[0])}"] [data-world-icon]`);
    return row ? sharedTransition(row, open) : open();
  };
  const trashMany = () => removeWorlds(instance, worlds.filter((w) => selected.has(w.folder)), reload);

  function worldRowFor(w) {
    const pick = checkbox({ name: `w-${w.folder}`, label: tr('worlds_move.select_title', { title: w.title }), checked: selected.has(w.folder), disabled: w.damaged,
      onChange: (on) => { if (on) selected.add(w.folder); else selected.delete(w.folder); draw(); } });
    pick.classList.add('xfer-check');
    const moreTip = iconButton({ icon: 'ellipsis', label: tr('worlds_move.actions_for_title', { title: w.title }), size: 'sm', tip: true });
    const more = moreTip.querySelector('button');   // tip: true wraps the button; the menu and focus belong to the button itself
    const items = () => worldMenuItems(w, { busy: working, locked: locked(),
      onCopy: () => transfer([w.folder], 'copy', more), onMove: () => transfer([w.folder], 'move', more),
      onBackup: () => run(() => api.backup_world(instance.id, w.folder), tr('instance_worlds.backed_up_title', { title: w.title })),
      onFolder: () => api.open_world_folder(instance.id, w.folder).catch((e) => toast.error(e.message)),
      onTrash: () => removeWorld(instance, w, reload) });
    menuButton(more, items, { label: tr('worlds_move.actions_for_title', { title: w.title }) });
    const row = worldRow(w, { lead: pick, selected: selected.has(w.folder), flip: `w-${w.folder}`, draggable: w.damaged ? null : 'true',
      tail: [w.hardcore ? badge(tr('instance_worlds.hardcore'), 'bad') : null,
        w.damaged ? badge(tr('instance_worlds.cannot_read_level_dat'), 'warn') : null,
        h('div', { class: 'row-acts' },
          button({ label: tr('instance_worlds.back_up'), icon: 'hard-drive', size: 'sm', disabled: working || locked(), onclick: () => run(() => api.backup_world(instance.id, w.folder), tr('instance_worlds.backed_up_title', { title: w.title })) }),
          moreTip)] });
    row.addEventListener('dragstart', (e) => { e.dataTransfer.effectAllowed = 'copyMove'; e.dataTransfer.setData('text/plain', w.folder); row.classList.add('is-dragging'); shelf.show(); });
    row.addEventListener('dragend', () => { row.classList.remove('is-dragging'); shelf.hide(); });
    contextMenu(row, items, { label: tr('worlds_move.actions_for_title', { title: w.title }) });
    return row;
  }

  function draw() {
    if (worlds) {
      for (const f of [...selected]) if (!worlds.some((w) => w.folder === f)) selected.delete(f);
      // Rows are rebuilt on every change: keep keyboard focus on the same control of the same world.
      const had = worldHost.contains(document.activeElement) ? [document.activeElement.closest('[data-flip]')?.dataset.flip, document.activeElement.getAttribute('aria-label') ?? document.activeElement.dataset.key] : null;
      flip(worldHost, () => worldHost.replaceChildren(...(worlds.length ? worlds.map(worldRowFor) : [emptyState({ flat: true, iconName: 'globe', title: tr('instance_worlds.no_worlds_title'), body: tr('instance_worlds.no_worlds_yet_worlds_you_create') })])));
      if (had?.[0]) [...(worldHost.querySelector(`[data-flip="${CSS.escape(had[0])}"]`)?.querySelectorAll('button, input') ?? [])].find((el) => (el.getAttribute('aria-label') ?? el.dataset.key) === had[1])?.focus({ preventScroll: true });
      toolbar.replaceChildren(...(selected.size ? [selectionBar({ count: selected.size, busy: working, locked: locked(),
        onCopy: (from) => transfer([...selected], 'copy', from), onMove: (from) => transfer([...selected], 'move', from),
        onTrash: trashMany, onClear: () => { selected.clear(); draw(); } })] : []));
    }
    backupHost.replaceChildren(backupList(instance, backups, { busy: working, locked: locked(), run, reload: loadBackups }));
  }
  async function loadWorlds() {
    try { worlds = await api.list_worlds(instance.id); draw(); } catch (e) {
      worldHost.replaceChildren(inlineError(e, loadWorlds));
    }
  }
  async function loadBackups() {
    try { backups = await api.list_backups(instance.id); draw(); } catch (e) { toast.error(e.message); }
  }
  const offGame = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected && worlds) draw(); });
  whenVisible(card, () => { loadWorlds(); loadBackups(); });
  return { el: card, reload: () => { if (worlds) { loadWorlds(); loadBackups(); } }, stop: offGame };
}
