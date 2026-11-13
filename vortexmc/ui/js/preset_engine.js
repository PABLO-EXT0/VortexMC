// Switching, saving and binding presets. Presets are data; this file decides what a switch writes.
import { store } from './store.js';
import { commit, crossfade, currentUi, setLayer, hasLayer, layerOf } from './theme.js';
import { LOOK_DEFAULTS, PRESETS, PRESET_KEYS, THEME_KEYS } from './presets.js';
import { announce } from './components/live.js';
import { layoutOf } from './layouts.js';
import { t } from './i18n.js';

// An instance's own look (pages/instance/appearance.js, id "i-...") is saved as a preset but belongs to that instance:
// it is left out of every list of looks (Settings, the chip, the palette) and found only by id.
export const isInstanceLook = (p) => p.id.startsWith('i-');
export const userPresets = (ui = currentUi()) => ui.presets.filter((p) => !isInstanceLook(p));
export const allPresets = (ui = currentUi()) => [...PRESETS, ...userPresets(ui)];
export const findPreset = (id, ui = currentUi()) => [...PRESETS, ...ui.presets].find((p) => p.id === id) ?? null;

export const newId = () => `u-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// The ui values a preset writes. Saved presets made before a key existed still get its default.
export const presetValues = (p) => ({ ...LOOK_DEFAULTS, ...p.values });

export function isModified(ui, p) {
  return Object.entries(presetValues(p)).some(([k, v]) => k !== 'theme_id' && !same(ui[k], v));
}

export function applyPreset(id, { silent = false } = {}) {
  const p = findPreset(id);
  if (!p) return;
  setLayer('instance', null);
  crossfade(() => commit({ ...presetValues(p), preset_id: id }));
  if (!silent) announce(t('appearance.preset_applied', { name: p.name }));
}

export function stepPreset(delta) {
  const list = allPresets();
  const at = list.findIndex((p) => p.id === currentUi().preset_id);
  applyPreset(list[(at + delta + list.length) % list.length].id);
}

export function presetByIndex(i) {
  const p = allPresets()[i];
  if (p) applyPreset(p.id);
}

// What a new preset or theme records from the current look.
export const capture = (ui, keys) => Object.fromEntries(keys.filter((k) => ui[k] !== undefined).map((k) => [k, ui[k]]));
export const capturePreset = (ui) => capture(ui, PRESET_KEYS);
export const captureTheme = (ui) => capture(ui, THEME_KEYS);

export function savePreset(name) {
  const ui = currentUi();
  const id = newId();
  commit({ presets: [...ui.presets, { id, name, values: capturePreset(ui) }], preset_id: id });
  return id;
}

export function duplicatePreset(p, name) {
  commit({ presets: [...currentUi().presets, { id: newId(), name, values: { ...p.values } }] });
}

export function renamePreset(id, name) {
  commit({ presets: currentUi().presets.map((p) => (p.id === id ? { ...p, name } : p)) });
}

export function deletePreset(id) {
  const ui = currentUi();
  const instance_presets = Object.fromEntries(Object.entries(ui.instance_presets).filter(([, v]) => v !== id));
  commit({ presets: ui.presets.filter((p) => p.id !== id), instance_presets, preset_id: ui.preset_id === id ? '' : ui.preset_id });
}

export function movePreset(from, to) {   // indexes among the presets the player sees; instance looks keep their place at the end
  const next = userPresets();
  next.splice(to, 0, next.splice(from, 1)[0]);
  commit({ presets: [...next, ...currentUi().presets.filter(isInstanceLook)] });
}

// --- per-instance binding: a page of a bound instance wears its preset; leaving puts the saved look back ---
// Which instance looks a layout wears are its own: VortexMC's layout keeps the plain id (so saved settings load as before), every
// other layout its own "<layout>_<id>" entry, so a look bound in one layout never shows in another.
export const bindingKey = (instanceId) => { const l = layoutOf(currentUi()); return l === 'vortex' ? instanceId : `${l}_${instanceId}`; };
const INSTANCE_PAGE = /^#\/(?:instance|packs)\?(?:.*&)?id=([^&]+)/;
let dismissed = new Set();          // instances the player asked to see in the default look, this session
let showing = '';                   // instance whose preset is on screen

const routeInstance = () => { const m = location.hash.match(INSTANCE_PAGE); return m ? decodeURIComponent(m[1]) : ''; };

// Opening or leaving an instance page repaints the whole backdrop (its own wallpaper, blurred) inside a page-wide crossfade. Done at the
// same moment as the page's own entrance that is one stutter, so a route change waits for the page to land first.
const SETTLE_MS = 280;
let swapTimer = 0;

export function syncBinding({ settle = false } = {}) {
  const id = routeInstance();
  const bound = id && !dismissed.has(id) ? findPreset(currentUi().instance_presets[bindingKey(id)]) : null;
  const key = bound ? `${id}:${bound.id}` : '';
  if (key === showing) return;
  showing = key;
  clearTimeout(swapTimer);
  window.__vxTheme.warm(bound ? presetValues(bound).bg_image : currentUi().bg_image);      // decoded and blurred while the page enters, so the swap is one step
  const swap = () => crossfade(() => setLayer('instance', bound ? presetValues(bound) : null), { page: false });
  if (settle) swapTimer = setTimeout(() => requestAnimationFrame(swap), SETTLE_MS); else swap();
  store.set({ boundPreset: bound ? { instance: id, name: bound.name } : null });
}

// The bound preset's values changed: put the page back in that look.
export function rebind() {
  showing = '';
  syncBinding();
}

export function returnToDefault() {
  const id = routeInstance();
  if (id) dismissed = new Set([...dismissed, id]);
  syncBinding();
}

export function bindPreset(instanceId, presetId) {
  const key = bindingKey(instanceId);
  const { [key]: _, ...rest } = currentUi().instance_presets;
  commit({ instance_presets: presetId ? { ...rest, [key]: presetId } : rest });
  dismissed.delete(instanceId);
  syncBinding();
}

export const bindingActive = () => hasLayer('instance');

// --- per-page accent: ui.page_accents[route id] replaces the accent on that page. An instance's own preset wins. ---
export const routeId = () => location.hash.replace(/^#\/?/, '').split('?')[0] || 'home';

export function syncPageAccent() {
  const accent = currentUi().page_accents?.[routeId()];
  const want = accent && !hasLayer('instance') ? { accent } : null;
  if (JSON.stringify(want) !== JSON.stringify(layerOf('page'))) setLayer('page', want);
}

export function setPageAccent(id, accent) {
  const { [id]: _, ...rest } = currentUi().page_accents ?? {};
  commit({ page_accents: accent ? { ...rest, [id]: accent } : rest });
  syncPageAccent();
}

export function initBindings() {
  window.addEventListener('hashchange', () => { syncBinding({ settle: true }); syncPageAccent(); });
  syncBinding();
  syncPageAccent();
}
