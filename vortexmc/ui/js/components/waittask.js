// Resolves with the final state ('done' | 'error' | 'cancelled') of a background task.
import { store } from '../store.js';

const FINAL = new Set(['done', 'error', 'cancelled']);

export function waitTask(id) {
  return new Promise((resolve) => {
    const check = (state) => { if (FINAL.has(state)) { off?.(); resolve({ state, error: store.get().tasks[id]?.error ?? null, result: store.get().tasks[id]?.public ?? null }); return true; } return false; };
    let off = null;
    off = store.select((s) => s.tasks[id]?.state, check);
    check(store.get().tasks[id]?.state);
  });
}
