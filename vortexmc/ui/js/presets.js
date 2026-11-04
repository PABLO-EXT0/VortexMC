// Built-in themes. Picking one writes its theme, accent and colors to config, so nothing here is
// needed at first paint. Keys in `colors` must match COLOR_KEYS in core/config.py (a test checks).
export const BASES = [
  { id: 'dark', name: 'Dark', swatch: { bg: '#0e1016', surface: '#1b1f2b', text: '#e8eaf2' } },
  { id: 'light', name: 'Light', swatch: { bg: '#f5f6fa', surface: '#ffffff', text: '#171a26' } },
  { id: 'amoled', name: 'AMOLED', swatch: { bg: '#000000', surface: '#101015', text: '#ececf3' } },
  { id: 'glass-dark', name: 'Glass Dark', swatch: { bg: 'linear-gradient(135deg, #3a3f86, #0a0d15 55%, #14586a)', surface: 'rgba(255, 255, 255, 0.16)', text: '#eef0f8' } },
  { id: 'glass-light', name: 'Glass Light', swatch: { bg: 'linear-gradient(135deg, #b9c4f5, #e8ecf6 55%, #f3c9e3)', surface: 'rgba(255, 255, 255, 0.7)', text: '#141826' } },
];

export const PRESETS = [
  { id: 'dusk', name: 'Dusk', theme: 'dark', accent: '#c58bff', colors: {
    bg: '#120f1c', surface: '#1a1628', 'surface-2': '#221d33', 'surface-hover': '#2b2540', border: '#322b4a', text: '#ece8f6', 'text-dim': '#a69fbd' } },
  { id: 'moss', name: 'Moss', theme: 'dark', accent: '#7fd18a', colors: {
    bg: '#0e1410', surface: '#151d17', 'surface-2': '#1b261e', 'surface-hover': '#223026', border: '#2a3a2e', text: '#e6efe7', 'text-dim': '#9bb0a0' } },
  { id: 'ember', name: 'Ember', theme: 'dark', accent: '#ff9d5c', colors: {
    bg: '#161010', surface: '#201716', 'surface-2': '#2a1e1c', 'surface-hover': '#352623', border: '#40302b', text: '#f3e9e4', 'text-dim': '#b8a59c' } },
  { id: 'tide', name: 'Tide', theme: 'dark', accent: '#4fd0d8', colors: {
    bg: '#0b1418', surface: '#111e24', 'surface-2': '#17282f', 'surface-hover': '#1e333b', border: '#264049', text: '#e3f0f3', 'text-dim': '#94afb6' } },
  { id: 'paper', name: 'Paper', theme: 'light', accent: '#b4532a', colors: {
    bg: '#f6f2ea', surface: '#fffdf8', 'surface-2': '#efe9dd', 'surface-hover': '#e7dfd0', border: '#ddd4c3', text: '#2a241b', 'text-dim': '#6c6251' } },
  { id: 'mist', name: 'Mist', theme: 'light', accent: '#0f7f8c', colors: {
    bg: '#eff5f6', surface: '#ffffff', 'surface-2': '#e4eef0', 'surface-hover': '#d9e6e9', border: '#cfdfe2', text: '#14282c', 'text-dim': '#50686d' } },
];

export const ACCENTS = ['#7c8cff', '#c58bff', '#ff7eb6', '#ff6b6b', '#ff9d5c', '#ffc552', '#7fd18a', '#4fd0d8'];

export const FONTS = [
  ['system', 'Inter'], ['native', 'System UI'], ['humanist', 'Humanist'], ['geometric', 'Geometric'],
  ['rounded', 'Rounded'], ['serif', 'Serif'], ['mono', 'Monospace'],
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
