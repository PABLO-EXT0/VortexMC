// Single source of truth for pages. Pages are lazy-loaded so startup stays fast.
export const ROUTES = [
  { path: '/', id: 'home', label: 'Home', icon: 'home', load: () => import('./pages/home.js') },
  { path: '/instances', id: 'instances', label: 'Instances', icon: 'box', load: () => import('./pages/instances.js') },
  { path: '/discover', id: 'discover', label: 'Discover', icon: 'compass', load: () => import('./pages/discover.js') },
  { path: '/accounts', id: 'accounts', label: 'Accounts', icon: 'user', load: () => import('./pages/accounts.js') },
  { path: '/settings', id: 'settings', label: 'Settings', icon: 'sliders', load: () => import('./pages/settings.js') },
];
