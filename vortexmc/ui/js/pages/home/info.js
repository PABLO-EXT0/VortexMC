// Under the hero: the launcher's own release notes (bundled text, replaced by the release's notes from GitHub when they arrive) and the player's totals, counting up.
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

const SHOWN = 4;     // notes shown before "Show all"
const LONG = 200;    // a note longer than this (characters) also gets "Show all"

// The notes as sections of plain text. Collapsed, the first few notes show, each cut to three lines; "Show all" opens the rest.
function notesBlock(log) {
  const flat = log.sections.flatMap((sec) => sec.items);
  const long = flat.length > SHOWN || flat.some((text) => text.length > LONG);
  let n = 0;
  const parts = log.sections.map((sec) => h('div', { class: 'home-log-sec' },
    sec.title ? h('h4', { class: 'home-log-sec-title' }, sec.title) : null,
    h('ul', { class: 'plain-list' }, sec.items.map((text) => h('li', n++ >= SHOWN ? { dataset: { extra: '' } } : {}, h('span', { class: 'home-log-text' }, text))))));
  const box = h('div', { class: 'home-log-notes', ...(long ? { 'data-clamp': '' } : {}) }, parts);
  if (!long) return [box];
  const more = h('button', { class: 'btn btn-sm btn-ghost home-log-more', type: 'button', 'aria-expanded': 'false' }, tr('home_info.show_all'));
  more.addEventListener('click', () => {
    const open = box.toggleAttribute('data-open');
    more.setAttribute('aria-expanded', String(open));
    more.textContent = tr(open ? 'home_info.show_less' : 'home_info.show_all');
  });
  return [box, more];
}

// Drawn at once from the notes bundled in whatsnew.js; replaced by the ones GitHub holds for this release when they arrive.
export function changelogCard(layout) {
  const version = store.get().info.version;
  const bundled = changelogFor(version);
  const crit = layout === 'crit';   // icon, name and version in a row with the date at the end, then the release title over the notes
  const card = h('section', { class: crit ? 'card home-log home-log-crit' : 'card home-log', 'aria-label': tr(crit ? 'home_info.changelog' : 'home_info.latest_changelog') });
  const fill = (log) => card.replaceChildren(...(crit
    ? [h('div', { class: 'home-log-head' }, icon('list', 16), h('h3', {}, tr('home_info.changelog')), h('span', { class: 'badge badge-accent tnum' }, `v${log.version}`),
        log.date ? h('span', { class: 'dim home-log-when tnum' }, shortDate(log.date)) : null),
       h('h4', { class: 'home-log-title' }, tr('home_info.version_title', { version: log.version })),
       ...notesBlock(log)]
    : [h('div', { class: 'home-log-top' }, h('h3', {}, tr('home_info.latest_changelog')),
         h('span', { class: 'home-log-ver' }, log.date ? h('span', { class: 'dim tnum' }, shortDate(log.date)) : null, h('span', { class: 'badge badge-accent tnum' }, `v${log.version}`))),
       ...notesBlock(log),
       h('p', { class: 'home-tip dim' }, icon('lightbulb', 16), h('span', {}, tipOfTheDay()))]));
  fill({ version: bundled.version, date: bundled.date, sections: [{ title: '', items: bundled.items }] });
  api.get_release_notes(version).then((notes) => { if (notes?.sections?.length) fill(notes); }, () => {});   // offline or off: the bundled text stays
  return card;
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
