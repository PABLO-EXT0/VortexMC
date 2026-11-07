// The contrast guard. Pure: give it ui values, it paints nothing and returns what would be unreadable.
// A look with any failure can be previewed but not saved. WCAG: 4.5:1 for text, 3:1 for control edges.
const core = globalThis.__vxColor;
const TEXT = 4.5;
const UI = 3;
const LAYERS = ['bg', 'surface-1', 'surface-2', 'surface-3'];
const MIX = { light: 0.75, 'glass-light': 0.75, 'high-contrast': 0.25 };

// The glass as it will really be painted (the tint raised to the contrast floor), for the worst picture.
const glassAlpha = (ui) => core.glassLook(ui, []).a1;

export function auditLook(ui) {
  const pal = core.palette(ui);
  const fails = [];
  const check = (what, fg, on, bg, need) => {
    const value = core.ratio(fg, bg);
    if (value < need) fails.push({ what, on, ratio: value, need });
  };
  for (const layer of LAYERS) {
    check('text-1', pal['text-1'], layer, pal[layer], TEXT);
    check('text-2', pal['text-2'], layer, pal[layer], TEXT);
    check('text-3', pal['text-3'], layer, pal[layer], TEXT);
    check('border-strong', core.mix(pal['text-2'], pal['surface-1'], 0.9), layer, pal[layer], UI);
  }
  for (const layer of LAYERS.slice(1)) {
    for (const s of ['status-danger', 'status-success', 'status-warning', 'status-info']) check(s, pal[s], layer, pal[layer], TEXT);
  }
  const fill = core.accentFill((ui.accent ?? '#f7a830').toLowerCase(), ui.theme);
  check('on-accent', core.onColor(fill), 'accent', fill, TEXT);
  const accentText = core.mix(fill, pal['text-1'], MIX[ui.theme] ?? 0.6);
  for (const layer of ['surface-1', 'surface-2']) check('accent-text', accentText, layer, pal[layer], TEXT);
  if (core.surfaceOf(ui) !== 'solid') {   // translucent cards: the worst case is any picture behind them, black or white, under the scrim
    const look = core.glassLook(ui, []);
    const alpha = glassAlpha(ui);
    for (const back of ['#000000', '#ffffff'].map((x) => core.over(pal.bg, x, look.scrim))) {
      const glass = core.over(pal['surface-1'], back, alpha);
      check('text-1', pal['text-1'], 'glass', glass, TEXT);
      check('text-2', pal['text-2'], 'glass', glass, TEXT);
    }
  }
  return fails.sort((a, b) => a.ratio / a.need - b.ratio / b.need);
}

// Colors for a small picture of a look: thumbnails and cards.
export function lookSwatch(ui) {
  const pal = core.palette(ui);
  return { bg: pal.bg, surface: pal['surface-2'], accent: core.accentFill((ui.accent ?? '#f7a830').toLowerCase(), ui.theme) };
}
