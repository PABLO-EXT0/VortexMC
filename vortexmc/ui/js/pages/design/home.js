// Gallery: the Home pieces in every state. Static, so nothing launches.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge } from '../../components/ui.js';
import { chipState } from '../home/side.js';
import { LAYERS, canvasUrl, paintLayer, paintSky, readColors } from '../../hero/panorama/voxel.js';
import { t } from '../../i18n.js';

const CHIPS = [{ state: 'idle' }, { state: 'running' }, { updating: true }, { worst: 'red' }, { worst: 'amber' }];

const SAMPLE = { name: 'Fabric Daily', sub: 'Fabric 0.16.9' };   // i18n-ok: sample data
const launchFace = (phase, step, p) => {
  const fill = h('span', { class: 'launch-fill', style: { transform: `scaleX(${p})` } });
  return h('div', { class: 'launch', dataset: { phase } },
    h('button', { class: `btn btn-play launch-main ${phase === 'idle' ? 'btn-primary' : ''}`.trim(), type: 'button', tabindex: '-1' }, icon(phase === 'running' ? 'square' : 'play'), h('span', {}, phase === 'idle' ? t('home_launch.launch') : phase === 'preparing' ? t('play.preparing') : t('common.stop'))),
    h('span', { class: 'launch-pick' }, h('span', { class: 'launch-pick-text' }, h('span', { class: 'launch-pick-name' }, SAMPLE.name), h('span', { class: 'launch-pick-sub dim' }, SAMPLE.sub)), icon('chevron-down')),
    h('span', { class: 'launch-morph' }, h('span', { class: 'launch-step' }, step), h('span', { class: 'launch-meter' }, fill)));
};

function timeTile([time, label]) {
  const tile = h('div', { class: 'gx-pano' });
  const colors = readColors(time);
  Promise.all([paintSky(colors, 7), ...LAYERS.map((l) => paintLayer(l, colors, 7))].map(canvasUrl)).then((urls) => {
    tile.style.backgroundImage = urls.reverse().map((u) => `url("${u}")`).join(', ');
  });
  return h('figure', { class: 'gx-pano-box' }, tile, h('figcaption', { class: 'dim' }, label));
}

export default function () {
  return [
    h('section', { class: 'card stack' }, h('h2', { class: 'section-title' }, t('home_side.instances')),
      h('div', { class: 'row' }, CHIPS.map((c) => { const [id, kind, label] = chipState({ state: 'idle', ...c }); return badge(label, kind, { dot: id !== 'ready', live: id === 'running' }); }))),
    h('section', { class: 'scene-sample scene card stack' }, h('h2', { class: 'section-title' }, t('home_launch.launch')),
      launchFace('idle', '', 0), launchFace('preparing', t('home_status_panel.prepare_java'), 0.45), launchFace('running', '', 1)),
    h('section', { class: 'card stack' }, h('h2', { class: 'section-title' }, t('settings_panorama.time_of_day')),
      h('div', { class: 'gx-pano-row' }, [['dawn', t('settings_panorama.dawn')], ['day', t('settings_panorama.day')], ['dusk', t('settings_panorama.dusk')], ['night', t('settings_panorama.night')]].map(timeTile))),
  ];
}
