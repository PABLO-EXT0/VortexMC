// Settings > Launcher: window behavior and Discord. Every switch saves at once.
import { api, on } from '../../api.js';
import { store } from '../../store.js';
import { adopt } from '../../theme.js';
import { h } from '../../components/dom.js';
import { field, segmented, toggle } from '../../components/controls.js';
import { badge } from '../../components/ui.js';
import { toast } from '../../components/toast.js';

const fail = (e) => toast.error(e.message || String(e));
const DISCORD = {
  off: ['Off', ''], idle: ['Ready: shows while you play', 'info'], connected: ['Showing now', 'ok'],
  unavailable: ['Discord is not running', 'warn'], not_configured: ['Needs an application ID', 'warn'],
};

export function launcherSection() {
  const body = h('div', { class: 'settings-body' });
  const section = h('section', { class: 'card' }, h('h2', { class: 'section-title' }, 'Launcher'), body);
  let integrations = null;

  const save = (patch) => api.set_config({ launcher: patch }).then((c) => { adopt(c); return refresh(); }, fail);

  function draw() {
    const l = store.get().config.launcher;
    const key = document.activeElement?.dataset?.key;
    if (!integrations) { body.replaceChildren(h('div', { class: 'skeleton dialog-sk' })); return; }   // never flash a wrong hint
    const tray = integrations.tray;
    const d = integrations.discord;
    const [label, kind] = DISCORD[d.state] ?? DISCORD.off;
    body.replaceChildren(
      field('Start on', segmented({ name: 'start_on', label: 'Start on', value: l.start_on, onChange: (v) => save({ start_on: v }),
        options: [['last', 'Last page'], ['home', 'Home']] }), 'Last page also brings back the instance, search and filters you had open.'),
      field('Prefetch', toggle({ name: 'prefetch', label: 'Prefetch on hover', checked: l.prefetch, disabled: store.get().config.ui.lite, onChange: (v) => save({ prefetch: v }) }),
        store.get().config.ui.lite ? 'Off while Lite mode is on.' : 'Loads version and update information when you point at an instance or a result, so the page opens faster. Never downloads files.'),
      field('Minimize while playing', toggle({ name: 'minimize_on_launch', label: 'Minimize while playing', checked: l.minimize_on_launch, onChange: (v) => save({ minimize_on_launch: v }) }),
        'Hides the launcher when the game opens and brings it back when you quit or it crashes.'),
      field('Tray icon', toggle({ name: 'tray', label: 'Tray icon', checked: l.tray, disabled: !tray.supported, onChange: (v) => save({ tray: v }) }),
        tray.supported ? 'Adds an icon to the notification area with Open, Play and Quit. If it cannot be created, the launcher minimizes to the taskbar instead.' : 'Available on Windows.'),
      field('Keep running in the tray when closed', toggle({ name: 'close_to_tray', label: 'Keep running in the tray when closed', checked: l.close_to_tray, disabled: !tray.supported || !l.tray, onChange: (v) => save({ close_to_tray: v }) }),
        'The close button hides the window. Quit from the tray menu or the command palette.'),
      field('Discord Rich Presence', h('div', { class: 'integration-state' }, badge(label, kind, { dot: true }),
        toggle({ name: 'discord_rpc', label: 'Discord Rich Presence', checked: l.discord_rpc, disabled: !d.configured, onChange: (v) => save({ discord_rpc: v }) })),
        d.configured ? 'Shows on your Discord profile while a game runs. Talks only to the Discord app on this computer.'
          : 'Needs a Discord application ID in VORTEX_DISCORD_CLIENT_ID (environment, .env or config.local.json). The README has the steps.'),
      field('What it shows', segmented({ name: 'discord_detail', label: 'What Discord shows', value: l.discord_detail, onChange: (v) => save({ discord_detail: v }),
        options: [['minimal', 'Playing Minecraft'], ['full', 'Instance and version']] }),
        'Never sent: your account name, server addresses or file paths.'));
    if (key) body.querySelector(`[data-key="${CSS.escape(key)}"]`)?.focus();
  }

  async function refresh() {
    try { integrations = await api.get_integrations(); } catch (e) {
      fail(e);
      integrations ??= { tray: { supported: false, active: false }, discord: { configured: false, state: 'off', message: '' } };
    }
    draw();
  }

  on('presence', (d) => { if (integrations && section.isConnected) { integrations = { ...integrations, discord: d }; draw(); } });
  draw();
  refresh();
  return section;
}
