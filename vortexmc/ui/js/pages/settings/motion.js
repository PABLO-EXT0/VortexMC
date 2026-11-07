// Settings > Motion and effects: the pointer effects (light on buttons, cards that lean toward the cursor, buttons that
// drift toward it) and the interface sounds. Every switch saves at once and applies at once. Lite mode (Home and startup)
// turns them off, and reduced motion turns the pointer effects off. The backdrop is a still picture: nothing to set there.
import { h } from '../../components/dom.js';
import { banner, button } from '../../components/ui.js';
import { field, slider, toggle } from '../../components/controls.js';
import { commit, currentUi, preview } from '../../theme.js';
import { playSound } from '../../sound.js';
import { t } from '../../i18n.js';

export function renderMotion(host, redraw) {
  const ui = currentUi();
  const lite = ui.lite;
  const sw = (key, label, hint) => field(label, toggle({ name: key, label, checked: ui[key], disabled: lite, onChange: (v) => { commit({ [key]: v }); redraw(); } }), hint);
  const notes = lite ? [banner({ kind: 'info', body: t('alive.lite_note') })] : [];
  host.replaceChildren(...notes,
    field(t('alive.pointer_effects'), toggle({ name: 'pointer_effects', label: t('alive.pointer_effects'), checked: ui.pointer_effects !== false,
      disabled: lite || ui.reduced_motion, onChange: (v) => { commit({ pointer_effects: v }); redraw(); } }),
      ui.reduced_motion ? t('alive.pointer_effects_reduced') : t('alive.pointer_effects_hint')),
    sw('sound', t('settings_hero.interface_sounds'), t('alive.sounds_hint')),
    field(t('settings_hero.volume'), slider({ name: 'sound_volume', label: t('settings_hero.sound_volume'), min: 0, max: 100, value: ui.sound_volume, unit: '%', disabled: lite || !ui.sound,
      onInput: (sound_volume) => preview({ sound_volume }), onCommit: (sound_volume) => commit({ sound_volume }) })),
    h('div', { class: 'row' }, button({ label: t('settings_hero.play_a_test_sound'), size: 'sm', disabled: lite || !ui.sound, onclick: () => playSound('launch', currentUi().sound_volume / 100) })));
}
