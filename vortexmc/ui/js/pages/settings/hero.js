// Settings > Home and startup: the splash, the hero scene and its layers, and the Lite switch that turns all of it (and
// the alive layer) off for slower computers. Every switch saves at once and takes effect the next time Home opens.
// Sounds moved to Motion and effects (settings/motion.js) in P3.
import { field, toggle } from '../../components/controls.js';
import { commit, currentUi } from '../../theme.js';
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
    sw('hero_accent_app', t('settings_hero.use_the_scene_colour_everywhere'), t('settings_hero.the_scene_takes_its_accent_from'), heroOff));
}
