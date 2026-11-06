// Frame-rate guard for auto-degrade. Fed one timestamp per animation frame; says when the frame rate has stayed under
// the floor long enough to step effects down. Pure, so node can test it with made-up timestamps.
// - A window is `windowMs` long; `needSlow` slow windows in a row trigger a step (one page render or a garbage
//   collection never does).
// - A gap over `stallMs` (the window slept, a tab came back) throws the window away instead of counting it.
// - After a step, or after reset() (resume), nothing is judged for a while, so the new level gets a fair chance.
export const FPS_FLOOR = 45;

export function createFpsGuard({ min = FPS_FLOOR, windowMs = 1000, needSlow = 3, stallMs = 1000, graceMs = 1500, cooldownMs = 4000 } = {}) {
  let start = null, frames = 0, prev = null, slow = 0, quietUntil = -Infinity, fps = null;
  const restart = (now) => { start = now; frames = 0; };
  return {
    reset(now) { start = null; prev = null; slow = 0; quietUntil = now + graceMs; },
    // Returns true when it is time to step down one level.
    tick(now) {
      if (prev !== null && now - prev > stallMs) { slow = 0; start = null; }
      prev = now;
      if (now < quietUntil) { start = null; return false; }
      if (start === null) { restart(now); return false; }
      frames += 1;
      const span = now - start;
      if (span < windowMs) return false;
      fps = (frames * 1000) / span;
      restart(now);
      slow = fps < min ? slow + 1 : 0;
      if (slow < needSlow) return false;
      slow = 0;
      quietUntil = now + cooldownMs;
      return true;
    },
    get fps() { return fps; },
  };
}
