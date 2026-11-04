// What the command palette can do. Items are plain data; `run` is called after the palette closes.
import { api } from '../api.js';
import { store } from '../store.js';
import { adopt } from '../theme.js';
import { launch, isActive, gameState, instanceLabel } from './play.js';
import { toast } from './toast.js';

const fail = (e) => toast.error(e.message || String(e));
const DARK = new Set(['dark', 'amoled', 'glass-dark']);

export function pageItems(routes, ui) {
  const hidden = new Set(ui.tabs_hidden);
  return routes.filter((r) => r.nav !== false).map((r) => ({
    id: `go:${r.id}`, group: 'Go to', label: r.label, icon: r.icon, hint: hidden.has(r.id) ? 'Hidden tab' : '',
    run: () => { location.hash = '#' + r.path; } }));
}

export function instanceItems(list) {
  const out = [];
  for (const i of list) {
    const active = isActive(gameState(i));
    out.push({ id: `play:${i.id}`, group: 'Instances', label: `${active ? 'Stop' : 'Play'} ${i.name}`, icon: active ? 'square' : 'play',
      hint: instanceLabel(i), keywords: `launch start ${active ? 'stop kill' : ''} ${i.name}`,
      run: () => (active ? api.stop_instance(i.id).catch(fail) : launch(i.id)) });
    out.push({ id: `open:${i.id}`, group: 'Instances', label: `Open ${i.name}`, icon: 'box', hint: 'Settings, mods, worlds',
      keywords: `instance manage ${i.name}`, run: () => { location.hash = `#/instance?id=${encodeURIComponent(i.id)}`; } });
  }
  return out;
}

export function actionItems({ showShortcuts }) {
  const ui = store.get().config.ui;
  const light = DARK.has(ui.theme);
  return [
    { id: 'act:new', group: 'Actions', label: 'New instance', icon: 'plus', keywords: 'create add', run: () => import('../pages/instances/new.js').then((m) => m.newInstanceDialog()) },
    { id: 'act:trash', group: 'Actions', label: 'Open the trash', icon: 'trash-2', keywords: 'restore deleted recover undo', run: () => { location.hash = '#/trash'; } },
    { id: 'act:discover', group: 'Actions', label: 'Find mods and modpacks', icon: 'search', keywords: 'discover modrinth curseforge download', run: () => { location.hash = '#/discover'; } },
    { id: 'act:theme', group: 'Actions', label: light ? 'Switch to the light theme' : 'Switch to the dark theme', icon: 'palette', keywords: 'appearance mode',
      run: () => api.set_config({ ui: { theme: light ? 'light' : 'dark' } }).then(adopt).catch(fail) },
    { id: 'act:update', group: 'Actions', label: 'Check for updates', icon: 'refresh-cw', keywords: 'upgrade version',
      run: () => api.check_for_updates().then((s) => {
        if (s.state === 'available') toast.info(`VortexMC ${s.latest} is available`, { label: 'View', onclick: () => { location.hash = '#/settings'; } });
        else toast.info(s.state === 'current' ? 'VortexMC is up to date' : s.message || 'Updates are not set up in this copy');
      }).catch(fail) },
    { id: 'act:data', group: 'Actions', label: 'Open the data folder', icon: 'folder', keywords: 'files directory', run: () => api.open_folder('data').catch(fail) },
    { id: 'act:logs', group: 'Actions', label: 'Open the logs folder', icon: 'folder', keywords: 'debug diagnostics', run: () => api.open_folder('logs').catch(fail) },
    { id: 'act:keys', group: 'Actions', label: 'Keyboard shortcuts', icon: 'circle-help', keywords: 'keys hotkeys help', run: showShortcuts },
    { id: 'act:quit', group: 'Actions', label: 'Quit VortexMC', icon: 'x', keywords: 'exit close', run: () => api.quit_app().catch(fail) },
  ];
}
