// Transfer sheet: copy or move worlds to other instances. The backend plans (sizes, version marks, name clashes, free
// space, what blocks it) after every change; the UI only holds ids. It grows from the control that opened it, the run
// shows in the sheet and in the Downloads panel (speed and time left), and the result has Undo.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { button, progressBar, setProgress } from './ui.js';
import { toast } from './toast.js';
import { waitTask } from './waittask.js';
import { splitMessage } from './task_row.js';
import { flip, swapContent } from '../motion.js';
import { modeSection, optionsSection, resultView, summaryLine, targetsSection, worldsSection } from './transfer_view.js';
import { t } from '../i18n.js';

const PLAN_DELAY_MS = 150;

export async function undoTransfer(undoId, onDone) {
  try {
    const task = await api.undo_world_transfer(undoId);
    const { state, error } = await waitTask(task.id);
    if (state === 'done') toast.info(t('transfer.undone')); else toast.error(error || t('transfer.undo_failed'));
  } catch (e) { toast.error(e.message); }
  onDone?.();
}

// instance: the source. worlds: its world list (from list_worlds). selected: folders to start with.
export async function openTransfer({ instance, worlds, selected = [], targets: startTargets = [], mode: startMode = 'copy', from, onDone }) {
  let all;
  try { ({ instances: all } = await api.list_instances()); } catch (e) { toast.error(e.message); return null; }
  const targets = all.filter((i) => i.id !== instance.id);
  const names = Object.fromEntries(all.map((i) => [i.id, i.name]));
  const usable = worlds.filter((w) => !w.damaged || selected.includes(w.folder));
  const sel = new Set(selected.filter((f) => usable.some((w) => w.folder === f)));
  let mode = startMode;
  const tgt = new Set(startTargets.filter((id) => targets.some((x) => x.id === id && x.type !== 'horizon')).slice(0, mode === 'move' ? 1 : 10));
  let conflict = 'rename', backupFirst = true, risk = false, plan = null, seq = 0, timer = 0, running = false, first = true;

  const body = h('div', { class: 'stack xfer' });
  const status = h('div', { class: 'xfer-status' });
  const start = button({ label: t('transfer.start_copy'), icon: 'copy', variant: 'primary', disabled: true, onclick: () => run() });
  const cancel = button({ label: t('common.cancel'), onclick: () => dlg.close() });
  const dlg = openDialog({ title: t('transfer.title', { name: instance.name }), body: h('div', { class: 'stack' }, body, status), actions: [cancel, start], shape: 'wide', from });

  const onDragStart = (e, w) => { e.dataTransfer.effectAllowed = 'copyMove'; e.dataTransfer.setData('text/plain', w.folder); };
  const onDrop = (e, id) => {
    const folder = e.dataTransfer.getData('text/plain');
    if (folder && usable.some((w) => w.folder === folder)) sel.add(folder);
    if (mode === 'move') tgt.clear();
    tgt.add(id);
    changed();
  };
  function draw() {
    flip(body, () => body.replaceChildren(...[
      h('p', { class: 'dim' }, t('transfer.from_name', { name: instance.name, version: instance.mc_version })),
      worldsSection({ worlds: usable, sel, plan, onDragStart, onToggle: (f, on) => { if (on) sel.add(f); else sel.delete(f); changed(); } }),
      modeSection({ mode, onMode: (m) => { mode = m; if (m === 'move' && tgt.size > 1) { const first = [...tgt][0]; tgt.clear(); tgt.add(first); } changed(); } }),
      targetsSection({ targets, tgt, mode, plan, onDrop, onPick: (id, on) => { if (mode === 'move') tgt.clear(); if (on) tgt.add(id); else tgt.delete(id); changed(); } }),
      optionsSection({ plan, conflict, backupFirst, risk, onConflict: (c) => { conflict = c; draw(); }, onBackup: (v) => { backupFirst = v; }, onRisk: (v) => { risk = v; ready(); } }),
    ].filter(Boolean)));
    swapContent(status, summaryLine(plan, names));
    if (first) { first = false; body.querySelector('.xfer-world[aria-selected="true"] [data-world-icon]')?.setAttribute('data-shared', ''); }
    ready();
  }
  function ready() {
    const red = plan?.targets.some((tg) => Object.values(tg.worlds).some((r) => r.worst === 'red'));
    start.disabled = running || !plan || plan.blocked.length > 0 || (red && !risk);
    start.lastElementChild.textContent = (mode === 'copy' ? t('transfer.start_copy_n', { count: sel.size }) : t('transfer.start_move_n', { count: sel.size }));
  }
  function changed() {
    plan = null;
    clearTimeout(timer);
    draw();
    if (!sel.size || !tgt.size) return;
    const mine = ++seq;
    timer = setTimeout(async () => {
      try {
        const p = await api.plan_world_transfer(instance.id, [...sel], [...tgt], mode);
        if (mine === seq && dlg.el.isConnected) { plan = p; draw(); }
      } catch (e) { if (mine === seq) swapContent(status, h('p', { class: 'field-error', role: 'alert' }, e.message)); }
    }, PLAN_DELAY_MS);
  }

  async function run() {
    running = true; ready();
    let task;
    try {
      task = await api.start_world_transfer(instance.id, [...sel], [...tgt], mode, { conflict, backup_first: conflict === 'replace' && backupFirst, accept_risk: risk });
    } catch (e) { running = false; ready(); toast.error(e.message); changed(); return; }
    const bar = progressBar(null, task.name);
    const step = h('span', { class: 'dim task-step' });
    const rate = h('span', { class: 'dim task-rate num' });
    const stop = button({ label: t('transfer.cancel_transfer'), variant: 'danger-quiet', onclick: () => api.cancel_task(task.id).catch((e) => toast.error(e.message)) });
    body.replaceChildren(h('div', { class: 'stack' }, h('p', {}, t('transfer.running', { name: task.name })), bar, h('div', { class: 'task-line' }, step, rate),
      h('p', { class: 'dim t-small' }, t('transfer.keeps_running'))));
    status.replaceChildren();
    cancel.textContent = t('common.close');
    start.replaceWith(stop);
    const off = store.select((s) => s.tasks[task.id], () => {
      const cur = store.get().tasks[task.id];
      if (!cur) return;
      setProgress(bar, cur.state === 'running' ? cur.progress : 1);
      const parts = splitMessage(cur.message);
      step.textContent = parts.step; rate.textContent = parts.rate;
    });
    const { state, error, result } = await waitTask(task.id);
    off();
    stop.hidden = true;
    running = false;
    onDone?.();
    if (state !== 'done' || !result) {
      body.replaceChildren(h('p', { role: 'alert' }, state === 'cancelled' ? t('transfer.cancelled_nothing_changed') : (error || t('transfer.failed'))));
      if (state === 'error') toast.error(error || t('transfer.failed'));
      return;
    }
    const undo = result.undo_id ? { label: t('common.undo'), onclick: () => undoTransfer(result.undo_id, onDone) } : null;
    swapContent(body, resultView(result, names), result.undo_id ? h('div', { class: 'row' }, button({ label: t('common.undo'), icon: 'rotate-ccw', onclick: () => { dlg.close(); undo.onclick(); } })) : null);
    const msg = (mode === 'copy' ? t('transfer.copied_n', { count: result.done.length }) : t('transfer.moved_n', { count: result.done.length }));
    if (result.done.length) toast.success(msg, undo); else toast.info(msg);
  }

  changed();
  return dlg;
}
