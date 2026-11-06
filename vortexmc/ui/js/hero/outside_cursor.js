// "Track cursor outside window": only while the setting is on, the backend says it can, the page is visible and the cursor
// has actually left the window. The poll is capped at 30 Hz and stops the moment the cursor comes back. Screen pixels are
// turned into this window's own coordinates, so the figure's math stays the same.
import { api } from '../api.js';

export const POLL_MS = 1000 / 30;

export const toClient = (p, w = window) => {
  const ratio = w.devicePixelRatio || 1;
  const chrome = Math.max(0, (w.outerHeight || 0) - (w.innerHeight || 0));
  return { x: p.x / ratio - (w.screenX || 0), y: p.y / ratio - (w.screenY || 0) - chrome };
};

export function outsideCursor({ enabled, onPoint }) {
  let timer = 0; let busy = false; let want = false; let supported = null;
  const stop = () => { clearTimeout(timer); timer = 0; };
  async function tick() {
    timer = 0;
    if (!want || document.hidden) return;
    if (!busy) {
      busy = true;
      const p = await api.get_cursor_position().catch(() => null);
      busy = false;
      if (want && p) onPoint(toClient(p));
    }
    if (want) timer = setTimeout(tick, POLL_MS);
  }
  return {
    async left() {
      if (!enabled) return;
      supported ??= await api.get_cursor_support().then((s) => s.supported, () => false);
      want = supported;
      if (want && !timer) tick();
    },
    back() { want = false; stop(); },
    dispose() { want = false; stop(); },
    get on() { return want; },
  };
}
