/* Classic script, loaded before preboot.js: everything that decides a color before first paint, plus the contrast
   math. No DOM here, so Node tests run the same code. OKLCH, because equal lightness keeps text contrast while a
   tint changes hue. NEUTRALS repeats the theme CSS (a test keeps them equal): the CSS is not loaded yet at preboot. */
(function (root) {
  var FLOOR = ['bg', 'surface-1', 'surface-2', 'surface-3', 'border', 'text-1', 'text-2', 'text-3'];
  function row(values, extra) {
    var out = {};
    FLOOR.forEach(function (key, i) { out[key] = values[i]; });
    for (var k in extra) out[k] = extra[k];
    return out;
  }
  var DARK_STATUS = { 'status-danger': '#fd736f', 'status-success': '#52db9c', 'status-warning': '#ead956', 'status-info': '#6bc3f4' };
  var LIGHT_STATUS = { 'status-danger': '#aa292e', 'status-success': '#0c6944', 'status-warning': '#6c5901', 'status-info': '#13618d' };
  var DARK = ['#081116', '#0f1920', '#172229', '#202d34', '#2c3941', '#e8eef1', '#b1bcc4', '#93a1a9'];
  var LIGHT = ['#f1f5f8', '#fbfdfe', '#e9eff2', '#dee5ea', '#ced6dc', '#162026', '#444f56', '#5a656c'];
  var NEUTRALS = {
    dark: row(DARK, DARK_STATUS),
    light: row(LIGHT, LIGHT_STATUS),
    amoled: row(['#000000', '#070d11', '#0e161b', '#172127', '#222d33', '#e8eef1', '#b1bcc4', '#93a1a9'], DARK_STATUS),
    'glass-dark': row(['#081116', '#0c151b', '#172229', '#202d34', '#2c3941', '#eef3f5', '#bdc7ce', '#a3b0b7'], DARK_STATUS),
    'glass-light': row(['#e6edf2', '#f7fafc', '#e9eff2', '#dee5ea', '#ced6dc', '#121b20', '#3c474e', '#4e5960'], LIGHT_STATUS),
    'high-contrast': row(['#000000', '#000000', '#0f0f0f', '#242424', '#ffffff', '#ffffff', '#ededed', '#ededed'],
      { 'status-danger': '#ffb3b3', 'status-success': '#7dffc4', 'status-warning': '#ffe27a', 'status-info': '#b3dcff' }),
  };
  var COLOR_KEY = { surface: 'surface-1', 'surface-hover': 'surface-3', text: 'text-1', 'text-dim': 'text-2',
    danger: 'status-danger', success: 'status-success', warning: 'status-warning' };
  var INK = '#081116';

  function hexToRgb(hex) { var n = parseInt(hex.slice(1), 16); return [(n >> 16) & 255, (n >> 8) & 255, n & 255]; }
  function rgbToHex(rgb) {
    return '#' + rgb.map(function (v) { return Math.round(v).toString(16).padStart(2, '0'); }).join('');
  }
  function toLinear(v) { v /= 255; return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); }
  function fromLinear(v) { return 255 * (v <= 0.0031308 ? 12.92 * v : 1.055 * Math.pow(v, 1 / 2.4) - 0.055); }
  function luminance(hex) {
    var c = hexToRgb(hex).map(toLinear);
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
  }
  function ratio(a, b) {
    var x = luminance(a), y = luminance(b);
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
  }
  function mix(a, b, share) {
    var x = hexToRgb(a), y = hexToRgb(b);
    return rgbToHex(x.map(function (v, i) { return v * share + y[i] * (1 - share); }));
  }
  function over(top, under, alpha) { return mix(top, under, alpha); }
  function onColor(hex) { return ratio(hex, INK) >= ratio(hex, '#ffffff') ? INK : '#ffffff'; }

  function toOklab(hex) {
    var c = hexToRgb(hex).map(toLinear);
    var l = Math.cbrt(0.4122214708 * c[0] + 0.5363325363 * c[1] + 0.0514459929 * c[2]);
    var m = Math.cbrt(0.2119034982 * c[0] + 0.6806995451 * c[1] + 0.1073969566 * c[2]);
    var s = Math.cbrt(0.0883024619 * c[0] + 0.2817188376 * c[1] + 0.6299787005 * c[2]);
    return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
      1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
      0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s];
  }
  function linearFromOklab(L, a, b) {
    var l = Math.pow(L + 0.3963377774 * a + 0.2158037573 * b, 3);
    var m = Math.pow(L - 0.1055613458 * a - 0.0638541728 * b, 3);
    var s = Math.pow(L - 0.0894841775 * a - 1.291485548 * b, 3);
    return [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
      -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
      -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s];
  }
  // Out-of-gamut colors keep lightness and hue and lose chroma, so contrast survives the clamp.
  function fromOklab(L, a, b) {
    L = Math.min(1, Math.max(0, L));
    var k = 1;
    for (var i = 0; i < 24; i++) {
      var c = linearFromOklab(L, a * k, b * k);
      if (Math.min(c[0], c[1], c[2]) >= -0.0005 && Math.max(c[0], c[1], c[2]) <= 1.0005) {
        return rgbToHex(c.map(function (v) { return fromLinear(Math.min(1, Math.max(0, v))); }));
      }
      k *= 0.92;
    }
    return rgbToHex(linearFromOklab(L, 0, 0).map(function (v) { return fromLinear(Math.min(1, Math.max(0, v))); }));
  }
  function toOklch(hex) {
    var lab = toOklab(hex);
    return { l: lab[0], c: Math.hypot(lab[1], lab[2]), h: (Math.atan2(lab[2], lab[1]) * 180 / Math.PI + 360) % 360 };
  }
  function fromOklch(l, c, h) {
    var r = h * Math.PI / 180;
    return fromOklab(l, c * Math.cos(r), c * Math.sin(r));
  }

  var isLight = function (theme) { return theme === 'light' || theme === 'glass-light'; };
  function surfaceOf(ui) {
    var s = ui.surface_style;
    if (s === 'solid' || s === 'frosted' || s === 'glass') return s;
    return /^glass-/.test(ui.theme || '') ? 'glass' : 'solid';
  }

  // Chroma room at this lightness: none at pure black or white, so AMOLED black stays black.
  function room(L) { return Math.max(0, Math.min(1, L / 0.2, (1 - L) / 0.06)); }
  var TINT_C = 0.045, WARM_C = 0.012, WARM_H = 70, COOL_H = 236;

  // The tint moves a neutral's chroma toward the hue and leaves lightness alone.
  function tint(hex, hue, strength, warmth) {
    var lab = toOklab(hex), s = strength / 100, cap = TINT_C * room(lab[0]);
    var r = hue * Math.PI / 180;
    var a = lab[1] * (1 - s) + cap * Math.cos(r) * s;
    var b = lab[2] * (1 - s) + cap * Math.sin(r) * s;
    if (warmth) {
      var w = (warmth > 0 ? WARM_H : COOL_H) * Math.PI / 180, amount = WARM_C * Math.abs(warmth) / 100 * room(lab[0]);
      a += amount * Math.cos(w);
      b += amount * Math.sin(w);
    }
    return fromOklab(lab[0], a, b);
  }

  var LIGHT_FILL = { '#f7a830': '#aa5f04' };   // the approved fill for the default amber, a little redder than the math gives

  // A light theme cannot fill with a bright accent and put readable text on it, so the same hue goes darker until
  // white text reaches 4.5:1. The saved accent never changes; switching back to a dark theme shows it again.
  function accentFill(hex, theme) {
    if (!isLight(theme)) return hex;
    if (LIGHT_FILL[hex]) return LIGHT_FILL[hex];
    if (ratio(hex, '#ffffff') >= 4.7) return hex;
    var c = toOklch(hex);
    for (var l = c.l; l > 0.2; l -= 0.005) {
      var next = fromOklch(l, c.c * (0.55 + 0.45 * l / c.l), c.h);
      if (ratio(next, '#ffffff') >= 4.7) return next;
    }
    return '#000000';
  }

  // Every neutral and status color this ui paints, after color overrides, border strength, tint and warmth.
  function palette(ui) {
    var theme = NEUTRALS[ui.theme] ? ui.theme : 'dark', out = {}, key;
    for (key in NEUTRALS[theme]) out[key] = NEUTRALS[theme][key];
    var colors = ui.colors || {};
    for (key in colors) out[COLOR_KEY[key] || key] = colors[key];
    if (theme === 'high-contrast') return out;           // white on black is the point of this theme
    var strength = Number(ui.border_strength == null ? 50 : ui.border_strength);
    if (strength !== 50) {
      var k = (strength - 50) / 50;
      out.border = k > 0 ? mix(out['text-2'], out.border, k * 0.6) : mix(out['surface-1'], out.border, -k * 0.7);
    }
    var s = Number(ui.tint_strength || 0), w = Number(ui.warmth || 0), hue = Number(ui.tint_hue || 0);
    if (s || w) FLOOR.forEach(function (name) { out[name] = tint(out[name], hue, s, w); });
    return out;
  }

  // The inline custom properties for this ui. Keys left out fall back to the theme CSS.
  function cssVars(ui) {
    var theme = ui.theme || 'dark', vars = {}, base = NEUTRALS[theme] || NEUTRALS.dark, pal = palette(ui);
    for (var key in pal) if (pal[key] !== base[key]) vars['--' + key] = pal[key];
    if (/^#[0-9a-fA-F]{6}$/.test(ui.accent || '')) {
      var fill = accentFill(ui.accent.toLowerCase(), theme);
      vars['--accent'] = fill;
      vars['--on-accent'] = onColor(fill);
    }
    var s = Number(ui.tint_strength || 0);
    if (s && theme !== 'high-contrast') {
      var hue = Number(ui.tint_hue || 0), rgb = hexToRgb(fromOklch(isLight(theme) ? 0.3 : 0.12, 0.05 * s / 100, hue));
      vars['--shadow-rgb'] = rgb.join(' ');
      vars['--ambient-b'] = fromOklch(isLight(theme) ? 0.82 : 0.4, 0.09, hue);
      vars['--ambient-c'] = fromOklch(isLight(theme) ? 0.86 : 0.3, 0.07, (hue + 40) % 360);
    }
    if (ui.shadow_strength != null) vars['--shadow-user'] = String(Number(ui.shadow_strength) / 100);
    if (ui.glass_blur != null && Number(ui.glass_blur) >= 0) vars['--glass-blur'] = Number(ui.glass_blur) + 'px';
    if (ui.glass_opacity != null && Number(ui.glass_opacity) >= 0) vars['--glass-a'] = String(Number(ui.glass_opacity));
    if (ui.glass_sat != null) vars['--glass-sat'] = String(Number(ui.glass_sat) / 100);
    return vars;
  }

  // Everything cssVars may ever set, so apply() can clear what a new value no longer needs.
  var MANAGED = FLOOR.map(function (k) { return '--' + k; }).concat(Object.keys(DARK_STATUS).map(function (k) { return '--' + k; }),
    ['--accent', '--on-accent', '--shadow-rgb', '--ambient-b', '--ambient-c', '--shadow-user', '--glass-blur', '--glass-a', '--glass-sat']);

  root.__vxColor = { NEUTRALS: NEUTRALS, COLOR_KEY: COLOR_KEY, MANAGED: MANAGED, ratio: ratio, mix: mix, over: over, luminance: luminance,
    onColor: onColor, toOklch: toOklch, fromOklch: fromOklch, tint: tint, accentFill: accentFill, palette: palette, cssVars: cssVars,
    isLight: isLight, surfaceOf: surfaceOf };
})(globalThis);
