/* Classic script, runs before first paint. Applies appearance values passed in the URL by the
   backend (main.boot_query) and exposes window.__vxTheme for the app to reuse. */
(function () {
  var COLORS = ['bg', 'surface', 'surface-2', 'surface-hover', 'border', 'text', 'text-dim', 'danger', 'success', 'warning'];
  var DARK_INK = '#0b0d14';
  var root = document.documentElement;
  var bgWanted = null;

  function osWants(query) {
    return typeof matchMedia === 'function' && matchMedia(query).matches;
  }
  function luminance(hex) {
    var n = parseInt(hex.slice(1), 16);
    var parts = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map(function (v) {
      v /= 255;
      return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
    });
    return 0.2126 * parts[0] + 0.7152 * parts[1] + 0.0722 * parts[2];
  }
  function contrast(hex) {
    var l = luminance(hex);
    return (l + 0.05) / (luminance(DARK_INK) + 0.05) >= 1.05 / (l + 0.05) ? DARK_INK : '#ffffff';
  }
  function mediaUrl(name) {
    if (/^data:/.test(name)) return name; // mock backend only
    return new URL('media/' + encodeURIComponent(name), location.href).href;
  }
  // The layer only turns on once the image has loaded, so a missing file leaves the plain theme.
  function setBackground(name) {
    if (name === bgWanted) return;
    bgWanted = name;
    if (!name) {
      root.dataset.bg = 'off';
      root.style.removeProperty('--bg-image');
      return;
    }
    var url = mediaUrl(name);
    var img = new Image();
    img.onload = function () {
      if (bgWanted !== name) return;
      root.style.setProperty('--bg-image', 'url("' + url + '")');
      root.dataset.bg = 'on';
    };
    img.onerror = function () {
      if (bgWanted === name) root.dataset.bg = 'off';
    };
    img.src = url;
  }
  function apply(ui) {
    var s = root.style;
    if (ui.theme) root.dataset.theme = ui.theme;
    if (ui.nav) root.dataset.nav = ui.nav;
    if (ui.density) root.dataset.density = ui.density;
    if (ui.font) root.dataset.font = ui.font;
    root.dataset.motion = ui.reduced_motion ? 'reduced' : 'full';
    root.dataset.transparency = ui.reduced_transparency || osWants('(prefers-reduced-transparency: reduce)') ? 'reduced' : 'full';
    if (ui.lite != null) root.dataset.lite = (ui.lite === true || ui.lite === '1' || ui.lite === 1) ? 'on' : 'off';
    if (ui.glass_intensity != null) s.setProperty('--glass-i', String(Number(ui.glass_intensity)));
    if (/^#[0-9a-fA-F]{6}$/.test(ui.accent || '')) {
      s.setProperty('--accent', ui.accent);
      s.setProperty('--accent-contrast', contrast(ui.accent));
    }
    if (ui.radius != null) s.setProperty('--radius', Number(ui.radius) + 'px');
    if (ui.bg_blur != null) s.setProperty('--bg-blur', Number(ui.bg_blur) + 'px');
    if (ui.bg_dim != null) s.setProperty('--bg-dim', String(Number(ui.bg_dim) / 100));
    if (ui.colors) {
      COLORS.forEach(function (key) {
        if (ui.colors[key]) s.setProperty('--' + key, ui.colors[key]);
        else s.removeProperty('--' + key);
      });
    }
    if (ui.bg_image != null) setBackground(ui.bg_image);
  }
  function parseColors(text) {
    try { return text ? JSON.parse(text) : {}; } catch (e) { return {}; }
  }
  var q = new URLSearchParams(location.search);
  apply({
    theme: q.get('theme'), nav: q.get('nav'), density: q.get('density'), font: q.get('font'),
    accent: q.get('accent'), radius: q.get('radius'), bg_blur: q.get('bg_blur'), bg_dim: q.get('bg_dim'),
    bg_image: q.get('bg_image') || '', colors: parseColors(q.get('colors')),
    reduced_motion: q.get('motion') === 'reduced', reduced_transparency: q.get('transparency') === 'reduced',
    glass_intensity: q.get('glass'), lite: q.get('lite')
  });
  // The splash only shows when the backend asks for it (splash=1), so plain browser runs and tests never wait for it.
  root.dataset.splash = q.get('splash') === '1' ? 'on' : 'off';
  window.__vxStart = { t0: performance.now(), splash: q.get('splash') === '1' };
  window.__vxTheme = { apply: apply, mediaUrl: mediaUrl, contrast: contrast };
})();
