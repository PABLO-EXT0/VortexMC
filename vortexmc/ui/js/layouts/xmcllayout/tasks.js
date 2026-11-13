// XMCL's Task Manager: a dialog behind the system bar's task button, in place of VortexMC's Downloads popover. The rows
// and the stopped-downloads list are VortexMC's own (components/task_row.js, downloads.js), so every action is kept.
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { openDialog } from '../../components/dialog.js';
import { tabs } from '../../components/controls.js';
import { emptyState } from '../../components/states.js';
import { downloadsPanel } from '../../components/downloads.js';
import { makeRow, updateRow, splitMessage } from '../../components/task_row.js';
import { t } from '../../i18n.js';
import { mi } from './index.js';

const cleared = new Set();   // finished rows the player cleared; the tasks themselves stay in the store
const shownTasks = () => Object.values(store.get().tasks).filter((x) => !cleared.has(x.id)).sort((a, b) => b.started - a.started);
const running = (list) => list.filter((x) => x.state === 'running');
// "3 tasks are running · 1.2 MB/s": the count, then the rate of whatever reports one.
const statusLine = (list) => {
  const live = running(list);
  const rate = live.map((x) => splitMessage(x.message).rate).find(Boolean);
  return live.length ? [t('xmcllayout.tasks_running', { count: live.length }), rate].filter(Boolean).join(' · ') : t('xmcllayout.no_tasks_running');
};

function open(from) {
  const rows = new Map();
  const status = h('p', { class: 'xm-task-status num' });
  const list = h('div', { class: 'xm-task-list', id: 'xm-task-panel' });
  const none = emptyState({ flat: true, iconName: 'download', title: t('tasks.no_downloads'), body: t('tasks.installs_and_updates_you_start_show') });
  const stopped = downloadsPanel();
  const clear = h('button', { class: 'btn btn-sm xm-pill', type: 'button', dataset: { key: 'clear-finished' },
    onclick: () => { for (const x of Object.values(store.get().tasks)) if (x.finished) cleared.add(x.id); render(); } }, mi('clear_all'), t('xmcllayout.clear_finished_tasks'));   // i18n-ok: icon name
  let tab = 'tasks';
  const bar = h('div', { class: 'xm-task-tabs' });
  function drawTabs(count) {
    bar.replaceChildren(tabs({ name: 'xm-tasks', label: t('xmcllayout.task_manager'), value: tab, onChange: (id) => { tab = id; render(); },
      items: [['tasks', t('xmcllayout.tasks'), false, count], ['stopped', t('xmcllayout.stopped_downloads'), false, stopped.count()]] }));
  }
  let counts = '';
  function render() {
    const all = shownTasks();
    status.textContent = statusLine(all);
    if (counts !== `${all.length}/${stopped.count()}`) { counts = `${all.length}/${stopped.count()}`; drawTabs(all.length); }
    list.hidden = tab !== 'tasks' || !all.length;
    stopped.el.hidden = tab !== 'stopped' || !stopped.count();
    none.hidden = tab === 'tasks' ? Boolean(all.length) : Boolean(stopped.count());
    clear.hidden = !all.some((x) => x.finished);
    const live = new Set(all.map((x) => x.id));
    for (const [id, row] of rows) if (!live.has(id)) { rows.delete(id); row.el.remove(); }
    for (const x of all) {
      let row = rows.get(x.id);
      if (!row) { row = makeRow(x, { onDismiss: (id) => { cleared.add(id); render(); } }); rows.set(x.id, row); list.append(row.el); }
      updateRow(row, x);
    }
  }
  stopped.onChange(render);
  const dlg = openDialog({ title: t('xmcllayout.task_manager'), wide: true, from, body: h('div', { class: 'xm-task-body' }, status, bar, list, stopped.el, none),
    actions: [h('span', { class: 'xm-spacer' }), clear] });
  dlg.el.classList.add('xm-dialog', 'xm-task-manager');
  dlg.el.querySelector('.dialog-head').prepend(h('span', { class: 'xm-dialog-mark' }, mi('build')));   // i18n-ok: icon name
  const off = store.select((s) => s.tasks, render);
  dlg.el.addEventListener('close', off);
  render();
}

// The system bar's task button: XMCL's clipboard, with how many tasks are running beside it.
export function taskButton() {
  const text = h('span', { class: 'num' });
  const el = h('button', { class: 'xm-sys-btn', type: 'button', dataset: { key: 'tasks' }, onclick: () => open(el) }, mi('assignment'), text);   // i18n-ok: icon name
  const draw = () => {
    const count = running(Object.values(store.get().tasks)).length;
    text.textContent = count ? t('xmcllayout.tasks_running', { count }) : '';
    text.hidden = !count;
    el.setAttribute('aria-label', count ? `${t('xmcllayout.task_manager')}: ${t('xmcllayout.tasks_running', { count })}` : t('xmcllayout.task_manager'));
  };
  store.select((s) => s.tasks, draw);
  draw();
  return el;
}
