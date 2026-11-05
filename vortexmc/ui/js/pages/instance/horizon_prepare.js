// "Prepare modded game": where the build stands, what it costs, and the build itself with progress and its log.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { banner, badge, progressBar, setProgress } from '../../components/ui.js';
import { confirmDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { t } from '../../i18n.js';
import { estimateText, trustDialog } from './horizon_trust.js';

const LOG_POLL_MS = 1000;
const STATES = {
  up_to_date: () => [t('horizon_native.up_to_date'), 'ok'],
  needs_rebuild: () => [t('horizon_native.needs_rebuild'), 'warn'],
  not_built: () => [t('horizon_native.not_built'), 'warn'],
  failed: () => [t('horizon_native.build_failed'), 'bad'],
  mismatch: () => [t('horizon_native.cannot_build'), 'bad'],
  plain: () => [t('horizon_native.plain'), ''],
};

export function preparePanel(instance, { onChanged }) {
  const badgeHost = h('span', {});
  const line = h('p', { class: 'dim' });
  const notices = h('div', { class: 'stack' });
  const bar = progressBar(null, t('horizon_native.prepare_title'));
  const message = h('p', { class: 'dim', role: 'status' });
  const cancel = h('button', { class: 'btn btn-sm', type: 'button' }, t('common.cancel'));
  const running = h('div', { class: 'stack' }, bar, h('div', { class: 'row between' }, message, cancel));
  running.hidden = true;
  const logs = h('pre', { class: 'native-log', tabindex: '0', 'aria-label': t('horizon_native.build_log') });
  const logBox = h('details', { class: 'native-log-box' }, h('summary', {}, t('horizon_native.build_log')), logs);
  const go = h('button', { class: 'btn btn-primary', type: 'button' }, icon('wrench'), t('horizon_native.prepare'));
  let view = null, taskId = null, timer = null, unwatch = null;

  const readLog = async () => {
    try { logs.textContent = (await api.horizon_native_log(instance.id)).lines.join('\n'); logs.scrollTop = logs.scrollHeight; } catch { /* the log is a convenience */ }
  };
  const follow = (id) => {
    taskId = id;
    running.hidden = false; go.disabled = true; logBox.open = true;
    cancel.onclick = () => api.cancel_task(id).catch((e) => toast.error(e.message));
    unwatch = store.select((s) => s.tasks[id], (task) => { if (task) { setProgress(bar, task.progress); message.textContent = task.message; } });
    timer = setInterval(readLog, LOG_POLL_MS);
  };
  const settle = () => { clearInterval(timer); unwatch?.(); unwatch = null; running.hidden = true; taskId = null; };

  async function start() {
    go.disabled = true;
    try {
      const review = await api.horizon_native_review(instance.id);
      const token = await trustDialog(review);
      if (!token) { go.disabled = false; return; }
      const task = await api.horizon_native_build(instance.id, token);
      follow(task.id);
      const end = await waitTask(task.id);
      settle();
      await readLog();
      if (end.state === 'done') toast.success(t('horizon_native.ready'));
      else if (end.state === 'error') toast.error(end.error ?? t('horizon_native.build_failed'));
      onChanged();
    } catch (e) {
      toast.error(e.message);
      go.disabled = false;
      onChanged();
    }
  }
  go.addEventListener('click', start);

  const turnOffOthers = async (group) => {
    const keep = new Set(group.mods);
    for (const mod of view.mods.filter((m) => m.kind === 'native' && m.enabled && m.hooks === null && !keep.has(m.id))) await api.horizon_native_toggle(instance.id, mod.file, false);
    onChanged();
  };
  const checkBase = async () => {
    try {
      const s = await api.horizon_native_base_status(instance.id);
      if (!s.newer) { toast.success(t('channel.base_same', { title: s.base.title })); return; }
      if (!await confirmDialog({ title: t('channel.base_title', { title: s.latest.title }), body: t('channel.base_body', { base: s.base.title }), confirm: t('channel.base_go') })) return;
      const task = await api.horizon_native_move_base(instance.id, true);
      const end = await waitTask(task.id);
      if (end.state === 'error') toast.error(end.error);
      onChanged();
    } catch (e) { toast.error(e.message); }
  };
  const base = h('button', { class: 'btn', type: 'button', onclick: checkBase }, icon('refresh-cw'), t('channel.base_check'));
  const goLabel = h('span', {}, t('horizon_native.prepare'));
  go.replaceChildren(icon('wrench'), goLabel);
  const copy = (text) => h('button', { class: 'btn btn-sm', type: 'button', onclick: () => navigator.clipboard?.writeText(text) }, icon('copy'), t('horizon_native.copy_command'));

  function draw(next) {
    view = next;
    const { status, prerequisites } = view;
    const [label, kind] = (view.building ? [t('horizon_native.building'), 'info'] : STATES[status.state]?.()) ?? STATES.plain();
    badgeHost.replaceChildren(badge(label, kind));
    line.textContent = status.state === 'up_to_date' ? t('horizon_native.plays', { version: status.version, base: status.base })
      : status.state === 'plain' ? t('horizon_native.plain_body') : estimateText(view.estimate);
    const out = [];
    if (status.state === 'failed') out.push(banner({ kind: 'danger', title: t('horizon_native.failed_title'), body: status.error }));
    if (status.state === 'mismatch') {
      out.push(banner({ kind: 'danger', title: t('horizon_native.mismatch_title'), body: t('horizon_native.mismatch_body') }));
      out.push(h('ul', { class: 'native-groups' }, status.groups.map((g) => h('li', { class: 'row between' },
        h('span', {}, h('code', {}, g.commit), ` ${g.mods.join(', ')}`),
        h('button', { class: 'btn btn-sm', type: 'button', onclick: () => turnOffOthers(g).catch((e) => toast.error(e.message)) }, t('horizon_native.keep_group'))))));
    }
    if (prerequisites) out.push(banner({ kind: 'warning', title: t('horizon_native.prereq_title'), body: prerequisites.message, actions: prerequisites.command ? [copy(prerequisites.command)] : [] }));
    notices.replaceChildren(...out);
    notices.hidden = !out.length;
    go.hidden = status.state === 'plain';
    goLabel.textContent = t(status.state === 'needs_rebuild' ? 'horizon_native.rebuild' : 'horizon_native.prepare');
    go.disabled = Boolean(taskId) || view.building || status.state === 'mismatch' || status.state === 'up_to_date' || Boolean(prerequisites);
    if (status.state === 'failed' || status.state === 'up_to_date') readLog();
  }

  const el = h('section', { class: 'card native-panel' },
    h('div', { class: 'row between' }, h('h2', { class: 'section-title' }, t('horizon_native.prepare_title')), badgeHost),
    line, notices, running, h('div', { class: 'row' }, go, base), logBox);
  return { el, draw, stop: () => { clearInterval(timer); unwatch?.(); } };
}
