// One instance: a plate that says what it is and how to play it, then one tab per thing you do with it. Tabs are built the
// first time they open and stay in the page, hidden, so a running task in one keeps its state while you look at another.
import { api } from '../api.js';
import { store } from '../store.js';
import { h } from '../components/dom.js';
import { emptyState } from '../components/states.js';
import { swapPanel, tabs } from '../components/controls.js';
import { issuesCard } from './instance/issues.js';
import { instancePlate } from './instance/header.js';
import { tabDefs } from './instance/views.js';
import { t } from '../i18n.js';

const FOCUS_TAB = { console: 'console', issues: 'health' };   // links from Home and from notifications

// A layout adds its own cards to a tab as the tab is built (never after it is on screen, which made content jump):
// instanceHooks.settings(el, ctx) runs once, on the Settings view's element, before it is shown.
export const instanceHooks = { settings: null };

export default async function mount(host, { query }) {
  let instance;
  try {
    instance = await api.get_instance(query.id ?? '');
  } catch (e) {
    host.append(emptyState({ iconName: 'box', tone: 'danger', title: t('instance.instance_not_found'), body: e.message, action: h('a', { class: 'btn btn-primary', href: '#/instances' }, t('instance.all_instances')) }));
    return undefined;
  }
  const isHorizon = instance.type === 'horizon';
  const defs = tabDefs(isHorizon);
  const built = new Map();
  const plate = instancePlate(instance);
  const panel = h('div', { id: 'instance-tab-panel', class: 'inst-panel' });

  // A fix can change settings, Java or the loader: re-read the instance and redraw what shows them.
  const refresh = async () => {
    try { Object.assign(instance, await api.get_instance(instance.id)); } catch { return; }
    plate.draw();
    for (const view of built.values()) view.refresh?.();
  };
  const ctx = { instance, isHorizon, plate, refresh, hooks: instanceHooks, redraw: () => { plate.draw(); built.get('overview')?.refresh?.(); }, open: (id) => bar.querySelector(`[data-key="instance-${id}"]`)?.click() };
  ctx.issues = issuesCard(instance, { onChanged: refresh, onReport: (r) => {
    store.set((s) => ({ health: { ...s.health, [instance.id]: r.summary } }));   // the plate, the chip and Play read this
    const blocking = r.findings.filter((f) => f.severity !== 'blue').length;
    bar.setCount('health', r.findings.length, { alert: blocking > 0 });
  } });

  function show(id) {
    let view = built.get(id);
    if (!view) {
      view = defs.find(([key]) => key === id)[2](ctx);
      view.el.dataset.view = id;
      built.set(id, view);
      panel.append(view.el);
    }
    for (const [key, other] of built) other.el.hidden = key !== id;
    view.onShow?.();
  }
  const wanted = FOCUS_TAB[query.focus] ?? query.tab;
  const start = defs.some(([id]) => id === wanted) ? wanted : 'overview';
  const bar = tabs({ name: 'instance', label: t('instance.sections'), items: defs.map(([id, label]) => [id, label]), value: start, panel,
    onChange: (id, dir) => {
      history.replaceState(null, '', `#/instance?id=${encodeURIComponent(instance.id)}&tab=${id}`);   // no hashchange: the page stays
      show(id);
      swapPanel(panel, dir);
      const view = document.getElementById('view');
      const line = plate.el.offsetTop + plate.el.offsetHeight;
      if (view.scrollTop > line) view.scrollTop = line;   // the tab bar stays stuck where it was; the new tab starts at its top
    } });
  bar.classList.add('inst-tabs');
  host.append(plate.el, bar, panel);
  show(start);
  return () => { plate.stop(); ctx.issues.stop(); for (const view of built.values()) view.stop?.(); };
}
