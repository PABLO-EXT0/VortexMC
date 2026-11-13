// Every app layout as one data entry. Nothing here runs: layouts.js reads it, pages/home/compose.js turns it into
// Home, and css/layouts/<id>.css (if the layout needs one) styles it.
//
//   id        the value of ui.layout and html[data-layout]; the same list is in core/config.py LAYOUTS and js/preboot.js
//   name      shown as is (a launcher's name is not translated); hint is an i18n key; icon is a Lucide name from assets/icons.svg
//   css       the class the Home grid carries ('$css' in a region class), so a layout can restyle only its own Home
//   nav       'sidebar' | 'top': where the tabs go. Picking the layout sets it (Settings > Navigation can still change it)
//   density   'comfortable' | 'compact', set the same way
//   look      the colours it applies when picked (theme, accent, surfaces, radius); editable afterwards
//   home      what Home contains, in order. A string is a piece (PIECES below); an object is a named region:
//               { region, tag?, class?, label?, heading?: { tag?, class?, text }, skipEmpty?, kids: [...] }
//
//   ownLaunch optional: true when the layout's own Home module draws the Launch control (Leather), so the pieces need not list one
//   shell     optional: () => import(...) of a module with mount({ pages, view }). The layout draws its own windows instead of the
//             sidebar and top bar and may swap page modules in `pages` (app.js). Home stays reachable at #/.
//
// Adding a layout: see LAYOUT_GUIDE.md. tests/test_layouts.py checks the entry against core/config.py and preboot.js.
import { prismlayout } from './prismlayout/entry.js';
import { xmcllayout } from './xmcllayout/entry.js';
import { critlayout } from './critlayout/entry.js';
import { leatherlayout } from './leatherlayout/entry.js';

export const PIECES = ['banner', 'hero', 'launch', 'changelog', 'stats', 'servers', 'account', 'status', 'instances', 'horizon', 'community', 'broken'];

const region = (name, kids, rest = {}) => ({ region: name, kids, ...rest });
const side = (kids, label = 'home_side.your_side') => region('side', kids, { tag: 'aside', class: 'home-side', label });
const main = (kids) => region('main', kids, { class: 'home-main' });
const under = (kids = ['changelog', 'stats']) => region('under', kids, { class: 'home-under' });
const grid = (kids, rest = '') => region('grid', kids, { class: `home-grid $css${rest}` });

const DARK = { theme: 'dark', theme_id: 'dark', tint_strength: 0, warmth: 0 };

const VORTEX_HOME = ['banner', grid([main(['hero', under(), 'servers']), side(['account', 'status', 'instances', 'horizon', 'community'])]), 'broken'];

export const REGISTRY = [
  { id: 'vortex', name: 'VortexMC', icon: 'house', hint: 'layouts.vortex_hint', css: '', nav: 'sidebar', density: 'comfortable',
    look: { ...DARK, accent: '#f7a830', colors: {}, surface_style: 'auto', radius: 12 },
    home: VORTEX_HOME },
  { ...prismlayout, home: VORTEX_HOME },   // its windows are its shell; Home is VortexMC's, opened from its VortexMC menu
  xmcllayout,
  critlayout,
  leatherlayout,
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
    if (e.shell != null && typeof e.shell !== 'function') at('shell must be a function that imports the module');   // i18n-ok: developer message, never shown
    if (!['sidebar', 'top'].includes(e.nav)) at('nav must be sidebar or top');
    if (!['comfortable', 'compact'].includes(e.density)) at('density must be comfortable or compact');
    if (!e.look?.accent || !e.look?.theme) at('look needs a theme and an accent');
    const used = new Set();
    const regions = new Set();
    const walk = (n) => {
      if (typeof n === 'string') { if (!PIECES.includes(n)) at(`unknown piece ${n}`); if (used.has(n)) at(`piece ${n} is placed twice`); used.add(n); return; }
      if (!n.region || !Array.isArray(n.kids)) { at('a region needs a name and kids'); return; }
      if (regions.has(n.region)) at(`region name ${n.region} is used twice`);
      regions.add(n.region);
      n.kids.forEach(walk);
    };
    e.home.forEach(walk);
    if (!e.ownLaunch && !used.has('hero') && !used.has('launch')) at('Home has no way to launch');   // i18n-ok: developer message, never shown
  }
  return problems;
}
