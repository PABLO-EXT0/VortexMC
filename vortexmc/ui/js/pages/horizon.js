// Horizon: where setup stands, as a track of real steps, then the runtime and the dedicated server on their own tabs.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { noticeCard } from '../components/states.js';
import { horizonLimits } from '../components/horizon.js';
import { badge, banner, button, iconButton } from '../components/ui.js';
import { swapPanel, tabs } from '../components/controls.js';
import { toast } from '../components/toast.js';
import { serverCard } from './horizon/server.js';
import { gateNotice } from './horizon/gate.js';
import { t as tr } from '../i18n.js';

const fail = (e) => toast.error(e.message || String(e));
const OURS = /^(Installing|Preparing) Horizon/;
const finishedTasks = (s) => Object.values(s.tasks).filter((t) => OURS.test(t.name) && t.finished).length;
const running = (s) => Object.values(s.tasks).some((t) => OURS.test(t.name) && !t.finished);

// done: the step is behind the player. Only the first step not done is "current".
function track(status) {
  const ready = status.step === 'ready';
  const steps = [[tr('horizon.track_player'), status.owner], [tr('horizon.track_install'), status.builds.length > 0], [tr('horizon.track_prepare'), ready], [tr('horizon.track_play'), false]];
  const at = steps.findIndex(([, done]) => !done);
  return h('ol', { class: 'hz-track', 'aria-label': tr('horizon.setup_steps') }, steps.map(([label, done], i) => h('li', { class: done ? 'is-done' : i === at ? 'is-now' : '', 'aria-current': i === at ? 'step' : null },
    h('span', { class: 'hz-dot', 'aria-hidden': 'true' }, done ? icon('check', 16) : null), label)));
}

function plate(status) {
  const fresh = status.step !== 'ready';
  const update = async () => {
    const latest = await api.horizon_check_update();
    if (latest.installed && !fresh) toast.success(tr('horizon.title_is_the_current_build', { title: latest.title }));
    else await api.horizon_install();
  };
  const run = (action) => async (e) => {
    const b = e.currentTarget;
    b.disabled = true;
    try { await action(); } catch (err) { fail(err); }
    b.disabled = false;
  };
  const busy = running(store.get());
  return h('section', { class: 'hz-plate' },
    h('div', { class: 'hz-plate-text' }, h('h2', { class: 't-heading' }, fresh ? tr('horizon.set_up_horizon') : tr('horizon.horizon_is_ready')), h('p', { class: 'dim' }, tr('horizon.a_community_rewrite_of_minecraft_java'))),
    h('div', { class: 'hz-plate-acts' },
      status.supported ? button({ label: fresh ? tr('horizon.install_horizon') : tr('horizon.check_for_a_new_build'), variant: fresh && status.owner ? 'primary' : 'secondary', disabled: !status.owner || busy, busy, onclick: run(update) }) : null,
      !fresh ? button({ label: tr('horizon.prepare_again'), variant: 'ghost', disabled: !status.owner || busy, onclick: run(() => api.horizon_prepare()) }) : null,
      !fresh ? button({ label: tr('common.instances'), href: '#/instances', variant: 'ghost' }) : null),
    track(status));
}

// Task errors leave the tray after a while; this one stays until the next attempt.
function lastError() {
  const last = Object.values(store.get().tasks).filter((t) => OURS.test(t.name) && t.finished).sort((a, b) => b.finished - a.finished)[0];
  return last?.state === 'error' ? banner({ kind: 'danger', title: tr('horizon.task_failed', { name: last.name }), body: last.error }) : null;
}

function buildsCard(status, reload) {
  const remove = (id) => api.horizon_remove_build(id).then(reload, fail);
  const rows = status.builds.map((b, i) => h('div', { class: 'list-row', dataset: { flip: b.id } },
    h('div', { class: 'list-main' }, h('span', {}, h('strong', {}, b.title)),
      h('span', { class: 'dim' }, tr('horizon.horizon_horizon_minecraft_minecraft_launch_api', { horizon: b.horizon || tr('horizon.unknown'), minecraft: b.minecraft, launch_api: b.launch_api }))),
    i === 0 ? badge(tr('horizon.newest'), 'accent') : null,
    badge(b.prepared ? tr('horizon.prepared') : tr('horizon.not_prepared'), b.prepared ? 'ok' : ''),
    iconButton({ icon: 'trash-2', label: tr('common.remove_name_2', { name: b.title }), size: 'sm', tip: true, onclick: () => remove(b.id) })));
  return h('section', { class: 'card stack' }, h('h3', {}, tr('horizon.installed_builds')), rows.length ? h('div', { class: 'list' }, rows)
    : h('p', { class: 'dim' }, tr('horizon.installs_the_current_signed_nightly_and')));
}

export default async function mount(host) {
  const top = h('div', { class: 'stack' });
  const panel = h('div', { class: 'hz-panel', id: 'hz-panel' });
  let current = 'runtime';
  let status = null;
  let server = null;

  const drawPanel = () => {
    if (current === 'server') { server.el.hidden = false; panel.replaceChildren(server.el); return; }
    panel.replaceChildren(h('div', { class: 'inst-split' },
      h('div', { class: 'inst-main' }, buildsCard(status, reloadSafe), h('p', { class: 'dim hz-foot' }, tr('horizon.game_files_come_straight_from_mojang'))),
      h('div', { class: 'inst-aside' }, horizonLimits())));
  };
  const load = async () => {
    status = await api.horizon_status();
    server?.stop();
    server = serverCard(status);
    top.replaceChildren(...[lastError(), plate(status), status.supported ? null : noticeCard({ title: tr('horizon.no_horizon_build_for_this_computer'), body: tr('horizon.horizon_publishes_builds_for_windows_x64'), kind: 'error' }),
      status.owner ? null : gateNotice()].filter(Boolean));
    drawPanel();
  };
  const reloadSafe = () => load().catch(fail);
  const stops = [store.select(finishedTasks, () => { if (top.isConnected) reloadSafe(); }), store.select((s) => s.accounts, () => { if (top.isConnected) reloadSafe(); }), store.select((s) => s.info, () => { if (top.isConnected) reloadSafe(); })];
  const bar = tabs({ name: 'horizon', label: tr('horizon.sections'), value: current, panel, items: [['runtime', tr('horizon.tab_runtime')], ['server', tr('horizon_server.dedicated_server')]],
    onChange: (id, dir) => { current = id; drawPanel(); swapPanel(panel, dir); } });
  host.append(top, bar, panel);
  await load();
  return () => { stops.forEach((s) => s()); server?.stop(); };
}
