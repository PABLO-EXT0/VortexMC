// App layouts: how the shell, Home and the shared components are arranged (css/layouts/*.css, pages/home/compose.js).
// vortex is VortexMC's own. The others follow launchers players may already know, so they feel at home; they are
// credited in README.md and use VortexMC's own icons and art, nothing from those launchers.
// Picking a layout also applies its colours (a look: theme, accent, surfaces, radius), which the player can change
// afterwards under Appearance like any other look. Colours never decide the layout and the layout never locks colours.
import { t } from './i18n.js';

export const LAYOUT_IDS = ['vortex', 'crit', 'fastclient', 'lunar'];   // core/config.py LAYOUTS

export const LAYOUTS = () => [
  { id: 'vortex', name: 'VortexMC', hint: t('layouts.vortex_hint'),     // back to VortexMC's own default look (the Ember preset)
    look: { theme: 'dark', theme_id: 'dark', accent: '#f7a830', colors: {}, surface_style: 'auto', radius: 12, tint_strength: 0, warmth: 0 } },
  { id: 'crit', name: 'Crit', hint: t('layouts.crit_hint'),
    look: { theme: 'amoled', theme_id: 'amoled', accent: '#4ade80', colors: {}, surface_style: 'glass', radius: 14, tint_strength: 0, warmth: 0 } },
  { id: 'fastclient', name: 'FastClient', hint: t('layouts.fastclient_hint'),
    look: { theme: 'dark', theme_id: 'dark', accent: '#f08a24', surface_style: 'solid', radius: 10, tint_strength: 0, warmth: 0,
      colors: { bg: '#141416', surface: '#1c1c1f', 'surface-2': '#242428', 'surface-hover': '#2e2e33', border: '#34343a', text: '#f1f1f3', 'text-dim': '#b9b9c0', 'text-3': '#9d9da6' } } },
  { id: 'lunar', name: 'Lunar Client', hint: t('layouts.lunar_hint'),
    look: { theme: 'dark', theme_id: 'dark', accent: '#3fd17a', surface_style: 'frosted', radius: 12, tint_strength: 0, warmth: 0,
      colors: { bg: '#080c14', surface: '#101624', 'surface-2': '#161e2e', 'surface-hover': '#1f2939', border: '#26324a', text: '#eef2f8', 'text-dim': '#b4bfd2', 'text-3': '#97a3b9' } } },
];

export const layoutOf = (ui) => (LAYOUT_IDS.includes(ui?.layout) ? ui.layout : 'vortex');
