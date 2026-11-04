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
import { downloadsPanel } from './downloads.js';
import { flip, numberEl, removeItem, setNumber } from '../motion.js';

const LINGER_MS = 8000;
const ERROR_LINGER_MS = 60000;  // long enough to read a whole error
const linger = (t) => (t.state === 'error' ? ERROR_LINGER_MS : LINGER_MS);

function visible(tasks) {
  const now = Date.now();
  return Object.values(tasks)
    .filter((t) => !t.finished || now - t.finished * 1000 < linger(t))
    .sort((a, b) => a.started - b.started);
}

function makeRow(t) {
  const cancel = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => api.cancel_task(t.id).catch((e) => toast.error(e.message)) }, 'Cancel');
  const pause = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', hidden: true, onclick: () => api.pause_download(t.id).catch((e) => toast.error(e.message)) }, icon('pause'), 'Pause');
  const name = h('strong', {}, t.name);
  const pct = numberEl(0, { format: (n) => `${Math.round(n)}%`, className: 'num dim' });
  const bar = progressBar(null);
  const status = h('span', { class: 'dim' });
  const el = h('div', { class: 'task-item', dataset: { flip: t.id } }, h('div', { class: 'row between' }, name, h('span', { class: 'row' }, pct, pause, cancel)), bar, status);
  return { el, name, pct, pause, cancel, bar, status };
}

function update(row, t) {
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
  const none = emptyState({ flat: true, iconName: 'download', title: 'No downloads', body: 'Installs and updates you start show up here, with their progress.' });

  function sync() {
    pill.setAttribute('aria-expanded', String(open));
    pop.hidden = !open;
  }

  function render() {
    const tasks = visible(store.get().tasks);
    const running = tasks.filter((t) => t.state === 'running').length;
    const waiting = stopped.count();
    pill.replaceChildren(icon('list-checks'), running ? `${running} running` : waiting ? `${waiting} stopped` : tasks.length ? 'Tasks' : 'Downloads');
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

  store.select((s) => s.tasks, render);
  render();
}
