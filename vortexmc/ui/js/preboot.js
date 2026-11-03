/* Classic script, runs before first paint. Applies theme values passed in the URL by the
   backend and exposes window.__vxTheme.apply(ui) for the app to reuse. */
(function () {
  function contrast(hex) {
    var n = parseInt(hex.slice(1), 16);
    var lum = 0.299 * ((n >> 16) & 255) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255);
    return lum > 150 ? '#0b0d14' : '#ffffff';
  }
  function apply(ui) {
    var r = document.documentElement;
    if (ui.theme) r.dataset.theme = ui.theme;
    if (ui.nav) r.dataset.nav = ui.nav;
    if (ui.density) r.dataset.density = ui.density;
    r.dataset.motion = ui.reduced_motion ? 'reduced' : 'full';
    if (/^#[0-9a-fA-F]{6}$/.test(ui.accent || '')) {
      r.style.setProperty('--accent', ui.accent);
      r.style.setProperty('--accent-contrast', contrast(ui.accent));
    }
  }
  var q = new URLSearchParams(location.search);
  apply({
    theme: q.get('theme'), nav: q.get('nav'), density: q.get('density'),
    accent: q.get('accent'), reduced_motion: q.get('motion') === 'reduced'
  });
  window.__vxTheme = { apply: apply };
})();
