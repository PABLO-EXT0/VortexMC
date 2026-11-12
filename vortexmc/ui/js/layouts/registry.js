// Every app layout as one data entry. Nothing here runs: layouts.js turns it into the picker, pages/home/compose.js into
// Home, layouts/thumb.js into the little drawing on each card, and css/layouts/<id>.css styles it.
//
//   id        the value of ui.layout and html[data-layout]; the same list is in core/config.py LAYOUTS and js/preboot.js
//   name      shown as is (a launcher's name is not translated); hint is an i18n key
//   css       the class the Home grid carries ('$css' in a region class), so a layout can restyle only its own Home
//   nav       'sidebar' | 'top': where the tabs go. Picking the layout sets it (Settings > Navigation can still change it)
//   density   'comfortable' | 'compact', set the same way
//   look      the colours it applies when picked (theme, accent, surfaces, radius); editable afterwards
//   home      what Home contains, in order. A string is a piece (PIECES below); an object is a named region:
//               { region, tag?, class?, label?, heading?: { tag?, class?, text }, skipEmpty?, kids: [...] }
//   thumb     the drawing: [of, kind, x, y, w, h] in percent of a 16:9 window. `of` is a region or piece of `home`, or a
//             shell part (rail, topbar, tabs); kind picks the colour (rail, top, tabs, hero, side, tile, strip, cta)
//
// Adding a layout: add an entry, its css file (css/layouts/<id>.css, linked in index.html), the id to core/config.py and
// preboot.js, and a hint in i18n/en.json. tests/test_layouts.py checks every one of those against this file.
export const PIECES = ['banner', 'hero', 'launch', 'changelog', 'stats', 'servers', 'account', 'status', 'instances', 'horizon', 'community', 'broken'];
export const SHELL_PARTS = ['rail', 'topbar', 'tabs'];

const region = (name, kids, rest = {}) => ({ region: name, kids, ...rest });
const side = (kids, label = 'home_side.your_side') => region('side', kids, { tag: 'aside', class: 'home-side', label });
const main = (kids) => region('main', kids, { class: 'home-main' });
const under = (kids = ['changelog', 'stats']) => region('under', kids, { class: 'home-under' });
const grid = (kids, rest = '') => region('grid', kids, { class: `home-grid $css${rest}` });

const DARK = { theme: 'dark', theme_id: 'dark', tint_strength: 0, warmth: 0 };

export const REGISTRY = [
  { id: 'vortex', name: 'VortexMC', hint: 'layouts.vortex_hint', css: '', nav: 'sidebar', density: 'comfortable',
    look: { ...DARK, accent: '#f7a830', colors: {}, surface_style: 'auto', radius: 12 },
    home: ['banner', grid([main(['hero', under(), 'servers']), side(['account', 'status', 'instances', 'horizon', 'community'])]), 'broken'],
    thumb: [['rail', 'rail', 0, 0, 18, 100], ['topbar', 'top', 18, 0, 82, 12], ['hero', 'hero', 23, 20, 50, 50], ['side', 'side', 77, 20, 19, 72], ['hero', 'cta', 36, 56, 24, 9]] },
];

// A mistake in an entry fails here (and in tests/test_layouts.py) instead of drawing a broken Home.
export function validate(entries = REGISTRY) {
  const problems = [];
  const ids = new Set();
  const cssSeen = new Set();
  for (const e of entries) {
    const at = (m) => problems.push(`${e.id}: ${m}`);
    if (!/^[a-z0-9]+$/.test(e.id)) at('id must be lowercase letters and digits');
    if (ids.has(e.id)) at('duplicate id');
    ids.add(e.id);
    if (e.css && cssSeen.has(e.css)) at(`css class ${e.css} is used twice`);
    if (e.css) cssSeen.add(e.css);
    if (!['sidebar', 'top'].includes(e.nav)) at('nav must be sidebar or top');
    if (!['comfortable', 'compact'].includes(e.density)) at('density must be comfortable or compact');
    if (!e.look?.accent || !e.look?.theme) at('look needs a theme and an accent');
    const names = new Set(SHELL_PARTS);
    const used = new Set();
    const walk = (n) => {
      if (typeof n === 'string') { if (!PIECES.includes(n)) at(`unknown piece ${n}`); if (used.has(n)) at(`piece ${n} is placed twice`); used.add(n); names.add(n); return; }
      if (!n.region || !Array.isArray(n.kids)) { at('a region needs a name and kids'); return; }
      if (names.has(n.region)) at(`region name ${n.region} is used twice`);
      names.add(n.region);
      n.kids.forEach(walk);
    };
    e.home.forEach(walk);
    if (!used.has('hero') && !used.has('launch')) at('Home has no way to launch');   // i18n-ok: developer message, never shown
    for (const [of, kind, x, y, w, h] of e.thumb) {
      if (!names.has(of)) at(`thumb names ${of}, which is not in home or the shell`);
      if (!['rail', 'top', 'tabs', 'hero', 'side', 'tile', 'strip', 'cta'].includes(kind)) at(`unknown thumb kind ${kind}`);
      if ([x, y, w, h].some((v) => !(v >= 0)) || x + w > 100.01 || y + h > 100.01) at(`thumb box of ${of} leaves the window`);
    }
    if (e.nav === 'top' && e.thumb.some((r) => r[0] === 'rail')) at('a top-tabs layout draws no rail');
    if (e.nav === 'sidebar' && e.thumb.some((r) => r[0] === 'tabs')) at('a sidebar layout draws no tabs');
  }
  return problems;
}
