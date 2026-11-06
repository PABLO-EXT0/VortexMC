// The player figure on the hero: the flat picture at once, the 3D model fading in after first paint. Owns the
// name tag, pointer/keyboard turning and the pause rules. The flat picture stays underneath until the model has
// really drawn, and comes back whenever the model is lost, so the figure never disappears. The 3D model itself is
// shared for the whole run (model_pool.js): dispose() hands it back instead of destroying the WebGL context.
import { api } from '../api.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { loadImage } from '../components/skinhead.js';
import { drawDefaultSkin } from './skin_default.js';
import { flatFigure } from './skin_flat.js';
import { webglAvailable } from './skin_model.js';
import { borrowModel, modelReady } from './model_pool.js';
import { lookTarget, lookSettled, newLook, stepLook } from './look.js';
import { gestures } from './gestures.js';
import { outsideCursor } from './outside_cursor.js';
import { t } from '../i18n.js';

const skins = new Map();   // account id + skin url + name -> {image, variant}
const STAGE_ZOOM = 0.72;   // the whole figure in frame, with room above the head for the name tag
const STAGE_LIFT = -2;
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

const mediaImage = (name) => new Promise((resolve) => {
  if (!name) { resolve(null); return; }
  const img = new Image();
  img.onload = () => resolve(img);
  img.onerror = () => resolve(null);
  img.src = window.__vxTheme.mediaUrl(name);
});

// The settings' skin source, on top of the account's skin: a custom PNG, or a flat cutout. A file that went missing falls
// back to the account, so the figure never disappears.
export async function resolveHeroSkin(ui, account, accent) {
  if (ui?.skin_source === 'flat' && ui.flat_file) {
    const flat = await mediaImage(ui.flat_file);
    if (flat) return { image: flat, variant: 'classic', custom: true, cutout: true };
  }
  if (ui?.skin_source === 'custom' && ui.skin_file) {
    const [image, cape] = await Promise.all([mediaImage(ui.skin_file), mediaImage(ui.cape_file)]);
    if (image) return { image, cape, variant: ui.skin_variant === 'slim' ? 'slim' : 'classic', custom: true };
  }
  return resolveSkin(account, accent);
}

// Flat pictures lean toward the cursor with the same springs as the 3D head. Frames run only until it has settled.
function leanFigure(target) {
  const look = newLook();
  let raf = 0; let last = 0;
  const frame = (now) => {
    raf = 0;
    stepLook(look, Math.min(0.1, (now - last) / 1000 || 0.016)); last = now;
    target.style.transform = `perspective(900px) rotateY(${(look.yaw.x * 0.28).toFixed(4)}rad) rotateX(${(-look.pitch.x * 0.28).toFixed(4)}rad)`;
    if (!lookSettled(look)) raf = requestAnimationFrame(frame);
  };
  return {
    lookAt(yaw, pitch) { look.tyaw = yaw; look.tpitch = pitch; if (!raf) { last = performance.now(); raf = requestAnimationFrame(frame); } },
    dispose() { cancelAnimationFrame(raf); },
  };
}

export function mountStage({ account, accent, mode, ui = null }) {
  const label = account ? t('hero_stage.name_s_player_model', { name: account.name }) : t('hero_stage.player_model');
  const flatHost = h('div', { class: 'scene-flat-host' });
  const glHost = h('div', { class: 'scene-gl-host', hidden: true });
  const shadow = h('div', { class: 'scene-ground', 'aria-hidden': 'true' });
  const skinLink = account?.id ? h('a', { class: 'scene-tag-edit', href: `#/skin?id=${encodeURIComponent(account.id)}`, 'aria-label': t('hero_stage.change_name_s_skin', { name: account.name }), title: t('hero_stage.change_skin') }, icon('pencil')) : null;
  const tag = h('div', { class: 'scene-tag' }, h('span', { class: 'scene-tag-name' }, account?.name ?? t('common.player')), skinLink);
  const figure = h('div', { class: 'scene-figure', role: 'img', 'aria-label': mode === 'model' ? t('hero_stage.label_drag_or_use_the_arrow', { label }) : label,
    tabindex: mode === 'model' ? '0' : null }, shadow, flatHost, glHost);
  const el = h('div', { class: 'scene-stage' }, figure, tag);
  let model = null;
  let disposed = false;
  let active = true;
  let rebuilds = 0;
  let skin = null;
  let pointer = null;           // last cursor position in the window, so a fresh model looks the right way at once
  let ro = null;
  let lease = null;            // the shared 3D model, borrowed while this page shows it
  let offGestures = null;

  let lean = null;
  const showFlat = () => { flatHost.classList.remove('is-behind'); glHost.classList.remove('is-in'); };
  const aimAt = (a) => { model?.lookAt(a.yaw, a.pitch); lean?.lookAt(a.yaw, a.pitch); };
  const aim = () => {
    if (!pointer) return;
    aimAt(lookTarget(pointer.x, pointer.y, figure.getBoundingClientRect(), { width: innerWidth, height: innerHeight }));
  };
  const rest = () => { pointer = null; aimAt({ yaw: 0, pitch: 0 }); };
  // The whole window, not just the hero: the figure follows the cursor wherever it goes, and eases back to looking ahead
  // when it leaves the window or the window loses focus. Passive listeners: nothing runs while the model is resting.
  const outside = outsideCursor({ enabled: Boolean(ui?.track_outside), onPoint: (p) => { pointer = p; if (active) aim(); } });
  const onMove = (e) => { outside.back(); pointer = { x: e.clientX, y: e.clientY }; if (active) aim(); };
  const onLeave = (e) => { if (!e.relatedTarget) { rest(); outside.left(); } };
  const onBlur = () => { if (!outside.on) rest(); };
  const onKey = (e) => {
    const d = { ArrowLeft: -0.3, ArrowRight: 0.3 }[e.key];
    if (d) { e.preventDefault(); model?.turn(d); }
    if (e.key === 'Enter') model?.wave();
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
    if (!modelReady()) await idle();      // the first build waits for a quiet moment; later visits reuse the model at once
    if (disposed || leaving()) return;
    const box = figure.getBoundingClientRect();
    try {
      lease = await borrowModel({ width: Math.round(box.width), height: Math.round(box.height), skin: skin.image, variant: skin.variant, accent, attempt: blanks, present: blackFixes ? 'copy' : undefined,
        cape: skin.cape ?? null, startYaw: 0, zoom: STAGE_ZOOM, lift: STAGE_LIFT, onLost: lost,
        onQuality: (tier) => { el.dataset.quality = tier; },
        // The flat picture stays up until the canvas has really drawn the figure; an empty canvas hands it back.
        onPainted: () => { flatHost.classList.add('is-behind'); glHost.classList.add('is-in'); },
        onBlank: (detail, kind) => blank(detail, kind),
        onStolen: () => { lease = null; model = null; showFlat(); } });
      model = lease.model;
      lease.el.classList.add('scene-gl');
      lease.el.classList.remove('skin-preview-gl');
      lease.el.setAttribute('aria-hidden', 'true');
      glHost.replaceChildren(lease.el);
    } catch (e) { fail(e); return; }
    if (disposed) { lease?.release(); lease = null; model = null; return; }
    glHost.hidden = false;
    el.dataset.render = 'model';
    model.setActive(active);
    aim();
  }
  let blanks = 0;
  let blackFixes = 0;
  function blank(detail, kind) {     // the canvas drew nothing (or only black): log which graphics stack, show the flat figure, retry
    api.report_ui_error(`3D player model drew nothing (${detail}, quality ${el.dataset.quality ?? '?'}, attempt ${blanks})`, '').catch(() => {});
    if (kind === 'black' && blackFixes < 2) {
      // The figure was drawn but its skin came out black: build a fresh context with the skin read again from disk.
      blackFixes += 1;
      showFlat();
      lease?.discard(); lease = null; model = null;
      if (account?.id) forgetSkin(account.id);
      setTimeout(async () => {
        if (disposed) return;
        skin = await resolveSkin(account, getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() || accent);
        if (!disposed) build();
      }, 200);
      return;
    }
    blanks += 1;
    if (blanks >= 2) {               // two different render paths failed: the flat figure is the answer on this machine
      showFlat();
      lease?.discard(); lease = null; model = null;
      el.dataset.render = 'flat';
      return;
    }
    lost();
  }
  function lost() {
    showFlat();
    lease?.discard(); lease = null; model = null;
    if (disposed) return;
    if (rebuilds < MAX_REBUILDS) { rebuilds += 1; setTimeout(() => { if (!disposed && active) build(); else if (!disposed) pendingRebuild = true; }, 300); return; }
    el.dataset.render = 'flat';
  }
  let pendingRebuild = false;
  function fail(e) {
    lease?.discard(); lease = null; model = null;
    glHost.replaceChildren(); glHost.hidden = true;
    showFlat();
    el.dataset.render = 'flat';
    api.report_ui_error(`3D player model unavailable: ${e?.message ?? e}`, '').catch(() => {});
  }

  const listen = () => {
    window.addEventListener('pointermove', onMove, { passive: true });
    document.addEventListener('pointerout', onLeave, { passive: true });
    window.addEventListener('blur', onBlur);
  };

  async function start() {
    // The default skin uses the app accent (not the scene's), so it looks the same here and on the skin page.
    const color = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() || accent;
    skin = await resolveHeroSkin(ui, account, color);
    if (disposed) return;
    el.dataset.skin = skin.custom ? 'custom' : 'default';
    if (skin.cutout) {                     // flat image mode: the player's PNG as it is, leaning toward the cursor
      const img = h('img', { class: 'scene-cutout', src: skin.image.src, alt: '', draggable: 'false' });
      flatHost.replaceChildren(img);
      el.dataset.render = 'flat';
      if (mode === 'model') { lean = leanFigure(img); listen(); }
      return;
    }
    flatHost.replaceChildren(flatFigure(skin.image, skin.variant));
    if (mode !== 'model' || !webglAvailable()) {
      el.dataset.render = 'flat';
      if (mode === 'model') { lean = leanFigure(flatHost.firstChild); listen(); }
      return;
    }
    // Two frames after first paint: the page is up before any WebGL work starts.
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    if (disposed) return;
    offGestures = gestures(figure, { onWave: () => model?.wave(), onPose: () => model?.togglePose() });
    figure.addEventListener('pointerdown', () => model?.poke());
    figure.addEventListener('keydown', onKey);
    listen();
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
      window.removeEventListener('blur', onBlur);
      outside.dispose(); lean?.dispose(); offGestures?.();
      ro?.disconnect();
      lease?.release(); lease = null; model = null;   // the model lives on, off screen, for the next visit
    },
  };
}
