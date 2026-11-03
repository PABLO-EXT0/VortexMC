import { h } from './dom.js';
import { icon } from './icons.js';

// Owns the nav links. setRoutes() redraws them; setActive() marks the current page.
export function createNav(nav) {
  let current = null;
  const mark = () => {
    for (const a of nav.children) {
      if (a.dataset.id === (current?.parent ?? current?.id)) a.setAttribute('aria-current', 'page');
      else a.removeAttribute('aria-current');
    }
  };
  return {
    setRoutes(routes) {
      nav.replaceChildren(...routes.map((r) =>
        h('a', { class: 'nav-item', href: '#' + r.path, dataset: { id: r.id }, title: r.label }, icon(r.icon), h('span', {}, r.label))));
      mark();
    },
    setActive(route) {
      current = route;
      mark();
      document.getElementById('page-title').textContent = route?.label ?? '';
    },
  };
}
