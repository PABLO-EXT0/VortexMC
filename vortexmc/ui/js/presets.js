// Built-in themes. Picking one writes its theme, accent and colors to config, so nothing here is
// needed at first paint. Keys in `colors` must match COLOR_KEYS in core/config.py (a test checks).
import { t } from './i18n.js';
export const BASES = [
  { id: 'dark', name: t('presets.dark'), swatch: { bg: '#0e1016', surface: '#1b1f2b', text: '#e8eaf2' } },
  { id: 'light', name: t('presets.light'), swatch: { bg: '#f5f6fa', surface: '#ffffff', text: '#171a26' } },
  { id: 'amoled', name: 'AMOLED', swatch: { bg: '#000000', surface: '#101015', text: '#ececf3' } },
  { id: 'glass-dark', name: t('presets.glass_dark'), swatch: { bg: 'linear-gradient(135deg, #3a3f86, #0a0d15 55%, #14586a)', surface: 'rgba(255, 255, 255, 0.16)', text: '#eef0f8' } },
  { id: 'glass-light', name: t('presets.glass_light'), swatch: { bg: 'linear-gradient(135deg, #b9c4f5, #e8ecf6 55%, #f3c9e3)', surface: 'rgba(255, 255, 255, 0.7)', text: '#141826' } },
  { id: 'high-contrast', name: t('presets.high_contrast'), swatch: { bg: '#000000', surface: '#2e2e2e', text: '#ffffff' } },
];

export const PRESETS = [
  { id: 'dusk', name: t('presets.dusk'), theme: 'dark', accent: '#c58bff', colors: {
    bg: '#120f1c', surface: '#1a1628', 'surface-2': '#221d33', 'surface-hover': '#2b2540', border: '#322b4a', text: '#ece8f6', 'text-dim': '#a69fbd' } },
  { id: 'moss', name: t('presets.moss'), theme: 'dark', accent: '#7fd18a', colors: {
    bg: '#0e1410', surface: '#151d17', 'surface-2': '#1b261e', 'surface-hover': '#223026', border: '#2a3a2e', text: '#e6efe7', 'text-dim': '#9bb0a0' } },
  { id: 'ember', name: t('presets.ember'), theme: 'dark', accent: '#ff9d5c', colors: {
    bg: '#161010', surface: '#201716', 'surface-2': '#2a1e1c', 'surface-hover': '#352623', border: '#40302b', text: '#f3e9e4', 'text-dim': '#b8a59c' } },
  { id: 'tide', name: t('presets.tide'), theme: 'dark', accent: '#4fd0d8', colors: {
    bg: '#0b1418', surface: '#111e24', 'surface-2': '#17282f', 'surface-hover': '#1e333b', border: '#264049', text: '#e3f0f3', 'text-dim': '#94afb6' } },
  { id: 'paper', name: t('presets.paper'), theme: 'light', accent: '#b4532a', colors: {
    bg: '#f6f2ea', surface: '#fffdf8', 'surface-2': '#efe9dd', 'surface-hover': '#e7dfd0', border: '#ddd4c3', text: '#2a241b', 'text-dim': '#6c6251' } },
  { id: 'mist', name: t('presets.mist'), theme: 'light', accent: '#0f7f8c', colors: {
    bg: '#eff5f6', surface: '#ffffff', 'surface-2': '#e4eef0', 'surface-hover': '#d9e6e9', border: '#cfdfe2', text: '#14282c', 'text-dim': '#50686d' } },
];

export const ACCENTS = ['#7c8cff', '#c58bff', '#ff7eb6', '#ff6b6b', '#ff9d5c', '#ffc552', '#7fd18a', '#4fd0d8'];

export const FONTS = [
  ['system', t('presets.inter')], ['native', t('presets.system_ui')], ['humanist', t('presets.humanist')], ['geometric', t('presets.geometric')],
  ['rounded', t('presets.rounded')], ['serif', t('presets.serif')], ['mono', t('presets.monospace')],
];

const sameColors = (a, b) => {
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((k) => a[k] === b[k]);
};

// Id of the card matching ui: a preset id, a base id, or 'custom' for imported colors.
export function activeThemeId(ui) {
  const count = Object.keys(ui.colors).length;
  if (!count) return ui.theme;
  const match = PRESETS.find((p) => p.theme === ui.theme && sameColors(p.colors, ui.colors));
  return match ? match.id : 'custom';
}
