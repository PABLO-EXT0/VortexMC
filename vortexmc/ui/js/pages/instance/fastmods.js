// "Add performance mods" dialog: the curated Fabric list, checked against this instance's Minecraft version.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { openDialog } from '../../components/dialog.js';
import { banner, progressBar, setProgress } from '../../components/ui.js';
import { fastList } from '../../components/fastlist.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { t as tr } from '../../i18n.js';

export function openFastDialog(instance, { onDone }) {
  const selected = new Set();
  const body = h('div', { class: 'fast-box' }, h('div', { class: 'skeleton dialog-sk' }));
  const bar = progressBar(null);
  bar.hidden = true;
  const status = h('p', { class: 'dim', role: 'status' });
  const go = h('button', { class: 'btn btn-primary', type: 'button', disabled: true }, tr('instance_fastmods.add_to_this_instance'));
  const dlg = openDialog({ title: tr('instance_fastmods.performance_mods'), body: [body, bar, status],
    actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, tr('common.cancel')), go] });
  const sync = () => { go.disabled = selected.size === 0; };

  const load = async () => {
    try {
      const res = await api.fast_mode_catalog(instance.mc_version, instance.id);
      const usable = res.mods.some((m) => m.available && !m.installed);
      body.replaceChildren(
        h('p', { class: 'dim' }, `Well-known Fabric mods that make the game faster. Only builds for Minecraft ${instance.mc_version} are offered; the rest are shown dimmed.`),
        fastList(res.mods, selected, sync),
        ...(usable ? [] : [banner({ kind: 'info', title: tr('instance_fastmods.nothing_to_add'), body: tr('instance_fastmods.everything_that_exists_for_this_version') })]));
      sync();
    } catch (e) {
      body.replaceChildren(h('p', { class: 'badge-bad' }, e.message), h('button', { class: 'btn btn-sm', type: 'button', onclick: load }, tr('common.try_again')));
    }
  };
  go.addEventListener('click', async () => {
    go.disabled = true; bar.hidden = false;
    try {
      const task = await api.install_fast_mods(instance.id, [...selected]);
      const off = store.select((s) => s.tasks[task.id], () => { const t = store.get().tasks[task.id]; if (t) { setProgress(bar, t.state === 'running' ? t.progress : null); status.textContent = t.message ?? ''; } });
      const { state, error } = await waitTask(task.id);
      off();
      if (state === 'error') { toast.error(error || tr('instance_fastmods.could_not_add_the_mods')); go.disabled = false; bar.hidden = true; return; }
      if (state === 'done') toast.success(store.get().tasks[task.id]?.message || tr('instance_fastmods.performance_mods_added'));
      dlg.close();
      onDone();
    } catch (e) { toast.error(e.message); go.disabled = false; bar.hidden = true; }
  });
  load();
}
