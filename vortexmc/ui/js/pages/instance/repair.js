// Repair card: re-download only damaged game files, reinstall the loader, reset config (with a backup you can restore).
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { badge, button, progressBar, setProgress } from '../../components/ui.js';
import { confirmDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { gameState, isActive } from '../../components/play.js';
import { t as tr } from '../../i18n.js';

export function repairCard(instance, { onChanged }) {
  const st = { busy: '', taskId: null };
  const bar = progressBar(null);
  bar.hidden = true;
  const status = h('p', { class: 'dim', role: 'status' });
  const row = (title, text, btn) => h('div', { class: 'list-row repair-row' }, h('div', { class: 'list-main' }, h('span', {}, title), h('span', { class: 'dim' }, text)), btn);
  const rows = h('div', { class: 'list repair-list' });
  const card = h('section', { class: 'card stack repair-card' }, h('div', {}, h('h3', {}, tr('common.repair')), h('p', { class: 'dim' }, tr('instance_repair.fixes_for_an_instance_that_will'))), rows, bar, status);

  const running = () => isActive(gameState(instance));
  const follow = () => store.get().tasks[st.taskId];
  const offTask = store.select((s) => s.tasks[st.taskId], () => {
    const t = follow();
    if (!t) return;
    setProgress(bar, t.state === 'running' ? t.progress : null);
    status.textContent = t.message ?? '';
  });

  let report = null;
  api.get_verify_report(instance.id).then((r) => { report = r; draw(); }).catch(() => {});
  const verify = async () => {
    st.busy = 'verify'; draw();
    try {
      const task = await api.verify_instance_files(instance.id);
      st.taskId = task.id; bar.hidden = false;
      const { state, error } = await waitTask(task.id);
      if (state === 'error') toast.error(error || tr('instance_repair.the_check_did_not_finish'));
      else report = await api.get_verify_report(instance.id);
    } catch (e) { toast.error(e.message); }
    bar.hidden = true; status.textContent = ''; st.busy = ''; draw();
  };
  // One line a person can read: what was checked and what was found. Nothing here changes any file.
  const verifyText = () => {
    if (!report) return tr('instance_repair.compares_the_game_files_and_installed');
    const f = report.files, m = report.mods;
    if (!f.installed) return tr('instance_repair.the_game_is_not_downloaded_yet');
    const bits = [tr('instance_repair.checked_game_files_checked', { checked: f.checked }), f.damaged_count ? `${f.damaged_count} damaged` : tr('instance_repair.none_damaged'), tr('instance_repair.checked_mods_checked', { checked: m.checked }), m.modified_count ? tr('instance_repair.modified_count_modified_since_install', { modified_count: m.modified_count }) : tr('instance_repair.none_modified')];
    return bits.join(' · ');
  };
  const verifyDetail = () => {
    if (!report || report.ok) return null;
    const names = [...report.files.damaged.slice(0, 5).map((d) => `${d.name}: ${d.reason}`), ...report.mods.modified.slice(0, 5).map((x) => `${x.title}: ${x.reason}`)];
    return h('ul', { class: 'health-list' }, names.map((n) => h('li', {}, n)));
  };
  const runTask = async (key, start, done) => {
    st.busy = key; draw();
    try {
      const task = await start();
      st.taskId = task.id; bar.hidden = false;
      const { state, error } = await waitTask(task.id);
      status.textContent = '';
      if (state === 'error') toast.error(error || tr('common.that_did_not_work'));
      else if (state === 'done') toast.success(done(follow()?.message ?? ''));
    } catch (e) { toast.error(e.message); }
    bar.hidden = true; st.busy = ''; draw(); onChanged();
  };
  const reset = async () => {
    if (!(await confirmDialog({ title: tr('instance_repair.reset_the_config_folder'), body: tr('instance_repair.every_mod_setting_in_this_instance'), confirm: tr('instance_repair.reset_config'), danger: true }))) return;
    st.busy = 'reset'; draw();
    try {
      const res = await api.reset_instance_config(instance.id);
      toast.success(tr('instance_repair.config_reset'), { label: tr('common.restore'), onclick: async () => {
        try { await api.restore_instance_config(instance.id, res.backup); toast.info(tr('instance_repair.config_restored')); } catch (e) { toast.error(e.message); }
      } });
    } catch (e) { toast.error(e.message); }
    st.busy = ''; draw();
  };

  function draw() {
    const off = Boolean(st.busy) || running();
    const items = [row(tr('instance_repair.verify_files'), verifyText(), h('div', { class: 'row' }, report ? badge(report.ok ? tr('instance_repair.all_good') : tr('instance_repair.needs_a_look'), report.ok ? 'ok' : 'warn', { dot: true }) : null,
      button({ label: tr('instance_repair.verify_files'), icon: 'shield-check', busy: st.busy === 'verify', disabled: off, onclick: verify }))), verifyDetail(),
      row(tr('instance_repair.repair_game_files'), tr('instance_repair.checks_the_game_libraries_and_assets'),
      button({ label: tr('instance_repair.repair_files'), icon: 'hard-drive', busy: st.busy === 'files', disabled: off, onclick: () => runTask('files', () => api.repair_instance(instance.id), (m) => m || tr('instance_repair.game_files_are_fine')) }))];
    if (instance.loader) items.push(row(tr('instance_repair.reinstall_the_loader'), tr('instance_repair.downloads_value1_again_your_mods_and', { value1: instance.loader[0].toUpperCase() + instance.loader.slice(1) }),
      button({ label: tr('instance_repair.reinstall_loader'), icon: 'refresh-cw', busy: st.busy === 'loader', disabled: off, onclick: () => runTask('loader', () => api.reinstall_loader(instance.id), () => tr('instance_repair.loader_reinstalled')) })));
    items.push(row(tr('instance_repair.reset_config'), tr('instance_repair.puts_every_mod_setting_back_to'),
      button({ label: tr('instance_repair.reset_config'), icon: 'rotate-ccw', busy: st.busy === 'reset', disabled: off, onclick: reset })));
    rows.replaceChildren(...items.filter(Boolean));
  }
  const offGame = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected) draw(); });
  draw();
  return { el: card, stop: () => { offTask(); offGame(); } };
}
