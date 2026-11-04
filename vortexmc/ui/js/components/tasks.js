// Topbar task tray: shows running/recent background tasks with progress and cancel.
// Rows are kept and updated in place, so the bar slides to each new value, the percentage counts up,
// and rows that appear or disappear animate while the others move.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { toast } from './toast.js';
import { progressBar, setProgress } from './ui.js';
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
  const name = h('strong', {}, t.name);
  const pct = numberEl(0, { format: (n) => `${Math.round(n)}%`, className: 'num dim' });
  const bar = progressBar(null);
  const status = h('span', { class: 'dim' });
  const el = h('div', { class: 'task-item', dataset: { flip: t.id } }, h('div', { class: 'row between' }, name, h('span', { class: 'row' }, pct, cancel)), bar, status);
  return { el, name, pct, cancel, bar, status };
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
  row.status.textContent = (t.state === 'error' ? t.error : running ? t.message : t.state) || ' ';
  row.status.className = `dim${t.state === 'error' ? ' badge-bad' : ''}`;
}

export function initTasks(host) {
  let open = false;
  let timer = null;
  const rows = new Map();
  // The pill's children are built once and only their text changes. Progress events arrive many times a second,
  // and replacing the icon between a mouse press and release makes the browser drop the click.
  const pillLabel = h('span', {});
  const pill = h('button', { class: 'btn btn-sm', type: 'button', 'aria-haspopup': 'true', 'aria-expanded': 'false', onclick: () => { open = !open; sync(); } },
    icon('list-checks'), pillLabel);
  const pop = h('div', { class: 'popover popover-panel task-pop', hidden: true });

  function sync() {
    const expanded = String(open);
    if (pill.getAttribute('aria-expanded') !== expanded) pill.setAttribute('aria-expanded', expanded);
    if (pop.hidden === open) pop.hidden = !open;
  }

  function render() {
    const tasks = visible(store.get().tasks);
    if (!tasks.length) { host.replaceChildren(); rows.clear(); pop.replaceChildren(); open = false; sync(); return; }
    const running = tasks.filter((t) => t.state === 'running').length;
    const label = running ? `${running} running` : 'Tasks';
    if (pillLabel.textContent !== label) pillLabel.textContent = label;
    if (!pill.isConnected) host.replaceChildren(pill, pop);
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
