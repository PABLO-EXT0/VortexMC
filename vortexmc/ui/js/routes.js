// Single source of truth for pages. Pages are lazy-loaded so startup stays fast.
export const ROUTES = [
  { path: '/', id: 'home', label: 'Home', icon: 'house', load: () => import('./pages/home.js') },
  { path: '/instances', id: 'instances', label: 'Instances', icon: 'box', load: () => import('./pages/instances.js') },
  { path: '/horizon', id: 'horizon', label: 'Horizon', icon: 'zap', load: () => import('./pages/horizon.js') },
  { path: '/discover', id: 'discover', label: 'Discover', icon: 'compass', load: () => import('./pages/discover.js') },
  { path: '/accounts', id: 'accounts', label: 'Accounts', icon: 'user', load: () => import('./pages/accounts.js') },
  { path: '/instance', id: 'instance', label: 'Instance', parent: 'instances', nav: false, load: () => import('./pages/instance.js') },
  { path: '/skin', id: 'skin', label: 'Skin', parent: 'accounts', nav: false, load: () => import('./pages/skin.js') },
  { path: '/design', id: 'design', label: 'Design gallery', parent: 'settings', nav: false, load: () => import('./pages/design.js') },
  { path: '/trash', id: 'trash', label: 'Trash', icon: 'trash-2', parent: 'settings', nav: false, load: () => import('./pages/trash.js') },
  { path: '/settings', id: 'settings', label: 'Settings', icon: 'sliders-horizontal', load: () => import('./pages/settings.js') },
];

// Saved order first, then pages the saved order does not know yet. Unknown ids are dropped.
export function orderedRoutes(routes, ui) {
  const rank = (r) => { const i = ui.tabs_order.indexOf(r.id); return i < 0 ? ui.tabs_order.length : i; };
  return routes.filter((r) => r.nav !== false).map((r, i) => [r, i]).sort((a, b) => rank(a[0]) - rank(b[0]) || a[1] - b[1]).map(([r]) => r);
}

export const visibleRoutes = (routes, ui) => orderedRoutes(routes, ui).filter((r) => !ui.tabs_hidden.includes(r.id));
