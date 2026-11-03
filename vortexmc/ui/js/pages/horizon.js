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

const fail = (e) => toast.error(e.message || String(e));
const OURS = /^(Installing|Preparing) Horizon/;
const finishedTasks = (s) => Object.values(s.tasks).filter((t) => OURS.test(t.name) && t.finished).length;

function ownerCard() {
  const configured = store.get().info.configured.microsoft_client_id;
  return h('section', { class: 'card notice stack' }, h('h3', {}, 'Sign in to use Horizon'),
    h('p', { class: 'dim' }, 'Horizon asks launchers to set it up and start it only for a Microsoft account that owns Minecraft: Java Edition. Your worlds and offline profiles stay where they are.'),
    configured ? h('div', { class: 'row' }, h('button', { class: 'btn btn-primary', type: 'button', onclick: signIn }, 'Sign in with Microsoft'))
      : h('p', { class: 'dim' }, 'Microsoft sign-in is not configured in this copy of VortexMC. The Accounts page says how.'));
}

function setupCard(status) {
  if (!status.supported) return noticeCard({ title: 'No Horizon build for this computer', body: 'Horizon publishes builds for Windows x64, Linux x86-64, and macOS.', kind: 'error' });
  const run = async (action, e) => {
    e.target.disabled = true;
    try { await action(); } catch (err) { fail(err); }
    e.target.disabled = false;
  };
  const update = async () => {
    const latest = await api.horizon_check_update();
    if (latest.installed && status.step === 'ready') toast.success(`${latest.title} is the current build`);
    else await api.horizon_install();
  };
  const fresh = status.step !== 'ready';
  return h('section', { class: 'card stack' },
    h('div', { class: 'row between' },
      h('div', {}, h('h3', {}, fresh ? 'Set up Horizon' : 'Horizon is ready'),
        h('p', { class: 'dim' }, 'Installs the current signed Nightly and the Minecraft version it needs, then builds its resources on this computer. It takes a few minutes the first time.')),
      h('button', { class: `btn${fresh ? ' btn-primary' : ''}`, type: 'button', disabled: !status.owner, onclick: (e) => run(update, e) }, fresh ? 'Install Horizon' : 'Check for a new build')),
    status.step === 'ready' ? h('div', { class: 'row' }, h('button', { class: 'btn', type: 'button', disabled: !status.owner, onclick: (e) => run(() => api.horizon_prepare(), e) }, 'Prepare again')) : null,
    h('p', { class: 'dim' }, 'Game files come straight from Mojang, and files a Minecraft instance here already has are reused. Playing requires owning Minecraft and accepting its EULA.'));
}

// Task errors leave the tray after a while; this one stays until the next attempt.
function lastError() {
  const last = Object.values(store.get().tasks).filter((t) => OURS.test(t.name) && t.finished).sort((a, b) => b.finished - a.finished)[0];
  return last?.state === 'error' ? noticeCard({ title: `${last.name} failed`, body: last.error, kind: 'error' }) : null;
}

function buildsCard(status, reload) {
  const remove = (id) => api.horizon_remove_build(id).then(reload, fail);
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, 'Installed builds'), h('div', { class: 'stack' },
    status.builds.map((b, i) => h('div', { class: 'row between account-row' },
      h('div', {}, h('strong', {}, b.title), ' ', h('span', { class: `badge${b.prepared ? ' badge-ok' : ''}` }, b.prepared ? 'Prepared' : 'Not prepared'), i === 0 ? h('span', { class: 'badge' }, 'Newest') : null,
        h('div', { class: 'dim' }, `Horizon ${b.horizon || 'unknown'} · Minecraft ${b.minecraft} · Launch API ${b.launch_api}`)),
      h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => remove(b.id) }, 'Remove')))));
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
  host.append(h('section', { class: 'card card-hero' }, h('h2', {}, 'Horizon'),
    h('p', { class: 'dim' }, 'A community rewrite of Minecraft: Java Edition in Rust: a native game with no Java at play time. It is not an official Minecraft product and is not affiliated with Mojang or Microsoft. You need your own copy of Minecraft.'),
    h('div', { class: 'row' }, h('a', { class: 'btn', href: '#/instances' }, 'Instances'))), body);
  await load();
  return () => { off(); offAccounts(); serverStop(); };
}
