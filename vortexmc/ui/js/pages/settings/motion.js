// Settings > Motion and accessibility: reduce motion and transparency, and the pointer effects (light on buttons, cards that lean toward the cursor, buttons that
// drift toward it) and the interface sounds. Every switch saves at once and applies at once. Lite mode (Home and startup)
// turns them off, and reduced motion turns the pointer effects off. The backdrop is a still picture: nothing to set there.
import { h } from '../../components/dom.js';
import { banner, button } from '../../components/ui.js';
import { field, slider, toggle } from '../../components/controls.js';
import { commit, currentUi, preview } from '../../theme.js';
import { osReducedMotion } from '../../hero/prefs.js';
import { playSound } from '../../sound.js';
import { t } from '../../i18n.js';

export function renderMotion(host, redraw) {
  const ui = currentUi();
  const lite = ui.lite;
  const sw = (key, label, hint) => field(label, toggle({ name: key, label, checked: ui[key], disabled: lite, onChange: (v) => { commit({ [key]: v }); redraw(); } }), hint);
  const os = osReducedMotion();
  const follow = ui.follow_system_motion !== false;
  const notes = lite ? [banner({ kind: 'info', body: t('alive.lite_note') })]
    : ui.reduced_motion ? [banner({ kind: 'info', body: t('alive.app_reduced_note') })]
      : os && follow ? [banner({ kind: 'info', title: t('alive.system_reduced_title'), body: t('alive.system_reduced_note') })] : [];   // pointer effects only
  const stillByMotion = ui.reduced_motion || (os && follow);
  host.replaceChildren(...notes,
    field(t('settings_layout.reduce_motion'), toggle({ name: 'motion', label: t('settings_layout.reduce_motion'), checked: ui.reduced_motion,
      onChange: (reduced_motion) => commit({ reduced_motion }) }), t('settings_layout.turns_off_animations_and_transitions')),
    field(t('settings_layout.reduce_transparency'), toggle({ name: 'transparency', label: t('settings_layout.reduce_transparency'), checked: ui.reduced_transparency,
      onChange: (reduced_transparency) => commit({ reduced_transparency }) }), t('settings_layout.uses_solid_surfaces_instead_of_glass')),
    field(t('alive.follow_system_motion'), toggle({ name: 'follow_system_motion', label: t('alive.follow_system_motion'), checked: follow, disabled: lite,
      onChange: (v) => { commit({ follow_system_motion: v }); redraw(); } }), os ? t('alive.follow_system_on_hint') : t('alive.follow_system_off_hint')),
    field(t('alive.pointer_effects'), toggle({ name: 'pointer_effects', label: t('alive.pointer_effects'), checked: ui.pointer_effects !== false,
      disabled: lite || stillByMotion, onChange: (v) => { commit({ pointer_effects: v }); redraw(); } }),
      stillByMotion ? t('alive.pointer_effects_reduced') : t('alive.pointer_effects_hint')),
    sw('sound', t('settings_hero.interface_sounds'), t('alive.sounds_hint')),
    field(t('settings_hero.volume'), slider({ name: 'sound_volume', label: t('settings_hero.sound_volume'), min: 0, max: 100, value: ui.sound_volume, unit: '%', disabled: lite || !ui.sound,
      onInput: (sound_volume) => preview({ sound_volume }), onCommit: (sound_volume) => commit({ sound_volume }) })),
    h('div', { class: 'row' }, button({ label: t('settings_hero.play_a_test_sound'), size: 'sm', disabled: lite || !ui.sound, onclick: () => playSound('launch', currentUi().sound_volume / 100) })));
}
