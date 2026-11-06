// Design gallery (#/design, linked from Settings > About): every token and component, every state, in any theme.
// Switching the theme here previews it without saving; leaving the page puts the saved look back.
import { h } from '../components/dom.js';
import { pageHeader } from '../components/ui.js';
import { select, swapPanel, tabs } from '../components/controls.js';
import { BASES } from '../presets.js';
import { currentUi, preview } from '../theme.js';
import { t } from '../i18n.js';

const TABS = [
  ['foundations', t('design.foundations'), () => import('./design/foundations.js')],
  ['controls', t('design.controls'), () => import('./design/controls.js')],
  ['menus', t('gx.tab_menus'), () => import('./design/menus.js')],
  ['overlays', t('gx.tab_overlays'), () => import('./design/overlays.js')],
  ['feedback', t('gx.tab_feedback'), () => import('./design/feedback.js')],
  ['data', t('gx.tab_data'), () => import('./design/data.js')],
  ['motion', t('design.motion'), () => import('./design/motion.js')],
  ['alive', t('gx.tab_alive'), () => import('./design/alive.js')],
  ['shell', t('gx.tab_shell'), () => import('./design/shell.js')],
  ['home', t('gx.tab_home'), () => import('./design/home.js')],
  ['instances', t('common.instances'), () => import('./design/instances.js')],
  ['content', t('gx.tab_content'), () => import('./design/content.js')],
  ['accounts', t('routes.accounts'), () => import('./design/accounts.js')],
  ['system', t('gx.tab_system'), () => import('./design/system.js')],
];
const SURFACES = () => [['auto', t('gx.surface_auto')], ['solid', t('gx.surface_solid')], ['frosted', t('gx.surface_frosted')], ['glass', t('gx.surface_glass')]];

export default async function mount(host, { query }) {
  const ui = currentUi();
  const before = { theme: ui.theme, colors: ui.colors, surface_style: ui.surface_style, ambient_particles: ui.ambient_particles };
  let current = TABS.some(([id]) => id === query.tab) ? query.tab : 'foundations';
  let look = { theme: ui.theme, surface_style: ui.surface_style || 'auto' };
  const body = h('div', { class: 'stack-lg', id: 'gx-panel' });

  async function draw(dir = 0) {
    const mod = await TABS.find(([id]) => id === current)[2]();
    body.replaceChildren(...mod.default());
    if (dir) swapPanel(body, dir);
  }
  const apply = (patch) => { look = { ...look, ...patch }; preview({ ...look, colors: {} }); draw(); };

  const themes = select({ name: 'gx-theme', label: t('design.preview_theme'), value: ui.theme, options: BASES.map((b) => [b.id, b.name]), onChange: (theme) => apply({ theme }) });
  const surface = select({ name: 'gx-surface', label: t('gx.surface'), value: look.surface_style, options: SURFACES(), onChange: (surface_style) => apply({ surface_style }) });
  host.append(
    pageHeader({ title: t('design.every_token_and_component'), subtitle: t('design.with_every_state_switch_themes_to'), actions: [h('div', { class: 'gx-look' }, themes, surface)] }),
    tabs({ name: 'gx-page', label: t('design.gallery_sections'), value: current, items: TABS.map(([id, text]) => [id, text]), panel: body,
      onChange: (id, dir) => { current = id; history.replaceState(null, '', `#/design?tab=${id}`); draw(dir); } }),
    body);
  await draw();
  return () => preview(before);
}
