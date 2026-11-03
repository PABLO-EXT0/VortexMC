import { h } from './dom.js';
import { icon } from './icons.js';

// Renders nav links; returns setActive(route) to mark the current page.
export function renderSidebar(nav, routes) {
  nav.replaceChildren(...routes.map((r) =>
    h('a', { class: 'nav-item', href: '#' + r.path, dataset: { id: r.id }, title: r.label }, icon(r.icon), h('span', {}, r.label))));
  return (route) => {
    for (const a of nav.children) {
      if (a.dataset.id === route?.id) a.setAttribute('aria-current', 'page');
      else a.removeAttribute('aria-current');
    }
    document.getElementById('page-title').textContent = route?.label ?? '';
  };
}
