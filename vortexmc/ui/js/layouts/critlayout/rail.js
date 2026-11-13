// Crit's rail: 80 px wide, icons only. The brand mark, five pages, the instances (the current one ringed), then Accounts
// and Settings at the bottom. VortexMC's own sidebar is hidden by css/layouts/critlayout.css.
import { api, on } from '../../api.js';
import { store } from '../../store.js';
import { t } from '../../i18n.js';
import { h, icon, pathNow, instanceFace, sideTip } from './kit.js';
import { currentOf, setPick } from './current.js';

// On Home the scene switches instance where it stands; without a scene (Lite) Home is drawn again.
function pickOnHome(id, router) {
  const scene = document.querySelector('.scene');
  if (scene) scene.dispatchEvent(new CustomEvent('vx-pick', { detail: id })); else router.reload();
}

const SHOWN = 8;   // Crit lists every instance; VortexMC keeps the rest on the Instances page

// A rail item: a link (href) or a button (onclick). `match(path)` says when it is the selected page.
function item({ key, label, ic, face, href, onclick, match }) {
  const el = sideTip(h(href ? 'a' : 'button', { class: 'cr-rail-item', href: href ?? null, type: href ? null : 'button', 'aria-label': label, dataset: { key }, onclick: onclick ?? null }, face ?? icon(ic, 22)), label);
  return { el, match };
}

export function mountRail({ app, main, router }) {
  const fixed = [
    item({ key: 'home', label: t('routes.home'), ic: 'house', href: '#/', match: (p) => p === '/' || p === '/home' }),
    item({ key: 'instances', label: t('common.instances'), ic: 'box', href: '#/instances', match: (p) => p === '/instances' || p === '/instance' || p === '/packs' }),
    item({ key: 'addons', label: t('critlayout.addons'), ic: 'puzzle', href: '#/discover', match: (p) => p === '/discover' || p === '/horizon-project' }),
    item({ key: 'skins', label: t('common.skin'), ic: 'shirt', href: '#/skin', match: (p) => p === '/skin' }),
    item({ key: 'servers', label: t('critlayout.servers'), ic: 'server', href: '#/servers', match: (p) => p === '/servers' }),
    item({ key: 'horizon', label: t('common.horizon'), ic: 'zap', href: '#/horizon', match: (p) => p === '/horizon' }),
  ];
  const foot = [
    item({ key: 'accounts', label: t('routes.accounts'), ic: 'user', href: '#/accounts', match: (p) => p === '/accounts' }),
    item({ key: 'settings', label: t('common.settings'), ic: 'settings', href: '#/settings', match: (p) => ['/settings', '/security', '/trash', '/design', '/themelab'].includes(p) }),
  ];
  // Skins opens for the active profile, offline or not: a profile id in the link, none when there is no profile yet.
  const skinsLink = fixed.find((x) => x.el.dataset.key === 'skins').el;
  const aim = () => { const id = store.get().accounts.active; skinsLink.href = id ? `#/skin?id=${encodeURIComponent(id)}` : '#/skin'; };
  store.select((s) => s.accounts, aim);
  aim();
  const instances = h('div', { class: 'cr-rail-instances', role: 'group', 'aria-label': t('common.instances') });
  const brand = h('a', { class: 'cr-brand', href: '#/', 'aria-label': t('routes.home') }, h('span', { class: 'cr-brand-mark' }, h('span', { class: 'brand-mark' })));
  const rail = h('nav', { class: 'cr-rail', 'aria-label': t('shell.main_nav') },
    brand, h('div', { class: 'cr-rail-group' }, ...fixed.map((i) => i.el)), h('span', { class: 'cr-rail-rule' }), instances,
    h('span', { class: 'cr-spacer' }), h('span', { class: 'cr-rail-rule' }), h('div', { class: 'cr-rail-group' }, ...foot.map((i) => i.el)));
  app.insertBefore(rail, main);

  let list = [];
  let drawn = '';
  const sync = () => {
    const p = pathNow();
    for (const i of [...fixed, ...foot]) i.el.setAttribute('aria-current', i.match(p) ? 'page' : 'false');
    const cur = currentOf(list)?.id;
    for (const b of instances.children) b.classList.toggle('is-current', b.dataset.id === cur);
  };
  async function draw() {
    ({ instances: list } = await api.list_instances().catch(() => ({ instances: [] })));
    const sig = list.slice(0, SHOWN).map((i) => `${i.id}\u0000${i.name}\u0000${i.icon ?? ''}\u0000${i.icon_data?.length ?? ''}`).join('\u0001');
    if (sig !== drawn) {   // the same rail is not rebuilt on every page change or game event: it flashed
      drawn = sig;
      instances.replaceChildren(...list.slice(0, SHOWN).map((i) => {
        const b = item({ key: `instance-${i.id}`, label: i.name, face: instanceFace(i, 22), onclick: () => { setPick(i.id); sync(); if (pathNow() === '/') pickOnHome(i.id, router); } }).el;
        b.dataset.id = i.id;
        return b;
      }));
    }
    sync();
  }
  rail.addEventListener('cr-select', sync);
  rail.addEventListener('cr-redraw', draw);   // an instance was renamed or got another icon   // the Instances page changed the current instance
  draw();
  on('game', draw);
  on('task', (task) => { if (task.state === 'done' || task.status === 'done') draw(); });
  window.addEventListener('hashchange', () => { sync(); if (pathNow() === '/instances') draw(); });
  return { sync, draw };
}
