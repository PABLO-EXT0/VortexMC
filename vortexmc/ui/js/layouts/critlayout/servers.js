// Crit's Servers page: a title, New, and a dashed empty card, over VortexMC's Horizon dedicated server (pages/horizon/server.js).
// Crit hosts Vanilla/Paper/Fabric servers; VortexMC has no backend for those, so New sets up the one server it has.
import { api } from '../../api.js';
import { h, icon, button } from './kit.js';
import { serverCard } from '../../pages/horizon/server.js';
import { t } from '../../i18n.js';

export default async function mount(host) {
  const status = await api.horizon_status();
  const srv = await api.horizon_server_status().catch(() => ({ available: false }));
  const card = serverCard(status);
  const ready = status.step === 'ready' && srv.available;
  let open = ready && srv.configured;      // a configured server is shown; otherwise New reveals its setup
  const body = h('div', { class: 'cr-servers' });
  const fresh = button({ label: t('critlayout.new'), ic: 'plus', kind: 'primary', onclick: () => { if (!ready) { location.hash = '#/horizon'; return; } open = true; draw(); } });
  const draw = () => {
    fresh.hidden = open;
    body.replaceChildren(open ? card.el : h('div', { class: 'cr-empty' }, icon('server', 32), h('p', {}, t('critlayout.no_servers'))));
  };
  draw();
  host.append(h('div', { class: 'cr-page' },
    h('div', { class: 'cr-phead' }, h('div', {}, h('h2', { class: 'cr-title' }, t('critlayout.servers')), h('p', { class: 'cr-sub' }, t('critlayout.servers_sub'))), fresh), body));
  return () => card.stop();
}
