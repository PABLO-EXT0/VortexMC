// Mod manager card: turn mods on and off, find problems, update, switch versions, remove with Undo.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button, skeletonLines } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { gameState, isActive } from '../../components/play.js';
import { versionsDialog } from '../discover/versions.js';
import { issueBanner, modRow } from './mods_row.js';

const SHOW_ISSUES = 4;
const CHUNK = 120;   // long lists render in chunks, not all at once

const ago = (t) => {
  const s = Math.max(0, Date.now() / 1000 - t);
  return s < 60 ? 'just now' : s < 3600 ? `${Math.floor(s / 60)} min ago` : s < 86400 ? `${Math.floor(s / 3600)} h ago` : `${Math.floor(s / 86400)} d ago`;
};

export function modsCard(instance) {
  const st = { data: null, updates: new Map(), checked: false, filter: '', busy: false, checking: false, shown: CHUNK, allIssues: false, error: null };
  const top = h('div', { class: 'stack' }, skeletonLines(3));
  const listHost = h('div', { class: 'stack' });
  const filterEl = h('input', { class: 'input', type: 'search', placeholder: 'Filter mods', 'aria-label': 'Filter mods', hidden: true, dataset: { key: 'mods-filter' },
    oninput: (e) => { st.filter = e.target.value; clearTimeout(timer); timer = setTimeout(() => { st.shown = CHUNK; drawList(); }, 200); } });
  const card = h('section', { class: 'card mods-card stack' }, top, filterEl, listHost);
  let timer = null;

  const running = () => isActive(gameState(instance));
  const load = async () => {
    try {
      st.data = await api.list_mods(instance.id);
      st.error = null;
    } catch (e) { st.error = e; }
    draw();
    if (st.data && !st.checked && !st.checking) check(true);   // updates are looked up on their own; installing is still the person's choice
  };
  const refreshAfter = async (taskId, done) => {
    st.busy = true; draw();
    const { state, error } = await waitTask(taskId);
    st.busy = false;
    if (state === 'error') toast.error(error || 'That did not work');
    if (state === 'done') { st.updates = new Map(); st.checked = false; st.checked = false; await load(); done?.(); } else draw();
  };
  const undoToast = (message, changeId) => toast.success(message, { label: 'Undo', onclick: async () => {
    try { await api.undo_mod_change(instance.id, changeId); st.updates = new Map(); st.checked = false; await load(); toast.info('Change undone'); } catch (e) { toast.error(e.message); }
  } });
  const act = async (fn) => { st.busy = true; draw(); try { await fn(); } catch (e) { toast.error(e.message); } st.busy = false; await load(); };

  const toggleMod = (m, on) => act(() => api.set_mod_enabled(instance.id, m.path, on));
  const removeMod = (m) => act(async () => { undoToast(`Removed ${m.title}`, await api.remove_mod(instance.id, m.path)); });
  const fix = (issue) => {
    const f = issue.fix;
    const m = st.data.mods.find((x) => x.path === f.path);
    if (f.type === 'remove') return removeMod(m);
    return toggleMod(m, f.type === 'enable');
  };
  const updateOne = async (m) => {
    try {
      const task = await api.update_mods(instance.id, [m.path]);
      toast.info(`Updating ${m.title}`);
      await refreshAfter(task.id, () => st.data.history[0] && undoToast(`Updated ${m.title}`, st.data.history[0].id));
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
      if (res.failed.length) toast.error(`Could not check ${res.failed.length} mod${res.failed.length === 1 ? '' : 's'} for updates: ${res.failed[0].message}`);
      else if (!silent && !res.updates.length) toast.success(`All ${res.checked} mods are up to date`);
    } catch (e) { st.checked = true; if (!silent) toast.error(e.message); }
    st.checking = false; draw();
  };
  const versions = (m) => versionsDialog({ hit: { title: m.title, source: m.source, id: m.project_id, kind: 'mod' }, mc: st.data.mc_version, loader: st.data.loader,
    canInstall: true, target: instance.name, action: 'Switch', current: m.version_id, onInstall: async (v) => {
      try {
        const task = await api.switch_mod_version(instance.id, m.path, v.id, !v.compatible);
        await refreshAfter(task.id, () => st.data.history[0] && undoToast(`${m.title} is now ${v.number || v.name}`, st.data.history[0].id));
      } catch (e) { toast.error(e.message); }
    } });

  const busy = () => st.busy || running();

  function draw() {
    const d = st.data;
    if (st.error) {
      top.replaceChildren(h('p', { class: 'badge-bad' }, st.error.message), button({ label: 'Try again', icon: 'refresh-cw', onclick: () => { st.error = null; top.replaceChildren(skeletonLines(3)); load(); } }));
      listHost.replaceChildren();
      return;
    }
    if (!d) return;
    const off = d.mods.filter((m) => !m.enabled).length;
    const pending = st.updates.size;
    const issues = st.allIssues ? d.issues : d.issues.slice(0, SHOW_ISSUES);
    const last = d.history[0];
    filterEl.hidden = d.mods.length <= 8;
    const kids = [
      h('div', { class: 'mods-head' },
        h('div', {}, h('h3', {}, 'Mods'), h('p', { class: 'dim' }, d.mods.length ? `${d.mods.length} mod${d.mods.length === 1 ? '' : 's'}${off ? ` · ${off} turned off` : ''}` : 'Nothing installed yet')),
        h('div', { class: 'row' },
          pending ? button({ label: `Update all (${pending})`, icon: 'download', variant: 'primary', disabled: busy(), onclick: updateAll })
            : button({ label: st.checking ? 'Checking for updates' : 'Check again', icon: 'refresh-cw', busy: st.checking, disabled: busy() || st.checking || !d.mods.some((m) => m.tracked), onclick: () => check(false) }),
          h('a', { class: 'btn', href: `#/discover?instance=${encodeURIComponent(instance.id)}` }, icon('compass'), 'Add mods'))),
      running() ? h('p', { class: 'dim' }, 'Stop the game to change mods.') : null,
      ...issues.map((i) => issueBanner(i, { instanceId: instance.id, busy: busy(), onFix: fix })),
      d.issues.length > SHOW_ISSUES && !st.allIssues ? button({ label: `Show ${d.issues.length - SHOW_ISSUES} more problems`, size: 'sm', onclick: () => { st.allIssues = true; draw(); } }) : null,
      last ? h('div', { class: 'mods-last' }, h('span', { class: 'dim' }, `${last.label} · ${ago(last.time)}`),
        h('button', { class: 'btn btn-sm btn-ghost', type: 'button', disabled: busy() || null, onclick: () => act(async () => { await api.undo_mod_change(instance.id, last.id); st.updates = new Map(); st.checked = false; toast.info('Change undone'); }) }, icon('rotate-ccw'), 'Undo')) : null];
    top.replaceChildren(...kids.filter(Boolean));
    drawList();
  }

  function drawList() {
    const d = st.data;
    const q = st.filter.trim().toLowerCase();
    const hasUpdate = (m) => (st.updates.has(m.path) ? 0 : 1);
    const rows = d.mods.filter((m) => !q || `${m.title} ${m.file} ${m.mod_id}`.toLowerCase().includes(q)).sort((a, b) => hasUpdate(a) - hasUpdate(b));   // mods with an update come first
    const kids = [
      d.mods.length ? h('div', { class: 'list mods-list' }, rows.slice(0, st.shown).map((m) => modRow(m, { update: st.updates.get(m.path), busy: busy(), onToggle: toggleMod, onVersions: versions, onRemove: removeMod, onUpdate: updateOne })))
        : h('p', { class: 'dim' }, 'Mods you add from Discover appear here. Jars you drop into the mods folder show up too.'),
      rows.length > st.shown ? button({ label: `Show ${Math.min(CHUNK, rows.length - st.shown)} more`, onclick: () => { st.shown += CHUNK; drawList(); } }) : null,
      d.mods.length && !rows.length ? h('p', { class: 'dim' }, 'No mod matches that filter.') : null];
    listHost.replaceChildren(...kids.filter(Boolean));
  }

  const unwatch = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected) draw(); });
  load();
  return { el: card, reload: load, stop: () => { clearTimeout(timer); unwatch(); } };
}
