// Settings > Home and startup: the splash, the hero scene and its layers, sounds, and the Lite switch that turns all of
// it off for slower computers. Every switch saves at once and takes effect the next time Home opens.
import { h } from '../../components/dom.js';
import { button } from '../../components/ui.js';
import { field, slider, toggle } from '../../components/controls.js';
import { commit, currentUi, preview } from '../../theme.js';
import { playSound } from '../../hero/sound.js';

export function renderHome(host, redraw) {
  const ui = currentUi();
  const lite = ui.lite;
  const sw = (key, label, hint, off = false) => field(label, toggle({ name: key, label, checked: ui[key], disabled: lite || off, onChange: (v) => { commit({ [key]: v }); redraw(); } }), hint);
  const heroOff = !ui.hero;
  host.replaceChildren(
    field('Lite mode', toggle({ name: 'lite', label: 'Lite mode', checked: lite, onChange: (v) => { commit({ lite: v }); redraw(); } }),
      'For slower computers: turns off the splash screen, the Home scene, particles, parallax, the player model and sounds, and shortens the animations that remain.'),
    sw('splash', 'Show splash screen', 'A short branded screen while the launcher loads. It never lasts longer than two seconds, and is skipped when you start the launcher from the command line.'),
    sw('hero', 'Home scene', 'The large picture at the top of Home with the Launch button.'),
    sw('hero_skin', 'Player model', 'Your profile\'s skin as a 3D model that looks at your cursor. Shows a flat picture instead if 3D is not available.', heroOff),
    sw('hero_particles', 'Ambient particles', 'Embers, dust or snow, depending on the instance. Off automatically when motion is reduced.', heroOff),
    sw('hero_parallax', 'Parallax', 'The picture shifts slightly as you move the cursor. Off automatically when motion is reduced.', heroOff),
    sw('hero_cycle', 'Cycle through screenshots', 'Fades between the instance\'s newest screenshots every few seconds.', heroOff),
    sw('hero_tint', 'Time-of-day tint', 'A soft tint that follows the hour: dawn, day, dusk, night.', heroOff),
    sw('hero_accent_app', 'Use the scene colour everywhere', 'The scene takes its accent from the picture. By default it stays inside the scene.', heroOff),
    sw('sound', 'Interface sounds', 'Tiny sounds for launching and errors, made on the fly. No audio files.'),
    field('Volume', slider({ name: 'sound_volume', label: 'Sound volume', min: 0, max: 100, value: ui.sound_volume, unit: '%', disabled: lite || !ui.sound,
      onInput: (sound_volume) => preview({ sound_volume }), onCommit: (sound_volume) => commit({ sound_volume }) }),
    ),
    h('div', { class: 'row' }, button({ label: 'Play a test sound', size: 'sm', disabled: lite || !ui.sound, onclick: () => playSound('launch', currentUi().sound_volume / 100) })));
}
