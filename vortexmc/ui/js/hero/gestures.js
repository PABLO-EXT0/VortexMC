// The little things the figure does when touched: a wave and a held pose. Small enough to live next to the head look,
// and pure about time (now comes in), so a test can walk through them.
export const WAVE_MS = 1500;
const SETTLE = 0.16;

export const newActs = () => ({ wave: 0, pose: false, poseAmount: 0 });

// 0 at the ends of the wave, 1 in the middle: the arm goes up, swings, comes down.
export const waveEnvelope = (t) => Math.min(1, Math.min(t, 1 - t) * 5);

export function actSpine(acts, player, now) {
  const arm = player.skin.rightArm;
  const left = player.skin.leftArm;
  acts.poseAmount += ((acts.pose ? 1 : 0) - acts.poseAmount) * SETTLE;
  const p = acts.poseAmount;
  if (p > 0.002) {                           // hand on hip, the other relaxed outward
    left.rotation.z += 0.5 * p;
    left.rotation.x += 0.2 * p;
    arm.rotation.z -= 0.18 * p;
  }
  if (!acts.wave) return;
  const t = (now - acts.wave) / WAVE_MS;
  if (t >= 1) { acts.wave = 0; return; }
  const e = waveEnvelope(t);
  arm.rotation.x = arm.rotation.x * (1 - e) + (Math.PI * 0.03) * e;
  arm.rotation.z = arm.rotation.z * (1 - e) + (-Math.PI * 0.86 + Math.sin(t * 22) * 0.2) * e;
}

// Click, drag and double click on one element. A press that moved or lasted is a drag and does nothing here (the viewer's
// own controls turn the figure); a clean click waits a moment in case a second one makes it a double click.
const CLICK_PX = 6;
const CLICK_MS = 320;
const DOUBLE_MS = 240;

export function gestures(el, { onWave, onPose }) {
  let down = null; let timer = 0;
  const press = (e) => { down = { x: e.clientX, y: e.clientY, t: performance.now() }; };
  const release = (e) => {
    if (!down) return;
    const clean = Math.hypot(e.clientX - down.x, e.clientY - down.y) < CLICK_PX && performance.now() - down.t < CLICK_MS;
    down = null;
    if (!clean) return;
    clearTimeout(timer);
    timer = setTimeout(onWave, DOUBLE_MS);
  };
  const double = () => { clearTimeout(timer); onPose(); };
  el.addEventListener('pointerdown', press);
  el.addEventListener('pointerup', release);
  el.addEventListener('dblclick', double);
  return () => { clearTimeout(timer); el.removeEventListener('pointerdown', press); el.removeEventListener('pointerup', release); el.removeEventListener('dblclick', double); };
}
