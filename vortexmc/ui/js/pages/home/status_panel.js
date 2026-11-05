// Under the Launch button: what the launch is doing right now (real steps from the backend), then a compact Running
// panel, or the reason it failed with a Repair action. It redraws only when the state or the step changes.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { toast } from '../../components/toast.js';
import { t as tr } from '../../i18n.js';

const STEPS = {
  java: [['files', tr('home_status_panel.verify_files')], ['java', tr('home_status_panel.prepare_java')], ['command', tr('home_status_panel.build_command_line')], ['start', tr('home_status_panel.start')]],
  horizon: [['files', tr('home_status_panel.check_resources')], ['start', tr('home_status_panel.start')]],
};

export const clock = (seconds) => {
  const s = Math.max(0, Math.floor(seconds));
  const m = Math.floor(s / 60);
  return m >= 60 ? `${Math.floor(m / 60)}:${String(m % 60).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}` : `${m}:${String(s % 60).padStart(2, '0')}`;
};

const launchTask = (instance) => Object.values(store.get().tasks).filter((t) => t.name === `Launching ${instance.name}`).sort((a, b) => b.started - a.started)[0];

export function statusPanel(instance, { onSound }) {
  const el = h('div', { class: 'scene-status', 'aria-live': 'polite' });
  const steps = STEPS[instance.type === 'horizon' ? 'horizon' : 'java'];
  let key = ''; let furthest = 0; let timer = 0; let dismissed = '';
  let lastPhase = 'idle';
  const hideKey = () => `${store.get().games[instance.id]?.started ?? ''}|${launchTask(instance)?.id ?? ''}`;

  function preparing(task) {
    furthest = Math.max(furthest, Math.max(0, steps.findIndex(([id]) => id === task?.step)));
    const list = h('ol', { class: 'steps' }, steps.map(([id, label], i) => h('li', { class: 'step', dataset: { state: i < furthest ? 'done' : i === furthest ? 'active' : 'todo' } },
      h('span', { class: 'step-dot', 'aria-hidden': 'true' }), h('span', {}, label))));
    const text = h('p', { class: 'step-text dim' }, task?.message || tr('home_status_panel.getting_ready'));
    el.replaceChildren(list, text);
  }
  function running(game) {
    const time = h('span', { class: 'run-time' });
    const tick = () => { if (!document.hidden) time.textContent = clock(Date.now() / 1000 - (game.started || Date.now() / 1000)); };
    tick(); clearInterval(timer); timer = setInterval(tick, 1000);
    el.replaceChildren(h('div', { class: 'run-panel' },
      h('span', { class: 'run-dot', 'aria-hidden': 'true' }), h('strong', {}, tr('common.running')), time,
      h('button', { class: 'btn btn-sm', type: 'button', onclick: () => api.stop_instance(instance.id).catch((e) => toast.error(e.message)) }, icon('square', 16), tr('common.stop')),
      h('a', { class: 'btn btn-sm btn-ghost', href: `#/instance?id=${encodeURIComponent(instance.id)}&focus=console` }, icon('terminal', 16), tr('home_status_panel.show_console'))));
  }
  function failed(reason) {
    el.replaceChildren(h('div', { class: 'fail-panel', role: 'alert' },
      h('span', { class: 'fail-icon', 'aria-hidden': 'true' }, icon('triangle-alert')),
      h('p', { class: 'fail-text' }, reason),
      h('button', { class: 'btn btn-sm btn-primary', type: 'button', onclick: () => api.repair_instance(instance.id).then(() => toast.info(tr('home_status_panel.repair_started_progress_is_in_the')), (e) => toast.error(e.message)) }, icon('wrench', 16), tr('common.repair')),
      h('a', { class: 'btn btn-sm btn-ghost', href: `#/instance?id=${encodeURIComponent(instance.id)}&focus=console` }, tr('home_status_panel.show_console')),
      h('button', { class: 'btn btn-sm btn-ghost btn-icon', type: 'button', 'aria-label': tr('home_status_panel.dismiss'), onclick: () => { dismissed = hideKey(); draw(); } }, icon('x', 16))));
  }

  function draw() {
    const game = store.get().games[instance.id];
    const task = launchTask(instance);
    const state = game?.state ?? 'idle';
    let next = 'idle';
    let reason = '';
    if (state === 'preparing') next = `prep:${task?.step ?? ''}:${task?.message ?? ''}`;
    else if (state === 'running') next = 'run';
    else if (state === 'crashed' || (task?.state === 'error' && state !== 'preparing')) {
      reason = state === 'crashed' ? (game.exit_code != null ? tr('home.crashed_code', { code: game.exit_code }) : tr('home.crashed')) : (task.error || tr('home_status_panel.the_game_could_not_start'));
      next = dismissed === hideKey() ? 'idle' : `fail:${reason}`;
    }
    if (next === key) return;
    key = next;
    const phase = state === 'preparing' ? 'preparing' : state === 'running' ? 'running' : next.startsWith('fail') ? 'failed' : 'idle';
    if (phase !== 'preparing') furthest = 0;
    if (phase !== 'running') { clearInterval(timer); timer = 0; }
    if (phase === 'preparing') preparing(task);
    else if (phase === 'running') running(game);
    else if (phase === 'failed') failed(reason);
    else el.replaceChildren();
    if (phase !== lastPhase) { if (phase === 'running') onSound?.('ready'); if (phase === 'failed') onSound?.('error'); lastPhase = phase; }
    el.dataset.phase = phase;
  }
  const offs = [store.select((s) => s.games[instance.id], draw), store.select((s) => s.tasks, draw)];
  draw();
  return { el, stop() { offs.forEach((f) => f()); clearInterval(timer); } };
}
