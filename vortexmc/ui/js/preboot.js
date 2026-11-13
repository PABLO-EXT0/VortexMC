/* Classic script, runs before first paint. Applies appearance values passed in the URL by the
   backend (main.boot_query) and exposes window.__vxTheme for the app to reuse. */
(function () {
  var color = window.__vxColor;
  var root = document.documentElement;
  var bgWanted = null;
  var bgCache = {}, bgOrder = [], BG_KEEP = 4;   // the last few pictures, kept decoded: Home and an instance's own wallpaper swap often
  var picture = null;   // the background picture's [brightest, darkest] tones: [] while it loads, null without one
  var lastUi = null;
  var scaleWanted = 1;
  var MIN_LAYOUT_W = 900; // layouts hold down to here: a big UI scale in a small window stops at the width that still fits

  function osWants(query) {
    return typeof matchMedia === 'function' && matchMedia(query).matches;
  }
  function fitScale() {
    root.style.setProperty('--ui-scale', String(Math.max(0.5, Math.min(scaleWanted, window.innerWidth / MIN_LAYOUT_W))));
  }
  function mediaUrl(name) {
    if (/^data:/.test(name)) return name; // mock backend only
    return new URL('media/' + encodeURIComponent(name), location.href).href;
  }
  // The picture's tones, read once from a small copy (the backdrop is blurred anyway): the 2nd and 98th percentile by
  // luminance, so one stray pixel does not decide the scrim. Unreadable (it never is for /media/): assume the worst.
  function measure(img) {
    try {
      var c = document.createElement('canvas'); c.width = 48; c.height = 27;
      var g = c.getContext('2d', { willReadFrequently: true });
      g.drawImage(img, 0, 0, 48, 27);
      var d = g.getImageData(0, 0, 48, 27).data, px = [];
      for (var i = 0; i < d.length; i += 4) {
        var hex = '#' + [d[i], d[i + 1], d[i + 2]].map(function (v) { return v.toString(16).padStart(2, '0'); }).join('');
        px.push([color.luminance(hex), hex]);
      }
      px.sort(function (a, b) { return a[0] - b[0]; });
      return [px[Math.floor(px.length * 0.98)][1], px[Math.floor(px.length * 0.02)][1]];
    } catch (e) { return []; }
  }
  // The layer only turns on once the image has loaded, so a missing file leaves the plain theme. Until then the
  // glass and scrim floors assume the worst picture; after, they fit this one.
  function setBackground(name) {
    if (name === bgWanted) return;
    bgWanted = name;
    if (!name) {
      picture = null;
      ghost('');
      root.dataset.bg = 'off';
      root.style.removeProperty('--bg-image');
      if (lastUi) paint(lastUi);
      return;
    }
    var hit = bgCache[name];      // a picture seen before is already decoded and measured: the swap is one step, inside a crossfade
    if (hit) { show(name, hit); return; }
    picture = [];
    if (lastUi) paint(lastUi);
    var url = mediaUrl(name);
    var img = new Image();
    img.onload = function () {
      // decode off the main thread first, so the first paint of a big picture does not stall the page
      (img.decode ? img.decode() : Promise.resolve()).catch(function () {}).then(function () {
        if (bgWanted !== name) return;
        var entry = { img: img, url: url, picture: measure(img) };
        bgOrder.push(name);
        bgCache[name] = entry;
        if (bgOrder.length > BG_KEEP) delete bgCache[bgOrder.shift()];
        show(name, entry);
      });
    };
    img.onerror = function () {
      if (bgWanted !== name) return;
      picture = null;
      root.dataset.bg = 'off';
      if (lastUi) paint(lastUi);
    };
    img.src = url;
  }
  // The old picture stays as a copy that fades out over the new one (opacity only, so it costs one composited layer): a swap that
  // lands after the page-wide crossfade, or on a glass theme, would otherwise pop.
  function ghost(next) {
    var old = root.style.getPropertyValue('--bg-image');
    if (root.dataset.bg !== 'on' || !old || old === next || root.dataset.motion === 'reduced' || root.dataset.fading) return;
    document.querySelectorAll('.bg-ghost').forEach(function (g) { g.remove(); });
    var g = document.createElement('div');
    g.className = 'bg-ghost';
    g.setAttribute('aria-hidden', 'true');
    g.style.backgroundImage = old;
    g.addEventListener('animationend', function () { g.remove(); });
    document.body.append(g);
  }
  function show(name, entry) {
    ghost('url("' + entry.url + '")');
    picture = entry.picture;
    if (lastUi) paint(lastUi);
    root.style.setProperty('--bg-image', 'url("' + entry.url + '")');
    root.dataset.bg = 'on';
  }
  // The theme's colours and the glass for this look (color_core.js), written as inline custom properties.
  function paint(whole) {
    var s = root.style, vars = color.cssVars(whole, picture);
    root.dataset.surface = color.surfaceOf(whole);
    color.MANAGED.forEach(function (name) {
      if (vars[name] != null) s.setProperty(name, vars[name]);
      else s.removeProperty(name);
    });
    // One switch for glass.css: translucent surfaces only when the look asks for them and nothing asks for solid.
    root.dataset.glass = root.dataset.surface !== 'solid' && root.dataset.transparency !== 'reduced' ? 'on' : 'off';
  }
  function apply(ui) {
    var s = root.style;
    if (ui.theme) root.dataset.theme = ui.theme;
    if (ui.nav) root.dataset.nav = ui.nav;
    if (ui.nav_compact != null) root.dataset.rail = ui.nav_compact ? 'compact' : 'wide';
    if (ui.density) root.dataset.density = ui.density;
    if (ui.font) root.dataset.font = ui.font;
    root.dataset.motion = ui.reduced_motion ? 'reduced' : 'full';
    if (ui.layout) root.dataset.layout = /^(vortex|prismlayout|xmcllayout|critlayout|leatherlayout)$/.test(ui.layout) ? ui.layout : 'vortex';
    if (ui.lite != null) root.dataset.lite = (ui.lite === true || ui.lite === '1' || ui.lite === 1) ? 'on' : 'off';
    // Lite drops the blur: the same solid surfaces as reduced transparency.
    root.dataset.transparency = ui.reduced_transparency || osWants('(prefers-reduced-transparency: reduce)')
      || root.dataset.lite === 'on' ? 'reduced' : 'full';
    if (ui.glass_intensity != null) s.setProperty('--glass-i', String(Number(ui.glass_intensity)));
    if (ui.radius != null) s.setProperty('--radius', Number(ui.radius) + 'px');
    if (ui.bg_blur != null) s.setProperty('--bg-blur', Number(ui.bg_blur) + 'px');
    if (ui.bg_dim != null) s.setProperty('--bg-dim', String(Number(ui.bg_dim) / 100));
    if (ui.ui_scale != null) { scaleWanted = Number(ui.ui_scale) / 100; fitScale(); }
    if (ui.theme) {
      var whole = {};
      for (var key in ui) whole[key] = ui[key];
      whole.theme = root.dataset.theme;
      lastUi = whole;
      paint(whole);
    } else if (lastUi) paint(lastUi);
    if (ui.bg_image != null) setBackground(ui.bg_image);
  }
  function parseColors(text) {
    try { return text ? JSON.parse(text) : {}; } catch (e) { return {}; }
  }
  function num(value) { return value === null || value === '' ? null : Number(value); }
  var q = new URLSearchParams(location.search);
  // WebKitGTK gets a lighter blur (tokens.css).
  root.dataset.engine = /Chrom(e|ium)|Edg\//.test(navigator.userAgent) ? 'chromium' : 'webkit';
  apply({
    theme: q.get('theme') || 'dark', nav: q.get('nav'), nav_compact: q.get('rail') === 'compact', density: q.get('density'), font: q.get('font'),
    accent: q.get('accent'), radius: q.get('radius'), bg_blur: q.get('bg_blur'), bg_dim: q.get('bg_dim'),
    bg_image: q.get('bg_image') || '', colors: parseColors(q.get('colors')),
    reduced_motion: q.get('motion') === 'reduced', reduced_transparency: q.get('transparency') === 'reduced',
    glass_intensity: q.get('glass'), lite: q.get('lite'), surface_style: q.get('surface'), layout: q.get('layout') || 'vortex',
    tint_hue: num(q.get('hue')), tint_strength: num(q.get('strength')), warmth: num(q.get('warmth')),
    glass_blur: num(q.get('gblur')), glass_opacity: num(q.get('gopacity')), glass_sat: num(q.get('gsat')),
    border_strength: num(q.get('border')), shadow_strength: num(q.get('shadow')), ui_scale: num(q.get('scale'))
  });
  // The window is frameless or not from the moment it opens, so this is read once and never follows a setting change.
  root.dataset.titlebar = q.get('titlebar') === '1' ? 'on' : 'off';
  window.addEventListener('resize', fitScale);
  // The splash only shows when the backend asks for it (splash=1), so plain browser runs and tests never wait for it.
  // Reduced motion (the setting or the system) skips it: the app simply appears.
  var calm = q.get('motion') === 'reduced' || (window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches);
  var splash = q.get('splash') === '1' && !calm;
  root.dataset.splash = splash ? 'on' : 'off';
  window.__vxStart = { t0: performance.now(), splash: splash };
  window.__vxTheme = { apply: apply, mediaUrl: mediaUrl, contrast: color.onColor };
})();
