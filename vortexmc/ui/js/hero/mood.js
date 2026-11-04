// Per-instance mood: the instance's own accent (from its loader and id), scoped to one card or page header.
import { sceneFor } from './scene.js';

export function applyMood(el, instance) {
  const s = sceneFor(instance);
  el.classList.add('accent-scope', 'mood');
  el.style.setProperty('--accent', s.accent);
  el.style.setProperty('--accent-contrast', window.__vxTheme?.contrast?.(s.accent) ?? '');
  el.dataset.mood = s.key;
  return el;
}
