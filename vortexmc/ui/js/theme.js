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

export function applyTheme(ui) {
  window.__vxTheme.apply(ui);
}

export const currentUi = () => store.get().config.ui;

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
