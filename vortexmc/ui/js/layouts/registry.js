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
const news = (label, kids, name = 'news') => region(name, kids, { tag: 'section', class: 'home-news', label, heading: { tag: 'h2', class: 'home-news-title', text: label } });
const grid = (kids, rest = '') => region('grid', kids, { class: `home-grid $css${rest}` });

const DARK = { theme: 'dark', theme_id: 'dark', tint_strength: 0, warmth: 0 };

export const REGISTRY = [
  { id: 'vortex', name: 'VortexMC', hint: 'layouts.vortex_hint', css: '', nav: 'sidebar', density: 'comfortable',
    look: { ...DARK, accent: '#f7a830', colors: {}, surface_style: 'auto', radius: 12 },
    home: ['banner', grid([main(['hero', under(), 'servers']), side(['account', 'status', 'instances', 'horizon', 'community'])]), 'broken'],
    thumb: [['rail', 'rail', 0, 0, 18, 100], ['topbar', 'top', 18, 0, 82, 12], ['hero', 'hero', 23, 20, 50, 50], ['side', 'side', 77, 20, 19, 72], ['hero', 'cta', 36, 56, 24, 9]] },

  { id: 'crit', name: 'Crit', hint: 'layouts.crit_hint', css: 'home-crit', nav: 'sidebar', density: 'comfortable',
    look: { ...DARK, theme: 'amoled', theme_id: 'amoled', accent: '#4ade80', colors: {}, surface_style: 'glass', radius: 14 },
    home: ['banner', grid(['hero', 'changelog', region('launch', ['launch'], { class: 'home-crit-launch', skipEmpty: true })]), 'broken'],
    thumb: [['rail', 'rail', 0, 0, 9, 100], ['topbar', 'top', 9, 0, 91, 12], ['hero', 'hero', 14, 20, 26, 50], ['changelog', 'side', 44, 20, 52, 58], ['launch', 'cta', 38, 82, 30, 11]] },

  { id: 'fastclient', name: 'FastClient', hint: 'layouts.fastclient_hint', css: 'home-fast', nav: 'sidebar', density: 'comfortable',
    look: { ...DARK, accent: '#f08a24', surface_style: 'solid', radius: 10,
      colors: { bg: '#141416', surface: '#1c1c1f', 'surface-2': '#242428', 'surface-hover': '#2e2e33', border: '#34343a', text: '#f1f1f3', 'text-dim': '#b9b9c0', 'text-3': '#9d9da6' } },
    home: ['banner', grid([main(['hero', news('layouts.news', [under()]), 'servers']), side(['community', 'horizon', 'instances', 'status'])]), 'broken'],
    thumb: [['rail', 'rail', 0, 0, 12, 100], ['topbar', 'top', 0, 0, 100, 10], ['hero', 'hero', 15, 20, 58, 48], ['side', 'side', 77, 20, 19, 72], ['hero', 'cta', 34, 50, 20, 9]] },

  { id: 'lunar', name: 'Lunar Client', hint: 'layouts.lunar_hint', css: 'home-lunar', nav: 'sidebar', density: 'comfortable',
    look: { ...DARK, accent: '#3fd17a', surface_style: 'frosted', radius: 12,
      colors: { bg: '#080c14', surface: '#101624', 'surface-2': '#161e2e', 'surface-hover': '#1f2939', border: '#26324a', text: '#eef2f8', 'text-dim': '#b4bfd2', 'text-3': '#97a3b9' } },
    home: ['banner', 'servers', grid([main(['hero', news('layouts.latest_news', [under()])]), side(['account', 'instances', 'status', 'horizon', 'community'], 'layouts.people')]), 'broken'],
    thumb: [['rail', 'rail', 0, 0, 8, 100], ['topbar', 'top', 8, 0, 92, 14], ['hero', 'hero', 12, 22, 62, 42], ['side', 'side', 77, 22, 19, 72], ['hero', 'cta', 33, 38, 20, 10]] },

  // --- B: the big launchers' apps ---
  { id: 'prism', name: 'Prism Launcher', hint: 'layouts.prism_hint', css: 'home-prism', nav: 'top', density: 'compact',
    look: { ...DARK, accent: '#4f9bd9', surface_style: 'solid', radius: 4,
      colors: { bg: '#1c1e22', surface: '#25282d', 'surface-2': '#2d3137', 'surface-hover': '#30343a', border: '#3a3f47', text: '#e8eaed', 'text-dim': '#b6bcc5', 'text-3': '#a9afb9' } },
    home: ['banner', grid([main(['instances', under()]), side(['hero', 'status', 'account', 'horizon'])]), 'broken'],
    thumb: [['tabs', 'tabs', 0, 0, 100, 11], ['instances', 'tile', 4, 18, 17, 22], ['instances', 'tile', 24, 18, 17, 22], ['instances', 'tile', 44, 18, 17, 22], ['instances', 'tile', 4, 44, 17, 22],
      ['instances', 'tile', 24, 44, 17, 22], ['hero', 'side', 68, 18, 28, 56], ['hero', 'cta', 72, 62, 20, 9], ['under', 'strip', 4, 72, 58, 18]] },

  { id: 'modrinth', name: 'Modrinth App', hint: 'layouts.modrinth_hint', css: 'home-modr', nav: 'sidebar', density: 'comfortable',
    look: { ...DARK, accent: '#1bd96a', surface_style: 'solid', radius: 16,
      colors: { bg: '#16181c', surface: '#1f2227', 'surface-2': '#26292f', 'surface-hover': '#30343b', border: '#2f333a', text: '#ecedef', 'text-dim': '#b7bbc2', 'text-3': '#9a9fa8' } },
    home: ['banner', grid(['hero', news('layouts.jump_back_in', ['instances'], 'jump'), news('layouts.news', [under()])]), 'broken'],
    thumb: [['rail', 'rail', 0, 0, 9, 100], ['topbar', 'top', 9, 0, 91, 11], ['hero', 'hero', 14, 17, 82, 30], ['hero', 'cta', 18, 36, 18, 7],
      ['jump', 'tile', 14, 52, 25, 16], ['jump', 'tile', 42, 52, 25, 16], ['jump', 'tile', 70, 52, 26, 16], ['under', 'strip', 14, 74, 82, 16]] },

  { id: 'curseforge', name: 'CurseForge', hint: 'layouts.curseforge_hint', css: 'home-cf', nav: 'sidebar', density: 'comfortable',
    look: { ...DARK, accent: '#f16436', surface_style: 'solid', radius: 8,
      colors: { bg: '#1c1c1e', surface: '#262628', 'surface-2': '#2f2f32', 'surface-hover': '#323235', border: '#3c3c40', text: '#f2f2f3', 'text-dim': '#bdbdc2', 'text-3': '#adadb3' } },
    home: ['banner', grid(['hero', region('row', ['instances', 'changelog'], { class: 'home-cf-row' }), 'stats']), 'broken'],
    thumb: [['rail', 'rail', 0, 0, 15, 100], ['topbar', 'top', 15, 0, 85, 11], ['hero', 'hero', 19, 16, 77, 36], ['hero', 'cta', 23, 40, 20, 8],
      ['instances', 'side', 19, 57, 45, 32], ['changelog', 'side', 67, 57, 29, 32]] },

  { id: 'official', name: 'Official Launcher', hint: 'layouts.official_hint', css: 'home-off', nav: 'top', density: 'comfortable',
    look: { ...DARK, accent: '#52a535', surface_style: 'solid', radius: 2,
      colors: { bg: '#1e1e1f', surface: '#2a2a2b', 'surface-2': '#313233', 'surface-hover': '#343537', border: '#48494a', text: '#f4f4f5', 'text-dim': '#c2c2c6', 'text-3': '#b2b2b8' } },
    home: ['banner', grid(['hero', news('layouts.patch_notes', ['changelog'])]), 'broken'],
    thumb: [['tabs', 'tabs', 0, 0, 100, 11], ['hero', 'hero', 4, 15, 92, 56], ['hero', 'cta', 38, 58, 24, 9], ['news', 'strip', 4, 76, 92, 16]] },

  // --- C ---
  { id: 'sklauncher', name: 'SKLauncher / TLauncher', hint: 'layouts.sklauncher_hint', css: 'home-sk', nav: 'top', density: 'compact',
    look: { ...DARK, accent: '#ffb400', surface_style: 'solid', radius: 6,
      colors: { bg: '#1a1d22', surface: '#23272e', 'surface-2': '#2b3038', 'surface-hover': '#2e333b', border: '#383e48', text: '#f0f1f3', 'text-dim': '#bcc1ca', 'text-3': '#adb3be' } },
    home: ['banner', grid([news('layouts.news', [under()]), 'hero', region('dock', ['account', 'launch'], { class: 'home-sk-dock' })]), 'broken'],
    thumb: [['tabs', 'tabs', 0, 0, 100, 11], ['news', 'side', 4, 16, 58, 56], ['hero', 'hero', 66, 16, 30, 56], ['dock', 'strip', 4, 78, 92, 14], ['launch', 'cta', 56, 80, 38, 10]] },

  { id: 'badlion', name: 'Badlion Client', hint: 'layouts.badlion_hint', css: 'home-bad', nav: 'sidebar', density: 'comfortable',
    look: { ...DARK, accent: '#2f8bff', surface_style: 'glass', radius: 10,
      colors: { bg: '#0b0f17', surface: '#111826', 'surface-2': '#172033', 'surface-hover': '#212c44', border: '#1f2b42', text: '#eef2fa', 'text-dim': '#b3bdd0', 'text-3': '#98a3b8' } },
    home: ['banner', grid([main(['hero', 'servers']), side(['account', 'status', 'changelog'])]), 'broken'],
    thumb: [['rail', 'rail', 0, 0, 8, 100], ['topbar', 'top', 8, 0, 92, 11], ['hero', 'hero', 12, 16, 62, 46], ['hero', 'cta', 33, 46, 22, 10], ['servers', 'strip', 12, 67, 62, 24], ['side', 'side', 77, 16, 19, 75]] },

  { id: 'pcl', name: 'PCL2 / HMCL', hint: 'layouts.pcl_hint', css: 'home-pcl', nav: 'top', density: 'comfortable',
    look: { theme: 'light', theme_id: 'light', accent: '#2268c9', colors: {}, surface_style: 'solid', radius: 6, tint_strength: 0, warmth: 0 },
    home: ['banner', grid([region('panel', ['account', 'hero', 'status'], { class: 'home-pcl-panel' }), main(['changelog', 'instances', 'stats'])]), 'broken'],
    thumb: [['tabs', 'tabs', 0, 0, 100, 11], ['panel', 'side', 4, 16, 30, 76], ['hero', 'hero', 6, 34, 26, 34], ['hero', 'cta', 8, 74, 22, 9], ['main', 'hero', 38, 16, 58, 24], ['main', 'strip', 38, 44, 58, 20], ['main', 'strip', 38, 68, 58, 24]] },

  { id: 'atlauncher', name: 'ATLauncher', hint: 'layouts.atlauncher_hint', css: 'home-atl', nav: 'top', density: 'comfortable',
    look: { ...DARK, accent: '#3b82f6', surface_style: 'solid', radius: 4,
      colors: { bg: '#202225', surface: '#2a2d31', 'surface-2': '#32363b', 'surface-hover': '#32363b', border: '#43484f', text: '#eceef0', 'text-dim': '#bcc1c8', 'text-3': '#adb3bc' } },
    home: ['banner', grid([main([news('layouts.news', [under()])]), side(['account', 'hero', 'instances'])]), 'broken'],
    thumb: [['tabs', 'tabs', 0, 0, 100, 11], ['news', 'side', 4, 16, 56, 76], ['side', 'side', 64, 16, 32, 76], ['hero', 'hero', 67, 34, 26, 30], ['hero', 'cta', 69, 54, 22, 8]] },

  // --- D ---
  { id: 'gdlauncher', name: 'GDLauncher', hint: 'layouts.gdlauncher_hint', css: 'home-gdl', nav: 'sidebar', density: 'comfortable',
    look: { ...DARK, accent: '#4d7cff', surface_style: 'frosted', radius: 14,
      colors: { bg: '#0e1118', surface: '#161a24', 'surface-2': '#1d2230', 'surface-hover': '#272d3f', border: '#252b3c', text: '#eef0f7', 'text-dim': '#b5bacb', 'text-3': '#9aa0b4' } },
    home: ['banner', grid(['hero', news('layouts.your_instances', ['instances']), under()]), 'broken'],
    thumb: [['rail', 'rail', 0, 0, 8, 100], ['topbar', 'top', 8, 0, 92, 11], ['hero', 'hero', 12, 16, 84, 22], ['hero', 'cta', 16, 26, 16, 7],
      ['instances', 'tile', 12, 44, 26, 20], ['instances', 'tile', 41, 44, 26, 20], ['instances', 'tile', 70, 44, 26, 20], ['under', 'strip', 12, 70, 84, 20]] },

  { id: 'console', name: 'Console', hint: 'layouts.console_hint', css: 'home-con', nav: 'top', density: 'compact',
    look: { ...DARK, theme: 'amoled', theme_id: 'amoled', accent: '#3dff7a', surface_style: 'solid', radius: 0,
      colors: { bg: '#000000', surface: '#050a06', 'surface-2': '#0a120c', 'surface-hover': '#12201a', border: '#1f6b36', text: '#c9f7d6', 'text-dim': '#9fd8b1', 'text-3': '#82b894' } },
    home: ['banner', grid(['hero', 'instances', 'changelog', 'status']), 'broken'],
    thumb: [['tabs', 'tabs', 0, 0, 100, 9], ['hero', 'hero', 3, 14, 46, 36], ['hero', 'cta', 14, 38, 22, 7], ['instances', 'side', 51, 14, 46, 36], ['changelog', 'side', 3, 54, 46, 36], ['status', 'side', 51, 54, 46, 36]] },

  { id: 'minimal', name: 'Minimal', hint: 'layouts.minimal_hint', css: 'home-min', nav: 'sidebar', density: 'compact',
    look: { ...DARK, theme: 'amoled', theme_id: 'amoled', accent: '#e7e9ee', surface_style: 'solid', radius: 8,
      colors: { bg: '#0a0a0b', surface: '#121214', 'surface-2': '#18181b', 'surface-hover': '#222226', border: '#2a2a2f', text: '#f2f2f4', 'text-dim': '#bdbdc4', 'text-3': '#a0a0a8' } },
    home: ['banner', grid(['hero']), 'broken'],
    thumb: [['rail', 'rail', 0, 0, 6, 100], ['hero', 'hero', 30, 22, 40, 56], ['hero', 'cta', 38, 62, 24, 9]] },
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
