// Worlds and backups card. Backups never overwrite: a world comes back as a new folder, an instance as a new instance.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, button, iconButton, progressBar, setProgress } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { gameState, isActive } from '../../components/play.js';
import { formatBytes, formatWhen } from '../../components/format.js';
import { whenVisible } from '../../components/lazy.js';
import { emptyNote } from '../../components/lightbox.js';
import { removeWorld } from '../../components/removal.js';
import { backupList } from './backups.js';
import { t as tr } from '../../i18n.js';

export function worldsCard(instance) {
  let worlds = null;
  let backups = [];
  let working = false;
  const bar = progressBar(null);
  const status = h('p', { class: 'dim', role: 'status' });
  const progress = h('div', { class: 'stack', hidden: true }, bar, status);
  const worldHost = h('div', { class: 'list' }, h('div', { class: 'skeleton dialog-sk' }));
  const backupHost = h('div', { class: 'stack' });
  const card = h('section', { class: 'card stack worlds-card' },
    h('div', { class: 'row between card-head' },
      h('div', {}, h('h3', {}, tr('instance_worlds.worlds_and_backups')), h('p', { class: 'dim' }, tr('instance_worlds.a_backup_is_a_zip_you'))),
      h('div', { class: 'row tight' },
        button({ label: tr('instance_worlds.back_up_instance'), icon: 'hard-drive', size: 'sm', onclick: () => run(() => api.backup_instance(instance.id), tr('instance_worlds.instance_backed_up')) }),
        iconButton({ icon: 'folder', label: tr('instance_worlds.open_backups_folder'), onclick: () => api.open_backups_folder(instance.id).catch((e) => toast.error(e.message)) }))),
    progress, worldHost, backupHost);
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

  const worldRow = (w) => h('div', { class: 'list-row world-row' },
    w.icon ? h('img', { class: 'world-icon', src: w.icon, alt: '', width: 40, height: 40 }) : h('span', { class: 'world-icon world-icon-none' }, icon('layers')),
    h('div', { class: 'list-main' }, h('span', {}, w.title),
      h('span', { class: 'dim world-meta' }, w.damaged ? tr('instance_worlds.folder_folder', { folder: w.folder }) : [w.mode, w.version && tr('instance_worlds.minecraft_version', { version: w.version }), formatBytes(w.size, w.size_exact), `played ${formatWhen(w.last_played, { lower: true })}`].filter(Boolean).join(' · '))),
    w.hardcore ? badge(tr('instance_worlds.hardcore'), 'bad') : null,
    w.damaged ? badge(tr('instance_worlds.cannot_read_level_dat'), 'warn') : null,
    button({ label: tr('instance_worlds.back_up'), icon: 'hard-drive', size: 'sm', disabled: working || locked(), onclick: () => run(() => api.backup_world(instance.id, w.folder), tr('instance_worlds.backed_up_title', { title: w.title })) }),
    iconButton({ icon: 'trash-2', label: tr('instance_worlds.delete_title', { title: w.title }), size: 'sm', disabled: working || locked(), onclick: () => removeWorld(instance, w, loadWorlds) }),
    iconButton({ icon: 'folder', label: tr('instance_worlds.open_title_folder', { title: w.title }), size: 'sm', onclick: () => api.open_world_folder(instance.id, w.folder).catch((e) => toast.error(e.message)) }));

  function draw() {
    if (worlds) {
      worldHost.replaceChildren(...(worlds.length ? worlds.map(worldRow) : [emptyNote('layers', tr('instance_worlds.no_worlds_yet_worlds_you_create'))]));
    }
    backupHost.replaceChildren(backupList(instance, backups, { busy: working, locked: locked(), run, reload: loadBackups }));
  }
  async function loadWorlds() {
    try { worlds = await api.list_worlds(instance.id); draw(); } catch (e) {
      worldHost.replaceChildren(h('p', { class: 'badge-bad' }, e.message), button({ label: tr('common.try_again'), icon: 'refresh-cw', size: 'sm', onclick: loadWorlds }));
    }
  }
  async function loadBackups() {
    try { backups = await api.list_backups(instance.id); draw(); } catch (e) { toast.error(e.message); }
  }
  const offGame = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected && worlds) draw(); });
  whenVisible(card, () => { loadWorlds(); loadBackups(); });
  return { el: card, reload: () => { if (worlds) { loadWorlds(); loadBackups(); } }, stop: offGame };
}
