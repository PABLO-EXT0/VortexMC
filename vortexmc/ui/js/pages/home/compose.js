// Where the Home pieces go in each app layout (layouts.js). The pieces are the same everywhere and keep all their
// behaviour; only their order and grouping change, plus a class the layout CSS (css/layouts/*.css) styles.
//   vortex      hero and the tiles under it, a side column (account, status, instances, Horizon, community)
//   crit        the character standing on the backdrop beside the changelog panel, one wide Launch bar under both
//   fastclient  a hero card, news tiles under it, and a side column of link cards and the instance list
//   lunar       a quick play strip of your servers, a wide hero with the Launch button centred, news and a people panel
import { h } from '../../components/dom.js';
import { t } from '../../i18n.js';

const keep = (...nodes) => nodes.filter(Boolean);

export function composeHome(layout, p) {
  const side = (label, nodes) => h('aside', { class: 'home-side', 'aria-label': label }, ...keep(...nodes));
  if (layout === 'crit') {
    const grid = h('div', { class: 'home-grid home-crit' }, p.hero, p.changelog);
    if (p.scene) grid.append(h('div', { class: 'home-crit-launch' }, p.scene.parts.launch));   // under the character and the changelog
    return keep(p.banner, grid, h('div', { class: 'home-under' }, p.stats, p.status), p.servers, p.broken);
  }
  if (layout === 'fastclient') {
    const news = h('section', { class: 'home-news', 'aria-label': t('layouts.news') }, h('h2', { class: 'home-news-title' }, t('layouts.news')),
      h('div', { class: 'home-under' }, p.changelog, p.stats));
    return keep(p.banner, h('div', { class: 'home-grid home-fast' },
      h('div', { class: 'home-main' }, p.hero, news, p.servers),
      side(t('home_side.your_side'), [p.community, p.horizon, p.instances, p.status])), p.broken);
  }
  if (layout === 'lunar') {
    const news = h('section', { class: 'home-news', 'aria-label': t('layouts.latest_news') }, h('h2', { class: 'home-news-title' }, t('layouts.latest_news')),
      h('div', { class: 'home-under' }, p.changelog, p.stats));
    return keep(p.banner, p.servers, h('div', { class: 'home-grid home-lunar' },
      h('div', { class: 'home-main' }, p.hero, news),
      side(t('layouts.people'), [p.account, p.instances, p.status, p.horizon, p.community])), p.broken);
  }
  return keep(p.banner, h('div', { class: 'home-grid' },
    h('div', { class: 'home-main' }, p.hero, h('div', { class: 'home-under' }, p.changelog, p.stats), p.servers),
    side(t('home_side.your_side'), [p.account, p.status, p.instances, p.horizon, p.community])), p.broken);
}
