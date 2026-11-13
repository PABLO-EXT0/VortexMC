// Leather layout's shell: a 48 px bar across the window and a 208 px labelled rail under it, in place of VortexMC's sidebar and
// top bar (css/layouts/leatherlayout.css). Every page is Crit's (swapPages); Home and Horizon are Leather's own.
import { mountBar } from './bar.js';
import { mountRail } from './rail.js';
import { swapPages } from '../critlayout/index.js';

export function mount({ pages, view, router }) {
  const main = view.parentElement;
  const app = main.parentElement;
  mountBar(app);
  mountRail({ app, main, router });
  const hz = pages.findIndex((r) => r.path === '/horizon');
  pages[hz] = { ...pages[hz], load: () => import('./horizon.js') };      // the Horizon page with the Horizon mods under it
  swapPages(pages, { home: () => import('./home.js') });
}
