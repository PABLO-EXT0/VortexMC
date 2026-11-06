// Gallery: an instance in every state, both views, and the states of a tab. Static and inert, so nothing launches.
import { h } from '../../components/dom.js';
import { statusBadge, statusOf } from '../../components/instance_status.js';
import { skyline } from '../../components/skyline.js';
import { emptyState, inlineError, skeletonRows } from '../../components/states.js';
import { progressBar, setProgress } from '../../components/ui.js';
import { instanceCard } from '../instances/card.js';
import { liveGlow } from '../../motion.js';
import { t } from '../../i18n.js';

const section = (title, ...body) => h('section', { class: 'card stack' }, h('h2', { class: 'section-title' }, title), body);
const SAMPLE = { id: 'gx-sample', name: 'Create: Above and Beyond', type: 'vanilla', mc_version: '1.20.1', loader: 'forge', loader_version: '47.3.0', playtime_s: 412000 };   // i18n-ok: sample data
const STATES = [{ state: 'idle' }, { state: 'preparing' }, { state: 'running' }, { updating: true }, { worst: 'amber' }, { worst: 'red' }, { state: 'crashed' }];

function card(spec, n) {
  const c = instanceCard({ ...SAMPLE, id: `gx-${n}` });
  const [id, kind, label] = statusOf({ state: 'idle', ...spec });
  c.el.inert = true;
  c.el.removeAttribute('data-tilt');
  c.el.dataset.status = id;
  c.el.querySelector('.inst-chip').replaceChildren(statusBadge({ id, kind, label }));
  const bar = c.el.querySelector('.inst-progress');
  if (id === 'preparing' || id === 'updating') { bar.hidden = false; setProgress(bar, 0.42); }
  if (id === 'running') c.el.append(liveGlow());
  return c.el;
}

export default function () {
  return [
    section(t('gx_inst.cards'), h('div', { class: 'inst-grid', dataset: { view: 'grid' } }, STATES.map(card))),
    section(t('gx_inst.rows'), h('div', { class: 'inst-grid', dataset: { view: 'list' } }, STATES.slice(0, 3).map((s, n) => card(s, n + 10)))),
    section(t('gx_inst.skylines'), h('div', { class: 'gx-skies' }, ['alpha', 'beta', 'gamma', 'delta'].map((id) => skyline(id)))),
    section(t('gx_inst.tab_states'), h('div', { class: 'stack' }, skeletonRows(2), progressBar(null),
      inlineError({ message: t('gx_inst.error_sample') }, () => {}), inlineError({ code: 'offline', message: t('gx_inst.offline_sample') }, () => {}),
      emptyState({ iconName: 'globe', title: t('instance_worlds.no_worlds_title'), body: t('instance_worlds.no_worlds_yet_worlds_you_create') }))),
  ];
}
