// App layouts: how the shell, Home and the shared components are arranged. Each layout is one data entry in
// layouts/registry.js (regions, which Home pieces go where, nav position, density, default look, css class); this file
// reads it, pages/home/compose.js renders Home from it, layouts/thumb.js draws its card, css/layouts/<id>.css styles it.
// vortex is VortexMC's own. The others follow launchers players may already know, so they feel at home; they are
// credited in README.md and use VortexMC's own icons and art, nothing from those launchers.
// Picking a layout also applies its colours (a look: theme, accent, surfaces, radius), its navigation and its density,
// which the player can change afterwards under Appearance and Layout like any other setting.
// Colours never decide the layout and the layout never locks colours.
import { t } from './i18n.js';
import { REGISTRY } from './layouts/registry.js';

export const LAYOUT_IDS = REGISTRY.map((l) => l.id);   // core/config.py LAYOUTS and preboot.js hold the same list; tests/test_layouts.py compares them

export const LAYOUTS = () => REGISTRY.map((l) => ({ id: l.id, name: l.name, hint: t(l.hint), look: l.look, nav: l.nav, density: l.density, entry: l }));

export const layoutOf = (ui) => (LAYOUT_IDS.includes(ui?.layout) ? ui.layout : 'vortex');
export const layoutEntry = (id) => REGISTRY.find((l) => l.id === id) ?? REGISTRY[0];
