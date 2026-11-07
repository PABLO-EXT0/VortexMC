// Built-in looks. A theme decides how the UI is painted; a preset bundles a theme with the Home switches around it.
// Records are {id, name, values}: saved ones live in config.ui.themes / ui.presets, these six are read-only.
// THEME_KEYS and PRESET_KEYS match core/appearance_schema.py (a test checks), COLOR keys match COLOR_KEYS in core.
import { t } from './i18n.js';

export const THEME_KEYS = ['theme', 'accent', 'colors', 'density', 'radius', 'font', 'glass_intensity', 'tint_hue', 'tint_strength', 'warmth',
  'surface_style', 'glass_blur', 'glass_opacity', 'glass_sat', 'border_strength', 'shadow_strength', 'ui_scale'];
export const PRESET_KEYS = [...THEME_KEYS, 'theme_id', 'tint_auto', 'bg_image', 'bg_blur', 'bg_dim', 'hero',
  'hero_skin', 'sound', 'sound_volume', 'skin_source', 'skin_file', 'skin_variant', 'cape_file', 'flat_file'];

// A preset names what makes it itself; everything else comes from here, so switching is the same from any starting point.
// The background picture and skin are left out on purpose: built-in presets never take away what the player chose.
export const LOOK_DEFAULTS = {
  theme: 'dark', theme_id: 'dark', accent: '#f7a830', colors: {}, density: 'comfortable', radius: 12, font: 'onest', glass_intensity: 60,
  tint_hue: 72, tint_strength: 0, tint_auto: 'off', warmth: 0, surface_style: 'auto', glass_blur: -1, glass_opacity: -1, glass_sat: 180,
  border_strength: 50, shadow_strength: 100, ui_scale: 100,
  hero: true, hero_skin: true, sound: false, sound_volume: 40,
};

export const BASES = [
  { id: 'dark', name: t('presets.dark') },
  { id: 'light', name: t('presets.light') },
  { id: 'amoled', name: 'AMOLED' },
  { id: 'glass-dark', name: t('presets.glass_dark') },
  { id: 'glass-light', name: t('presets.glass_light') },
  { id: 'high-contrast', name: t('presets.high_contrast') },
];

const preset = (id, name, values) => ({ id, name, builtin: true, values: { ...LOOK_DEFAULTS, ...values, theme_id: values.theme ?? 'dark' } });

export const PRESETS = [
  preset('ember', t('presets.ember'), {}),
  preset('glass-dawn', t('presets.glass_dawn'), { theme: 'glass-light', accent: '#d9603f', tint_hue: 40, tint_strength: 35, warmth: 20 }),
  preset('deep-current', t('presets.deep_current'), { theme: 'glass-dark', accent: '#3ec9c1', tint_hue: 225, tint_strength: 45 }),
  preset('moss', t('presets.moss'), { accent: '#8fcb6b', tint_hue: 140, tint_strength: 45, warmth: 10 }),
  preset('monochrome', t('presets.monochrome'), { accent: '#dfe3e6', colors: {
    bg: '#101010', surface: '#181818', 'surface-2': '#212121', 'surface-hover': '#2b2b2b', border: '#383838', text: '#ededed', 'text-dim': '#b4b4b4', 'text-3': '#9c9c9c' } }),
  preset('dusk', t('presets.dusk'), { accent: '#c58bff', tint_hue: 300, tint_strength: 40 }),
];

export const ACCENTS = ['#f7a830', '#7c8cff', '#c58bff', '#ff7eb6', '#ff6b6b', '#ffc552', '#7fd18a', '#4fd0d8'];

export const FONTS = [
  ['onest', t('presets.onest')], ['system', t('presets.inter')], ['atkinson', t('presets.atkinson')], ['native', t('presets.system_ui')], ['humanist', t('presets.humanist')],
  ['geometric', t('presets.geometric')], ['rounded', t('presets.rounded')], ['serif', t('presets.serif')], ['mono', t('presets.monospace')],
];

// Id of the card matching ui: a saved theme, a base theme, or 'custom' for colors with no saved theme behind them.
export function activeThemeId(ui) {
  if (ui.themes?.some((r) => r.id === ui.theme_id)) return ui.theme_id;
  return Object.keys(ui.colors ?? {}).length ? 'custom' : ui.theme;
}
