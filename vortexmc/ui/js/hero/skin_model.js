// The 3D player: skinview3d (vendored, MIT) loaded only after first paint. Idle animation, head follows the cursor,
// drag to turn. Rendering is capped (60 fps while you interact, 20 when idle), pauses when nobody looks, and the
// WebGL context is released on dispose. Anything that goes wrong throws, and the caller shows the flat picture.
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

export function webglAvailable() {
  try {
    const c = document.createElement('canvas');
    const gl = c.getContext('webgl2') || c.getContext('webgl');
    gl?.getExtension('WEBGL_lose_context')?.loseContext();
    return Boolean(gl);
  } catch { return false; }
}

const FAST_MS = 1000 / 60;
const IDLE_MS = 50;
const BUSY_FOR_MS = 3000;
const REST_AFTER_MS = 12000;   // nobody touched it: hold the pose and stop rendering until the cursor comes back

export async function createModel({ canvas, width, height, skin, variant, startYaw = -0.5 }) {
  const sv = await loadLibrary();
  const viewer = new sv.SkinViewer({
    canvas, width, height, renderPaused: true, fov: 36, zoom: 0.95,
    pixelRatio: Math.min(window.devicePixelRatio || 1, 2),
  });
  await viewer.loadSkin(skin, { model: variant === 'slim' ? 'slim' : 'default' });
  viewer.controls.enableZoom = false;
  viewer.controls.enablePan = false;
  viewer.controls.minPolarAngle = Math.PI * 0.4;     // turn left and right freely, tilt only a little
  viewer.controls.maxPolarAngle = Math.PI * 0.6;
  viewer.playerWrapper.rotation.y = startYaw;

  const look = { x: 0, y: 0, tx: 0, ty: 0 };
  const idle = new sv.IdleAnimation();
  idle.addAnimation((player) => {
    look.x += (look.tx - look.x) * 0.12;
    look.y += (look.ty - look.y) * 0.12;
    player.skin.head.rotation.y = look.x;
    player.skin.head.rotation.x = look.y;
  });
  viewer.animation = idle;

  let busyUntil = 0;
  let last = 0;
  let lastTouch = performance.now();
  let resting = false;
  let looping = true;
  const draw = viewer.draw.bind(viewer);
  viewer.draw = () => {                                  // frame cap: skipped frames only re-arm the next one
    const now = performance.now();
    if (resting) { looping = false; return; }            // no re-arm: zero cost until wake()
    looping = true;
    if (now - last < (now < busyUntil ? FAST_MS : IDLE_MS) - 1) { viewer.animationID = requestAnimationFrame(() => viewer.draw()); return; }
    last = now;
    draw();
    if (now > busyUntil && now - lastTouch > REST_AFTER_MS) resting = true;   // this frame is the held pose
  };
  const wake = (ms = BUSY_FOR_MS) => {
    const now = performance.now();
    busyUntil = now + ms; lastTouch = now; resting = false;
    if (!looping && !viewer.disposed && !viewer.renderPaused) { looping = true; viewer.draw(); }
  };
  viewer.render();
  return {
    viewer,
    /** nx, ny in -1..1: where the cursor is relative to the figure. */
    lookAt(nx, ny) { look.tx = Math.max(-1, Math.min(1, nx)) * 0.7; look.ty = Math.max(-1, Math.min(1, ny)) * 0.35; wake(); },
    poke() { wake(); },
    turn(radians) { viewer.playerWrapper.rotation.y += radians; wake(); },
    setActive(active) { if (viewer.disposed) return; viewer.renderPaused = !active; if (active) wake(); },
    dispose() {
      try { viewer.renderPaused = true; viewer.renderer?.forceContextLoss?.(); viewer.dispose(); } catch { /* already gone */ }
    },
  };
}
