// "Continue playing": the last instance with one-click Play, or the first steps when there is none.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { instanceLabel, playButton } from '../../components/play.js';
import { healthBadge } from '../../components/health.js';
import { formatWhen } from '../../components/format.js';
import { formatPlaytime } from '../instances.js';
import { importFromFile } from '../modpacks/flow.js';
import { newInstanceDialog } from '../instances/new.js';

export function plainHero(instances) {
  if (!instances.length) {
    return h('section', { class: 'card card-hero home-hero' },
      h('span', { class: 'empty-icon', 'aria-hidden': 'true' }, icon('box')),
      h('h2', { class: 't-title' }, 'Make your first instance'),
      h('p', { class: 'dim' }, 'Pick a Minecraft version, press Play, and the game downloads the first time. Already have a modpack file? Import it, or look around in Discover.'),
      h('div', { class: 'row' },
        h('button', { class: 'btn btn-primary', type: 'button', onclick: () => newInstanceDialog() }, icon('plus'), 'New instance'),
        h('button', { class: 'btn', type: 'button', onclick: () => importFromFile() }, icon('package'), 'Import modpack'),
        h('a', { class: 'btn', href: '#/discover' }, icon('compass'), 'Discover')));
  }
  const last = instances.find((i) => i.last_played) ?? instances[0];
  const played = Boolean(last.last_played);
  return h('section', { class: 'card card-hero home-hero', 'aria-label': 'Continue playing' },
    h('div', { class: 't-eyebrow' }, played ? 'Continue playing' : 'Ready to play'),
    h('h2', { class: 't-title' }, h('a', { class: 'home-hero-name', href: `#/instance?id=${encodeURIComponent(last.id)}` }, last.name)),
    h('p', { class: 'dim' }, `${instanceLabel(last)} · ${played ? `played ${formatWhen(last.last_played, { lower: true })} · ${formatPlaytime(last.playtime_s)}` : 'not played yet'}`),
    h('div', { class: 'row' }, playButton(last), healthBadge(last),
      h('a', { class: 'btn btn-ghost', href: `#/instance?id=${encodeURIComponent(last.id)}` }, 'Open instance')));
}
