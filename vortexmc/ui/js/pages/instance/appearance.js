// Instance > Appearance: a look this instance wears while its page is open (theme, accent, corners, font, size).
// It is one saved preset owned by the instance, stored and bound through the same preset engine and config the global
// presets use (ui.presets, ui.instance_presets), so nothing new is saved and old configs load as before.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { colorField } from '../../components/colorpicker.js';
import { dropzone } from '../../components/dropzone.js';
import { MAX_BYTES, readBase64 } from '../settings/background.js';
import { select, slider, toggle } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { adopt, commit, currentUi, saved } from '../../theme.js';
import { auditLook } from '../../theme_audit.js';
import { auditMessage } from '../../components/theme_editor_fields.js';
import { ACCENTS, BASES, FONTS, LOOK_DEFAULTS } from '../../presets.js';
import { bindPreset, bindingKey, capturePreset, findPreset, presetValues, rebind } from '../../preset_engine.js';
import { presetRow, sheet, sheetRow } from './settings.js';
import { t } from '../../i18n.js';

const MAX_PRESETS = 32;   // core/appearance_schema.py MAX_RECORDS
const fail = (e) => toast.error(e.message || String(e));

// A record id the backend accepts (lowercase letters, digits, dashes) that stays the same for one instance.
export function ownId(instanceId) {
  let n = 5381;
  for (const c of String(instanceId)) n = ((n * 33) ^ c.charCodeAt(0)) >>> 0;
  return `i-${n.toString(36)}`;
}
// The name must be plain text to the backend: no markup characters, no addresses.
const lookName = (name) => (String(name).replace(/[<>{}]|:\/\//g, ' ').trim().slice(0, 56) || t('instance_appearance.instance_look'));

export function appearanceView(ctx) {
  const { instance } = ctx;
  const rid = ownId(instance.id);
  const el = h('div', { class: 'stack page-stack inst-settings inst-appearance' });
  const own = () => currentUi().presets.find((p) => p.id === rid) ?? null;
  const boundId = () => currentUi().instance_presets[bindingKey(instance.id)] ?? '';

  // The preset's values change; the page wearing it is re-dressed at once.
  function set(patch) {
    const p = own();
    if (!p) return;
    const values = { ...p.values, ...patch };
    const fails = auditLook({ ...LOOK_DEFAULTS, ...values });
    if (fails.length) { toast.error(auditMessage(fails[0])); draw(); return; }
    commit({ presets: currentUi().presets.map((r) => (r.id === rid ? { ...r, values } : r)) });
    rebind();
  }

  function enable() {
    const ui = currentUi();
    if (!own() && ui.presets.length >= MAX_PRESETS) { toast.error(t('instance_appearance.too_many')); return; }
    const from = findPreset(boundId(), ui);
    const { bg_image: _main, ...values } = from ? { ...presetValues(from) } : capturePreset(ui);   // no picture of its own yet: the main background shows
    const presets = [...ui.presets.filter((p) => p.id !== rid), { id: rid, name: lookName(instance.name), values }];
    commit({ presets });
    bindPreset(instance.id, rid);
    draw();
  }
  function disable() {
    commit({ presets: currentUi().presets.filter((p) => p.id !== rid) });
    bindPreset(instance.id, '');
    draw();
  }

  const exportLook = async () => {
    try { const { name } = await api.export_preset(rid); toast.success(t('appearance.exported_file', { name })); } catch (e) { fail(e); }
  };
  const file = h('input', { type: 'file', accept: '.json,application/json', hidden: true, onchange: async (e) => {
    const picked = e.target.files[0];
    e.target.value = '';
    if (!picked) return;
    try {
      const before = new Set(currentUi().presets.map((p) => p.id));
      const config = await api.import_preset(await picked.text());
      adopt(config);
      const added = config.ui.presets.find((p) => !before.has(p.id));
      if (added) bindPreset(instance.id, added.id);
      toast.success(t('settings_theme.imported_name', { name: picked.name }));
      draw();
    } catch (err) { fail(err); }
  } });

  // The instance's own wallpaper, shown instead of the main background while its page is open.
  const wallpaperChange = async (call) => {
    try { await saved(); adopt(await call()); rebind(); draw(); } catch (e) { fail(e); }   // the look must be on the backend before a picture is added to it
  };
  function wallpaperRow(v) {
    const has = Boolean(v.bg_image);
    const drop = dropzone({ title: has ? t('settings_background.replace_image') : t('settings_background.choose_image'), hint: t('settings_background.png_jpeg_webp_or_gif_up'),
      accept: ['image/png', 'image/jpeg', 'image/webp', 'image/gif'], maxBytes: MAX_BYTES,
      onFiles: ([picked]) => wallpaperChange(async () => api.set_look_background(rid, await readBase64(picked))) });
    const thumb = has ? h('span', { class: 'bg-thumb', role: 'img', 'aria-label': t('settings_background.current_background'), style: { backgroundImage: `url("${window.__vxTheme.mediaUrl(v.bg_image)}")` } }) : null;
    return sheetRow(t('instance_appearance.wallpaper'), t('instance_appearance.wallpaper_hint'), h('div', { class: 'stack te-tight' },
      has ? h('div', { class: 'row' }, thumb, h('button', { class: 'btn btn-ghost', type: 'button', dataset: { key: 'inst-bg-remove' }, onclick: () => wallpaperChange(() => api.clear_look_background(rid)) }, t('instance_appearance.use_main_background'))) : null,
      drop.el));
  }

  function draw() {
    const mine = own();
    const wears = boundId();
    const v = mine ? presetValues(mine) : null;
    const on = Boolean(mine) && wears === rid;
    const swatches = () => h('div', { class: 'swatches' }, ACCENTS.map((c) => h('button', { class: 'swatch', type: 'button', style: { background: c }, 'aria-label': t('settings_theme.accent_c', { c }),
      'aria-pressed': String(v.accent === c), onclick: () => { set({ accent: c }); draw(); } })));
    const accent = v ? h('div', { class: 'stack te-tight' }, colorField({ value: v.accent, label: t('settings_theme.pick_accent_color'), name: 'inst-accent', onChange: (c) => { set({ accent: c }); draw(); } }).el, swatches()) : null;
    el.replaceChildren(
      h('section', { class: 'card inst-sheet' },
        sheet(t('instance_appearance.title'),
          sheetRow(t('instance_appearance.custom_look'), on ? t('instance_appearance.custom_look_on') : t('instance_appearance.custom_look_off'),
            toggle({ name: 'inst-look-on', label: t('instance_appearance.custom_look'), checked: on, onChange: (yes) => (yes ? enable() : disable()) })),
          on ? null : presetRow(instance),
          on ? sheetRow(t('appearance.mode'), null, select({ name: 'inst-theme', label: t('appearance.mode'), value: v.theme, options: BASES.map((b) => [b.id, b.name]),
            onChange: (theme) => { set({ theme, theme_id: theme, colors: {} }); draw(); } })) : null,
          on ? sheetRow(t('settings_theme.accent_color'), null, accent) : null,
          on ? wallpaperRow(v) : null,
          on ? sheetRow(t('instance_appearance.rounded_corners'), t('instance_appearance.rounded_corners_hint'),
            toggle({ name: 'inst-rounded', label: t('instance_appearance.rounded_corners'), checked: v.radius > 0, onChange: (round) => { set({ radius: round ? 12 : 0 }); draw(); } })) : null,
          on ? sheetRow(t('settings_layout.font'), t('instance_appearance.font_hint'), select({ name: 'inst-font', label: t('settings_layout.font'), value: v.font, options: FONTS, onChange: (font) => set({ font }) })) : null,
          on ? sheetRow(t('appearance.ui_scale'), null, slider({ name: 'inst-scale', label: t('appearance.ui_scale'), min: 80, max: 130, step: 5, value: v.ui_scale, unit: '%', onCommit: (ui_scale) => set({ ui_scale }) })) : null)),
      mine ? h('section', { class: 'card inst-sheet' },
        sheet(t('instance_appearance.share'),
          sheetRow(t('instance_appearance.share_look'), t('instance_appearance.share_look_hint'), h('div', { class: 'row' },
            h('button', { class: 'btn', type: 'button', dataset: { key: 'inst-look-export' }, onclick: exportLook }, icon('download'), t('instance_appearance.export')),
            h('button', { class: 'btn', type: 'button', dataset: { key: 'inst-look-import' }, onclick: () => file.click() }, icon('upload'), t('instance_appearance.import')), file)))) : h('section', { class: 'card inst-sheet' },
        sheet(t('instance_appearance.share'),
          sheetRow(t('instance_appearance.import'), t('instance_appearance.import_hint'),
            h('div', { class: 'row' }, h('button', { class: 'btn', type: 'button', dataset: { key: 'inst-look-import' }, onclick: () => file.click() }, icon('upload'), t('instance_appearance.import')), file)))));
  }
  draw();
  return { el, refresh: draw };
}
