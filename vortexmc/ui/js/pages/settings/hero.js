// Settings > Home and startup: the splash, the hero scene and its layers, sounds, and the Lite switch that turns all of
// it off for slower computers. Every switch saves at once and takes effect the next time Home opens.
import { h } from '../../components/dom.js';
import { button } from '../../components/ui.js';
import { field, slider, toggle } from '../../components/controls.js';
import { commit, currentUi, preview } from '../../theme.js';
import { playSound } from '../../hero/sound.js';
import { t } from '../../i18n.js';

export function renderHome(host, redraw) {
  const ui = currentUi();
  const lite = ui.lite;
  const sw = (key, label, hint, off = false) => field(label, toggle({ name: key, label, checked: ui[key], disabled: lite || off, onChange: (v) => { commit({ [key]: v }); redraw(); } }), hint);
  const heroOff = !ui.hero;
  host.replaceChildren(
    field(t('settings_hero.lite_mode'), toggle({ name: 'lite', label: t('settings_hero.lite_mode'), checked: lite, onChange: (v) => { commit({ lite: v }); redraw(); } }),
      t('settings_hero.for_slower_computers_turns_off_the')),
    sw('splash', t('settings_hero.show_splash_screen'), t('settings_hero.a_short_branded_screen_while_the')),
    sw('hero', t('settings_hero.home_scene'), t('settings_hero.the_large_picture_at_the_top')),
    sw('hero_skin', t('settings_hero.player_model'), t('settings_hero.your_profile_s_skin_as_a'), heroOff),
    sw('hero_particles', t('settings_hero.ambient_particles'), t('settings_hero.embers_dust_or_snow_depending_on'), heroOff),
    sw('hero_parallax', t('settings_hero.parallax'), t('settings_hero.the_picture_shifts_slightly_as_you'), heroOff),
    sw('hero_cycle', t('settings_hero.cycle_through_screenshots'), t('settings_hero.fades_between_the_instance_s_newest'), heroOff),
    sw('hero_tint', t('settings_hero.time_of_day_tint'), t('settings_hero.a_soft_tint_that_follows_the'), heroOff),
    sw('hero_accent_app', t('settings_hero.use_the_scene_colour_everywhere'), t('settings_hero.the_scene_takes_its_accent_from'), heroOff),
    sw('sound', t('settings_hero.interface_sounds'), t('settings_hero.tiny_sounds_for_launching_and_errors')),
    field(t('settings_hero.volume'), slider({ name: 'sound_volume', label: t('settings_hero.sound_volume'), min: 0, max: 100, value: ui.sound_volume, unit: '%', disabled: lite || !ui.sound,
      onInput: (sound_volume) => preview({ sound_volume }), onCommit: (sound_volume) => commit({ sound_volume }) }),
    ),
    h('div', { class: 'row' }, button({ label: t('settings_hero.play_a_test_sound'), size: 'sm', disabled: lite || !ui.sound, onclick: () => playSound('launch', currentUi().sound_volume / 100) })));
}
