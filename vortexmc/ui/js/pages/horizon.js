// Horizon: setup steps, installed builds, limits and the dedicated server.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { noticeCard } from '../components/states.js';
import { horizonLimits } from '../components/horizon.js';
import { toast } from '../components/toast.js';
import { serverCard } from './horizon/server.js';

const fail = (e) => toast.error(e.message || String(e));
const OURS = /^(Installing|Preparing) Horizon/;
const finishedTasks = (s) => Object.values(s.tasks).filter((t) => OURS.test(t.name) && t.finished).length;

function pathField(label, hint, value, kind) {
  const input = h('input', { class: 'input wide', type: 'text', value, 'aria-label': label });
  const pick = async () => {
    try {
      const path = await api.pick_path(kind);
      if (path) input.value = path;
    } catch (e) { fail(e); }
  };
  return { input, el: h('div', { class: 'field' }, h('label', {}, label),
    h('div', { class: 'row' }, input, h('button', { class: 'btn', type: 'button', onclick: pick }, icon('folder'), 'Choose')),
    h('p', { class: 'dim' }, hint)) };
}

function filesForm(status) {
  const v = status.minecraft;
  const folder = pathField('Minecraft folder', `The game folder of a launcher where you played ${v}. It needs versions/${v}.`, status.minecraft_dir, 'folder');
  const jar = pathField(`Minecraft ${v} server jar`, status.server_jar ? 'Already saved. Choose one only to replace it.' : 'Needed once. Get it from minecraft.net/download/server, or from downloads.server in your version JSON.', '', 'jar');
  const prepare = () => api.horizon_prepare({ minecraft_dir: folder.input.value.trim(), server_jar: jar.input.value.trim() }).catch(fail);
  return [folder.el, jar.el,
    h('p', { class: 'dim' }, `VortexMC builds Horizon's resources on this computer from your own game files, using Java ${status.java_major}. This takes a few minutes.`),
    h('div', { class: 'row' }, h('button', { class: 'btn btn-primary', type: 'button', onclick: prepare }, status.step === 'ready' ? 'Prepare again' : 'Prepare resources'))];
}

function setupCard(status) {
  if (!status.supported) return noticeCard({ title: 'No Horizon build for this computer', body: 'Horizon publishes builds for Windows x64, Linux x86-64, and macOS.', kind: 'error' });
  const update = async (e) => {
    e.target.disabled = true;
    try {
      const latest = await api.horizon_check_update();
      if (latest.installed) toast.success(`${latest.title} is the current build`);
      else await api.horizon_install();
    } catch (err) { fail(err); }
    e.target.disabled = false;
  };
  const install = h('button', { class: `btn ${status.step === 'install' ? 'btn-primary' : ''}`.trim(), type: 'button', onclick: update }, status.step === 'install' ? 'Install Horizon' : 'Check for a new build');
  const steps = [h('div', { class: 'row between' }, h('div', {}, h('h3', {}, status.step === 'install' ? '1. Install Horizon' : 'Horizon is installed'),
    h('p', { class: 'dim' }, 'Nightly builds from Horizon\'s GitHub releases, checked against their signature.')), install)];
  if (status.step !== 'install') steps.push(h('h3', {}, status.step === 'ready' ? 'Resources are prepared' : '2. Prepare resources'), ...filesForm(status));
  return h('section', { class: 'card stack' }, ...steps);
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
    body.replaceChildren(...[setupCard(status), status.builds.length ? buildsCard(status, reloadSafe) : null, horizonLimits(), server.el].filter(Boolean));
  };
  const reloadSafe = () => load().catch(fail);
  const off = store.select(finishedTasks, () => { if (body.isConnected) reloadSafe(); else off(); });
  host.append(h('section', { class: 'card card-hero' }, h('h2', {}, 'Horizon'),
    h('p', { class: 'dim' }, 'A community rewrite of Minecraft: Java Edition in Rust: a native game with no Java at play time. It is not an official Minecraft product and is not affiliated with Mojang or Microsoft. You need your own copy of Minecraft.'),
    h('div', { class: 'row' }, h('a', { class: 'btn', href: '#/instances' }, 'Instances'))), body);
  await load();
  return () => { off(); serverStop(); };
}
