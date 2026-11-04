// The player figure on the hero: the flat picture at once, the 3D model fading in after first paint. Owns the
// name tag, pointer/keyboard turning and the pause rules. The flat picture stays underneath until the model has
// really drawn, and comes back whenever the model is lost, so the figure never disappears. dispose() releases WebGL.
import { api } from '../api.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { loadImage } from '../components/skinhead.js';
import { drawDefaultSkin } from './skin_default.js';
import { flatFigure } from './skin_flat.js';
import { createModel, webglAvailable } from './skin_model.js';

const skins = new Map();   // account id + skin url + name -> {image, variant}
const EYE_DEPTH = 700;     // how far "behind the screen" the figure stands, in CSS px: sets how strongly it turns
const MAX_REBUILDS = 2;    // a lost WebGL context is rebuilt this often, then the flat picture stays

export function forgetSkin(accountId) {
  for (const key of skins.keys()) if (key.startsWith(`${accountId}|`)) skins.delete(key);
}

// The active profile's skin: a custom one if the player set it (offline profiles keep it in VortexMC; Microsoft
// profiles their own once sign-in is on), else a generated default. Any failure falls back to the generated one.
export async function resolveSkin(account, accent) {
  const key = `${account?.id ?? ''}|${account?.skin_url ?? ''}|${account?.name ?? ''}`;
  if (skins.has(key)) return skins.get(key);
  let found = null;
  if (account?.id && (account.type === 'microsoft' || account.skin_url)) {
    try {
      const p = await api.get_skin_profile(account.id);
      const image = p.skin ? await loadImage(p.skin) : null;
      if (image) found = { image, variant: p.variant === 'slim' ? 'slim' : 'classic', custom: true };
    } catch { /* offline, expired or removed: use the default */ }
  }
  found ??= { image: drawDefaultSkin(account?.name ?? 'player', accent), variant: 'classic', custom: false };
  skins.set(key, found);
  return found;
}

// Where the cursor is, seen from the figure's eyes: yaw/pitch in radians. Works anywhere in the window.
export function lookAngles(cx, cy, rect, depth = EYE_DEPTH) {
  const ex = rect.left + rect.width / 2;
  const ey = rect.top + rect.height * 0.2;          // eye line: the head is the top fifth of the figure
  return { yaw: Math.atan2(cx - ex, depth), pitch: Math.atan2(cy - ey, depth) };
}

export function mountStage({ account, accent, mode, scene }) {
  const label = account ? `${account.name}'s player model` : 'Player model';
  const flatHost = h('div', { class: 'scene-flat-host' });
  const glHost = h('div', { class: 'scene-gl-host', hidden: true });
  const shadow = h('div', { class: 'scene-ground', 'aria-hidden': 'true' });
  const skinLink = account?.id ? h('a', { class: 'scene-tag-edit', href: `#/skin?id=${encodeURIComponent(account.id)}`, 'aria-label': `Change ${account.name}'s skin`, title: 'Change skin' }, icon('pencil')) : null;
  const tag = h('div', { class: 'scene-tag' }, h('span', { class: 'scene-tag-name' }, account?.name ?? 'Player'), skinLink);
  const figure = h('div', { class: 'scene-figure', role: 'img', 'aria-label': mode === 'model' ? `${label}. Drag or use the arrow keys to turn it.` : label,
    tabindex: mode === 'model' ? '0' : null }, shadow, flatHost, glHost);
  const el = h('div', { class: 'scene-stage' }, figure, tag);
  let model = null;
  let disposed = false;
  let active = true;
  let rebuilds = 0;
  let skin = null;
  let pointer = null;           // last cursor position in the window, so a fresh model looks the right way at once
  let ro = null;

  const showFlat = () => { flatHost.classList.remove('is-behind'); glHost.classList.remove('is-in'); };
  const aim = () => {
    if (!model || !pointer) return;
    const a = lookAngles(pointer.x, pointer.y, figure.getBoundingClientRect());
    model.lookAt(a.yaw, a.pitch);
  };
  // The whole window, not just the hero: the figure follows the cursor wherever it goes, and looks back at you
  // (straight ahead) when it leaves the window. Passive listeners, nothing runs while the model is resting.
  const onMove = (e) => { pointer = { x: e.clientX, y: e.clientY }; if (active) aim(); };
  const onLeave = (e) => { if (!e.relatedTarget) { pointer = null; model?.lookAt(0, 0); } };
  const onKey = (e) => {
    const d = { ArrowLeft: -0.3, ArrowRight: 0.3 }[e.key];
    if (d) { e.preventDefault(); model?.turn(d); }
  };

  // Wait until the figure has a real size (the router puts the page in after it is built), so the canvas is never
  // created small and stretched.
  const sized = () => new Promise((resolve) => {
    const ok = () => { const r = figure.getBoundingClientRect(); return r.width >= 40 && r.height >= 80 ? r : null; };
    const now = ok();
    if (now) { resolve(now); return; }
    const o = new ResizeObserver(() => { const r = ok(); if (r) { o.disconnect(); resolve(r); } });
    o.observe(figure);
  });

  // Compiling shaders can block for a moment on slow machines: start when the main thread is idle, and never for a
  // page that is already leaving.
  const SETTLE_MS = 600;   // a player who only passes through Home never pays for the 3D start
  const idle = () => new Promise((r) => setTimeout(() => (typeof requestIdleCallback === 'function' ? requestIdleCallback(() => r(), { timeout: 1200 }) : r()), SETTLE_MS));
  const leaving = () => !figure.isConnected || Boolean(figure.closest('[inert]'));

  async function build() {
    await sized();
    await idle();
    if (disposed || leaving()) return;
    const box = figure.getBoundingClientRect();
    const canvas = h('canvas', { class: 'scene-gl', 'aria-hidden': 'true' });
    glHost.replaceChildren(canvas);
    try {
      model = await createModel({ canvas, width: Math.round(box.width), height: Math.round(box.height), skin: skin.image, variant: skin.variant, accent, onLost: lost,
        onQuality: (tier) => { el.dataset.quality = tier; },
        // The flat picture stays up until the canvas has really drawn the figure; an empty canvas hands it back.
        onPainted: () => { flatHost.classList.add('is-behind'); glHost.classList.add('is-in'); },
        onBlank: (detail) => blank(detail) });
    } catch (e) { fail(e); return; }
    if (disposed) { model.dispose(); model = null; return; }
    glHost.hidden = false;
    el.dataset.render = 'model';
    model.setActive(active);
    aim();
  }
  let blanks = 0;
  function blank(detail) {           // the canvas drew nothing: tell the log which graphics stack, show the flat figure, try once more
    api.report_ui_error(`3D player model drew nothing (${detail}, quality ${el.dataset.quality ?? '?'})`, '').catch(() => {});
    blanks += 1;
    lost();
    if (blanks >= 2) { rebuilds = MAX_REBUILDS; el.dataset.render = 'flat'; }
  }
  function lost() {
    showFlat();
    const old = model; model = null;
    setTimeout(() => old?.dispose(), 0);
    if (disposed) return;
    if (rebuilds < MAX_REBUILDS) { rebuilds += 1; setTimeout(() => { if (!disposed && active) build(); else if (!disposed) pendingRebuild = true; }, 300); return; }
    el.dataset.render = 'flat';
  }
  let pendingRebuild = false;
  function fail(e) {
    model?.dispose(); model = null;
    glHost.replaceChildren(); glHost.hidden = true;
    showFlat();
    el.dataset.render = 'flat';
    api.report_ui_error(`3D player model unavailable: ${e?.message ?? e}`, '').catch(() => {});
  }

  async function start() {
    // The default skin uses the app accent (not the scene's), so it looks the same here and on the skin page.
    skin = await resolveSkin(account, getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() || accent);
    if (disposed) return;
    flatHost.replaceChildren(flatFigure(skin.image, skin.variant));
    el.dataset.skin = skin.custom ? 'custom' : 'default';
    if (mode !== 'model' || !webglAvailable()) { el.dataset.render = 'flat'; return; }
    // Two frames after first paint: the page is up before any WebGL work starts.
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    if (disposed) return;
    figure.addEventListener('pointerdown', () => model?.poke());
    figure.addEventListener('keydown', onKey);
    window.addEventListener('pointermove', onMove, { passive: true });
    document.addEventListener('pointerout', onLeave, { passive: true });
    ro = new ResizeObserver(() => { const r = figure.getBoundingClientRect(); model?.resize(Math.round(r.width), Math.round(r.height)); });
    ro.observe(figure);
    await build();
  }
  start().catch((e) => fail(e));

  return {
    el,
    state: {
      setActive(on) {
        active = on;
        if (!on) { model?.setActive(false); return; }
        if (model?.lost) { lost(); return; }                // the webview dropped the context while hidden
        if (pendingRebuild && !model) { pendingRebuild = false; build(); return; }
        model?.setActive(true); aim();
      },
    },
    dispose() {
      disposed = true;
      window.removeEventListener('pointermove', onMove);
      document.removeEventListener('pointerout', onLeave);
      ro?.disconnect();
      model?.dispose(); model = null;
    },
  };
}
