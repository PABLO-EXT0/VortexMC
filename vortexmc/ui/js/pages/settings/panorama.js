// Settings > Panorama: what sits behind the character. The library holds the player's own pictures, copied into the data folder
// through the canvas (no metadata), with a small thumbnail. Controls are saved at once and show the next time Home opens.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { field, select, slider } from '../../components/controls.js';
import { dropzone } from '../../components/dropzone.js';
import { toast } from '../../components/toast.js';
import { adopt, commit, currentUi } from '../../theme.js';
import { decode, encode, isJpeg, isPng, isWebp } from '../../hero/picture_io.js';
import { t } from '../../i18n.js';

const MAX_BYTES = 20 * 1024 ** 2;
const MAX_WIDE = 4096;
const MAX_FACE = 1024;
const THUMB = 320;
const baseName = (f) => f.name.replace(/\.[^.]+$/, '').slice(0, 60).replace(/[<>{}]/g, '') || t('settings_panorama.my_panorama');
const faceIndex = (f) => Number(/(\d)(?!.*\d)/.exec(f.name)?.[1] ?? 0);

// Two to one is a 360 picture, six files are the faces of a box, anything else is one picture with parallax.
export const kindOf = (count, width, height) => (count === 6 ? 'cube' : width === height * 2 ? 'equirect' : 'image');

async function addFiles(files) {
  if (files.length !== 1 && files.length !== 6) throw new Error(t('settings_panorama.choose_one_picture_or_six'));
  const sorted = [...files].sort((a, b) => faceIndex(a) - faceIndex(b));
  const decoded = await Promise.all(sorted.map(async (f) => {
    const d = await decode(f).catch(() => null);
    if (!d || !(isPng(d.bytes) || isJpeg(d.bytes) || isWebp(d.bytes))) throw new Error(t('settings_panorama.use_png_jpeg_or_webp'));
    return d;
  }));
  const kind = kindOf(sorted.length, decoded[0].width, decoded[0].height);
  if (kind === 'cube' && decoded.some((d) => d.width !== d.height)) throw new Error(t('settings_panorama.faces_must_be_square'));
  const type = 'image/jpeg';
  const data = decoded.map((d) => encode(d.img, { side: kind === 'cube' ? MAX_FACE : MAX_WIDE, type }));
  adopt(await api.add_panorama(baseName(sorted[0]), kind, data, encode(decoded[0].img, { side: THUMB, type })));
}

const sliders = () => [['pano_blur', t('settings_panorama.blur'), 30, ' px'], ['pano_dim', t('settings_panorama.dim'), 90, '%'], ['pano_saturation', t('settings_panorama.saturation'), 200, '%'],
  ['pano_tint', t('settings_panorama.tint'), 100, '%'], ['pano_speed', t('settings_panorama.rotation_speed'), 100, '%'], ['pano_parallax', t('settings_panorama.parallax_strength'), 100, '%'],
  ['pano_vignette', t('settings_panorama.vignette'), 100, '%'], ['pano_scrim', t('settings_panorama.text_scrim'), 100, '%']];

function gameRow(ui, redraw, versions) {
  if (ui.backdrop !== 'game') return null;
  if (!versions.length) return h('p', { class: 'dim' }, t('settings_panorama.no_game_installed'));
  return field(t('settings_panorama.game_version'), select({ name: 'pano-game', label: t('settings_panorama.game_version'), value: ui.pano_game || versions[0],
    options: versions.map((v) => [v, v]), onChange: (pano_game) => { commit({ pano_game }); redraw(); } }), t('settings_panorama.game_note'));
}

export function renderPanorama(host, redraw) {
  const ui = currentUi();
  const off = ui.lite || !ui.hero;
  const tile = (r) => h('div', { class: 'pano-tile', dataset: { on: String(r.id === ui.pano_id && ui.backdrop === 'panorama') } },
    h('button', { class: 'pano-pick', type: 'button', 'aria-pressed': String(r.id === ui.pano_id), 'aria-label': t('settings_panorama.use_name', { name: r.name }), onclick: () => { commit({ pano_id: r.id, backdrop: 'panorama' }); redraw(); } },
      h('img', { src: window.__vxTheme.mediaUrl(r.thumb), alt: '', draggable: 'false' })),
    h('span', { class: 'pano-tile-name' }, r.name),
    h('button', { class: 'btn btn-ghost btn-icon btn-sm', type: 'button', 'aria-label': t('settings_panorama.remove_name', { name: r.name }), onclick: () => api.remove_panorama(r.id).then((c) => { adopt(c); redraw(); }, (e) => toast.error(e.message)) }, icon('trash-2', 16)));
  const zone = dropzone({ title: t('settings_panorama.add_a_panorama'), hint: t('settings_panorama.add_hint'), accept: ['image/png', 'image/jpeg', 'image/webp'], maxBytes: MAX_BYTES, multiple: true, disabled: off,
    onFiles: (files) => addFiles(files).then(redraw, (e) => toast.error(e.message || String(e))) });
  const source = field(t('settings_panorama.source'), select({ name: 'pano-source', label: t('settings_panorama.source'), value: ui.backdrop, disabled: off,
    options: [['auto', t('appearance.backdrop_auto')], ['scene', t('appearance.backdrop_scene')], ['panorama', t('settings_panorama.from_library')], ['image', t('appearance.backdrop_image')], ['screenshot', t('appearance.backdrop_screenshot')], ['game', t('settings_panorama.from_game')]],
    onChange: (backdrop) => { commit({ backdrop }); redraw(); } }));
  const time = field(t('settings_panorama.time_of_day'), select({ name: 'pano-time', label: t('settings_panorama.time_of_day'), value: ui.pano_time, disabled: off,
    options: [['auto', t('settings_panorama.time_auto')], ['dawn', t('settings_panorama.dawn')], ['day', t('settings_panorama.day')], ['dusk', t('settings_panorama.dusk')], ['night', t('settings_panorama.night')]],
    onChange: (pano_time) => commit({ pano_time }) }));
  const controls = sliders().map(([key, label, max, unit]) => field(label, slider({ name: key, label, min: 0, max, value: ui[key], unit, disabled: off, onInput: () => {}, onCommit: (v) => commit({ [key]: v }) })));
  const game = h('div');
  host.replaceChildren(...[source, game, time, ui.panoramas.length ? h('div', { class: 'pano-grid' }, ui.panoramas.map(tile)) : null, zone.el ?? zone, ...controls].filter(Boolean));
  if (ui.backdrop === 'game') api.list_game_panoramas().then((v) => { const row = gameRow(ui, redraw, v); if (row) game.replaceChildren(row); }, () => {});
}
