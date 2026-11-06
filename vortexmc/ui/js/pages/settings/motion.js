// Settings > Motion and effects: the ambient light behind the app, its particles and spotlight, auto-degrade, and the
// interface sounds. Every switch saves at once and applies at once. Lite mode (Home and startup) turns all of it off.
import { h } from '../../components/dom.js';
import { banner, button } from '../../components/ui.js';
import { field, segmented, slider, toggle } from '../../components/controls.js';
import { commit, currentUi, preview } from '../../theme.js';
import { playSound } from '../../sound.js';
import { restoreEffects } from '../../alive/index.js';
import { t } from '../../i18n.js';

const KINDS = () => [['off', t('alive.particles_off')], ['embers', t('alive.particles_embers')], ['dust', t('alive.particles_dust')], ['snow', t('alive.particles_snow')]];
const STEP = () => ['', t('alive.step_1'), t('alive.step_2'), t('alive.step_3')];

export function renderMotion(host, redraw) {
  const ui = currentUi();
  const lite = ui.lite;
  const save = (patch) => { commit(patch); redraw(); };
  const sw = (key, label, hint, off = false) => field(label, toggle({ name: key, label, checked: ui[key], disabled: lite || off, onChange: (v) => save({ [key]: v }) }), hint);
  const ambientOff = !ui.ambient;
  const level = Number(ui.degrade) || 0;
  const notes = [];
  if (lite) notes.push(banner({ kind: 'info', body: t('alive.lite_note') }));
  else if (level > 0) {
    notes.push(banner({ kind: 'info', title: t('alive.turned_down_title'), body: STEP()[level],
      actions: [button({ label: t('alive.restore'), size: 'sm', onclick: () => { restoreEffects(); redraw(); } })] }));
  }
  host.replaceChildren(
    ...notes,
    sw('ambient', t('alive.ambient_light'), t('alive.ambient_light_hint')),
    field(t('alive.particles'), segmented({ name: 'ambient_particles', label: t('alive.particles'), value: ui.ambient_particles, options: KINDS(),
      disabled: lite || ambientOff, onChange: (ambient_particles) => save({ ambient_particles }) }), t('alive.particles_hint')),
    sw('ambient_spotlight', t('alive.spotlight'), t('alive.spotlight_hint'), ambientOff),
    sw('auto_degrade', t('alive.auto_degrade'), t('alive.auto_degrade_hint')),
    sw('sound', t('settings_hero.interface_sounds'), t('alive.sounds_hint')),
    field(t('settings_hero.volume'), slider({ name: 'sound_volume', label: t('settings_hero.sound_volume'), min: 0, max: 100, value: ui.sound_volume, unit: '%', disabled: lite || !ui.sound,
      onInput: (sound_volume) => preview({ sound_volume }), onCommit: (sound_volume) => commit({ sound_volume }) })),
    h('div', { class: 'row' }, button({ label: t('settings_hero.play_a_test_sound'), size: 'sm', disabled: lite || !ui.sound, onclick: () => playSound('launch', currentUi().sound_volume / 100) })));
}
