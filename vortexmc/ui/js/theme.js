// Applies config.ui to the document and saves appearance changes.
// The DOM work lives in preboot.js (shared with first paint).
import { api } from './api.js';
import { store } from './store.js';
import { toast } from './components/toast.js';

const SAVE_DELAY = 200;
let pending = null;
let timer = null;
let saving = false;
let generation = 0;

// Session-only layers on top of the saved look: a preset bound to the instance on screen, the auto tint. They paint
// but are never saved, so Settings keeps showing what the player chose.
const layers = new Map();
const effective = (ui) => Object.assign({}, ui, ...layers.values());

export function applyTheme(ui) {
  window.__vxTheme.apply(effective(ui));
}

export const currentUi = () => store.get().config.ui;

export function setLayer(name, values) {
  if (values) layers.set(name, values); else layers.delete(name);
  applyTheme(currentUi());
}

export const hasLayer = (name) => layers.has(name);
export const layerOf = (name) => layers.get(name) ?? null;

let running = null;

// Paint a change of look as one crossfade (budget 220 ms, --dur-3). View Transitions where they exist; elsewhere a
// veil in the old background color fades away. Sizes do not change here, so nothing jumps. A newer switch skips ahead.
// { page: false }: only the backdrop picture fades (the ghost in preboot.js, opacity on one layer); the colours change at once. A page-wide fade makes
// the engine snapshot and blend the whole window twice, with every frosted panel in it: too heavy for a change that comes with every page turn.
export function crossfade(change, { page = true } = {}) {
  const root = document.documentElement;
  const still = root.dataset.motion === 'reduced' || (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches);
  if (still || !page) { change(); return; }
  if (document.startViewTransition) {
    running?.skipTransition();
    root.dataset.fading = 'on';      // the page-wide fade covers the backdrop swap; preboot.js adds its own picture fade only when none runs
    const mine = document.startViewTransition(change);
    running = mine;
    mine.ready.catch(() => {});
    mine.finished.finally(() => { if (running === mine) delete root.dataset.fading; });
    return;
  }
  document.querySelector('.theme-veil')?.remove();
  const veil = document.createElement('div');
  veil.className = 'theme-veil';
  veil.style.background = getComputedStyle(root).getPropertyValue('--bg');
  root.dataset.fading = 'on';
  veil.addEventListener('animationend', () => { veil.remove(); delete root.dataset.fading; });
  document.body.append(veil);
  change();
}

// Show a change at once without saving it (a slider or color picker mid-drag).
export function preview(patch) {
  store.set((s) => ({ config: { ...s.config, ui: { ...s.config.ui, ...patch } } }));
  applyTheme(currentUi());
}

// Show a change and save it. Rapid changes merge into one write.
export function commit(patch) {
  preview(patch);
  pending = { ...pending, ...patch };
  clearTimeout(timer);
  timer = setTimeout(flush, SAVE_DELAY);
}

// Replace local state with a config the backend already saved. Queued edits are superseded.
export function adopt(config) {
  generation += 1;
  pending = null;
  clearTimeout(timer);
  store.set({ config });
  applyTheme(config.ui);
}

// Resolves when every queued change has reached the backend, for a call that needs to find what was just committed.
export async function saved() {
  clearTimeout(timer);
  while (pending || saving) {
    if (saving) await new Promise((r) => setTimeout(r, 20)); else await flush();
  }
}

async function flush() {
  if (saving || !pending) return;
  const batch = pending;
  const mine = generation;
  pending = null;
  saving = true;
  try {
    const config = await api.set_config({ ui: batch });
    if (!pending && mine === generation) store.set({ config });
  } catch (e) {
    toast.error(e.message || String(e));
    if (mine === generation) adopt(await api.get_config().catch(() => store.get().config));
  } finally {
    saving = false;
    if (pending) flush();
  }
}
