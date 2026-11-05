// Topbar task tray: shows running/recent background tasks with progress and cancel.
// Rows are kept and updated in place, so the bar slides to each new value, the percentage counts up,
// and rows that appear or disappear animate while the others move.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { toast } from './toast.js';
import { emptyState } from './states.js';
import { progressBar, setProgress } from './ui.js';
import { formatPercent } from './format.js';
import { downloadsPanel } from './downloads.js';
import { flip, numberEl, removeItem, setNumber } from '../motion.js';
import { announce } from './live.js';
import { dismissable } from './popover.js';
import { t as tr } from '../i18n.js';

const LINGER_MS = 8000;
const ERROR_LINGER_MS = 60000;  // long enough to read a whole error
const SPOKEN_STEP = 25;   // a screen reader hears 25, 50 and 75%, not every tick
const linger = (t) => (t.state === 'error' ? ERROR_LINGER_MS : LINGER_MS);

function visible(tasks) {
  const now = Date.now();
  return Object.values(tasks)
    .filter((t) => !t.finished || now - t.finished * 1000 < linger(t))
    .sort((a, b) => a.started - b.started);
}

function makeRow(t) {
  const cancel = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => api.cancel_task(t.id).catch((e) => toast.error(e.message)) }, tr('common.cancel'));
  const pause = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', hidden: true, onclick: () => api.pause_download(t.id).catch((e) => toast.error(e.message)) }, icon('pause'), tr('tasks.pause'));
  const name = h('strong', {}, t.name);
  const pct = numberEl(0, { format: (n) => formatPercent(n / 100), className: 'num dim' });
  const bar = progressBar(null, t.name);
  const status = h('span', { class: 'dim' });
  const el = h('div', { class: 'task-item', dataset: { flip: t.id } }, h('div', { class: 'row between' }, name, h('span', { class: 'row' }, pct, pause, cancel)), bar, status);
  return { el, name, pct, pause, cancel, bar, status };
}

function speak(row, t) {
  if (t.state !== row.spokenState) {
    if (row.spokenState !== undefined || t.state === 'running') {
      if (t.state === 'running') announce(tr('tasks.started_name', { name: t.name }));
      else if (t.state === 'error') announce(tr('tasks.failed_name_error', { name: t.name, error: t.error ?? '' }), { urgent: true });
      else announce(tr('tasks.finished_name', { name: t.name }));
    }
    row.spokenState = t.state;
  }
  const step = t.state === 'running' && t.progress != null ? Math.floor((t.progress * 100) / SPOKEN_STEP) * SPOKEN_STEP : 0;
  if (step > (row.spokenStep ?? 0) && step < 100) announce(`${t.name}: ${formatPercent(step / 100)}`);
  row.spokenStep = step;
}

function update(row, t) {
  speak(row, t);
  const running = t.state === 'running';
  const determinate = t.progress != null || !running;
  row.name.textContent = t.name;
  setProgress(row.bar, determinate ? (t.progress ?? 1) : null);
  row.bar.classList.toggle('is-error', t.state === 'error');
  row.pct.hidden = !(running && t.progress != null);
  if (running && t.progress != null) setNumber(row.pct, t.progress * 100);
  row.cancel.hidden = !(running && t.cancellable);
  row.pause.hidden = !(running && t.cancellable && /\/s\b/.test(t.message ?? ''));   // only while bytes are moving
  row.status.textContent = (t.state === 'error' ? t.error : running ? t.message : t.state) || ' ';
  row.status.className = `dim${t.state === 'error' ? ' badge-bad' : ''}`;
}

export function initTasks(host) {
  let open = false;
  let timer = null;
  const rows = new Map();
  const pill = h('button', { class: 'btn btn-sm', type: 'button', 'aria-haspopup': 'true', 'aria-expanded': 'false', onclick: () => { open = !open; sync(); } });
  const pop = h('div', { class: 'popover popover-panel task-pop', hidden: true });
  const stopped = downloadsPanel();
  stopped.onChange(() => render());
  const none = emptyState({ flat: true, iconName: 'download', title: tr('tasks.no_downloads'), body: tr('tasks.installs_and_updates_you_start_show') });

  function sync() {
    pill.setAttribute('aria-expanded', String(open));
    pop.hidden = !open;
  }

  function render() {
    const tasks = visible(store.get().tasks);
    const running = tasks.filter((t) => t.state === 'running').length;
    const waiting = stopped.count();
    pill.replaceChildren(icon('list-checks'), running ? `${running} running` : waiting ? `${waiting} stopped` : tasks.length ? tr('tasks.tasks') : tr('common.downloads'));
    if (!pill.isConnected) host.replaceChildren(pill, pop);
    if (!tasks.length) { rows.clear(); pop.replaceChildren(stopped.el, ...(waiting ? [] : [none])); sync(); return; }
    if (stopped.el.parentNode !== pop) pop.prepend(stopped.el);
    none.remove();
    const live = new Set(tasks.map((t) => t.id));
    for (const [id, row] of rows) if (!live.has(id)) { rows.delete(id); removeItem(pop, row.el); }
    for (const t of tasks) {
      let row = rows.get(t.id);
      if (!row) {
        row = makeRow(t);
        rows.set(t.id, row);
        flip(pop, () => pop.append(row.el));
        if (t.progress != null) setNumber(row.pct, t.progress * 100, { immediate: true });
      }
      update(row, t);
    }
    sync();
    clearTimeout(timer);
    const finishedAt = tasks.filter((t) => t.finished).map((t) => t.finished * 1000 + linger(t));
    if (finishedAt.length) timer = setTimeout(render, Math.max(250, Math.min(...finishedAt) - Date.now() + 50));
  }

  dismissable(host, { isOpen: () => open, close: () => { open = false; sync(); }, trigger: pill });
  store.select((s) => s.tasks, render);
  render();
}
