// Crit layout: VortexMC arranged like Crit Launcher's default theme (data-style="default"), by the same author, MIT.
// Plan and decisions: docs/layouts/Crit/PLAN.md; assets and credits: docs/layouts/Crit/ASSETS.md. No Crit code is copied;
// its own artwork (the crosshair mark, the background pattern) is redrawn or reused as the notice in THIRD_PARTY_LICENSES says.
// Crit's colours are its :root tokens (index.linux.html). The look is an ordinary look, editable after picking.
// font 'native' draws as Inter under this layout (css/layouts/critlayout.css); every other font choice stays the player's.
const region = (name, kids, rest = {}) => ({ region: name, kids, ...rest });

export const critlayout = {
  id: 'critlayout', name: 'Crit layout', icon: 'crosshair', hint: 'layouts.critlayout_hint', css: '', nav: 'sidebar', density: 'comfortable',
  look: { theme: 'dark', theme_id: 'dark', tint_strength: 0, warmth: 0, accent: '#4ade80', surface_style: 'solid', radius: 14, font: 'native',
    colors: { bg: '#0b0c0e', surface: '#111318', 'surface-2': '#171a20', 'surface-hover': '#1e222a', border: '#242831', text: '#e8eaed', 'text-dim': '#8b929c', 'text-3': '#848b95' } },
  // Crit's Home: the player on the left, the Changelog card, and the Launch bar (home.js moves it to the bottom). VortexMC's
  // other Home pieces follow as tabs on the card (home.js), so none is lost.
  home: [region('home', [
    region('figure', ['hero'], { class: 'cr-figure' }),
    region('card', ['changelog', region('more', ['status', 'instances', 'servers', 'stats', 'horizon', 'community', 'account'], { class: 'cr-more' })], { class: 'cr-card' }),
  ], { class: 'cr-home' }), 'banner', 'broken'],
  shell: () => import('./index.js'),
};
