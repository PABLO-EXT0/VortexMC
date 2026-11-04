// The player figure on the hero: the flat picture at once, the 3D model fading in after first paint. Owns the
// name tag, pointer/keyboard turning and the pause rules. dispose() releases WebGL.
import { api } from '../api.js';
import { h } from '../components/dom.js';
import { loadImage } from '../components/skinhead.js';
import { drawDefaultSkin } from './skin_default.js';
import { flatFigure } from './skin_flat.js';
import { createModel, webglAvailable } from './skin_model.js';

const skins = new Map();   // account id + name -> {image, variant}

// The active profile's skin. Offline profiles get a generated default; Microsoft profiles their own skin once sign-in
// is on (it is off for now, so this path is only taken then). Any failure falls back to the generated one.
export async function resolveSkin(account, accent) {
  const key = `${account?.id ?? ''}|${account?.name ?? ''}`;
  if (skins.has(key)) return skins.get(key);
  let found = null;
  if (account?.type === 'microsoft') {
    try {
      const p = await api.get_skin_profile(account.id);
      const image = p.skin ? await loadImage(p.skin) : null;
      if (image) found = { image, variant: p.variant === 'slim' ? 'slim' : 'classic' };
    } catch { /* offline or expired: use the default */ }
  }
  found ??= { image: drawDefaultSkin(account?.name ?? 'player', accent), variant: 'classic' };
  skins.set(key, found);
  return found;
}

export function mountStage({ account, accent, mode, scene }) {
  const label = account ? `${account.name}'s player model` : 'Player model';
  const flatHost = h('div', { class: 'scene-flat-host' });
  const glHost = h('div', { class: 'scene-gl-host', hidden: true });
  const tag = h('div', { class: 'scene-tag' }, account?.name ?? 'Player');
  const el = h('div', { class: 'scene-stage', role: 'img', 'aria-label': mode === 'model' ? `${label}. Drag or use the arrow keys to turn it.` : label,
    tabindex: mode === 'model' ? '0' : null }, flatHost, glHost, tag);
  let model = null;
  let disposed = false;
  let active = true;
  const state = { setActive(on) { active = on; model?.setActive(on); } };

  async function start() {
    const skin = await resolveSkin(account, accent);
    if (disposed) return;
    flatHost.replaceChildren(flatFigure(skin.image, skin.variant));
    if (mode !== 'model' || !webglAvailable()) { el.dataset.render = 'flat'; return; }
    // Two frames after first paint: the page is up before any WebGL work starts.
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    if (disposed) return;
    try {
      const canvas = h('canvas', { class: 'scene-gl', 'aria-hidden': 'true' });
      glHost.append(canvas);
      const box = el.getBoundingClientRect();
      model = await createModel({ canvas, width: Math.max(120, Math.round(box.width)), height: Math.max(180, Math.round(box.height)), skin: skin.image, variant: skin.variant });
      if (disposed) { model.dispose(); model = null; return; }
      glHost.hidden = false;
      el.dataset.render = 'model';
      requestAnimationFrame(() => { flatHost.classList.add('is-behind'); glHost.classList.add('is-in'); });
      model.setActive(active);
      el.addEventListener('pointerdown', () => model?.poke());
      el.addEventListener('keydown', (e) => {
        const d = { ArrowLeft: -0.3, ArrowRight: 0.3 }[e.key];
        if (d) { e.preventDefault(); model?.turn(d); }
      });
      scene.addEventListener('pointermove', (e) => {
        const r = el.getBoundingClientRect();
        model?.lookAt((e.clientX - (r.left + r.width / 2)) / Math.max(r.width, 240), (e.clientY - (r.top + r.height * 0.18)) / Math.max(r.height, 240));
      });
    } catch (e) {
      model?.dispose(); model = null;
      el.querySelector('canvas')?.remove();
      glHost.hidden = true;
      el.dataset.render = 'flat';
      api.report_ui_error(`3D player model unavailable: ${e.message}`, '').catch(() => {});
    }
  }
  start().catch(() => { el.dataset.render = 'flat'; });
  return { el, state, dispose() { disposed = true; model?.dispose(); model = null; } };
}
