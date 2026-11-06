// Where the figure looks. Pure: no DOM, node tests drive it. The cursor is measured from the model's own place on screen and
// scaled by the room on the far side of the window, so the far edge is a full turn and the cursor near the face still reads.
// Two critically damped springs: the head goes first, the body follows late. Nothing here starts a frame by itself.
import { stepSpring } from '../motion/spring.js';

export const MAX_YAW = 1.22;     // about 70 degrees
export const MAX_PITCH = 0.61;   // about 35 degrees
export const BODY_SHARE = 0.32;  // how much of the turn the body takes
const REST = 0.002;
const HEAD = { k: 144, c: 24, m: 1 };  // critically damped: c = 2 * sqrt(k * m), so it arrives without a wobble
const BODY = { k: 49, c: 14, m: 1 };   // slower and critically damped too: the lag is what sells the turn

// Quick near the middle, flattening toward the edge: 0 at 0, 1 at 1.
const soft = (x) => (x * 1.4) / (0.4 + Math.abs(x));

export function lookTarget(cx, cy, rect, win) {
  const ex = rect.left + rect.width / 2;
  const ey = rect.top + rect.height * 0.2;           // eye line: the head is the top fifth of the figure
  const rx = Math.max(ex, win.width - ex, 1);
  const ry = Math.max(ey, win.height - ey, 1);
  const nx = Math.max(-1, Math.min(1, (cx - ex) / rx));
  const ny = Math.max(-1, Math.min(1, (cy - ey) / ry));
  return { yaw: soft(nx) * MAX_YAW, pitch: soft(ny) * MAX_PITCH };
}

export const newLook = () => ({ yaw: { x: 0, v: 0 }, pitch: { x: 0, v: 0 }, body: { x: 0, v: 0 }, tyaw: 0, tpitch: 0 });

export function stepLook(s, dt) {
  stepSpring(s.yaw, s.tyaw, dt, HEAD);
  stepSpring(s.pitch, s.tpitch, dt, HEAD);
  stepSpring(s.body, s.tyaw * BODY_SHARE, dt, BODY);
  return s;
}

export const lookSettled = (s) => [[s.yaw, s.tyaw], [s.pitch, s.tpitch], [s.body, s.tyaw * BODY_SHARE]]
  .every(([v, to]) => Math.abs(v.x - to) < REST && Math.abs(v.v) < REST);
