// Under the hero: the launcher's own release notes (local text) and the player's totals, counting up.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { statTile } from '../../components/stat.js';
import { changelogFor, tipOfTheDay } from '../../whatsnew.js';
import { t as tr } from '../../i18n.js';

const HOUR = 3600;
export const hoursPlayed = (seconds) => Math.floor((seconds || 0) / HOUR);

const shortDate = (iso) => {   // 2026-11-04 -> Nov 4, 2026
  const d = new Date(`${iso}T00:00:00`);
  return iso && !Number.isNaN(d.getTime()) ? d.toLocaleDateString(document.documentElement.lang || undefined, { month: 'short', day: 'numeric', year: 'numeric' }) : iso;
};

export function changelogCard(layout) {
  const version = store.get().info.version;
  const log = changelogFor(version);
  if (layout === 'crit') {   // icon, name and version in a row with the date at the end, then the release title over the notes
    return h('section', { class: 'card home-log home-log-crit', 'aria-label': tr('home_info.changelog') },
      h('div', { class: 'home-log-head' }, icon('list', 16), h('h3', {}, tr('home_info.changelog')), h('span', { class: 'badge badge-accent tnum' }, `v${log.version}`),
        log.date ? h('span', { class: 'dim home-log-when tnum' }, shortDate(log.date)) : null),
      h('h4', { class: 'home-log-title' }, tr('home_info.version_title', { version: log.version })),
      h('ul', { class: 'plain-list' }, log.items.map((t) => h('li', {}, t))));
  }
  return h('section', { class: 'card home-log', 'aria-label': tr('home_info.latest_changelog') },
    h('div', { class: 'row between' }, h('h3', {}, tr('home_info.latest_changelog')), h('span', { class: 'badge badge-accent tnum' }, `v${log.version}`)),
    h('p', { class: 'dim home-log-date' }, log.date),
    h('ul', { class: 'plain-list' }, log.items.map((t) => h('li', {}, t))),
    h('p', { class: 'home-tip dim' }, icon('lightbulb', 16), h('span', {}, tipOfTheDay())));
}

export function statsCard() {
  const grid = h('div', { class: 'stat-grid' });
  const tiles = (s) => [
    statTile({ label: tr('home_info.hours_played'), value: s ? hoursPlayed(s.playtime_s) : 0, iconName: 'clock', loading: !s }),
    statTile({ label: tr('home_info.instances'), value: s?.instances ?? 0, iconName: 'box', loading: !s }),
    statTile({ label: tr('home_info.launches'), value: s?.launches ?? 0, iconName: 'play', loading: !s }),
    statTile({ label: tr('home_info.mods_installed'), value: s?.mods ?? 0, iconName: 'package', loading: !s }),
  ];
  const place = (s) => grid.replaceChildren(...tiles(s).map((x) => x.el ?? x));
  place(null);
  api.get_home_stats().then(place, () => grid.replaceChildren(h('p', { class: 'dim' }, tr('home_info.stats_unavailable'))));
  return h('section', { class: 'card home-stats', 'aria-label': tr('home_info.your_stats') }, h('h3', {}, tr('home_info.your_stats')), grid);
}
