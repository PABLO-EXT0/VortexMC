// Horizon: setup steps, installed builds, limits and the dedicated server.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { noticeCard } from '../components/states.js';
import { horizonLimits } from '../components/horizon.js';
import { toast } from '../components/toast.js';
import { serverCard } from './horizon/server.js';
import { signIn } from '../components/login.js';
import { t as tr } from '../i18n.js';

const fail = (e) => toast.error(e.message || String(e));
const OURS = /^(Installing|Preparing) Horizon/;
const finishedTasks = (s) => Object.values(s.tasks).filter((t) => OURS.test(t.name) && t.finished).length;

function ownerCard() {
  const configured = store.get().info.configured.microsoft_client_id;
  return h('section', { class: 'card notice stack' }, h('h3', {}, tr('horizon.sign_in_to_use_horizon')),
    h('p', { class: 'dim' }, tr('horizon.horizon_asks_launchers_to_set_it')),
    configured ? h('div', { class: 'row' }, h('button', { class: 'btn btn-primary', type: 'button', onclick: () => signIn() }, tr('common.sign_in_with_microsoft')))
      : h('p', { class: 'dim' }, tr('horizon.microsoft_sign_in_is_not_configured')));
}

function setupCard(status) {
  if (!status.supported) return noticeCard({ title: tr('horizon.no_horizon_build_for_this_computer'), body: tr('horizon.horizon_publishes_builds_for_windows_x64'), kind: 'error' });
  const run = async (action, e) => {
    e.target.disabled = true;
    try { await action(); } catch (err) { fail(err); }
    e.target.disabled = false;
  };
  const update = async () => {
    const latest = await api.horizon_check_update();
    if (latest.installed && status.step === 'ready') toast.success(tr('horizon.title_is_the_current_build', { title: latest.title }));
    else await api.horizon_install();
  };
  const fresh = status.step !== 'ready';
  return h('section', { class: 'card stack' },
    h('div', { class: 'row between' },
      h('div', {}, h('h3', {}, fresh ? tr('horizon.set_up_horizon') : tr('horizon.horizon_is_ready')),
        h('p', { class: 'dim' }, tr('horizon.installs_the_current_signed_nightly_and'))),
      h('button', { class: `btn${fresh ? ' btn-primary' : ''}`, type: 'button', disabled: !status.owner, onclick: (e) => run(update, e) }, fresh ? tr('horizon.install_horizon') : tr('horizon.check_for_a_new_build'))),
    status.step === 'ready' ? h('div', { class: 'row' }, h('button', { class: 'btn', type: 'button', disabled: !status.owner, onclick: (e) => run(() => api.horizon_prepare(), e) }, tr('horizon.prepare_again'))) : null,
    h('p', { class: 'dim' }, tr('horizon.game_files_come_straight_from_mojang')));
}

// Task errors leave the tray after a while; this one stays until the next attempt.
function lastError() {
  const last = Object.values(store.get().tasks).filter((t) => OURS.test(t.name) && t.finished).sort((a, b) => b.finished - a.finished)[0];
  return last?.state === 'error' ? noticeCard({ title: `${last.name} failed`, body: last.error, kind: 'error' }) : null;
}

function buildsCard(status, reload) {
  const remove = (id) => api.horizon_remove_build(id).then(reload, fail);
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, tr('horizon.installed_builds')), h('div', { class: 'stack' },
    status.builds.map((b, i) => h('div', { class: 'row between account-row' },
      h('div', {}, h('strong', {}, b.title), ' ', h('span', { class: `badge${b.prepared ? ' badge-ok' : ''}` }, b.prepared ? tr('horizon.prepared') : tr('horizon.not_prepared')), i === 0 ? h('span', { class: 'badge' }, tr('horizon.newest')) : null,
        h('div', { class: 'dim' }, tr('horizon.horizon_horizon_minecraft_minecraft_launch_api', { horizon: b.horizon || 'unknown', minecraft: b.minecraft, launch_api: b.launch_api }))),
      h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => remove(b.id) }, tr('common.remove'))))));
}

export default async function mount(host) {
  const body = h('div', { class: 'stack' });
  let serverStop = () => {};
  const load = async () => {
    const status = await api.horizon_status();
    serverStop();
    const server = serverCard(status);
    serverStop = server.stop;
    body.replaceChildren(...[lastError(), status.owner ? null : ownerCard(), setupCard(status), status.builds.length ? buildsCard(status, reloadSafe) : null, horizonLimits(), server.el].filter(Boolean));
  };
  const reloadSafe = () => load().catch(fail);
  const off = store.select(finishedTasks, () => { if (body.isConnected) reloadSafe(); else off(); });
  const offAccounts = store.select((s) => s.accounts, () => { if (body.isConnected) reloadSafe(); });
  host.append(h('section', { class: 'card card-hero' }, h('h2', {}, tr('common.horizon')),
    h('p', { class: 'dim' }, tr('horizon.a_community_rewrite_of_minecraft_java')),
    h('div', { class: 'row' }, h('a', { class: 'btn', href: '#/instances' }, tr('common.instances')))), body);
  await load();
  return () => { off(); offAccounts(); serverStop(); };
}
