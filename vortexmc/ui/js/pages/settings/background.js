// Settings > Background: image picker with blur and dim.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { field, slider } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { adopt, commit, currentUi, preview } from '../../theme.js';
import { t } from '../../i18n.js';

const MAX_BYTES = 10 * 1024 * 1024; // matches services/appearance.py

function readBase64(file) {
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
  const choose = h('button', { class: 'btn', type: 'button', dataset: { key: 'bg-choose' }, onclick: () => file.click() }, has ? t('settings_background.replace_image') : t('settings_background.choose_image'));
  const file = h('input', { type: 'file', accept: 'image/png,image/jpeg,image/webp,image/gif', hidden: true, onchange: async (e) => {
    const picked = e.target.files[0];
    e.target.value = '';
    if (!picked) return;
    if (picked.size > MAX_BYTES) { toast.error(t('settings_background.that_image_is_too_large_10')); return; }
    choose.disabled = true;
    choose.textContent = t('settings_background.adding_image');
    try {
      adopt(await api.set_background(await readBase64(picked)));
    } catch (err) { toast.error(err.message || String(err)); }
    redraw();
  } });
  const remove = async () => {
    try { adopt(await api.clear_background()); redraw(); } catch (e) { toast.error(e.message || String(e)); }
  };
  const thumb = has
    ? h('span', { class: 'bg-thumb', role: 'img', 'aria-label': t('settings_background.current_background'), style: { backgroundImage: `url("${window.__vxTheme.mediaUrl(ui.bg_image)}")` } })
    : null;
  host.replaceChildren(...[
    field(t('settings_background.image'), h('div', { class: 'row' }, thumb, choose,
      has ? h('button', { class: 'btn btn-ghost', type: 'button', dataset: { key: 'bg-remove' }, onclick: remove }, t('common.remove')) : null, file),
    t('settings_background.png_jpeg_webp_or_gif_up')),
    has ? field(t('settings_background.blur'), slider({ name: 'blur', label: t('settings_background.background_blur'), min: 0, max: 30, value: ui.bg_blur, unit: ' px',
      onInput: (bg_blur) => preview({ bg_blur }), onCommit: (bg_blur) => commit({ bg_blur }) })) : null,
    has ? field(t('settings_background.dim'), slider({ name: 'dim', label: t('settings_background.background_dim'), min: 0, max: 90, value: ui.bg_dim, unit: '%',
      onInput: (bg_dim) => preview({ bg_dim }), onCommit: (bg_dim) => commit({ bg_dim }) })) : null,
  ].filter(Boolean));
}
