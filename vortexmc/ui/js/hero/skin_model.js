// The 3D player: skinview3d (vendored, MIT) loaded only after first paint. Rendered at the element's real size and
// supersampled (sharp on any screen), lit with a key light and an accent rim light, idle "breathing", the head turns
// toward the cursor anywhere in the window, drag to turn with inertia, click waves, double click holds a pose. Frame rate is capped (60 while you interact, 20 idle), it
// rests (no rendering) after 12 s untouched, pauses when nobody looks, survives a lost WebGL context, and releases the
// context on dispose. Anything that goes wrong throws or calls onLost, and the caller shows the flat picture.
import { t } from '../i18n.js';
import { BODY_SHARE, lookSettled, newLook, stepLook } from './look.js';
import { actSpine, newActs } from './gestures.js';
let loading = null;

export function loadLibrary() {
  loading ??= new Promise((resolve, reject) => {
    if (window.skinview3d) { resolve(window.skinview3d); return; }
    const s = document.createElement('script');
    s.src = new URL('../../vendor/skinview3d.bundle.js', import.meta.url).href;
    s.onload = () => (window.skinview3d ? resolve(window.skinview3d) : reject(new Error('The 3D viewer did not start')));
    s.onerror = () => { loading = null; reject(new Error('The 3D viewer could not be loaded')); };
    document.head.append(s);
  });
  return loading;
}

let webglKnown = null;
export function webglAvailable() {
  if (webglKnown !== null) return webglKnown;   // one throwaway context per run: creating and killing them is what some webviews dislike
  try {
    const c = document.createElement('canvas');
    const gl = c.getContext('webgl2') || c.getContext('webgl');
    gl?.getExtension('WEBGL_lose_context')?.loseContext();
    webglKnown = Boolean(gl);
  } catch { webglKnown = false; }
  return webglKnown;
}

const FAST_MS = 1000 / 60;
const IDLE_MS = 50;
const BUSY_FOR_MS = 3000;
const REST_AFTER_MS = 12000;   // nobody touched it: hold the pose and stop rendering until the cursor comes back

// Rendered pixels per CSS pixel by quality tier. high: at least 1.5 (smooth edges on 1x screens), at most 2.5 (cost
// on 4K/HiDPI); normal: the screen's own density; low: 1. A software renderer starts at normal; slow frames step down.
export const TIERS = ['high', 'normal', 'low'];
export const renderScale = (dpr = 1, tier = 'high') => {
  const d = dpr || 1;
  if (tier === 'low') return 1;
  if (tier === 'normal') return Math.min(2, d);
  return Math.min(2.5, Math.max(1.5, d));
};
// Is anything actually on the canvas? Reads one pixel column through the middle of the figure right after a frame
// (the drawing buffer is only valid then). A context that "works" but paints nothing (some webview/GPU combinations)
// is caught here, so the flat picture can stay on screen instead of an empty box.
// Returns 'ok', 'blank' (nothing drawn) or 'black' (the figure is there but every pixel of it is black: the skin
// texture or the lights are gone, which some Apple GPU / WebKit builds do after the page was switched).
function probeFigure(renderer, expectLight) {
  try {
    const gl = renderer.getContext();
    const w = gl.drawingBufferWidth; const h = gl.drawingBufferHeight;
    if (w < 4 || h < 4) return 'ok';
    const buf = new Uint8Array(4 * h);
    let seen = 0; let brightest = 0;
    for (const x of [Math.floor(w * 0.5), Math.floor(w * 0.42), Math.floor(w * 0.58), Math.floor(w * 0.36), Math.floor(w * 0.64)]) {
      gl.readPixels(x, 0, 1, h, gl.RGBA, gl.UNSIGNED_BYTE, buf);
      for (let i = 0; i < buf.length; i += 4) {
        if (buf[i + 3] <= 24) continue;
        seen += 1;
        brightest = Math.max(brightest, buf[i], buf[i + 1], buf[i + 2]);
      }
    }
    if (!seen) return 'blank';
    return expectLight && brightest <= 8 ? 'black' : 'ok';
  } catch { return 'ok'; }      // cannot read it: assume fine, the other safety nets still apply
}

// Brightest channel of the skin picture itself (0-255): a skin with real light in it must not render pitch black.
export function skinLight(image) {
  try {
    const c = document.createElement('canvas');
    c.width = 64; c.height = 64;
    const g = c.getContext('2d', { willReadFrequently: true });
    g.drawImage(image, 0, 0);
    const d = g.getImageData(0, 0, 64, 64).data;
    let max = 0;
    for (let i = 0; i < d.length; i += 4) if (d[i + 3] > 24) max = Math.max(max, d[i], d[i + 1], d[i + 2]);
    return max;
  } catch { return 0; }
}

export function describeRenderer(renderer) {
  try {
    const gl = renderer.getContext();
    const info = gl.getExtension('WEBGL_debug_renderer_info');
    return `${info ? gl.getParameter(info.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER)} ${gl.drawingBufferWidth}x${gl.drawingBufferHeight}`;
  } catch { return t('hero_skin_model.unknown_renderer'); }
}

const SLOW_MS = 14;             // a frame that takes longer than this, on average, costs too much: step down a tier
const SAMPLE = 12;

function softwareRenderer(renderer) {
  try {
    const gl = renderer.getContext();
    const info = gl.getExtension('WEBGL_debug_renderer_info');
    const name = String(info ? gl.getParameter(info.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER));
    return /swiftshader|llvmpipe|software|basic render/i.test(name);
  } catch { return false; }
}

// WebKit (WebKitGTK on Linux, WKWebView on macOS) sometimes shows a WebGL canvas black or stale after the page
// around it changed, even though the GL picture itself is fine (readPixels sees it). There the figure is presented
// through a plain 2D canvas that copies each frame, which those webviews always show correctly. Chromium (WebView2)
// shows the WebGL canvas directly.
export const defaultPresent = () => {
  const ua = navigator.userAgent || '';
  return /AppleWebKit/.test(ua) && !/Chrome|Chromium|Edg\//.test(ua) ? 'copy' : 'direct';
};

const hexToInt = (hex) => (/^#[0-9a-f]{6}$/i.test(hex ?? '') ? parseInt(hex.slice(1), 16) : null);

export async function createModel({ canvas, width, height, skin, variant, accent, startYaw = 0, zoom = 0.9, lift = 0, onLost, onQuality, onPainted, onBlank, attempt = 0, present = defaultPresent() }) {
  const cb = { onLost, onQuality, onPainted, onBlank };   // swapped by configure() when the shared model moves to another page
  const sv = await loadLibrary();
  const viewer = new sv.SkinViewer({
    canvas, width, height, renderPaused: true, fov: 30, zoom,
    pixelRatio: renderScale(window.devicePixelRatio, 'normal'),
    preserveDrawingBuffer: true,            // the picture survives the webview recycling its compositor layer (tab/page switches)
  });
  // The library's own post-processing (half-float render targets + a depth texture + FXAA) is what some Apple GPU /
  // WebKit combinations draw nothing with, at random. We supersample instead, so attempt 0 renders straight to the
  // canvas; if that ever draws nothing the stage rebuilds with the library's own path (attempt 1).
  if (attempt === 0) {
    viewer.renderer.outputColorSpace = 'srgb-linear';   // the library's path writes without the final sRGB encode; keep the same colours
    viewer.render = () => viewer.renderer.render(viewer.scene, viewer.camera);
  }
  // What the page shows: the GL canvas itself, or (copy) a 2D canvas on top that receives every frame. In copy mode
  // the GL canvas stays underneath at opacity 0 so dragging still reaches the library's controls.
  canvas.classList.add('gl-src');
  const el = document.createElement('div');
  el.className = 'gl-wrap';
  el.dataset.present = present;
  el.append(canvas);
  let copy = null; let copyCtx = null;
  if (present === 'copy') {
    copy = document.createElement('canvas');
    copy.className = 'gl-copy';
    copy.setAttribute('aria-hidden', 'true');
    copyCtx = copy.getContext('2d');
    el.append(copy);
  }
  const blit = () => {
    if (!copy) return;
    const w = canvas.width; const h = canvas.height;
    if (copy.width !== w || copy.height !== h) { copy.width = w; copy.height = h; }
    copyCtx.clearRect(0, 0, w, h);
    copyCtx.drawImage(canvas, 0, 0);
  };
  const baseRender = viewer.render.bind(viewer);
  viewer.render = () => { baseRender(); blit(); };
  let tier = softwareRenderer(viewer.renderer) ? 'normal' : 'high';
  const applyTier = () => { viewer.pixelRatio = renderScale(window.devicePixelRatio, tier); cb.onQuality?.(tier); };
  applyTier();
  let slowSum = 0; let slowN = 0;
  const measure = (ms) => {                              // adaptive quality: never cost more than the machine can give
    slowSum += ms; slowN += 1;
    if (slowN < SAMPLE) return;
    const avg = slowSum / slowN; slowSum = 0; slowN = 0;
    const i = TIERS.indexOf(tier);
    if (avg > SLOW_MS && i < TIERS.length - 1) { tier = TIERS[i + 1]; applyTier(); }
  };
  await viewer.loadSkin(skin, { model: variant === 'slim' ? 'slim' : 'default' });
  viewer.controls.enableZoom = false;
  viewer.controls.enablePan = false;
  viewer.controls.enableDamping = true;
  viewer.controls.dampingFactor = 0.12;
  viewer.controls.minPolarAngle = Math.PI * 0.42;     // turn left and right freely, tilt only a little
  viewer.controls.maxPolarAngle = Math.PI * 0.58;
  viewer.playerWrapper.rotation.y = startYaw;
  viewer.playerWrapper.position.y = lift;

  // Light: softer ambient, a warm-neutral key from the upper left, a rim in the scene accent from behind.
  const Point = viewer.cameraLight.constructor;
  viewer.globalLight.intensity = 1.55;
  viewer.cameraLight.intensity = 0;
  const key = new Point(0xffffff, 2.1, 0, 0);
  key.position.set(-30, 42, 48);
  const rim = new Point(hexToInt(accent) ?? 0xffffff, 1.5, 0, 0);
  rim.position.set(26, 22, -46);
  viewer.scene.add(key, rim);

  // Head look. Targets are angles in camera space (where the cursor is on screen), turned into model space each frame
  // so the head keeps looking at you after the figure was dragged around. The springs live in look.js.
  const look = newLook();
  let want = { yaw: 0, pitch: 0 };
  let stepped = performance.now();
  const acts = newActs();
  const idle = new sv.IdleAnimation();
  idle.addAnimation((player) => {
    const now = performance.now();
    const cam = viewer.camera.position;
    look.tyaw = want.yaw + Math.atan2(cam.x, cam.z) - viewer.playerWrapper.rotation.y;
    look.tpitch = want.pitch;
    stepLook(look, Math.min(0.1, (now - stepped) / 1000));
    stepped = now;
    player.rotation.y = look.body.x;
    player.skin.head.rotation.y = look.yaw.x - look.body.x;
    player.skin.head.rotation.x = look.pitch.x;
    actSpine(acts, player, now);
  });
  idle.speed = 0.8;
  viewer.animation = idle;

  let busyUntil = 0;
  let last = 0;
  let lastTouch = performance.now();
  let resting = false;
  let looping = true;
  let lost = false;
  let checks = 1; let blankFrames = 0; let painted = false;
  let skinLightNow = skinLight(skin);
  let expectLight = skinLightNow >= 40;
  const draw = viewer.draw.bind(viewer);
  viewer.draw = () => {                                  // frame cap: skipped frames only re-arm the next one
    if (lost || viewer.disposed) { looping = false; return; }
    const now = performance.now();
    if (resting) { looping = false; viewer.animationID = null; return; }   // no re-arm: zero cost until wake()
    looping = true;
    if (now - last < (now < busyUntil ? FAST_MS : IDLE_MS) - 1) { viewer.animationID = requestAnimationFrame(() => viewer.draw()); return; }
    last = now;
    try { draw(); } catch (e) { looping = false; lost = true; cb.onLost?.(e); return; }
    measure(performance.now() - now);
    if (checks > 0) {                                    // the first frames after (re)start prove the canvas really shows the figure
      const seen = probeFigure(viewer.renderer, expectLight);
      if (seen === 'ok') { checks = 0; blankFrames = 0; if (!painted) { painted = true; cb.onPainted?.(); } }
      else if (++blankFrames >= 6) {
        checks = 0; lost = true; looping = false;
        cb.onBlank?.(`${seen}, ${describeRenderer(viewer.renderer)}, skin light ${skinLightNow}`, seen);
        return;
      }
    }
    if (now > busyUntil && now - lastTouch > REST_AFTER_MS && lookSettled(look) && !acts.wave) resting = true;   // this frame is the held pose
  };
  const wake = (ms = BUSY_FOR_MS) => {
    if (lost || viewer.disposed) return;
    const now = performance.now();
    busyUntil = Math.max(busyUntil, now + ms); lastTouch = now; resting = false;
    if (!looping && !viewer.renderPaused) { looping = true; viewer.animationID = null; viewer.draw(); }
  };
  const onCtxLost = (e) => { e.preventDefault(); lost = true; looping = false; cb.onLost?.(new Error('WebGL context lost')); };
  canvas.addEventListener('webglcontextlost', onCtxLost);
  try { viewer.render(); } catch (e) { canvas.removeEventListener('webglcontextlost', onCtxLost); viewer.dispose(); throw e; }

  return {
    viewer,
    get tier() { return tier; },
    attempt,
    present,
    canvas,
    el,
    /** Point the shared model at a new host page: new callbacks, rim colour, zoom and pose; proves it paints again. */
    configure(next) {
      Object.assign(cb, { onLost: next.onLost, onQuality: next.onQuality, onPainted: next.onPainted, onBlank: next.onBlank });
      if (next.accent) rim.color.setHex(hexToInt(next.accent) ?? 0xffffff);
      if (next.zoom) viewer.zoom = next.zoom;
      if (typeof next.startYaw === 'number') viewer.playerWrapper.rotation.y = next.startYaw;
      if (typeof next.lift === 'number') viewer.playerWrapper.position.y = next.lift;
      painted = false; checks = 1; blankFrames = 0;
      cb.onQuality?.(tier);
    },
    get lost() { return lost || viewer.renderer.getContext().isContextLost(); },
    /** yaw, pitch in radians: the direction of the cursor seen from the figure's eyes. */
    lookAt(yaw, pitch) { want = { yaw, pitch }; wake(); },
    poke() { wake(); },
    wave() { acts.wave = performance.now(); wake(2400); },
    togglePose() { acts.pose = !acts.pose; wake(1600); },
    /** Show a cape picture, or none. */
    async setCape(image) {
      if (lost || viewer.disposed) return;
      if (image) await viewer.loadCape(image); else viewer.loadCape(null);
      wake(600);
    },
    turn(radians) { viewer.playerWrapper.rotation.y += radians; wake(); },
    /** Swap the picture (skin page preview) without a new WebGL context. */
    async setSkin(image, kind) {
      if (lost || viewer.disposed) return;
      await viewer.loadSkin(image, { model: kind === 'slim' ? 'slim' : 'default' });
      skinLightNow = skinLight(image); expectLight = skinLightNow >= 40; checks = 1; blankFrames = 0;
      wake();
    },
    resize(w, h) { if (lost || viewer.disposed || w < 2 || h < 2) return; checks = 1; viewer.setSize(w, h); viewer.pixelRatio = renderScale(window.devicePixelRatio, tier); try { viewer.render(); } catch { /* lost: onLost handles it */ } wake(600); },
    /** Paused while hidden; on return always draws one fresh frame (a hidden webview may drop the picture). */
    setActive(active) {
      if (viewer.disposed || lost) return;
      viewer.renderPaused = !active;
      if (active) { checks = 1; blankFrames = 0; try { viewer.render(); } catch { /* handled by onLost */ } wake(); }
    },
    dispose() {
      canvas.removeEventListener('webglcontextlost', onCtxLost);
      try { viewer.renderPaused = true; viewer.dispose(); viewer.renderer?.forceContextLoss?.(); } catch { /* already gone */ }
    },
  };
}
