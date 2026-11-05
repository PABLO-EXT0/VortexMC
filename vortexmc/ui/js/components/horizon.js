// What a Horizon instance can and cannot do. Keep in step with Horizon's docs when they change.
import { store } from '../store.js';
import { h } from './dom.js';
import { t } from '../i18n.js';

const OFFLINE_PLAY = t('horizon.singleplayer_lan_and_offline_mode_servers');
const LIMITS = [
  [t('horizon.multiplayer'), t('horizon.horizon_needs_a_signed_in_microsoft')],
  [t('horizon.java_mods'), t('horizon.fabric_quilt_forge_and_neoforge_mods')],
  [t('horizon.horizon_mods'), 'Content mods (.hmod) go in the instance\'s horizon-mods folder. Turn them on in the game under Options > Mods, then restart it. Native mods (.hnmod) must be built by Horizon\'s own launcher.'],
];

export function horizonLimits() {
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, t('horizon.what_horizon_supports')),
    h('dl', { class: 'kv kv-wide' }, LIMITS.flatMap(([term, text]) => [h('dt', {}, term), h('dd', {}, term === 'Multiplayer' && !store.get().info.features.microsoft_login ? OFFLINE_PLAY : text)])));
}
