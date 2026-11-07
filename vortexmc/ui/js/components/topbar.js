// The top bar: where you are (a child page shows the way back to its parent), back and forward through the pages you
// visited (shown by the layouts that have them, css/layouts/), and a hairline that appears only once the page has
// scrolled under it, so a resting page has no line across the top.
import { h } from './dom.js';
import { icon } from './icons.js';
import { swapContent } from '../motion.js';
import { t } from '../i18n.js';

export function createTopbar({ routes, view }) {
  const bar = document.querySelector('.topbar');
  const title = document.getElementById('page-title');
  const crumb = document.getElementById('page-crumb');
  const link = h('a', { class: 'crumb-link' });
  crumb.append(link, icon('chevron-right', 16));
  const step = (dir, name, label) => h('button', { class: 'btn btn-ghost btn-icon topbar-step', type: 'button', 'aria-label': label, dataset: { step: dir },
    onclick: () => (dir === 'back' ? history.back() : history.forward()) }, icon(name, 18));
  bar.querySelector('.topbar-lead').append(h('span', { class: 'topbar-steps' }, step('back', 'chevron-left', t('topbar.back')), step('forward', 'chevron-right', t('topbar.forward'))));
  const edge = () => bar.classList.toggle('is-scrolled', view.scrollTop > 0);
  view.addEventListener('scroll', edge, { passive: true });
  return {
    setRoute(route) {
      const parent = route?.parent ? routes.find((r) => r.id === route.parent) : null;
      crumb.hidden = !parent;
      if (parent) { link.textContent = parent.label; link.href = '#' + parent.path; }
      const text = route?.label ?? '';
      if (title.textContent !== text) swapContent(title, h('span', {}, text));
      edge();
    },
  };
}
