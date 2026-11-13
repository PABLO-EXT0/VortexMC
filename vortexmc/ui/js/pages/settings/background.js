// Settings > Background: image picker with blur and dim.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { field, slider } from '../../components/controls.js';
import { dropzone } from '../../components/dropzone.js';
import { toast } from '../../components/toast.js';
import { adopt, commit, currentUi, preview } from '../../theme.js';
import { t } from '../../i18n.js';

export const MAX_BYTES = 10 * 1024 * 1024; // matches services/appearance.py

export function readBase64(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(',')[1] ?? '');
    reader.onerror = () => reject(new Error(`Could not read ${file.name}`));
    reader.readAsDataURL(file);
  });
}

export function renderBackground(host, redraw) {
  const ui = currentUi();
  const has = Boolean(ui.bg_image);
  const drop = dropzone({ title: has ? t('settings_background.replace_image') : t('settings_background.choose_image'), hint: t('settings_background.png_jpeg_webp_or_gif_up'),
    accept: ['image/png', 'image/jpeg', 'image/webp', 'image/gif'], maxBytes: MAX_BYTES,
    onFiles: async ([picked]) => {
      try { adopt(await api.set_background(await readBase64(picked))); redraw(); } catch (err) { toast.error(err.message || String(err)); }
    } });
  const remove = async () => {
    try { adopt(await api.clear_background()); redraw(); } catch (e) { toast.error(e.message || String(e)); }
  };
  const thumb = has
    ? h('span', { class: 'bg-thumb', role: 'img', 'aria-label': t('settings_background.current_background'), style: { backgroundImage: `url("${window.__vxTheme.mediaUrl(ui.bg_image)}")` } })
    : null;
  host.replaceChildren(...[
    has ? field(t('settings_background.image'), h('div', { class: 'row' }, thumb,
      h('button', { class: 'btn btn-ghost', type: 'button', dataset: { key: 'bg-remove' }, onclick: remove }, t('common.remove')))) : null,
    drop.el,
    has ? field(t('settings_background.blur'), slider({ name: 'blur', label: t('settings_background.background_blur'), min: 0, max: 30, value: ui.bg_blur, unit: ' px',
      onInput: (bg_blur) => preview({ bg_blur }), onCommit: (bg_blur) => commit({ bg_blur }) })) : null,
    has ? field(t('settings_background.dim'), slider({ name: 'dim', label: t('settings_background.background_dim'), min: 0, max: 90, value: ui.bg_dim, unit: '%',
      onInput: (bg_dim) => preview({ bg_dim }), onCommit: (bg_dim) => commit({ bg_dim }) })) : null,
  ].filter(Boolean));
}
