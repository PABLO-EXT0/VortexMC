// The picture behind the character. One engine, four kinds of source:
//   scene     painted voxel strips, each layer sliding at its own speed
//   strip     an equirectangular picture sliding sideways (it wraps at 360 degrees)
//   cube      six faces on a CSS 3D box (the player's six-face panorama, or the game's own title panorama)
//   still     one picture with parallax only (a single image, a screenshot)
// Rotation is a Web Animation on transform only, so after the first paint it costs the main thread nothing. It holds still
// under reduced motion or at speed 0, and pauses while nobody looks.
import { h } from '../../components/dom.js';
import { LAYERS, TILE, canvasUrl, paintLayer, paintSky, readColors } from './voxel.js';

const ROTATION_MS = 240000;    // one full turn at speed 50

const spin = (el, keyframes, ms) => el.animate?.(keyframes, { duration: ms, iterations: Infinity, easing: 'linear' }) ?? null;

export const applyControls = (host, c) => {
  const set = (k, v) => host.style.setProperty(k, v);
  set('--pano-blur', `${c.pano_blur}px`);
  set('--pano-dim', String(c.pano_dim / 100));
  set('--pano-sat', String(c.pano_saturation / 100));
  set('--pano-tint', String(c.pano_tint / 100));
  set('--pano-vignette', String(c.pano_vignette / 100));
  set('--pano-scrim', String(c.pano_scrim / 100));
};

export const rateOf = (speed) => Math.max(0, Number(speed) || 0) / 50;

async function sceneLayers({ time, seed }) {
  const colors = readColors(time);
  const sky = await canvasUrl(paintSky(colors, seed));
  const layers = await Promise.all(LAYERS.map(async (l) => ({ l, url: await canvasUrl(paintLayer(l, colors, seed)) })));
  return { sky, layers };
}

export function mountPanorama({ source, time = 'day', seed = 1, rotate = true, speed = 30 }) {
  const el = h('div', { class: 'pano', dataset: { kind: source.kind } });
  const anims = [];
  const urls = [];
  let disposed = false;
  let active = true;
  const rate = rateOf(speed);
  const run = (a) => {
    if (!a) return;
    a.playbackRate = rate || 1;
    if (!active) a.pause();
    anims.push(a);
  };
  const moving = rotate && rate > 0;

  function strip(url, cls, factor, ratio) {
    const layer = h('div', { class: `pano-strip ${cls}`, style: { aspectRatio: `${ratio * 2} / 1`, backgroundImage: `url("${url}")` } });
    el.append(layer);
    if (moving) run(spin(layer, [{ transform: 'translate3d(0, 0, 0)' }, { transform: 'translate3d(-50%, 0, 0)' }], ROTATION_MS / factor));
    return layer;
  }

  async function ready() {
    if (source.kind === 'scene') {
      const { sky, layers } = await sceneLayers({ time, seed });
      if (disposed) { [sky, ...layers.map((x) => x.url)].forEach((u) => u && URL.revokeObjectURL(u)); return; }
      urls.push(sky, ...layers.map((x) => x.url));
      el.append(h('div', { class: 'pano-sky', style: { backgroundImage: `url("${sky}")` } }));
      for (const { l, url } of layers) strip(url, `pano-layer pano-${l.id}`, l.speed, TILE.w / TILE.h);
    } else if (source.kind === 'strip') {
      strip(source.urls[0], 'pano-wide', 1, 2);
    } else if (source.kind === 'cube') {
      const box = h('div', { class: 'pano-box' }, source.urls.map((url, i) => h('img', { class: `pano-face pano-face-${i}`, src: url, alt: '', draggable: 'false' })));
      el.append(h('div', { class: 'pano-cube' }, box));
      if (moving) run(spin(box, [{ transform: 'translateZ(var(--pano-z)) rotateY(0deg)' }, { transform: 'translateZ(var(--pano-z)) rotateY(-360deg)' }], ROTATION_MS));
    } else {
      el.append(h('div', { class: 'pano-still', style: { backgroundImage: `url("${source.urls[0]}")` } }));
    }
    el.classList.add('is-in');
  }

  return {
    el,
    ready,
    get layers() { return [...el.querySelectorAll('.pano-near, .pano-mid, .pano-far, .pano-wide, .pano-still, .pano-cube')]; },
    setActive(on) { active = on; for (const a of anims) { if (on) a.play(); else a.pause(); } },
    dispose() { disposed = true; for (const a of anims) a.cancel(); for (const u of urls) if (u) URL.revokeObjectURL(u); el.remove(); },
  };
}

// What to show, from the backdrop setting and what exists. Pure apart from the url helper passed in.
export function pickPanorama({ backdrop, ui, gameFaces = null, mediaUrl }) {
  if (backdrop.kind !== 'scene') return { kind: 'still', urls: backdrop.urls.slice(0, 1) };
  if (ui.backdrop === 'game' && gameFaces?.length === 6) return { kind: 'cube', urls: gameFaces };
  if (ui.backdrop === 'panorama') {
    const record = (ui.panoramas ?? []).find((r) => r.id === ui.pano_id);
    if (record) {
      const urls = record.files.map(mediaUrl);
      return { kind: record.kind === 'cube' ? 'cube' : record.kind === 'equirect' ? 'strip' : 'still', urls };
    }
  }
  return { kind: 'scene', urls: [] };
}

export const timeOf = (setting, tintFor, hour) => (setting && setting !== 'auto' ? setting : tintFor(hour));
