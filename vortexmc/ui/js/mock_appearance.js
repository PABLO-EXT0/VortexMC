// Mock of the theme and preset bridge methods, with the same limits as services/appearance.py.
// &preset=dusk shows a preset's id as selected; &hue= &strength= &warmth= &surface= &scale= start from that look (previews, tests).
export const APPEARANCE_DEFAULTS = { theme_id: 'dark', preset_id: 'ember', themes: [], presets: [], instance_presets: {}, tint_hue: 72, tint_strength: 0, tint_auto: 'off', warmth: 0,
  surface_style: 'auto', glass_blur: -1, glass_opacity: -1, glass_sat: 180, border_strength: 50, shadow_strength: 100, ui_scale: 100, backdrop: 'auto',
  ambient: true, ambient_particles: 'embers', ambient_spotlight: true,
  pano_id: '', pano_game: '', pano_time: 'auto', pano_blur: 0, pano_dim: 0, pano_saturation: 100, pano_tint: 0, pano_speed: 30, pano_parallax: 50, pano_vignette: 40, pano_scrim: 50,
  skin_source: 'account', skin_file: '', skin_variant: 'classic', cape_file: '', flat_file: '', panoramas: [], track_outside: false, community_url: '' };

const THEME_FIELDS = ['theme', 'accent', 'colors', 'density', 'radius', 'font', 'glass_intensity', 'tint_hue', 'tint_strength', 'warmth', 'surface_style', 'glass_blur',
  'glass_opacity', 'glass_sat', 'border_strength', 'shadow_strength', 'ui_scale', 'backdrop'];
const MAX_CHARS = 256 * 1024;
const num = (q, key) => (q.get(key) === null ? {} : { [{ hue: 'tint_hue', strength: 'tint_strength', warmth: 'warmth', scale: 'ui_scale' }[key]]: Number(q.get(key)) });

export const lookQuery = (q) => ({ ...num(q, 'hue'), ...num(q, 'strength'), ...num(q, 'warmth'), ...num(q, 'scale'),
  ...(q.get('surface') && { surface_style: q.get('surface') }), ...(q.get('preset') && { preset_id: q.get('preset') }),
  // Alive layer (P3): &ambient=0 &ambp=snow (particle kind) &spot=0 &degrade=2 &autodegrade=0. &saver=1 is read by alive/power.js.
  ...(q.get('ambient') && { ambient: q.get('ambient') === '1' }), ...(q.get('ambp') && { ambient_particles: q.get('ambp') }),
  ...(q.get('spot') && { ambient_spotlight: q.get('spot') === '1' }), ...(q.get('degrade') && { degrade: Number(q.get('degrade')) }),
  ...(q.get('autodegrade') && { auto_degrade: q.get('autodegrade') === '1' }) });

export function mockAppearance({ ok, fail, config }) {
  const read = (text, format, label) => {
    if (text.length > MAX_CHARS) return { error: fail('validation', 'That file is too large (256 KB maximum)') };
    let raw = null;
    try { raw = JSON.parse(text); } catch { return { error: fail('validation', 'That file is not valid JSON') }; }
    if (raw?.format !== format) return { error: fail('validation', `That file is not a VortexMC ${label}`) };
    return { raw };
  };
  const id = () => `u-${Math.random().toString(36).slice(2, 14)}`;
  return {
    export_theme: (name) => ok({ name: `${name}.vortextheme.json`, path: `/mock/themes/${name}.vortextheme.json` }),
    import_theme: (text) => {
      const { raw, error } = read(text, 'vortexmc-theme', 'theme');
      if (error) return error;
      const unknown = Object.keys(raw).filter((k) => !['format', 'version', 'name', ...THEME_FIELDS].includes(k));
      if (unknown.length) return fail('validation', `Theme file: unknown values: ${unknown.join(', ')}`);
      const values = { colors: {}, ...Object.fromEntries(THEME_FIELDS.filter((k) => raw[k] !== undefined).map((k) => [k, raw[k]])) };
      const ui = config().ui;
      const rid = id();
      ui.themes = [...ui.themes, { id: rid, name: raw.name || 'Imported theme', values }];
      Object.assign(ui, values, { theme_id: rid, preset_id: '' });
      return ok(structuredClone(config()));
    },
    export_preset: (presetId) => {
      const record = config().ui.presets.find((r) => r.id === presetId);
      return record ? ok({ name: `${record.name}.vortexpreset.json`, path: `/mock/themes/${record.name}.vortexpreset.json` }) : fail('validation', 'That preset no longer exists');
    },
    import_preset: (text) => {
      const { raw, error } = read(text, 'vortexmc-preset', 'preset');
      if (error) return error;
      const ui = config().ui;
      ui.presets = [...ui.presets, { id: id(), name: raw.name || 'Imported preset', values: raw.values ?? {} }];
      return ok(structuredClone(config()));
    },
  };
}
