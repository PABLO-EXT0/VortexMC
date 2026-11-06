// Mod manager card: turn mods on and off, find problems, update, switch versions, remove with Undo.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { banner, button, chip, progressBar, setProgress } from '../../components/ui.js';
import { emptyState, inlineError, skeletonRows } from '../../components/states.js';
import { textInput } from '../../components/inputs.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { gameState, isActive } from '../../components/play.js';
import { versionsDialog } from '../discover/versions.js';
import { modRow } from './mods_row.js';
import { virtualList } from '../../components/vlist.js';
import { timeAgo } from '../../components/format.js';
import { t } from '../../i18n.js';

const FILTER_FROM = 8;
const SHOW = { all: () => true, updates: (m, st) => st.updates.has(m.path), problems: (m) => Boolean(m.damaged || m.level), off: (m) => !m.enabled };
const ROW_PX = 64;   // first guess for a row's height; each row is measured once shown

export function modsCard(instance, { onChanged } = {}) {
  const st = { data: null, updates: new Map(), checked: false, filter: '', show: 'all', busy: false, checking: false, error: null };
  const top = h('div', { class: 'stack' }, skeletonRows(5));
  const listHost = h('div', { class: 'stack' });
  const rowsList = virtualList({ className: 'list mods-list', label: t('instance_mods.installed_mods'), estimate: ROW_PX, key: (m) => m.path,
    render: (m) => modRow(m, { update: st.updates.get(m.path), busy: busy(), onToggle: toggleMod, onVersions: versions, onRemove: removeMod, onUpdate: updateOne }) });
  const filterEl = h('div', { class: 'mods-tools', hidden: true });
  const search = textInput({ name: 'mods-filter', label: t('instance_mods.filter_mods'), placeholder: t('instance_mods.filter_mods'), iconName: 'search', clearable: true, type: 'search',
    onInput: (v) => { st.filter = v; clearTimeout(timer); timer = setTimeout(drawList, 200); } });
  const chips = h('div', { class: 'inst-filters', role: 'group', 'aria-label': t('instance_mods.show') });
  filterEl.append(search, chips);
  const taskBar = Object.assign(progressBar(null, t('instance_mods.updating_mods')), { hidden: true });
  taskBar.classList.add('mods-progress');
  const card = h('section', { class: 'card mods-card stack' }, top, taskBar, filterEl, listHost);
  let timer = null;

  const running = () => isActive(gameState(instance));
  const load = async () => {
    try {
      st.data = await api.list_mods(instance.id);
      st.error = null;
    } catch (e) { st.error = e; }
    draw();
    onChanged?.();
    if (st.data && !st.checked && !st.checking) check(true);   // updates are looked up on their own; installing is still the person's choice
  };
  const refreshAfter = async (taskId, done) => {
    st.busy = true; draw();
    taskBar.hidden = false;
    const off = store.select((s) => s.tasks[taskId]?.progress, (p) => setProgress(taskBar, p ?? null));
    const { state, error } = await waitTask(taskId);
    off();
    taskBar.hidden = true;
    st.busy = false;
    if (state === 'error') toast.error(error || t('common.that_did_not_work'));
    if (state === 'done') { st.updates = new Map(); st.checked = false; await load(); done?.(); } else draw();
  };
  const undoToast = (message, changeId) => toast.success(message, { label: t('common.undo'), onclick: async () => {
    try { await api.undo_mod_change(instance.id, changeId); st.updates = new Map(); st.checked = false; await load(); toast.info(t('instance_mods.change_undone')); } catch (e) { toast.error(e.message); }
  } });
  const act = async (fn) => { st.busy = true; draw(); try { await fn(); } catch (e) { toast.error(e.message); } st.busy = false; await load(); };

  const toggleMod = (m, on) => act(() => api.set_mod_enabled(instance.id, m.path, on));
  const removeMod = (m) => act(async () => { undoToast(t('instance_mods.removed_title', { title: m.title }), await api.remove_mod(instance.id, m.path)); });
  const updateOne = async (m) => {
    try {
      const task = await api.update_mods(instance.id, [m.path]);
      toast.info(t('instance_mods.updating_title', { title: m.title }));
      await refreshAfter(task.id, () => st.data.history[0] && undoToast(t('instance_mods.updated_title', { title: m.title }), st.data.history[0].id));
    } catch (e) { toast.error(e.message); }
  };
  const updateAll = async () => {
    try {
      const task = await api.update_mods(instance.id, []);
      await refreshAfter(task.id, () => st.data.history[0] && undoToast(st.data.history[0].label, st.data.history[0].id));
    } catch (e) { toast.error(e.message); }
  };
  const check = async (silent = false) => {
    if (st.checking || !st.data?.mods.some((m) => m.tracked)) { st.checked = true; return; }
    st.checking = true; draw();
    try {
      const res = await api.check_mod_updates(instance.id);
      st.updates = new Map(res.updates.map((u) => [u.path, u]));
      st.checked = true;
      if (res.failed.length) toast.error(t('mods.could_not_check', { count: res.failed.length, message: res.failed[0].message }));
      else if (!silent && !res.updates.length) toast.success(t('instance_mods.all_checked_mods_are_up_to', { checked: res.checked }));
    } catch (e) { st.checked = true; if (!silent) toast.error(e.message); }
    st.checking = false; draw();
  };
  const versions = (m) => versionsDialog({ hit: { title: m.title, source: m.source, id: m.project_id, kind: 'mod' }, mc: st.data.mc_version, loader: st.data.loader,
    canInstall: true, target: instance.name, action: t('common.switch'), current: m.version_id, onInstall: async (v) => {
      try {
        const task = await api.switch_mod_version(instance.id, m.path, v.id, !v.compatible);
        await refreshAfter(task.id, () => st.data.history[0] && undoToast(t('instance_mods.title_is_now_number', { title: m.title, number: v.number || v.name }), st.data.history[0].id));
      } catch (e) { toast.error(e.message); }
    } });

  const busy = () => st.busy || running();

  function draw() {
    const d = st.data;
    if (st.error) {
      top.replaceChildren(inlineError(st.error, () => { st.error = null; top.replaceChildren(skeletonRows(5)); load(); }));
      listHost.replaceChildren();
      return;
    }
    if (!d) return;
    const off = d.mods.filter((m) => !m.enabled).length;
    const pending = st.updates.size;
    const last = d.history[0];
    filterEl.hidden = d.mods.length <= FILTER_FROM;
    drawChips();
    const kids = [
      h('div', { class: 'mods-head' },
        h('div', {}, h('h3', {}, t('common.mods')), h('p', { class: 'dim' }, d.mods.length ? [t('common.mods', { count: d.mods.length }), off ? t('mods.turned_off', { count: off }) : ''].filter(Boolean).join(' · ') : t('instance_mods.nothing_installed_yet'))),
        h('div', { class: 'row' },
          pending ? button({ label: t('instance_mods.update_all_pending', { pending }), icon: 'download', variant: 'primary', disabled: busy(), onclick: updateAll })
            : button({ label: st.checking ? t('instance_mods.checking_for_updates') : t('instance_mods.check_again'), icon: 'refresh-cw', busy: st.checking, disabled: busy() || st.checking || !d.mods.some((m) => m.tracked), onclick: () => check(false) }),
          h('a', { class: 'btn', href: `#/discover?instance=${encodeURIComponent(instance.id)}` }, icon('compass'), t('instance_mods.add_mods')))),
      running() ? banner({ kind: 'info', body: t('instance_mods.stop_the_game_to_change_mods') }) : null,
      last ? h('div', { class: 'mods-last' }, h('span', { class: 'dim' }, `${last.label} · ${timeAgo(last.time)}`),
        h('button', { class: 'btn btn-sm btn-ghost', type: 'button', disabled: busy() || null, onclick: () => act(async () => { await api.undo_mod_change(instance.id, last.id); st.updates = new Map(); st.checked = false; toast.info(t('instance_mods.change_undone')); }) }, icon('rotate-ccw'), t('common.undo'))) : null];
    top.replaceChildren(...kids.filter(Boolean));
    drawList();
  }

  function drawChips() {
    const d = st.data;
    const count = (id) => d.mods.filter((m) => SHOW[id](m, st)).length;
    const offered = [['all', t('instances.filter_all')], ['updates', t('instance_mods.show_updates')], ['problems', t('instance_mods.show_problems')], ['off', t('instance_mods.show_off')]].filter(([id]) => id === 'all' || count(id));
    if (!offered.some(([id]) => id === st.show)) st.show = 'all';
    chips.replaceChildren(...offered.map(([id, label]) => chip({ label: id === 'all' ? label : `${label} ${count(id)}`, pressed: st.show === id, onclick: () => { st.show = id; drawChips(); drawList(); } })));
  }

  function drawList() {
    const d = st.data;
    const q = st.filter.trim().toLowerCase();
    const hasUpdate = (m) => (st.updates.has(m.path) ? 0 : 1);
    const rows = d.mods.filter((m) => SHOW[st.show](m, st) && (!q || `${m.title} ${m.file} ${m.mod_id}`.toLowerCase().includes(q))).sort((a, b) => hasUpdate(a) - hasUpdate(b));   // mods with an update come first
    const add = h('a', { class: 'btn btn-primary', href: `#/discover?instance=${encodeURIComponent(instance.id)}` }, icon('compass'), t('instance_mods.add_mods'));
    const kids = [
      d.mods.length ? rowsList.el : emptyState({ flat: true, iconName: 'puzzle', title: t('instance_mods.nothing_installed_yet'), body: t('instance_mods.mods_you_add_from_discover_appear'), action: add }),
      d.mods.length && !rows.length ? emptyState({ flat: true, iconName: 'search', title: t('instance_mods.no_mod_matches_that_filter'), body: t('instance_mods.try_another_word') }) : null];
    rowsList.el.hidden = !rows.length;
    listHost.replaceChildren(...kids.filter(Boolean));
    rowsList.setItems(rows);
    rowsList.attach();
  }

  const unwatch = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected) draw(); });
  load();
  return { el: card, reload: load, show: () => rowsList.draw(), stop: () => { clearTimeout(timer); unwatch(); rowsList.stop(); } };
}
