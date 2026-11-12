// Single source of truth for pages. Pages are lazy-loaded so startup stays fast.
import { t } from './i18n.js';
export const ROUTES = [
  { path: '/', alias: ['/home'], id: 'home', label: t('routes.home'), icon: 'house', mi: 'settle', load: () => import('./pages/home.js') },
  { path: '/instances', id: 'instances', label: t('common.instances'), icon: 'box', load: () => import('./pages/instances.js') },
  { path: '/horizon', id: 'horizon', label: t('common.horizon'), icon: 'zap', load: () => import('./pages/horizon.js') },
  { path: '/discover', id: 'discover', label: t('common.discover'), icon: 'compass', load: () => import('./pages/discover.js') },
  { path: '/accounts', id: 'accounts', label: t('routes.accounts'), icon: 'user', load: () => import('./pages/accounts.js') },
  { path: '/instance', id: 'instance', label: t('common.instance'), parent: 'instances', nav: false, load: () => import('./pages/instance.js') },
  { path: '/packs', id: 'packs', label: t('packs.resource_packs'), parent: 'instances', nav: false, load: () => import('./pages/packs.js') },
  { path: '/horizon-project', id: 'horizon-project', label: t('hmods.project'), parent: 'discover', nav: false, load: () => import('./pages/horizon_project.js') },
  { path: '/skin', id: 'skin', label: t('common.skin'), parent: 'accounts', nav: false, load: () => import('./pages/skin.js') },
  { path: '/design', id: 'design', label: t('routes.design_gallery'), parent: 'settings', nav: false, load: () => import('./pages/design.js') },
  { path: '/themelab', id: 'themelab', label: t('lab.title'), parent: 'settings', nav: false, load: () => import('./pages/themelab.js') },
  { path: '/trash', id: 'trash', label: t('common.trash'), icon: 'trash-2', parent: 'settings', nav: false, load: () => import('./pages/trash.js') },
  { path: '/security', id: 'security', label: t('common.security_privacy'), parent: 'settings', nav: false, load: () => import('./pages/security.js') },
  { path: '/settings', id: 'settings', label: t('common.settings'), icon: 'settings', mi: 'turn', load: () => import('./pages/settings.js') },
];

// Saved order first, then pages the saved order does not know yet. Unknown ids are dropped.
export function orderedRoutes(routes, ui) {
  const rank = (r) => { const i = ui.tabs_order.indexOf(r.id); return i < 0 ? ui.tabs_order.length : i; };
  return routes.filter((r) => r.nav !== false).map((r, i) => [r, i]).sort((a, b) => rank(a[0]) - rank(b[0]) || a[1] - b[1]).map(([r]) => r);
}

export const visibleRoutes = (routes, ui) => orderedRoutes(routes, ui).filter((r) => !ui.tabs_hidden.includes(r.id));
