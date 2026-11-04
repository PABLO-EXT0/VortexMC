// Loading without flashing: nothing is shown for a fast load, and a skeleton that did appear stays long
// enough to read as a state instead of a glitch. These are perceptual thresholds, not animation timings,
// so they do not scale with --motion-scale.
export const LOADING_DELAY_MS = 120;
export const LOADING_MIN_MS = 300;

export function loadingGate({ show, delay = LOADING_DELAY_MS, min = LOADING_MIN_MS }) {
  let timer = null, shownAt = 0, done = false;
  return {
    start() {
      clearTimeout(timer);
      timer = setTimeout(() => { if (!done) { shownAt = Date.now(); show(); } }, delay);
    },
    get shown() { return shownAt > 0; },
    // Wait out the minimum if the skeleton is up; resolves at once otherwise.
    async finish() {
      done = true;
      clearTimeout(timer);
      if (!shownAt) return;
      const left = min - (Date.now() - shownAt);
      if (left > 0) await new Promise((r) => setTimeout(r, left));
    },
    cancel() { done = true; clearTimeout(timer); },
  };
}
