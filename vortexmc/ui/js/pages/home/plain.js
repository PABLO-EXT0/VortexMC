// "Continue playing": the last instance with one-click Play, or the first steps when there is none.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { instanceLabel, playButton } from '../../components/play.js';
import { healthBadge } from '../../components/health.js';
import { formatWhen } from '../../components/format.js';
import { formatPlaytime } from '../instances.js';
import { importFromFile, newInstanceDialog } from '../instances/lazy.js';
import { t } from '../../i18n.js';

export function plainHero(instances) {
  if (!instances.length) {
    return h('section', { class: 'card card-hero home-hero' },
      h('span', { class: 'empty-icon', 'aria-hidden': 'true' }, icon('box')),
      h('h2', { class: 't-title' }, t('home_plain.make_your_first_instance')),
      h('p', { class: 'dim' }, t('home_plain.pick_a_minecraft_version_press_play')),
      h('div', { class: 'row' },
        h('button', { class: 'btn btn-primary', type: 'button', onclick: () => newInstanceDialog() }, icon('plus'), t('common.new_instance')),
        h('button', { class: 'btn', type: 'button', onclick: () => importFromFile() }, icon('package'), t('home_plain.import_modpack')),
        h('a', { class: 'btn', href: '#/discover' }, icon('compass'), t('common.discover'))));
  }
  const last = instances.find((i) => i.last_played) ?? instances[0];
  const played = Boolean(last.last_played);
  return h('section', { class: 'card card-hero home-hero', 'aria-label': t('home_plain.continue_playing') },
    h('div', { class: 't-eyebrow' }, played ? t('home_plain.continue_playing') : t('common.ready_to_play')),
    h('h2', { class: 't-title' }, h('a', { class: 'home-hero-name', href: `#/instance?id=${encodeURIComponent(last.id)}` }, last.name)),
    h('p', { class: 'dim' }, `${instanceLabel(last)} · ${played ? t('home_plain.played_when_playtime', { when: formatWhen(last.last_played, { lower: true }), playtime: formatPlaytime(last.playtime_s) }) : t('home_plain.not_played_yet')}`),
    h('div', { class: 'row' }, playButton(last), healthBadge(last),
      h('a', { class: 'btn btn-ghost', href: `#/instance?id=${encodeURIComponent(last.id)}` }, t('home_plain.open_instance'))));
}
