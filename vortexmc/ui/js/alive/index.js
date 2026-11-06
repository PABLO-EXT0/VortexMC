// The alive layer, wired to the settings: the ambient canvas, the pointer effects switch (html[data-fx]) and
// auto-degrade. initAlive() runs once after boot. Pages never call this; they get it for free.
import { store } from '../store.js';
import { commit, currentUi } from '../theme.js';
import { toast } from '../components/toast.js';
import { t } from '../i18n.js';
import { MAX_DEGRADE, aliveFlags, aliveKey } from './flags.js';
import { createAmbient } from './ambient.js';
import { watchPower } from './power.js';
import { budget } from './budget.js';

const root = document.documentElement;
const REFRESH_MS = 120;
const media = (q) => (typeof matchMedia === 'function' ? matchMedia(q) : null);
let engine = null, power = null, started = false;

const env = () => ({
  osReducedMotion: Boolean(media('(prefers-reduced-motion: reduce)')?.matches),
  finePointer: media('(any-pointer: fine)')?.matches !== false,
});

export const currentFlags = () => aliveFlags(currentUi() ?? {}, env());

function apply() {
  const ui = currentUi();
  if (!ui) return;
  const f = aliveFlags(ui, env());
  root.dataset.fx = f.fx ? 'on' : 'off';
  if (!f.ambient) {
    engine?.dispose();
    engine = null;
    return;
  }
  engine ??= createAmbient({ onSlow: stepDown });
  engine.configure(f, power.active);
}

// A game being prepared or played competes for the same GPU: a slow frame then says nothing about this computer.
const gameBusy = () => Object.values(store.get().games ?? {}).some((g) => g?.state === 'running' || g?.state === 'preparing');

// One step down: particles, then parallax, then blur (see flags.js). The player hears about it once: when effects
// first leave full strength. Settings > Motion and effects shows the step and turns everything back on.
export function stepDown({ force = false } = {}) {
  const ui = currentUi();
  const now = Number(ui?.degrade) || 0;
  if (!ui || now >= MAX_DEGRADE || (!force && (ui.auto_degrade === false || gameBusy()))) return false;
  commit({ degrade: now + 1 });
  if (now === 0) toast.info(t('alive.turned_down'));
  return true;
}

export function restoreEffects() {
  commit({ degrade: 0 });
}

// For the gallery: what the layer is doing right now.
export function aliveStatus() {
  return { ...(engine?.status() ?? { running: false, active: false, particles: 0, fps: null }), saver: Boolean(power?.saver), flags: currentFlags(), budget: budget.used };
}

export function initAlive() {
  if (started) return;
  started = true;
  power = watchPower(() => engine?.setActive(power.active));
  media('(prefers-reduced-motion: reduce)')?.addEventListener?.('change', apply);
  media('(any-pointer: fine)')?.addEventListener?.('change', apply);
  store.select((s) => aliveKey(s.config?.ui), apply);
  // Colors follow the theme, accent, tint and session layers (a bound preset paints without touching the store).
  // A slider drag in the theme editor rewrites html's style every frame, so colors are read at most every REFRESH_MS.
  let pending = 0;
  new MutationObserver(() => {
    if (pending) return;
    pending = setTimeout(() => { pending = 0; engine?.refresh(); }, REFRESH_MS);
  }).observe(root, { attributes: true, attributeFilter: ['style', 'data-theme', 'data-surface', 'data-bg'] });
  apply();
}
