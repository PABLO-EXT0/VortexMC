// An instance's picture, and the dialogs that change it. Global (every layout shows and edits it the same way): the instance's
// `icon` field is a built-in key, "custom" (the picture it uploaded, `icon_data`) or empty (the cube).
// Built-in keys are Crit Launcher's set drawn with Lucide glyphs and VortexMC's own pixel blocks (block_icons.js); the list the
// backend accepts is services/instance_icons.py.
import { api } from '../api.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { openDialog } from './dialog.js';
import { askName } from './name_dialog.js';
import { toast } from './toast.js';
import { BLOCK_KEYS, blockSvg } from './block_icons.js';
import { decode, encode } from '../hero/picture_io.js';
import { t } from '../i18n.js';

// Key -> sprite name for the glyph set ("scroll" is Crit's own scroll glyph, "cloth" a folded cloth).
const GLYPHS = { box: 'box', shirt: 'shirt', cloth: 'layers', scroll: 'scroll-text', flame: 'flame', hammer: 'hammer', circle: 'circle', triangle: 'triangle', star: 'star',
  hexagon: 'hexagon', diamond: 'diamond', heart: 'heart', cat: 'cat', ghost: 'ghost', zap: 'zap', gem: 'gem' };
const NAMES = () => ({ box: t('instance_icon.box'), shirt: t('instance_icon.shirt'), cloth: t('instance_icon.cloth'), scroll: t('instance_icon.scroll'), flame: t('instance_icon.flame'), hammer: t('instance_icon.hammer'),
  circle: t('instance_icon.circle'), triangle: t('instance_icon.triangle'), star: t('instance_icon.star'), hexagon: t('instance_icon.hexagon'), diamond: t('instance_icon.diamond'), heart: t('instance_icon.heart'),
  cat: t('instance_icon.cat'), ghost: t('instance_icon.ghost'), zap: t('instance_icon.zap'), gem: t('instance_icon.gem'),
  workbench: t('instance_icon.workbench'), enchanter: t('instance_icon.enchanter'), chest: t('instance_icon.chest'), furnace: t('instance_icon.furnace'), grass: t('instance_icon.grass'), dirt: t('instance_icon.dirt'),
  stone: t('instance_icon.stone'), ore: t('instance_icon.ore'), crate: t('instance_icon.crate'), bookshelf: t('instance_icon.bookshelf'), lantern: t('instance_icon.lantern'), anvil: t('instance_icon.anvil') });

/** The instance's picture, `size` px: its upload, a block, a glyph, or the cube. Always a fresh node. */
export function instanceGlyph(instance, size = 20) {
  const key = instance?.icon;
  if (key === 'custom' && instance.icon_data) return h('img', { class: 'instance-glyph', src: instance.icon_data, alt: '', width: size, height: size, style: { imageRendering: 'pixelated', objectFit: 'cover', borderRadius: 'inherit' } });
  if (BLOCK_KEYS.includes(key)) return blockSvg(key, size);
  return icon(GLYPHS[key] ?? 'box', size);
}

/** Ask for a new display name and save it. The folder, saves and links are not touched. Resolves with the saved instance or null. */
export async function renameInstance(instance) {
  const name = await askName({ title: t('instance_icon.rename_title', { name: instance.name }), value: instance.name, confirm: t('instance_icon.rename') });
  if (!name || name === instance.name) return null;
  try { return await api.update_instance(instance.id, { name }); } catch (e) { toast.error(e.message); return null; }
}

/** The icon picker: the glyphs, the blocks, an upload, and the default. Resolves with the saved instance, or null if nothing changed. */
export function pickInstanceIcon(instance) {
  return new Promise((resolve) => {
    let saved = null;
    const names = NAMES();
    const apply = async (call) => {
      try { saved = await call(); dlg.close(); } catch (e) { toast.error(e.message); }
    };
    const tile = (key, face) => h('button', { class: `icon-pick${instance.icon === key ? ' is-on' : ''}`, type: 'button', title: names[key], 'aria-label': names[key], 'aria-pressed': String(instance.icon === key), dataset: { key },
      onclick: () => apply(() => api.set_instance_icon(instance.id, key)) }, face);
    const file = h('input', { type: 'file', accept: 'image/png,image/jpeg,image/webp', hidden: true, onchange: async (e) => {
      const f = e.target.files[0];
      e.target.value = '';
      if (!f) return;
      try {
        const { img } = await decode(f);
        await apply(() => api.upload_instance_icon(instance.id, encode(img, { side: 128, square: true })));
      } catch { toast.error(t('instance_icon.not_a_picture')); }
    } });
    const body = h('div', { class: 'stack' },
      h('div', { class: 'icon-grid', role: 'group', 'aria-label': t('instance_icon.icons') }, Object.keys(GLYPHS).map((k) => tile(k, icon(GLYPHS[k], 24)))),
      h('div', { class: 'icon-grid', role: 'group', 'aria-label': t('instance_icon.blocks') }, BLOCK_KEYS.map((k) => tile(k, blockSvg(k, 28)))),
      h('div', { class: 'row' },
        h('button', { class: 'btn', type: 'button', dataset: { key: 'upload-icon' }, onclick: () => file.click() }, icon('upload'), t('instance_icon.upload')),
        instance.icon_data ? h('button', { class: `btn${instance.icon === 'custom' ? ' btn-primary' : ''}`, type: 'button', dataset: { key: 'use-picture' }, onclick: () => apply(() => api.set_instance_icon(instance.id, 'custom')) }, t('instance_icon.use_my_picture')) : null,
        h('button', { class: 'btn btn-ghost', type: 'button', dataset: { key: 'default-icon' }, onclick: () => apply(() => api.set_instance_icon(instance.id, '')) }, t('instance_icon.default')), file));
    const dlg = openDialog({ title: t('instance_icon.change_title', { name: instance.name }), body, wide: true, actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel'))] });
    dlg.el.addEventListener('close', () => resolve(saved));
  });
}
