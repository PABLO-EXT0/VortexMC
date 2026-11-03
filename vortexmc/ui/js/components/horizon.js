// What a Horizon instance can and cannot do. Keep in step with Horizon's docs when they change.
import { store } from '../store.js';
import { h } from './dom.js';

const OFFLINE_PLAY = 'Singleplayer, LAN, and offline-mode servers work with any profile. Online-mode servers need a signed-in Microsoft account that owns the game.';
const LIMITS = [
  ['Multiplayer', 'Horizon needs a signed-in Microsoft account that owns Minecraft: Java Edition. That account joins online-mode servers too. Offline profiles play behind it, on singleplayer, LAN and offline-mode servers.'],
  ['Java mods', 'Fabric, Quilt, Forge and NeoForge mods do not run, so Discover installs are not offered for Horizon instances.'],
  ['Horizon mods', 'Content mods (.hmod) go in the instance\'s horizon-mods folder. Turn them on in the game under Options > Mods, then restart it. Native mods (.hnmod) must be built by Horizon\'s own launcher.'],
];

export function horizonLimits() {
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, 'What Horizon supports'),
    h('dl', { class: 'kv kv-wide' }, LIMITS.flatMap(([term, text]) => [h('dt', {}, term), h('dd', {}, term === 'Multiplayer' && !store.get().info.features.owner_gate ? OFFLINE_PLAY : text)])));
}
