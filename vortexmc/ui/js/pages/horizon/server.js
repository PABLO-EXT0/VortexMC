// The Horizon dedicated server card. The server runs on its own, so it survives closing VortexMC.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { field, numberStepper, toggle } from '../../components/controls.js';
import { icon } from '../../components/icons.js';
import { badge, button, iconButton } from '../../components/ui.js';
import { emptyState } from '../../components/states.js';
import { toast } from '../../components/toast.js';
import { t as tr } from '../../i18n.js';

const fail = (e) => toast.error(e.message || String(e));
const POLL_MS = 4000;

function setupForm(redraw) {
  let eula = false;
  let offline = false;
  const world = h('input', { class: 'input', type: 'text', value: 'world', maxlength: 48, 'aria-label': tr('horizon_server.world_name') });
  let portValue = 25565;
  const port = numberStepper({ name: 'server-port', label: tr('horizon_server.port'), min: 1, max: 65535, value: portValue, onChange: (v) => { portValue = v; } });
  const go = async () => {
    try {
      await api.horizon_server_setup({ eula, world: world.value.trim(), port: portValue, offline });
      redraw();
    } catch (e) { fail(e); }
  };
  return [h('div', { class: 'settings-body' },
    field(tr('common.world'), world), field(tr('horizon_server.port'), port),
    field(tr('horizon_server.offline_mode'), toggle({ name: 'server-offline', label: tr('horizon_server.offline_mode'), checked: offline, onChange: (v) => { offline = v; } }), tr('horizon_server.lets_players_join_without_microsoft_sign')),
    field(tr('horizon_server.minecraft_eula'), toggle({ name: 'server-eula', label: tr('horizon_server.i_agree_to_the_minecraft_eula'), checked: eula, onChange: (v) => { eula = v; } }), tr('horizon_server.i_agree_to_the_minecraft_eula_2'))),
  h('div', { class: 'row' }, button({ label: tr('horizon_server.set_up_server'), variant: 'primary', onclick: go }))];
}

export function serverCard(status) {
  const body = h('div', { class: 'stack' }, status.step === 'ready' ? null : emptyState({ flat: true, iconName: 'server', title: tr('horizon_server.dedicated_server'), body: tr('horizon_server.prepare_horizon_s_resources_first') }));
  const el = h('section', { class: 'card stack srv-host' }, body);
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
    const input = h('input', { class: 'input wide', type: 'text', placeholder: tr('horizon_server.console_command_for_example_list'), 'aria-label': tr('horizon_server.console_command'),
      onkeydown: async (e) => {
        if (e.key !== 'Enter' || !e.target.value.trim()) return;
        try { await api.horizon_server_command(e.target.value); e.target.value = ''; pollLogs(); } catch (err) { fail(err); }
      } });
    body.replaceChildren(
      h('div', { class: 'row between srv-host-head' },
        badge(up ? (s.tps != null ? tr('horizon.running_tps', { tps: s.tps }) : tr('common.running')) : s.phase, up ? 'ok' : '', { live: up, dot: true }),
        h('div', { class: 'row tight' },
          up ? button({ label: tr('common.stop'), icon: 'square', onclick: run(() => api.horizon_server_stop()) }) : button({ label: tr('horizon_server.start'), icon: 'play', variant: 'primary', onclick: run(() => api.horizon_server_start()) }),
          iconButton({ icon: 'refresh-cw', label: tr('horizon_server.refresh'), tip: true, onclick: draw }))),
      log, h('div', { class: 'srv-cmd' }, icon('terminal'), input));
    pollLogs();
    if (up) timer = setInterval(pollLogs, POLL_MS);
  };
  const off = store.select((st) => Object.values(st.tasks).filter((t) => t.name.endsWith('Horizon server') && t.finished).length, draw);   // i18n-ok: backend task name, not shown
  if (status.step === 'ready') draw();
  return { el, stop: () => { off(); clearInterval(timer); } };
}
