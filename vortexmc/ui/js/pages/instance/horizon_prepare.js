// "Prepare modded game": where the build stands, what it costs, and the build itself with progress and its log.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { banner, badge, progressBar, setProgress } from '../../components/ui.js';
import { checkbox, segmented } from '../../components/controls.js';
import { confirmDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { t } from '../../i18n.js';
import { estimateText, trustDialog } from './horizon_trust.js';

const LOG_POLL_MS = 1000;
const PROFILES = ['performance', 'dev', 'release'];
// Literal keys, so the dictionary check can see them.
const NAME = { performance: 'horizon_native.profile_performance', dev: 'horizon_native.profile_dev', release: 'horizon_native.profile_release' };
const NOTE = { performance: 'horizon_native.profile_performance_note', dev: 'horizon_native.profile_dev_note', release: 'horizon_native.profile_release_note' };
const LEFT_OUT = { other_version: 'horizon_native.left_out_other_version', stopped: 'horizon_native.left_out_stopped' };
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
  const profileHost = h('div', { class: 'stack' });
  const profileNote = h('p', { class: 'dim' });
  let view = null, taskId = null, timer = null, unwatch = null, shownProfile = null;
  let isolate = true;   // for the try-anyway builds: leave out a mod that stops the build and try again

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

  // `extra`: {strategy?, isolate?}. The dialog shows exactly these choices, and the token is good for them only.
  async function start(extra = {}) {
    go.disabled = true;
    const options = { profile: view.profile, ...extra };
    try {
      const review = await api.horizon_native_review(instance.id, options);
      const token = await trustDialog(review);
      if (!token) { go.disabled = false; onChanged(); return; }
      const task = await api.horizon_native_build(instance.id, token, options);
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
  go.addEventListener('click', () => start());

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
  const setProfile = async (value) => {
    shownProfile = value;
    try { await api.horizon_native_set_profile(instance.id, value); } catch (e) { toast.error(e.message); }
    onChanged();
  };
  const base = h('button', { class: 'btn', type: 'button', onclick: checkBase }, icon('refresh-cw'), t('channel.base_check'));
  const goLabel = h('span', {}, t('horizon_native.prepare'));
  go.replaceChildren(icon('wrench'), goLabel);
  const copy = (text) => h('button', { class: 'btn btn-sm', type: 'button', onclick: () => navigator.clipboard?.writeText(text) }, icon('copy'), t('horizon_native.copy_command'));

  const tryButton = (label, extra) => h('button', { class: 'btn', type: 'button', disabled: Boolean(taskId) || view.building || null, onclick: () => start(extra) }, label);
  const tryRow = (buttons) => h('div', { class: 'stack' }, h('div', { class: 'row' }, buttons),
    checkbox({ name: 'native-isolate', label: t('horizon_native.isolate'), hint: t('horizon_native.isolate_hint'), checked: isolate, onChange: (v) => { isolate = v; } }));
  const onBase = () => tryButton(t('horizon_native.build_on_base', { base: view.base_title || t('horizon_native.base_fallback') }), { strategy: 'base', isolate });
  const builtLine = (status) => {
    const when = status.seconds === null || status.seconds === undefined ? '' : status.seconds < 120 ? t('horizon_native.seconds', { count: status.seconds }) : t('horizon_native.minutes', { count: Math.round(status.seconds / 60) });
    const name = t(NAME[status.profile] ?? NAME.performance);
    return when ? t(status.first ? 'horizon_native.built_first' : 'horizon_native.built_again', { time: when, profile: name }) : '';
  };

  function drawProfile() {
    if (shownProfile !== view.profile) {
      shownProfile = view.profile;
      profileHost.replaceChildren(segmented({ name: 'native-profile', label: t('horizon_native.profile_label'), value: view.profile, onChange: setProfile,
        disabled: Boolean(taskId) || view.building, options: PROFILES.map((p) => [p, t(NAME[p])]) }));
    }
    profileNote.textContent = t(NOTE[view.profile] ?? NOTE.performance);
  }

  function draw(next) {
    view = next;
    const { status, prerequisites } = view;
    drawProfile();
    const [label, kind] = (view.building ? [t('horizon_native.building'), 'info'] : STATES[status.state]?.()) ?? STATES.plain();
    badgeHost.replaceChildren(badge(label, kind));
    line.textContent = status.state === 'up_to_date' ? [t('horizon_native.plays', { version: status.version, base: status.base }), builtLine(status)].filter(Boolean).join(' ')
      : status.state === 'needs_rebuild' && status.why === 'profile' ? t('horizon_native.profile_changed', { built: t(NAME[status.built_profile] ?? NAME.performance), now: t(NAME[view.profile] ?? NAME.performance) })
      : status.state === 'plain' ? t('horizon_native.plain_body') : estimateText(view.estimate);
    profileHost.hidden = profileNote.hidden = status.state === 'plain';
    const out = [];
    if (status.state === 'up_to_date') {
      if (status.foreign?.length) out.push(banner({ kind: 'warning', title: t('horizon_native.tried_title'), body: t('horizon_native.tried_body', { mods: status.foreign.map((f) => f.id).join(', ') }) }));
      for (const m of status.left_out ?? []) out.push(banner({ kind: 'warning', title: t(LEFT_OUT[m.reason] ?? LEFT_OUT.stopped, { id: m.id }) }));
      if (status.foreign?.length || status.left_out?.length) out.push(tryRow([onBase()]));
    }
    if (status.state === 'failed') {
      out.push(banner({ kind: 'danger', title: t('horizon_native.failed_title'), body: status.error }));
      out.push(tryRow([tryButton(t('horizon_native.retry_isolating'), { isolate: true }), onBase()]));
    }
    if (status.state === 'mismatch') {
      out.push(banner({ kind: 'warning', title: t('horizon_native.mismatch_title'), body: t('horizon_native.mismatch_body') }));
      out.push(h('ul', { class: 'native-groups' }, status.groups.map((g) => h('li', { class: 'row between' },
        h('span', {}, h('code', {}, g.commit), ` ${g.mods.join(', ')}`),
        h('div', { class: 'row' },
          h('button', { class: 'btn btn-sm', type: 'button', onclick: () => turnOffOthers(g).catch((e) => toast.error(e.message)) }, t('horizon_native.keep_group')),
          h('button', { class: 'btn btn-sm', type: 'button', disabled: Boolean(taskId) || view.building || null, onclick: () => start({ strategy: 'pin', commit: g.commit, isolate }) }, t('horizon_native.build_on_group')))))));
      out.push(h('p', { class: 'dim' }, t('horizon_native.try_intro')));
      out.push(tryRow([tryButton(t('horizon_native.try_newest'), { strategy: 'newest', isolate }), onBase()]));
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
    line, profileHost, profileNote, notices, running, h('div', { class: 'row' }, go, base), logBox);
  return { el, draw, stop: () => { clearInterval(timer); unwatch?.(); } };
}
