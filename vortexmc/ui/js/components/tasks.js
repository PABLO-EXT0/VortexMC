// Topbar task tray: shows running/recent background tasks with progress and cancel.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { toast } from './toast.js';

const LINGER_MS = 8000;
const ERROR_LINGER_MS = 60000;  // long enough to read a whole error
const linger = (t) => (t.state === 'error' ? ERROR_LINGER_MS : LINGER_MS);

function visible(tasks) {
  const now = Date.now();
  return Object.values(tasks)
    .filter((t) => !t.finished || now - t.finished * 1000 < linger(t))
    .sort((a, b) => a.started - b.started);
}

function taskRow(t) {
  const bar = h('div', { class: `progress${t.progress == null && t.state === 'running' ? ' indeterminate' : ''}` },
    h('i', { style: { width: `${Math.round((t.progress ?? (t.state === 'running' ? 0 : 1)) * 100)}%` } }));
  const status = t.state === 'error' ? t.error : t.state === 'running' ? t.message : t.state;
  return h('div', { class: 'task-item' },
    h('div', { class: 'row between' }, h('strong', {}, t.name),
      t.state === 'running' && t.cancellable
        ? h('button', { class: 'btn btn-sm btn-ghost', onclick: () => api.cancel_task(t.id).catch((e) => toast.error(e.message)) }, 'Cancel')
        : null),
    bar, h('span', { class: `dim${t.state === 'error' ? ' badge-bad' : ''}` }, status || ' '));
}

export function initTasks(host) {
  let open = false;
  let timer = null;

  function render() {
    const tasks = visible(store.get().tasks);
    const running = tasks.filter((t) => t.state === 'running').length;
    if (!tasks.length) { host.replaceChildren(); open = false; return; }
    const pill = h('button', { class: 'btn btn-sm', 'aria-expanded': String(open), onclick: () => { open = !open; render(); } },
      icon('tasks'), running ? `${running} running` : 'Tasks');
    host.replaceChildren(pill, ...(open ? [h('div', { class: 'task-pop' }, tasks.map(taskRow))] : []));
    clearTimeout(timer);
    const finishedAt = tasks.filter((t) => t.finished).map((t) => t.finished * 1000 + linger(t));
    if (finishedAt.length) timer = setTimeout(render, Math.max(250, Math.min(...finishedAt) - Date.now() + 50));
  }

  store.select((s) => s.tasks, render);
  render();
}
