// The Horizon dedicated server card. The server runs on its own, so it survives closing VortexMC.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { field, toggle } from '../../components/controls.js';
import { toast } from '../../components/toast.js';

const fail = (e) => toast.error(e.message || String(e));
const POLL_MS = 4000;

function setupForm(redraw) {
  let eula = false;
  let offline = false;
  const world = h('input', { class: 'input', type: 'text', value: 'world', maxlength: 48, 'aria-label': 'World name' });
  const port = h('input', { class: 'input short', type: 'number', value: 25565, min: 1, max: 65535, 'aria-label': 'Port' });
  const go = async () => {
    try {
      await api.horizon_server_setup({ eula, world: world.value.trim(), port: Number(port.value), offline });
      redraw();
    } catch (e) { fail(e); }
  };
  return [h('div', { class: 'settings-body' },
    field('World', world), field('Port', port),
    field('Offline mode', toggle({ name: 'server-offline', label: 'Offline mode', checked: offline, onChange: (v) => { offline = v; } }), 'Lets players join without Microsoft sign-in, including VortexMC offline profiles. Anyone can then join under any name, so use a whitelist.'),
    field('Minecraft EULA', toggle({ name: 'server-eula', label: 'I agree to the Minecraft EULA', checked: eula, onChange: (v) => { eula = v; } }), 'I agree to the Minecraft EULA at aka.ms/MinecraftEULA.')),
  h('div', { class: 'row' }, h('button', { class: 'btn btn-primary', type: 'button', onclick: go }, 'Set up server'))];
}

export function serverCard(status) {
  const body = h('div', { class: 'stack' }, h('p', { class: 'dim' }, status.step === 'ready' ? '' : 'Prepare Horizon\'s resources first.'));
  const el = h('section', { class: 'card' }, h('h2', { class: 'section-title' }, 'Dedicated server'), body);
  let timer = null;
  const log = h('pre', { class: 'log' });
  const pollLogs = async () => {
    try { log.textContent = (await api.horizon_server_logs()).join('\n'); log.scrollTop = log.scrollHeight; } catch { /* the next poll retries */ }
  };
  const run = (action) => () => action().catch(fail);
  const draw = async () => {
    clearInterval(timer);
    timer = null;
    let s;
    try { s = await api.horizon_server_status(); } catch (e) { fail(e); return; }
    if (!s.available) return;
    if (!s.configured) { body.replaceChildren(...setupForm(draw)); return; }
    const up = s.phase === 'running';
    const input = h('input', { class: 'input wide', type: 'text', placeholder: 'Console command, for example list', 'aria-label': 'Console command',
      onkeydown: async (e) => {
        if (e.key !== 'Enter' || !e.target.value.trim()) return;
        try { await api.horizon_server_command(e.target.value); e.target.value = ''; pollLogs(); } catch (err) { fail(err); }
      } });
    body.replaceChildren(
      h('div', { class: 'row between' },
        h('span', { class: `badge${up ? ' badge-ok' : ''}` }, up ? `Running${s.tps != null ? ` · ${s.tps} TPS` : ''}` : s.phase),
        h('div', { class: 'row' },
          h('button', { class: 'btn', type: 'button', onclick: run(() => api.horizon_server_start()) }, 'Start'),
          h('button', { class: 'btn', type: 'button', onclick: run(() => api.horizon_server_stop()) }, 'Stop'),
          h('button', { class: 'btn btn-ghost', type: 'button', onclick: draw }, 'Refresh'))),
      log, input);
    pollLogs();
    if (up) timer = setInterval(pollLogs, POLL_MS);
  };
  const off = store.select((st) => Object.values(st.tasks).filter((t) => t.name.endsWith('Horizon server') && t.finished).length, draw);
  if (status.step === 'ready') draw();
  return { el, stop: () => { off(); clearInterval(timer); } };
}
