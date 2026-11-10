// The nav rail: one link per page, a pill that glides to the current page, an icon that moves when its page opens.
// setRoutes() redraws the links; setActive() marks the current page. Reordering or hiding tabs in Settings slides the
// others into place. Wherever the labels are gone (the compact rail, an icon-only layout, top tabs with icons) a tooltip names
// each icon: beside the icon in the rail, under it in the tab bar.
import { h } from './dom.js';
import { icon } from './icons.js';
import { glide } from './glide.js';
import { place } from './float.js';
import { flip } from '../motion.js';

// A label that is not showing: not drawn, or faded out in the compact rail.
const unlabelled = (item) => {
  const label = item.querySelector('.nav-label');
  if (!label) return true;
  const css = getComputedStyle(label);
  return css.display === 'none' || label.offsetWidth === 0 || Number(css.opacity) < 0.1;
};

// One bubble for the whole rail, so moving down the icons never stacks two.
function railTip(nav) {
  const bubble = h('span', { class: 'tip-text rail-tip', role: 'tooltip' });
  const hide = () => bubble.classList.remove('is-shown', 'is-warm');
  const show = (item) => {
    if (!unlabelled(item)) return hide();
    const under = document.documentElement.dataset.nav === 'top';
    bubble.textContent = item.getAttribute('aria-label');
    bubble.classList.toggle('is-warm', bubble.classList.contains('is-shown'));
    if (!bubble.isConnected) document.body.append(bubble);
    bubble.classList.add('is-shown');
    bubble.classList.toggle('is-below', under);
    if (under) { place(bubble, { anchor: item, side: 'bottom', align: 'center' }); return; }
    place(bubble, { anchor: item, side: 'right' });
    bubble.style.top = `${Math.round(item.getBoundingClientRect().top + (item.offsetHeight - bubble.offsetHeight) / 2)}px`;
  };
  nav.addEventListener('pointerover', (e) => { const item = e.target.closest?.('.nav-item'); if (item) show(item); });
  nav.addEventListener('pointerleave', hide);
  nav.addEventListener('focusin', (e) => { if (e.target.matches?.(':focus-visible')) show(e.target); });
  nav.addEventListener('focusout', hide);
  nav.addEventListener('click', hide);
}

export function createNav(nav) {
  let current = null;
  const active = () => nav.querySelector('[aria-current="page"]');
  const pill = glide(nav, 'pill', active);
  railTip(nav);
  const mark = () => {
    let changed = false;
    for (const a of nav.querySelectorAll('.nav-item')) {
      const on = a.dataset.id === (current?.parent ?? current?.id);
      if (on === (a.getAttribute('aria-current') === 'page')) continue;
      changed = true;
      a.classList.toggle('is-current', on);
      if (on) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current');
    }
    if (changed) pill.move();
  };
  return {
    setRoutes(routes) {
      flip(nav, () => nav.replaceChildren(pill.el, ...routes.map((r) =>
        h('a', { class: `nav-item mi-${r.mi ?? 'pop'}`, href: '#' + r.path, dataset: { id: r.id, flip: r.id, prefetch: JSON.stringify({ kind: 'page', ref: { path: r.path } }) }, 'aria-label': r.label },
          icon(r.icon), h('span', { class: 'nav-label' }, r.label))),
        h('span', { class: 'nav-sep', 'aria-hidden': 'true' }), h('span', { class: 'nav-sep nav-sep-foot', 'aria-hidden': 'true' })));
      mark();
      pill.place();
    },
    setActive(route) {
      current = route;
      mark();
    },
  };
}
