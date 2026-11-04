// When the splash may leave. Pure logic (no DOM, injected clock and timers) so tests can drive it.
export const MIN_MS = 700;    // never shorter: a flash is worse than a short wait
export const CAP_MS = 2000;   // never longer: whatever is still loading shows as skeletons

// elapsed: ms since the splash appeared. ready: everything that was worth preloading has arrived.
export function revealPlan({ elapsed, ready, min = MIN_MS, cap = CAP_MS }) {
  if (elapsed >= cap) return { wait: 0, reason: 'cap' };
  if (ready) return { wait: Math.max(0, min - elapsed), reason: 'ready' };
  return { wait: cap - elapsed, reason: 'cap' };
}

export function createGate({ now, setTimer, clearTimer, onReveal, min = MIN_MS, cap = CAP_MS }) {
  const start = now();
  let timer = null;
  let ready = false;
  let done = false;
  const fire = (reason) => {
    if (done) return;
    done = true;
    clearTimer(timer);
    onReveal({ reason, elapsed: now() - start, ready });
  };
  const plan = () => {
    clearTimer(timer);
    const p = revealPlan({ elapsed: now() - start, ready, min, cap });
    timer = setTimer(() => fire(p.reason), p.wait);
  };
  plan();
  return {
    ready() { if (!done) { ready = true; plan(); } },
    cancel() { done = true; clearTimer(timer); },
    get done() { return done; },
  };
}
