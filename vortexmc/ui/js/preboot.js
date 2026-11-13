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
  // The blurred backdrop is baked once into a small picture instead of being blurred by the compositor: a CSS blur on a window-sized layer
  // is redone on every repaint and every swap (and again under every frosted panel); a quarter-size bitmap blurred once costs nothing after.
  // Engines whose canvas has no filter keep the CSS blur (data-bg-baked stays off).
  var BAKE_K = 4, bakeOk = (function () { try { return 'filter' in document.createElement('canvas').getContext('2d'); } catch (e) { return false; } })();
  function blurNow() { return parseFloat(getComputedStyle(root).getPropertyValue('--bg-blur')) || 0; }
  function bake(entry) {
    var blur = blurNow(), key = blur + 'x' + window.innerWidth + 'x' + window.innerHeight;
    if (!bakeOk || blur <= 0) return Promise.resolve(null);
    if (entry.baked && entry.baked.key === key) return Promise.resolve(entry.baked);
    var w = Math.ceil((window.innerWidth + 4 * blur) / BAKE_K), h = Math.ceil((window.innerHeight + 4 * blur) / BAKE_K);   // the layer is inset by -2 blur on every side
    var c = document.createElement('canvas'); c.width = w; c.height = h;
    var img = entry.img, r = Math.max(w / img.naturalWidth, h / img.naturalHeight), dw = Math.ceil(img.naturalWidth * r), dh = Math.ceil(img.naturalHeight * r);
    // The big picture is scaled down off the main thread (createImageBitmap); only the small copy is blurred and encoded here.
    var small = window.createImageBitmap ? createImageBitmap(img, { resizeWidth: dw, resizeHeight: dh, resizeQuality: 'medium' }).catch(function () { return img; }) : Promise.resolve(img);
    return small.then(function (src) {
      var g = c.getContext('2d');
      g.filter = 'blur(' + (blur / BAKE_K) + 'px)';
      g.drawImage(src, (w - dw) / 2, (h - dh) / 2, dw, dh);
      if (src.close) src.close();
      return finish(c, entry, key);
    });
  }
  function finish(c, entry, key) {
    return new Promise(function (resolve) {
      c.toBlob(function (blob) {
        if (!blob) { resolve(null); return; }
        var url = URL.createObjectURL(blob), look = new Image();
        var done = function () { if (entry.baked) { var old = entry.baked.url; setTimeout(function () { URL.revokeObjectURL(old); }, 2000); } entry.baked = { key: key, url: url }; resolve(entry.baked); };
        look.onload = function () { (look.decode ? look.decode() : Promise.resolve()).catch(function () {}).then(done); };
        look.onerror = function () { resolve(null); };
        look.src = url;
      }, 'image/jpeg', 0.9);
    });
  }
  function remember(name, img, url) {
    var entry = bgCache[name] || { img: img, url: url, picture: measure(img) };
    if (!bgCache[name]) {
      bgOrder.push(name);
      bgCache[name] = entry;
      if (bgOrder.length > BG_KEEP) { var gone = bgCache[bgOrder[0]]; delete bgCache[bgOrder.shift()]; if (gone && gone.baked) setTimeout(function () { URL.revokeObjectURL(gone.baked.url); }, 1000); }
    }
    return entry;
  }
  // Load, decode, measure and bake a picture that is about to be shown (an instance page is opening), without showing it: when the swap
  // comes it is one step. Nothing happens for a picture already ready.
  var warming = {};
  function warm(name) {
    if (!name || warming[name]) return;
    if (bgCache[name]) { if (bgCache[name] && bakeOk) bake(bgCache[name]); return; }
    warming[name] = true;
    var img = new Image(), url = mediaUrl(name), end = function () { delete warming[name]; };
    img.onload = function () { (img.decode ? img.decode() : Promise.resolve()).catch(function () {}).then(function () { bake(remember(name, img, url)).then(end, end); }); };
    img.onerror = end;
    img.src = url;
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
    if (hit) {
      if (!bakeOk || !blurNow() || (hit.baked && hit.baked.key === blurNow() + 'x' + window.innerWidth + 'x' + window.innerHeight)) show(name, hit);
      else bake(hit).then(function () { if (bgWanted === name) show(name, hit); });
      return;
    }
    picture = [];
    if (lastUi) paint(lastUi);
    var url = mediaUrl(name);
    var img = new Image();
    img.onload = function () {
      // decode off the main thread first, so the first paint of a big picture does not stall the page
      (img.decode ? img.decode() : Promise.resolve()).catch(function () {}).then(function () {
        if (bgWanted !== name) return;
        var entry = remember(name, img, url);
        bake(entry).then(function () { if (bgWanted === name) show(name, entry); });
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
    g.dataset.baked = root.dataset.bgBaked || 'off';
    g.addEventListener('animationend', function () { g.remove(); });
    document.body.append(g);
  }
  function show(name, entry) {
    var baked = bakeOk && blurNow() > 0 && entry.baked && entry.baked.key === blurNow() + 'x' + window.innerWidth + 'x' + window.innerHeight ? entry.baked.url : '';
    var next = 'url("' + (baked || entry.url) + '")';
    ghost(next);
    picture = entry.picture;
    if (lastUi) paint(lastUi);
    root.style.setProperty('--bg-image', next);
    root.dataset.bgBaked = baked ? 'on' : 'off';
    root.dataset.bg = 'on';
  }
  // The blur or the window size changed: bake again for the picture on screen (no ghost, no crossfade: the picture is the same).
  var rebakeTimer = 0;
  function rebake(now) {
    clearTimeout(rebakeTimer);
    rebakeTimer = setTimeout(function () {
      var name = bgWanted, entry = name && bgCache[name];
      if (!entry) return;
      bake(entry).then(function (b) {
        if (bgWanted !== name) return;
        root.style.setProperty('--bg-image', 'url("' + (b ? b.url : entry.url) + '")');
        root.dataset.bgBaked = b ? 'on' : 'off';
      });
    }, now ? 0 : 200);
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
    if (ui.bg_blur != null) { var was = blurNow(); s.setProperty('--bg-blur', Number(ui.bg_blur) + 'px'); if (was !== blurNow() && bgWanted) rebake(); }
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
  window.addEventListener('resize', function () { if (bgWanted) rebake(); });
  // The splash only shows when the backend asks for it (splash=1), so plain browser runs and tests never wait for it.
  // Reduced motion (the setting or the system) skips it: the app simply appears.
  var calm = q.get('motion') === 'reduced' || (window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches);
  var splash = q.get('splash') === '1' && !calm;
  root.dataset.splash = splash ? 'on' : 'off';
  window.__vxStart = { t0: performance.now(), splash: splash };
  window.__vxTheme = { apply: apply, warm: warm, mediaUrl: mediaUrl, contrast: color.onColor };
})();
