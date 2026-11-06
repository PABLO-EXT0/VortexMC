// Trash: two tabs. All items (mods, packs, screenshots, instances: the M16b trash) and Worlds (the P10 world trash, its
// own retention and countdowns). `#/trash?tab=worlds` opens the second one (the world trash notifications link there).
import { h } from '../components/dom.js';
import { button, pageHeader } from '../components/ui.js';
import { swapPanel, tabs } from '../components/controls.js';
import { itemsPanel } from './trash/items.js';
import { worldsPanel } from './trash/worlds.js';
import { t as tr } from '../i18n.js';

const TABS = [['items', () => tr('trash.all_items'), itemsPanel], ['worlds', () => tr('instance.worlds'), worldsPanel]];

export default async function mount(host, { query = {} } = {}) {
  let current = TABS.some(([id]) => id === query.tab) ? query.tab : 'items';
  let stop = null;
  const acts = h('div', { class: 'row tight' });
  const panel = h('div', { class: 'stack', id: 'trash-panel' });
  const setActions = (nodes) => acts.replaceChildren(...nodes);
  async function show(dir = 0) {
    stop?.();
    const next = h('div', { class: 'stack' });
    stop = await TABS.find(([id]) => id === current)[2](next, setActions);
    panel.replaceChildren(next);
    if (dir) swapPanel(panel, dir);
  }
  host.append(pageHeader({ title: tr('common.trash'), subtitle: tr('trash.deleted_items_wait_here_then_are'),
    actions: [button({ label: tr('common.settings'), icon: 'settings', variant: 'ghost', href: '#/settings?section=storage' }), acts] }),
  tabs({ name: 'trash', label: tr('trash.sections'), value: current, items: TABS.map(([id, label]) => [id, label()]), panel,
    onChange: (id, dir) => { current = id; history.replaceState(null, '', `#/trash${id === 'items' ? '' : `?tab=${id}`}`); show(dir); } }),
  panel);
  await show();
  return () => stop?.();
}
