// Crit layout's shell: Crit's 80 px rail and 62 px header around the router's outlet, in place of VortexMC's sidebar and top
// bar (css/layouts/critlayout.css hides those; their tools are moved into the header, not rebuilt). Falls back to VortexMC's
// own shell if this throws (app.js).
import { mountHeader } from './header.js';
import { mountRail } from './rail.js';
import modalRoute, { trackBehind } from './modalroutes.js';
import { t } from '../../i18n.js';

export function mount({ pages, view, router }) {
  const main = view.parentElement;
  mountHeader(main);
  mountRail({ app: main.parentElement, main, router });
  swapPages(pages);
}

/** The pages Crit draws itself, swapped into the router's copy. The Leather layout reuses all of them (its own Home and Servers aside). */
export function swapPages(pages, { home = () => import('./home.js'), servers = () => import('./servers.js') } = {}) {
  // Crit's Home in place of VortexMC's arrangement (the pieces are VortexMC's own).
  const at = pages.findIndex((r) => r.path === '/');
  pages[at] = { ...pages[at], load: home };
  pages[pages.findIndex((r) => r.path === '/discover')] = { ...pages.find((r) => r.path === '/discover'), label: t('critlayout.addons'), load: () => import('./addons.js') };   // Crit titles the page "Addons"
  pages.push({ path: '/servers', id: 'servers', label: t('critlayout.servers'), nav: false, load: servers });   // Crit's Servers; Horizon keeps its own page and rail item
  trackBehind();
  for (const path of ['/settings', '/accounts']) { const i = pages.findIndex((r) => r.path === path); pages[i] = { ...pages[i], load: async () => ({ default: modalRoute }) }; }      // already loaded with the shell: opening Settings fetches no extra chunk first
  const skin = pages.findIndex((r) => r.path === '/skin');
  pages[skin] = { ...pages[skin], label: t('skinlib.skins'), load: () => import('./skins.js') };
  const list = pages.findIndex((r) => r.path === '/instances');
  pages[list] = { ...pages[list], load: () => import('./instances.js') };
}
