// Design gallery: every token and component in every theme. A hidden page (Settings links to it).
import { h } from '../components/dom.js';
import { pageHeader } from '../components/ui.js';
import { segmented, tabs } from '../components/controls.js';
import { BASES } from '../presets.js';
import { currentUi, preview } from '../theme.js';
import { t } from '../i18n.js';

const TABS = [
  ['foundations', t('design.foundations'), () => import('./design/foundations.js')],
  ['controls', t('design.controls'), () => import('./design/controls.js')],
  ['feedback', t('design.feedback_and_data'), () => import('./design/feedback.js')],
  ['motion', t('design.motion'), () => import('./design/motion.js')],
];

export default async function mount(host, { query }) {
  const ui = currentUi();
  const before = { theme: ui.theme, colors: ui.colors };
  let current = TABS.some(([id]) => id === query.tab) ? query.tab : 'foundations';
  const body = h('div', { class: 'stack-lg', id: 'gx-panel' });

  async function draw() {
    const loader = TABS.find(([id]) => id === current)[2];
    const mod = await loader();
    body.replaceChildren(...mod.default());
  }

  // Previews a theme without saving it; leaving the page puts the saved one back.
  const themes = segmented({ name: 'gx-theme', label: t('design.preview_theme'), value: ui.theme, options: BASES.map((b) => [b.id, b.name]),
    onChange: (theme) => { preview({ theme, colors: {} }); draw(); } });

  host.append(
    pageHeader({ title: t('design.every_token_and_component'), subtitle: t('design.with_every_state_switch_themes_to'), actions: [themes] }),
    tabs({ name: 'gx-page', label: t('design.gallery_sections'), value: current, items: TABS.map(([id, text]) => [id, text]), panel: body, onChange: (id) => { current = id; draw(); } }),
    body);
  await draw();
  return () => preview(before);
}
