// Leather layout: VortexMC arranged like Crit Launcher's "Leather" theme (data-style="leather"), by the same author, MIT.
// Shares everything else with critlayout (js/layouts/critlayout/, imported, not copied). Plan: docs/layouts/Leather/PLAN.md;
// picture and credits: docs/layouts/Leather/credits.md. "Leather Client" is a style label only; VortexMC is not affiliated.
const region = (name, kids, rest = {}) => ({ region: name, kids, ...rest });

export const leatherlayout = {
  id: 'leatherlayout', name: 'Leather layout', icon: 'layers', hint: 'layouts.leatherlayout_hint', css: '', nav: 'sidebar', density: 'comfortable',
  // Crit's Leather tokens (index.linux.html :root[data-style="leather"]) and the White accent preset Crit switches to.
  look: { theme: 'dark', theme_id: 'dark', tint_strength: 0, warmth: 0, accent: '#e8e8ea', surface_style: 'solid', radius: 10, font: 'native',
    colors: { bg: '#0b0c0f', surface: '#111216', 'surface-2': '#17181c', 'surface-hover': '#1e1f24', border: '#26272c', text: '#f3f3f5', 'text-dim': '#9a9ba3', 'text-3': '#848b95' } },
  // Home draws no player and no card: only the update banner and the broken-instance notice, then home.js adds the Launch dock.
  home: [region('home', [], { class: 'lr-home', skipEmpty: true }), 'banner', 'broken'],
  ownLaunch: true,      // home.js draws the Launch dock
  shell: () => import('./index.js'),
};
