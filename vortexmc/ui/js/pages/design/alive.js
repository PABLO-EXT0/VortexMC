// Gallery > Alive layer: the spring, pointer effects and the interface sounds.
import { h } from '../../components/dom.js';
import { button } from '../../components/ui.js';
import { SPRING, springCurve, tilt } from '../../motion.js';
import { overshoot, settleTime } from '../../motion/spring.js';
import { playSound, soundPrefs, SOUNDS } from '../../sound.js';
import { currentUi } from '../../theme.js';
import { block, caption } from './kit.js';
import { more } from './alive_more.js';
import { t } from '../../i18n.js';

function spring() {
  const pct = (overshoot(SPRING) * 100).toFixed(1);
  return block(t('gx_alive.spring_title'), t('gx_alive.spring_note', { k: SPRING.k, c: SPRING.c, pct, ms: Math.round(settleTime(SPRING) * 1000) }),
    h('code', { class: 'gx-curve dim' }, springCurve()));
}

function pointer() {
  const card = tilt(h('div', { class: 'card card-interactive gx-tilt', tabindex: '0' },
    h('div', { class: 't-subheading' }, t('gx_alive.tilt_card')), h('p', { class: 'dim t-small' }, t('gx_alive.tilt_hint'))));
  return block(t('gx_alive.pointer_title'), t('gx_alive.pointer_note'),
    h('div', { class: 'gx-alive-row' }, card,
      h('div', { class: 'stack' }, button({ label: t('gx_alive.magnetic'), variant: 'primary', icon: 'play' }), h('p', { class: 'dim t-small' }, t('gx_alive.magnetic_hint')))));
}

function sounds() {
  const label = { click: t('gx_alive.sound_click'), 'toggle-on': t('gx_alive.sound_toggle_on'), 'toggle-off': t('gx_alive.sound_toggle_off'), success: t('gx_alive.sound_success'),
    error: t('gx_alive.sound_error'), launch: t('gx_alive.sound_launch'), ready: t('gx_alive.sound_ready') };
  const names = Object.keys(SOUNDS);
  // Plays even when sounds are off: this is the place to hear them. At the saved volume, or 40% when off.
  const vol = () => { const p = soundPrefs(currentUi()); return p.on ? p.volume : 0.4; };
  return block(t('gx_alive.sounds_title'), t('gx_alive.sounds_note'),
    h('div', { class: 'row' }, names.map((n) => button({ label: label[n] ?? n, size: 'sm', onclick: () => playSound(n, vol()) }))));
}

export default () => [pointer(), spring(), ...more(), sounds()];
