// The Downloads panel behind the top bar pill: what is moving, what stopped, what just ended. The pill carries the state at a
// glance (a ring with the overall share), so the panel needs opening only to act on something.
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { emptyState } from './states.js';
import { button, progressRing, setProgress } from './ui.js';
import { formatPercent } from './format.js';
import { downloadsPanel } from './downloads.js';
import { makeRow, updateRow } from './task_row.js';
import { flip, removeItem } from '../motion.js';
import { panelButton } from './menu.js';
import { t as tr } from '../i18n.js';

const LINGER_MS = 8000;
const ERROR_LINGER_MS = 60000;  // long enough to read a whole error
const linger = (t) => (t.state === 'error' ? ERROR_LINGER_MS : LINGER_MS);

function visible(tasks, cleared) {
  const now = Date.now();
  return Object.values(tasks)
    .filter((t) => !cleared.has(t.id) && (!t.finished || now - t.finished * 1000 < linger(t)))
    .sort((a, b) => a.started - b.started);
}

function share(running) {
  const known = running.filter((t) => t.progress != null);
  return known.length ? known.reduce((n, t) => n + t.progress, 0) / known.length : null;
}

function makePill() {
  const ring = progressRing(null, { size: 'sm' });
  ring.setAttribute('aria-hidden', 'true');
  ring.removeAttribute('role');
  const glyph = h('span', { class: 'task-pill-icon' });
  const text = h('span', { class: 'num' });
  const el = h('button', { class: 'btn btn-sm task-pill', type: 'button' }, ring, glyph, text);
  let shown = '';
  return { el, draw({ running, stopped, failed }) {
    const value = share(running);
    const mode = running.length ? 'running' : failed ? 'failed' : stopped ? 'stopped' : 'idle';
    el.dataset.mode = mode;
    el.classList.toggle('btn-icon', mode === 'idle');
    ring.hidden = mode !== 'running';
    if (mode === 'running') setProgress(ring, value);
    if (shown !== mode) { glyph.replaceChildren(...(mode === 'running' ? [] : [icon(mode === 'failed' ? 'triangle-alert' : mode === 'stopped' ? 'pause' : 'download', 16)])); shown = mode; }
    text.textContent = mode === 'running' ? (value == null ? String(running.length) : formatPercent(value)) : mode === 'idle' ? '' : String(failed || stopped);
    el.setAttribute('aria-label', mode === 'running' ? tr('tasks.pill_running', { count: running.length }) : mode === 'failed' ? tr('tasks.pill_failed', { count: failed }) : mode === 'stopped' ? tr('tasks.pill_stopped', { count: stopped }) : tr('common.downloads'));
  } };
}

export function initTasks(host) {
  let timer = null;
  const rows = new Map();
  const cleared = new Set();     // finished rows the player dismissed; the tasks themselves stay in the store
  const pill = makePill();
  const list = h('div', { class: 'task-list' });
  const title = h('h2', { class: 'task-title' }, tr('common.downloads'));
  const summary = h('span', { class: 'dim num' });
  const clear = button({ label: tr('tasks.clear_finished'), size: 'sm', variant: 'ghost', onclick: () => { for (const t of Object.values(store.get().tasks)) if (t.finished) cleared.add(t.id); render(); } });
  const pop = h('div', { class: 'popover-panel task-pop' }, h('div', { class: 'task-head' }, h('div', {}, title, summary), clear));
  const stopped = downloadsPanel();
  stopped.onChange(() => render());
  const none = emptyState({ flat: true, iconName: 'download', title: tr('tasks.no_downloads'), body: tr('tasks.installs_and_updates_you_start_show') });
  pop.append(list, stopped.el, none);

  function render() {
    const tasks = visible(store.get().tasks, cleared);
    const running = tasks.filter((t) => t.state === 'running');
    const waiting = stopped.count();
    const failedNow = tasks.filter((t) => t.state === 'error').length;
    pill.draw({ running, stopped: waiting, failed: failedNow });
    if (!pill.el.isConnected) host.replaceChildren(pill.el);
    summary.textContent = running.length ? tr('tasks.active', { count: running.length }) : '';
    clear.hidden = !tasks.some((t) => t.finished);
    none.hidden = Boolean(tasks.length || waiting);
    list.hidden = !tasks.length;
    const live = new Set(tasks.map((t) => t.id));
    for (const [id, row] of rows) if (!live.has(id)) { rows.delete(id); removeItem(list, row.el); }
    for (const t of tasks) {
      let row = rows.get(t.id);
      if (!row) {
        row = makeRow(t, { onDismiss: (id) => { cleared.add(id); render(); } });
        rows.set(t.id, row);
        flip(list, () => list.append(row.el));
      }
      updateRow(row, t);
    }
    clearTimeout(timer);
    const finishedAt = tasks.filter((t) => t.finished).map((t) => t.finished * 1000 + linger(t));
    if (finishedAt.length) timer = setTimeout(render, Math.max(250, Math.min(...finishedAt) - Date.now() + 50));
  }

  panelButton(pill.el, pop, { label: tr('common.downloads') });
  store.select((s) => s.tasks, render);
  render();
}
