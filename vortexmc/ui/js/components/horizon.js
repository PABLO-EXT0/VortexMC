// What a Horizon instance can and cannot do. Keep in step with Horizon's docs when they change.
import { h } from './dom.js';

const LIMITS = [
  ['Multiplayer', 'Singleplayer, LAN, and offline-mode servers work now. Online-mode servers need Microsoft sign-in, which VortexMC adds in a later update.'],
  ['Java mods', 'Fabric, Quilt, Forge and NeoForge mods do not run, so Discover installs are not offered for Horizon instances.'],
  ['Horizon mods', 'Content mods (.hmod) go in the instance\'s horizon-mods folder. Turn them on in the game under Options > Mods, then restart it. Native mods (.hnmod) must be built by Horizon\'s own launcher.'],
];

export function horizonLimits() {
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, 'What Horizon supports'),
    h('dl', { class: 'kv kv-wide' }, LIMITS.flatMap(([term, text]) => [h('dt', {}, term), h('dd', {}, text)])));
}
