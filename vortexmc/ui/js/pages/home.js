import { api } from '../api.js';
import { h } from '../components/dom.js';
import { noticeCard } from '../components/states.js';
import { loadSummaries } from '../components/health.js';
import { instanceCard } from './instances.js';
import { heroCard } from './home/hero.js';
import { statusCard } from './home/status.js';
import { horizonCard } from './home/horizon.js';
import { quickActions } from './home/actions.js';
import { infoCards } from './home/info.js';
import { updateBanner } from './home/update.js';

const RECENT = 6;

export default async function mount(host) {
  const { instances, broken } = await api.list_instances();
  loadSummaries(instances);
  const status = statusCard(instances);
  const hero = instances.find((i) => i.last_played) ?? instances[0];
  const others = instances.filter((i) => i !== hero).slice(0, RECENT);
  host.append(...[
    updateBanner(),
    heroCard(instances),
    h('div', { class: 'home-pair' }, status.el, horizonCard().el),
    quickActions(),
    others.length ? h('section', { class: 'stack', 'aria-label': 'Recent instances' },
      h('div', { class: 'section-head' }, h('h2', { class: 'section-title' }, 'Recent instances'), h('a', { class: 'btn btn-sm btn-ghost', href: '#/instances' }, 'All instances')),
      h('div', { class: 'grid' }, others.map(instanceCard))) : null,
    infoCards(),
    broken.length ? noticeCard({ title: 'Some instance folders could not be read', body: broken.join(', ') }) : null,
  ].filter(Boolean));
  return () => status.stop();
}
