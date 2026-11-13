// XMCL layout: VortexMC arranged like X Minecraft Launcher (https://xmcl.app, MIT). Plan, credits and asset sources:
// XMCL_LAYOUT_PLAN.md and docs/layouts/xmcl/. No XMCL code is used; its Roboto and Material Icons fonts (Apache 2.0) are.
// The look is XMCL's dark theme (its source's theme.ts); it is an ordinary look, editable after picking.
// font 'native' draws as Roboto under this layout (css/layouts/xmcllayout.css); every other font choice is the player's.
const region = (name, kids, rest = {}) => ({ region: name, kids, ...rest });
const section = (name, text, kids) => region(name, kids, { tag: 'section', class: `xm-section xm-${name}`, heading: { class: 'xm-section-title', text } });

export const xmcllayout = {
  id: 'xmcllayout', name: 'XMCL layout', icon: 'layout-grid', hint: 'layouts.xmcllayout_hint', css: '', nav: 'sidebar', density: 'comfortable',
  look: { theme: 'dark', theme_id: 'dark', tint_strength: 0, warmth: 0, accent: '#4caf50', surface_style: 'solid', radius: 16, font: 'native',
    colors: { bg: '#121212', surface: '#212121', 'surface-2': '#2c2c2c', 'surface-hover': '#333333', border: '#383838', text: '#ffffff', 'text-dim': '#c4c4c4', 'text-3': '#a8a8a8' } },
  // XMCL's Home: the account and the player on the left; News and the current instance on the right. VortexMC's other
  // Home pieces follow as tabs (home.js turns the 'more' region into a tab set), so none is lost.
  home: [region('home', [
    region('side', ['account', 'hero'], { tag: 'aside', class: 'xm-home-side', label: 'home_side.your_side' }),
    region('main', [
      'banner',
      section('news', 'xmcllayout.news', ['changelog']),
      section('current', 'xmcllayout.current_instance', ['launch']),
      region('more', ['instances', 'servers', 'status', 'stats', 'horizon', 'community'], { class: 'xm-more' }),
    ], { class: 'xm-home-main' }),
  ], { class: 'xm-home' }), 'broken'],
  shell: () => import('./index.js'),
};
