// Optional auto tint: the hue follows the skin, the background picture or the instance on screen. It is a session
// layer over the saved look, so the saved hue comes back when the source goes away. Sources are local images only.
import { api } from './api.js';
import { store } from './store.js';
import { crossfade, currentUi, setLayer } from './theme.js';
import { sceneFor } from './hero/scene.js';
import { accentFromPixels, extractAccent } from './hero/accent.js';

const MIN_STRENGTH = 30;   // a source with no strength set would otherwise change nothing
const core = globalThis.__vxColor;
const hueOf = (hex) => (hex ? Math.round(core.toOklch(hex).h) : null);

function pixelsAccent(base64) {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      const c = document.createElement('canvas');
      c.width = img.width; c.height = img.height;
      const g = c.getContext('2d', { willReadFrequently: true });
      g.drawImage(img, 0, 0);
      resolve(accentFromPixels(g.getImageData(0, 0, c.width, c.height).data));
    };
    img.onerror = () => resolve(null);
    img.src = `data:image/png;base64,${base64}`;
  });
}

const SOURCES = {
  backdrop: async (ui) => (ui.bg_image ? hueOf(await extractAccent(window.__vxTheme.mediaUrl(ui.bg_image))) : null),
  skin: async () => {
    const { active } = store.get().accounts;
    if (!active) return null;
    const skin = await api.get_account_skin(active).catch(() => null);
    return skin?.data ? hueOf(await pixelsAccent(skin.data)) : null;
  },
  instance: async () => {
    const id = location.hash.match(/[?&]id=([^&]+)/)?.[1];
    if (!id) return null;
    const instance = await api.get_instance(decodeURIComponent(id)).catch(() => null);
    return instance ? Math.round(core.toOklch(sceneFor(instance).accent).h) : null;
  },
};

let asked = 0;
let shown = null;

export async function refreshAutoTint() {
  const ui = currentUi();
  const mine = ++asked;
  const hue = ui.tint_auto === 'off' ? null : await SOURCES[ui.tint_auto]?.(ui).catch(() => null);
  if (mine !== asked || hue === shown) return;
  shown = hue ?? null;
  crossfade(() => setLayer('auto-tint', shown === null ? null : { tint_hue: shown, tint_strength: Math.max(ui.tint_strength, MIN_STRENGTH) }));
}

export function initAutoTint() {
  store.select((s) => s.config?.ui.tint_auto, refreshAutoTint);
  store.select((s) => s.config?.ui.bg_image, refreshAutoTint);
  store.select((s) => s.accounts?.active, refreshAutoTint);
  window.addEventListener('hashchange', () => { if (currentUi().tint_auto === 'instance') refreshAutoTint(); });
  refreshAutoTint();
}
