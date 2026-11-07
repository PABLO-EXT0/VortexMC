// The alive layer, wired to the settings: the pointer effects switch (html[data-fx]). initAlive() runs once after boot.
// Pages never call this; they get it for free.
import { store } from '../store.js';
import { currentUi } from '../theme.js';
import { aliveFlags, aliveKey } from './flags.js';
import { systemReducedMotion } from '../hero/prefs.js';

const root = document.documentElement;
const media = (q) => (typeof matchMedia === 'function' ? matchMedia(q) : null);
let started = false;

const env = () => ({
  osReducedMotion: systemReducedMotion(currentUi()),
  finePointer: media('(any-pointer: fine)')?.matches !== false,
});

export const currentFlags = () => aliveFlags(currentUi() ?? {}, env());

function apply() {
  if (!currentUi()) return;
  root.dataset.fx = currentFlags().fx ? 'on' : 'off';
}

/** For the gallery: what the layer is doing right now. */
export const aliveStatus = () => ({ flags: currentFlags() });

export function initAlive() {
  if (started) return;
  started = true;
  media('(prefers-reduced-motion: reduce)')?.addEventListener?.('change', apply);
  media('(any-pointer: fine)')?.addEventListener?.('change', apply);
  store.select((s) => aliveKey(s.config?.ui), apply);
  apply();
}
