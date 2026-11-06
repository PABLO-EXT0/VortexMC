// Gallery > Alive layer: the ambient canvas and auto-degrade (live readout, a slow-computer simulation), the spring,
// pointer effects and the interface sounds. The particle switch here previews without saving (design.js puts the
// saved look back on leaving).
import { h } from '../../components/dom.js';
import { button } from '../../components/ui.js';
import { segmented } from '../../components/controls.js';
import { formatNumber } from '../../components/format.js';
import { SPRING, springCurve, tilt } from '../../motion.js';
import { overshoot, settleTime } from '../../motion/spring.js';
import { aliveStatus, restoreEffects } from '../../alive/index.js';
import { playSound, soundPrefs, SOUNDS } from '../../sound.js';
import { currentUi, preview } from '../../theme.js';
import { block, caption } from './kit.js';
import { more } from './alive_more.js';
import { t } from '../../i18n.js';

const SLOW_FRAME_MS = 28;     // a busy main thread: about 30 fps
const SLOW_FOR_MS = 5500;     // the guard's grace period plus three slow seconds in a row

function readout() {
  const rows = h('dl', { class: 'kv' });
  const state = (s) => (!s.flags.ambient ? t('gx_alive.state_off') : s.still ? t('gx_alive.state_still') : s.running ? t('gx_alive.state_running') : t('gx_alive.state_paused'));
  let shown = false;
  const draw = () => {
    if (shown && !rows.isConnected) { clearInterval(timer); return; }   // the page was left
    shown = shown || rows.isConnected;
    const s = aliveStatus();
    const yes = (v) => (v ? t('gx_alive.yes') : t('gx_alive.no'));
    rows.replaceChildren(
      h('dt', {}, t('gx_alive.ambient')), h('dd', {}, state(s)),
      h('dt', {}, t('gx_alive.frame_rate')), h('dd', { class: 'num' }, s.fps == null ? t('gx_alive.measuring') : t('gx_alive.fps', { n: formatNumber(Math.round(s.fps)) })),
      h('dt', {}, t('gx_alive.step')), h('dd', { class: 'num' }, t('gx_alive.step_of', { n: s.flags.degrade })),
      h('dt', {}, t('gx_alive.particles')), h('dd', { class: 'num' }, t('gx_alive.particles_of', { n: s.particles, used: s.budget })),
      h('dt', {}, t('gx_alive.pointer_effects')), h('dd', {}, yes(s.flags.fx)),
      h('dt', {}, t('gx_alive.battery_saver')), h('dd', {}, yes(s.saver)));
  };
  const timer = setInterval(draw, 500);
  draw();
  // Blocks the main thread for a few seconds, the way a slow computer would. The real guard decides what happens.
  const simulate = () => {
    const end = performance.now() + SLOW_FOR_MS;
    const burn = () => {
      window.dispatchEvent(new PointerEvent('pointermove', { clientX: innerWidth / 2, clientY: innerHeight / 2 }));   // "in use"
      const stop = performance.now() + SLOW_FRAME_MS;
      while (performance.now() < stop) { /* busy */ }
      if (performance.now() < end) requestAnimationFrame(burn);
    };
    requestAnimationFrame(burn);
  };
  const kinds = [['off', t('alive.particles_off')], ['embers', t('alive.particles_embers')], ['dust', t('alive.particles_dust')], ['snow', t('alive.particles_snow')]];
  return block(t('gx_alive.ambient_title'), t('gx_alive.ambient_note'), rows,
    caption(t('gx_alive.preview_particles')),
    h('div', { class: 'row' }, segmented({ name: 'gx-particles', label: t('alive.particles'), value: currentUi().ambient_particles, options: kinds, onChange: (ambient_particles) => preview({ ambient_particles }) })),
    h('div', { class: 'row' },
      button({ label: t('gx_alive.simulate_slow'), icon: 'clock', size: 'sm', onclick: simulate }),
      button({ label: t('alive.restore'), size: 'sm', onclick: restoreEffects })));
}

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

export default () => [readout(), pointer(), spring(), ...more(), sounds()];
