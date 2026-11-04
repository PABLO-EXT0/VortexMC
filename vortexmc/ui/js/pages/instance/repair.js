// Repair card: re-download only damaged game files, reinstall the loader, reset config (with a backup you can restore).
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { button, progressBar, setProgress } from '../../components/ui.js';
import { confirmDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { gameState, isActive } from '../../components/play.js';

export function repairCard(instance, { onChanged }) {
  const st = { busy: '', taskId: null };
  const bar = progressBar(null);
  bar.hidden = true;
  const status = h('p', { class: 'dim', role: 'status' });
  const row = (title, text, btn) => h('div', { class: 'list-row repair-row' }, h('div', { class: 'list-main' }, h('span', {}, title), h('span', { class: 'dim' }, text)), btn);
  const rows = h('div', { class: 'list' });
  const card = h('section', { class: 'card stack' }, h('div', {}, h('h3', {}, 'Repair'), h('p', { class: 'dim' }, 'Fixes for an instance that will not start. Each one is safe to try.')), rows, bar, status);

  const running = () => isActive(gameState(instance));
  const follow = () => store.get().tasks[st.taskId];
  const offTask = store.select((s) => s.tasks[st.taskId], () => {
    const t = follow();
    if (!t) return;
    setProgress(bar, t.state === 'running' ? t.progress : null);
    status.textContent = t.message ?? '';
  });

  const runTask = async (key, start, done) => {
    st.busy = key; draw();
    try {
      const task = await start();
      st.taskId = task.id; bar.hidden = false;
      const { state, error } = await waitTask(task.id);
      status.textContent = '';
      if (state === 'error') toast.error(error || 'That did not work');
      else if (state === 'done') toast.success(done(follow()?.message ?? ''));
    } catch (e) { toast.error(e.message); }
    bar.hidden = true; st.busy = ''; draw(); onChanged();
  };
  const reset = async () => {
    if (!(await confirmDialog({ title: 'Reset the config folder?', body: 'Every mod setting in this instance goes back to its default. A backup is saved first and you can restore it right after.', confirm: 'Reset config', danger: true }))) return;
    st.busy = 'reset'; draw();
    try {
      const res = await api.reset_instance_config(instance.id);
      toast.success('Config reset', { label: 'Restore', onclick: async () => {
        try { await api.restore_instance_config(instance.id, res.backup); toast.info('Config restored'); } catch (e) { toast.error(e.message); }
      } });
    } catch (e) { toast.error(e.message); }
    st.busy = ''; draw();
  };

  function draw() {
    const off = Boolean(st.busy) || running();
    const items = [row('Repair game files', 'Checks the game, libraries and assets against Mojang\'s checksums and downloads only what is damaged.',
      button({ label: 'Repair files', icon: 'hard-drive', busy: st.busy === 'files', disabled: off, onclick: () => runTask('files', () => api.repair_instance(instance.id), (m) => m || 'Game files are fine') }))];
    if (instance.loader) items.push(row('Reinstall the loader', `Downloads ${instance.loader[0].toUpperCase() + instance.loader.slice(1)} again. Your mods and worlds are not touched.`,
      button({ label: 'Reinstall loader', icon: 'refresh-cw', busy: st.busy === 'loader', disabled: off, onclick: () => runTask('loader', () => api.reinstall_loader(instance.id), () => 'Loader reinstalled') })));
    items.push(row('Reset config', 'Puts every mod setting back to its default. Backed up first.',
      button({ label: 'Reset config', icon: 'rotate-ccw', busy: st.busy === 'reset', disabled: off, onclick: reset })));
    rows.replaceChildren(...items);
  }
  const offGame = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected) draw(); });
  draw();
  return { el: card, stop: () => { offTask(); offGame(); } };
}
