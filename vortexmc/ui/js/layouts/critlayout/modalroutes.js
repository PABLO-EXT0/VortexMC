// Settings and Accounts are modals in Crit: the rail's gear and user icons, and every #/settings and #/accounts link, open VortexMC's own
// page inside a Crit-framed modal over the page that was showing. The route is a trigger only: the address goes back to the page behind.
import { t } from '../../i18n.js';
import { h, icon, critModal, pathNow } from './kit.js';
import { addButton } from './accounts.js';
import { critGroups, ALIAS } from './settings_groups.js';

const MODAL = { '/settings': { size: 'settings', ic: 'settings', title: () => t('common.settings'), page: () => import('../../pages/settings.js') },
  '/accounts': { size: 'md', ic: 'user', title: () => t('routes.accounts'), page: () => import('./accounts.js'), sub: () => t('critlayout.accounts_sub'), actions: () => [addButton()] } };
let behind = '#/';

/** Remember the last page that is not one of these modals (called once from index.js). */
export function trackBehind() {
  const note = () => { if (!MODAL[pathNow()]) behind = location.hash || '#/'; };
  note();
  window.addEventListener('hashchange', note);
}

export default async function mount(host, { query }) {
  const spec = MODAL[pathNow()];
  const back = behind;
  history.replaceState(null, '', back);      // the page behind takes the address back, and is drawn
  window.dispatchEvent(new HashChangeEvent('hashchange'));
  const body = h('div', { class: 'cr-feature page', dataset: { feature: pathNow() === back ? 'modal' : 'modal' } });
  const modal = critModal({ title: spec.title(), face: spec.sub ? null : icon(spec.ic, 24), sub: spec.sub?.() ?? '', actions: spec.actions?.() ?? [], size: spec.size, body, from: document.querySelector(`.cr-rail-item[data-key="${spec.ic === 'user' ? 'accounts' : 'settings'}"]`) });
  const title = document.getElementById('page-title');
  const keep = title.textContent;
  const stop = await (await spec.page()).default(body, { query, modal, groups: critGroups, alias: ALIAS });
  title.textContent = keep;
  modal.el.addEventListener('close', () => { stop?.(); title.textContent = keep; if (location.hash !== back) history.replaceState(null, '', back); });
  return undefined;
}
