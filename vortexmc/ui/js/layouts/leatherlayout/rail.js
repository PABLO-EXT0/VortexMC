// Leather's rail: 208 px, icon and label. Play, Instances, Addons, Servers, Skins, Horizon from the top, Settings at the bottom.
// VortexMC's instance tiles and Accounts item are not drawn (Accounts opens from the account chip; the current instance is picked from the Launch menu).
import { store } from '../../store.js';
import { t } from '../../i18n.js';
import { h, icon, pathNow } from '../critlayout/kit.js';

export function mountRail({ app, main }) {
  const item = (key, label, ic, href, match) => ({ match, el: h('a', { class: 'lr-item', href, dataset: { key } }, icon(ic, 24), h('span', { class: 'lr-label' }, label)) });
  const top = [
    item('home', t('common.play'), 'play', '#/', (p) => p === '/' || p === '/home'),
    item('instances', t('common.instances'), 'layers', '#/instances', (p) => p === '/instances' || p === '/instance' || p === '/packs'),
    item('addons', t('critlayout.addons'), 'sliders-horizontal', '#/discover', (p) => p === '/discover' || p === '/horizon-project'),
    item('servers', t('critlayout.servers'), 'users', '#/servers', (p) => p === '/servers'),
    item('skins', t('skinlib.skins'), 'shirt', '#/skin', (p) => p === '/skin'),
    item('horizon', t('common.horizon'), 'zap', '#/horizon', (p) => p === '/horizon'),
  ];
  const settings = item('settings', t('common.settings'), 'settings', '#/settings', (p) => ['/settings', '/security', '/trash', '/design', '/themelab'].includes(p));
  const skins = top[4].el;
  const aim = () => { const id = store.get().accounts.active; skins.href = id ? `#/skin?id=${encodeURIComponent(id)}` : '#/skin'; };   // Skins opens for the active profile
  store.select((s) => s.accounts, aim);
  aim();
  const rail = h('nav', { class: 'lr-rail', 'aria-label': t('shell.main_nav') }, h('div', { class: 'lr-group' }, ...top.map((i) => i.el)), h('span', { class: 'cr-spacer' }), settings.el);
  app.insertBefore(rail, main);
  const sync = () => { const p = pathNow(); for (const i of [...top, settings]) i.el.setAttribute('aria-current', i.match(p) ? 'page' : 'false'); };
  window.addEventListener('hashchange', sync);
  sync();
  return { sync };
}
