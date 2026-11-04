// Design gallery: every token and component in every theme. A hidden page (Settings links to it).
import { h } from '../components/dom.js';
import { pageHeader } from '../components/ui.js';
import { segmented, tabs } from '../components/controls.js';
import { BASES } from '../presets.js';
import { currentUi, preview } from '../theme.js';

const TABS = [
  ['foundations', 'Foundations', () => import('./design/foundations.js')],
  ['controls', 'Controls', () => import('./design/controls.js')],
  ['feedback', 'Feedback and data', () => import('./design/feedback.js')],
  ['motion', 'Motion', () => import('./design/motion.js')],
];

export default async function mount(host, { query }) {
  const ui = currentUi();
  const before = { theme: ui.theme, colors: ui.colors };
  let current = TABS.some(([id]) => id === query.tab) ? query.tab : 'foundations';
  const body = h('div', { class: 'stack-lg' });

  async function draw() {
    const loader = TABS.find(([id]) => id === current)[2];
    const mod = await loader();
    body.replaceChildren(...mod.default());
  }

  // Previews a theme without saving it; leaving the page puts the saved one back.
  const themes = segmented({ name: 'gx-theme', label: 'Preview theme', value: ui.theme, options: BASES.map((b) => [b.id, b.name]),
    onChange: (theme) => { preview({ theme, colors: {} }); draw(); } });

  host.append(
    pageHeader({ title: 'Every token and component', subtitle: 'With every state. Switch themes to check contrast.', actions: [themes] }),
    tabs({ name: 'gx-page', label: 'Gallery sections', value: current, items: TABS.map(([id, text]) => [id, text]), onChange: (id) => { current = id; draw(); } }),
    body);
  await draw();
  return () => preview(before);
}
