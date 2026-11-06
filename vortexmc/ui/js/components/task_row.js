// One row of the Downloads panel. Kept and updated in place: the bar slides to each new value and the percentage counts up.
// The backend reports "Step: 3/40 files · 1.2 MB/s · 12s left"; the step stays on the left and the rate lines up on the right.
import { api } from '../api.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { toast } from './toast.js';
import { iconButton, progressBar, setProgress } from './ui.js';
import { formatPercent } from './format.js';
import { numberEl, setNumber } from '../motion.js';
import { announce } from './live.js';
import { t as tr } from '../i18n.js';

const SPOKEN_STEP = 25;   // a screen reader hears 25, 50 and 75%, not every tick
const MARK = { running: 'download', done: 'circle-check', error: 'circle-x', cancelled: 'x' };
const fail = (e) => toast.error(e.message);

export function splitMessage(message) {
  const parts = String(message ?? '').split(' · ');
  const at = parts.findIndex((p) => /\/s$/.test(p));
  return at < 0 ? { step: parts.join(' · '), rate: '' } : { step: parts.slice(0, at).join(' · '), rate: parts.slice(at).join(' · ') };
}

export function makeRow(t, { onDismiss }) {
  const mark = h('span', { class: 'task-mark', 'aria-hidden': 'true' });
  const name = h('strong', { class: 'task-name' }, t.name);
  const pct = numberEl(0, { format: (n) => formatPercent(n / 100), className: 'num dim' });
  const bar = progressBar(null, t.name);
  const step = h('span', { class: 'dim task-step' });
  const rate = h('span', { class: 'dim task-rate num' });
  const pause = iconButton({ icon: 'pause', label: tr('tasks.pause_name', { name: t.name }), size: 'sm', hidden: true, onclick: () => api.pause_download(t.id).catch(fail) });
  const cancel = iconButton({ icon: 'x', label: tr('tasks.cancel_name', { name: t.name }), size: 'sm', hidden: true, onclick: () => api.cancel_task(t.id).catch(fail) });
  const dismiss = iconButton({ icon: 'x', label: tr('tasks.dismiss_name', { name: t.name }), size: 'sm', hidden: true, onclick: () => onDismiss(t.id) });
  const el = h('div', { class: 'task-item', dataset: { flip: t.id } }, mark,
    h('div', { class: 'task-body' }, h('div', { class: 'task-line' }, name, pct), bar, h('div', { class: 'task-line' }, step, rate)),
    h('div', { class: 'task-acts' }, pause, cancel, dismiss));
  return { el, mark, name, pct, pause, cancel, dismiss, bar, step, rate };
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

export function updateRow(row, t) {
  speak(row, t);
  const running = t.state === 'running';
  const { step, rate } = running ? splitMessage(t.message) : { step: '', rate: '' };
  row.el.dataset.state = t.state;
  if (row.markFor !== t.state) { row.mark.replaceChildren(icon(MARK[t.state] ?? 'info', 16)); row.markFor = t.state; }
  row.name.textContent = t.name;
  row.bar.hidden = !running;
  setProgress(row.bar, running ? t.progress : (t.progress ?? 1));
  row.pct.hidden = !(running && t.progress != null);
  if (running && t.progress != null) setNumber(row.pct, t.progress * 100);
  row.cancel.hidden = !(running && t.cancellable);
  row.pause.hidden = !(running && t.cancellable && rate !== '' && t.public?.pausable !== false);   // only while bytes are moving (a world transfer cannot pause)
  row.dismiss.hidden = running;
  row.step.textContent = t.state === 'error' ? t.error : running ? step : t.state === 'cancelled' ? tr('tasks.state_cancelled') : tr('tasks.state_done');
  row.rate.textContent = rate;
  row.rate.hidden = !rate;
}
